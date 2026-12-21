//! Structured search. The screen provides choices and decides how to run a query.
use crate::{TextInput, icons, theme::rgb};
use rune::{El, Icon, InputMode, Key, KeyEvent, TextEdit, Tx, col, el, icon, row, text};
use rune_kit::{ComboboxOption, Kit, Placement, PopupItem, PopupList};
use std::{ops::Range, rc::Rc, sync::Arc};

/// A shortcut and its possible values. Share a large catalog across renders with an `Arc`.
#[derive(Clone)]
pub struct SearchField {
    key: String,
    options: Arc<[ComboboxOption]>,
    multiple: bool,
}

impl SearchField {
    pub fn new(key: impl Into<String>, options: impl Into<Arc<[ComboboxOption]>>) -> Self {
        Self {
            key: key.into().to_lowercase(),
            options: options.into(),
            multiple: false,
        }
    }

    /// Allow several distinct values instead of replacing the previous one.
    pub fn multiple(mut self) -> Self {
        self.multiple = true;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchTag {
    pub key: String,
    pub id: String,
    pub label: String,
}

/// The complete output, without any unfinished filter token or editor state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchQuery {
    pub text: String,
    pub tags: Vec<SearchTag>,
}

impl SearchQuery {
    pub fn value(&self, key: &str) -> Option<&str> {
        self.tags
            .iter()
            .find(|tag| tag.key == key)
            .map(|tag| tag.id.as_str())
    }

    fn select(&mut self, field: &SearchField, option: &ComboboxOption, replacing: Option<usize>) {
        let tag = SearchTag {
            key: field.key.clone(),
            id: option.id.clone(),
            label: option.label.clone(),
        };
        if let Some(index) = replacing.or_else(|| {
            self.tags
                .iter()
                .position(|t| t.key == tag.key && (!field.multiple || t.id == tag.id))
        }) {
            self.tags[index] = tag;
        } else {
            self.tags.push(tag);
        }
    }
}

#[derive(Default)]
pub struct SearchState {
    query: SearchQuery,
    input: TextEdit,
    draft: Option<Draft>,
    active: Option<usize>,
}

struct Draft {
    span: Range<usize>,
    field: Option<String>,
    needle: String,
    replacing: Option<usize>,
}

fn normalized(s: &str) -> String {
    s.trim_start_matches('#').to_lowercase()
}

impl SearchState {
    pub fn query(&self) -> &SearchQuery {
        &self.query
    }

    /// Set the initial query, restore a saved search or reset the bar from outside.
    pub fn set_query(&mut self, query: SearchQuery) {
        self.input.replace_text(&query.text);
        self.query = query;
        self.draft = None;
        self.active = None;
    }

    fn cancel(&mut self) {
        if self.draft.take().is_some_and(|d| d.field.is_some()) {
            self.input.replace_text(&self.query.text);
        }
        self.active = None;
    }

    fn begin(&mut self, key: &str, replacing: Option<usize>) {
        self.cancel();
        let mut value = self.query.text.clone();
        if !value.is_empty() {
            value.push(' ');
        }
        let start = value.len();
        value.push_str(key);
        value.push(':');
        self.draft = Some(Draft {
            span: start..value.len(),
            field: Some(key.to_owned()),
            needle: String::new(),
            replacing,
        });
        self.input.replace_text(value);
    }

    fn edited(&mut self, fields: &[SearchField]) {
        let prior = self.draft.take();
        self.active = None;
        let raw = &self.input.text;
        let caret = self.input.focus;
        // Recognize complete tokens anywhere in a paste. Keep the unfinished token
        // in the editor, but out of the query sent to the caller.
        let mut kept = String::new();
        let mut copied = 0;
        let mut end = 0;
        let mut cursor = caret;
        let mut quoted = false;
        for word in raw
            .split(|ch: char| {
                if ch == '"' {
                    quoted = !quoted;
                }
                ch.is_whitespace() && !quoted
            })
            .filter(|w| !w.is_empty())
        {
            let start = raw.len() - raw[end..].trim_start().len();
            end = start + word.len();
            let current = start < caret && caret <= end;
            let Some((key, value)) = word.split_once(':') else {
                if !current {
                    continue;
                }
                let needle = word.to_lowercase();
                if fields.iter().any(|f| f.key.starts_with(&needle)) {
                    self.draft = Some(Draft {
                        span: start..end,
                        field: None,
                        needle,
                        replacing: None,
                    });
                }
                continue;
            };
            let Some(field) = fields.iter().find(|f| f.key.eq_ignore_ascii_case(key)) else {
                continue;
            };
            let needle = normalized(value.trim_matches('"'));
            let replacing = prior
                .as_ref()
                .filter(|d| d.span.start == start && d.field.as_ref() == Some(&field.key))
                .and_then(|d| d.replacing);
            if current {
                self.draft = Some(Draft {
                    span: start..end,
                    field: Some(field.key.clone()),
                    needle,
                    replacing,
                });
            } else if !needle.is_empty()
                && let Some(option) = field.options.iter().find(|o| {
                    !o.disabled
                        && (normalized(&o.label) == needle || o.id.eq_ignore_ascii_case(&needle))
                })
            {
                self.query.select(field, option, replacing);
                kept.push_str(&raw[copied..start]);
                copied = end
                    + raw[end..]
                        .chars()
                        .next()
                        .filter(|c| c.is_whitespace())
                        .map_or(0, char::len_utf8);
                if end < caret {
                    cursor -= copied - start;
                }
            }
        }
        if copied > 0 {
            kept.push_str(&raw[copied..]);
            if let Some(d) = &mut self.draft {
                let shift = caret - cursor;
                d.span = d.span.start - shift..d.span.end - shift;
            }
            self.input.replace_text(kept);
            self.input.set_caret(cursor);
        }
        let mut text = self.input.text.clone();
        if let Some(d) = &self.draft
            && d.field.is_some()
        {
            let end = text.len() - text[d.span.end..].trim_start().len();
            text.replace_range(d.span.start..end, "");
        }
        self.query.text = text.trim().to_owned();
    }
}

/// Reuse `ComboboxOption` so display labels, details and stable IDs stay separate.
struct Bindings<S> {
    id: String,
    access: Box<dyn Fn(&mut S) -> &mut SearchState>,
    fields: Vec<SearchField>,
    change: Option<Action<S>>,
    submit: Option<Action<S>>,
}

type OptionIcon = Box<dyn Fn(&str, &ComboboxOption) -> Option<&'static Icon>>;
type Action<S> = Box<dyn Fn(&mut S, &SearchQuery, &mut Tx)>;

/// Bind one state per mounted editor. Changes are emitted only for the applied query.
pub struct SearchBar<'a, S> {
    state: &'a SearchState,
    bindings: Bindings<S>,
    placeholder: String,
    phone: bool,
    trailing: Option<El>,
    mark: Option<OptionIcon>,
}

impl<S> Bindings<S> {
    fn update(&self, s: &mut S, tx: &mut Tx, edit: impl FnOnce(&mut SearchState)) {
        let state = (self.access)(s);
        let before = state.query.clone();
        edit(state);
        if state.query != before
            && let Some(notify) = &self.change
        {
            let query = state.query.clone();
            notify(s, &query, tx);
        }
    }

    fn selected(&self, state: &SearchState, choices: &[(usize, Option<usize>)]) -> Option<usize> {
        let draft = state.draft.as_ref()?;
        if let Some(i) = state.active.filter(|i| *i < choices.len()) {
            return Some(i);
        }
        if draft.needle.is_empty()
            && let Some(index) = draft.replacing
        {
            let id = &state.query.tags[index].id;
            return choices.iter().position(|&(field, option)| {
                option.is_some_and(|i| self.fields[field].options[i].id == *id)
            });
        }
        (draft.field.is_some() && !choices.is_empty()).then_some(0)
    }

    fn choices(&self, state: &SearchState) -> Vec<(usize, Option<usize>)> {
        let Some(d) = &state.draft else {
            return Vec::new();
        };
        let Some(key) = &d.field else {
            return self
                .fields
                .iter()
                .enumerate()
                .filter(|(_, f)| f.key.starts_with(&d.needle))
                .map(|(i, _)| (i, None))
                .collect();
        };
        let Some((i, field)) = self.fields.iter().enumerate().find(|(_, f)| &f.key == key) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut exact = None;
        for (j, option) in field.options.iter().enumerate() {
            let taken = field.multiple
                && state.query.tags.iter().enumerate().any(|(idx, t)| {
                    Some(idx) != d.replacing && t.key == field.key && t.id == option.id
                });
            if taken || option.disabled {
                continue;
            }
            if !d.needle.is_empty() {
                let label = normalized(&option.label);
                let id = option.id.to_lowercase();
                if !label.contains(&d.needle) && !id.contains(&d.needle) {
                    continue;
                }
                if exact.is_none() && (label == d.needle || id == d.needle) {
                    exact = Some(out.len());
                }
            }
            out.push((i, Some(j)));
        }
        if let Some(index) = exact {
            out[..=index].rotate_right(1);
        }
        out
    }

    fn pick(&self, s: &mut S, tx: &mut Tx, (i, j): (usize, Option<usize>)) {
        let f = &self.fields[i];
        self.update(s, tx, |state| {
            let Some(d) = state.draft.take() else { return };
            if let Some(j) = j {
                state.query.select(f, &f.options[j], d.replacing);
                let caret = state.input.text[..d.span.start].trim().len();
                state.input.replace_text(&state.query.text);
                state.input.set_caret(caret);
            } else {
                state.input.set_selection(d.span.start, d.span.end);
                let before = &state.input.text[..d.span.start];
                let space = if before.is_empty() || before.ends_with(char::is_whitespace) {
                    ""
                } else {
                    " "
                };
                state.input.insert(&format!("{space}{}:", f.key));
                state.edited(&self.fields);
            }
            state.active = None;
        });
        tx.focus(&self.id, false);
    }

    fn remove(&self, s: &mut S, tx: &mut Tx, index: usize) {
        self.update(s, tx, |state| {
            state.cancel();
            state.query.tags.remove(index);
        });
        tx.focus(&self.id, false);
    }

    fn key(&self, s: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
        let state = (self.access)(s);
        if state.input.is_composing() {
            return false;
        }
        match ev.key {
            Key::Backspace if state.input.range() == (0, 0) && !state.query.tags.is_empty() => {
                let i = state.query.tags.len() - 1;
                self.remove(s, tx, i);
            }
            Key::Escape if state.draft.is_some() => state.cancel(),
            Key::Tab if ev.mods.shift => {
                state.cancel();
                return false;
            }
            Key::Escape => tx.blur(),
            Key::Down | Key::Up if state.draft.is_none() && !self.fields.is_empty() => {
                let start = state.input.text.len();
                state.draft = Some(Draft {
                    field: None,
                    span: start..start,
                    needle: String::new(),
                    replacing: None,
                });
                state.active = Some(0);
            }
            Key::Down | Key::Up | Key::Tab | Key::Enter
                if !ev.mods.shift && state.draft.is_some() =>
            {
                let choices = self.choices(state);
                let count = choices.len();
                let selected = self.selected(state, &choices);
                if count == 0 {
                    if ev.key == Key::Tab {
                        state.cancel();
                    }
                    return false;
                }
                match ev.key {
                    Key::Down => state.active = Some(selected.map_or(0, |i| (i + 1) % count)),
                    Key::Up => {
                        state.active = Some(selected.map_or(count - 1, |i| (i + count - 1) % count))
                    }
                    Key::Enter if selected.is_none() => {
                        state.cancel();
                        return false;
                    }
                    _ => self.pick(s, tx, choices[selected.unwrap_or(0)]),
                }
            }
            _ => return false,
        }
        true
    }
}

impl<'a, S: 'static> SearchBar<'a, S> {
    pub fn new(
        id: impl Into<String>,
        state: &'a SearchState,
        access: impl Fn(&mut S) -> &mut SearchState + 'static,
    ) -> Self {
        Self {
            state,
            bindings: Bindings {
                id: id.into(),
                access: Box::new(access),
                fields: vec![],
                change: None,
                submit: None,
            },
            placeholder: "Search...".into(),
            phone: false,
            trailing: None,
            mark: None,
        }
    }
    pub fn fields(mut self, fields: impl IntoIterator<Item = SearchField>) -> Self {
        self.bindings.fields = fields.into_iter().collect();
        self
    }
    pub fn placeholder(mut self, value: impl Into<String>) -> Self {
        self.placeholder = value.into();
        self
    }
    pub fn phone(mut self, phone: bool) -> Self {
        self.phone = phone;
        self
    }
    pub fn trailing(mut self, value: El) -> Self {
        self.trailing = Some(value);
        self
    }
    pub fn option_icon(
        mut self,
        f: impl Fn(&str, &ComboboxOption) -> Option<&'static Icon> + 'static,
    ) -> Self {
        self.mark = Some(Box::new(f));
        self
    }
    pub fn on_change(mut self, f: impl Fn(&mut S, &SearchQuery, &mut Tx) + 'static) -> Self {
        self.bindings.change = Some(Box::new(f));
        self
    }
    pub fn on_submit(mut self, f: impl Fn(&mut S, &SearchQuery, &mut Tx) + 'static) -> Self {
        self.bindings.submit = Some(Box::new(f));
        self
    }

    pub fn build(self, k: &Kit, layer: &mut Vec<El>) -> El {
        let Self {
            state,
            bindings,
            placeholder,
            phone,
            trailing,
            mark,
        } = self;
        let b = Rc::new(bindings);
        let id = &b.id;
        let bar = format!("{id}-bar");
        let bar_width =
            rune::memo::layout_size(&bar).map_or(if phone { 280. } else { 600. }, |[w, _]| w);
        let phone = phone || bar_width < 410.;
        let mut field_kit = k.clone();
        let mut m = k
            .metrics
            .field
            .unwrap_or_else(|| rune_kit::FieldMetrics::kit(k));
        m.padding_x = 8.;
        field_kit.metrics.field = Some(m);
        let choices = b.choices(state);
        let (access, change, key, submit) = (b.clone(), b.clone(), b.clone(), b.clone());
        let input = TextInput::new(id, &state.input)
            .plain()
            .width(None)
            .height(if phone { 44. } else { 28. })
            .text_style(k.ty.body)
            .label(&placeholder)
            .placeholder(placeholder)
            .input_mode(InputMode::Search)
            .on_edit(move |s: &mut S| &mut (access.access)(s).input)
            .on_change(move |s, tx| change.update(s, tx, |state| state.edited(&change.fields)))
            .on_submit(move |s, tx| {
                let state = (submit.access)(s);
                if state.draft.is_none()
                    && let Some(f) = &submit.submit
                {
                    let query = state.query.clone();
                    f(s, &query, tx);
                }
            });
        // Touch browser events go through the hosted editor, not the Rune key path.
        #[cfg(target_arch = "wasm32")]
        let input = input.complete_on_tab(!choices.is_empty()).on_key({
            let key = key.clone();
            move |s, ev, tx| key.key(s, ev, tx)
        });
        let input = input
            .build(&field_kit)
            .on_key_preview(move |s: &mut S, ev, tx| key.key(s, ev, tx));
        let chip_fill = if k.dark { rgb(0x232328) } else { k.c.layer_03 };
        let selected_fill = if k.dark { rgb(0x2c2c32) } else { rgb(0xe5e5e9) };
        let hint = if k.dark { rgb(0xa6a6b0) } else { rgb(0x53535e) };
        let mut line = row().key("line").w_full().center_y();
        let lens = b.clone();
        line = line.child(
            el().w(if phone { 30. } else { 32. })
                .h(if phone { 44. } else { 28. })
                .center()
                .on_press(move |_: &mut S, tx: &mut Tx| tx.focus(&lens.id, false))
                .child(icon(&icons::SEARCH, 17.).color(k.c.icon_muted)),
        );
        let mut pills = row().key("tags").center_y().flex_wrap().gap(6.).min_w(0.);
        for (i, tag) in state.query.tags.iter().enumerate() {
            if i > 0 && state.query.tags[i - 1].key == tag.key {
                pills = pills.child(text("or").font(k.ty.small).color(k.c.text_muted));
            }
            let (edit, remove) = (b.clone(), b.clone());
            let key = tag.key.clone();
            let h = if phone { 32. } else { 28. };
            let chip = row()
                .center_y()
                .h(h)
                .radius(h / 2.)
                .fill(
                    if state.draft.as_ref().is_some_and(|d| d.replacing == Some(i)) {
                        selected_fill
                    } else {
                        chip_fill
                    },
                )
                .hover_fill(selected_fill)
                .child(
                    row()
                        .key(format!("{id}-tag-{i}"))
                        .role("button")
                        .label(format!("Edit {}: {}", tag.key, tag.label))
                        .focusable(true)
                        .center_y()
                        .pl(10.)
                        .gap(4.)
                        .h(if phone { 44. } else { h })
                        .on_press(move |s: &mut S, tx: &mut Tx| {
                            (edit.access)(s).begin(&key, Some(i));
                            tx.focus(&edit.id, false)
                        })
                        .child(text(format!("{}:", tag.key)).font(k.ty.small).color(hint))
                        .child(
                            text(&tag.label)
                                .font(k.ty.small)
                                .color(k.c.text_base)
                                .max_w(140.)
                                .truncate(),
                        ),
                )
                .child(
                    el().key(format!("{id}-remove-{i}"))
                        .role("button")
                        .label(format!("Remove {}: {}", tag.key, tag.label))
                        .focusable(true)
                        .size(if phone { 44. } else { 26. }, if phone { 44. } else { h })
                        .center()
                        .on_press(move |s: &mut S, tx: &mut Tx| remove.remove(s, tx, i))
                        .child(icon(&icons::CLOSE, 14.).color(k.c.icon_muted)),
                );
            pills = pills.child(if phone {
                el().h(44.).center().child(chip)
            } else {
                chip
            });
        }
        let mut shell = col()
            .key(&bar)
            .w_full()
            .padding(if phone { 2. } else { 8. })
            .radius(if phone { 24. } else { 22. })
            .fill(k.c.layer_01)
            .border(
                1.,
                if state.input.focused {
                    k.c.text_faint
                } else {
                    k.c.border_strong
                },
            );
        if !state.query.tags.is_empty() {
            if phone {
                shell = shell.child(pills.w_full().px(6.));
            } else {
                line = line.child(pills.shrink().pr(2.));
            }
        }
        line = line.child(
            el().key("editor")
                .grow(1.)
                .min_w(if phone { 0. } else { 136. })
                .child(input),
        );
        if !state.query.tags.is_empty() || !state.input.text.is_empty() {
            let clear = b.clone();
            let side = if phone { 44. } else { 28. };
            line = line.child(
                el().key(format!("{id}-clear"))
                    .role("button")
                    .label("Clear search")
                    .focusable(true)
                    .size(side, side)
                    .radius(side / 2.)
                    .center()
                    .hover_fill(k.c.hover)
                    .on_press(move |s: &mut S, tx: &mut Tx| {
                        clear.update(s, tx, |state| state.set_query(SearchQuery::default()));
                        tx.focus(&clear.id, false)
                    })
                    .child(icon(&icons::CLOSE, 16.).color(k.c.icon_muted)),
            );
        }
        let has_trailing = trailing.is_some();
        let mut hints = row()
            .w_full()
            .center_y()
            .flex_wrap()
            .px(4.)
            .min_h(if phone { 44. } else { 34. });
        if phone {
            hints = hints.justify_between();
        }
        if state.draft.is_none() {
            for field in &b.fields {
                let bind = b.clone();
                let key = field.key.clone();
                hints = hints.child(
                    row()
                        .key(format!("{id}-add-{key}"))
                        .role("button")
                        .label(format!("Filter by {key}"))
                        .focusable(true)
                        .h(if phone { 44. } else { 26. })
                        .min_w(if phone { 44. } else { 0. })
                        .px(if phone { 6. } else { 9. })
                        .center()
                        .radius(14.)
                        .hover_fill(k.c.hover)
                        .child(text(format!("{key}:")).font(k.ty.small).color(hint))
                        .on_press(move |s: &mut S, tx: &mut Tx| {
                            (bind.access)(s).begin(&key, None);
                            tx.focus(&bind.id, false)
                        }),
                );
            }
            if let Some(end) = trailing {
                hints = hints.child(row().grow(1.).justify_end().child(end));
            }
        } else {
            let choices = Rc::new(choices);
            let rows = choices.clone();
            let editing = state
                .draft
                .as_ref()
                .and_then(|d| d.replacing)
                .map(|i| state.query.tags[i].id.clone());
            let (display, choose, close, active) = (b.clone(), b.clone(), b.clone(), b.clone());
            let mut menu = k.clone();
            let h = if phone { 44. } else { 36. };
            menu.radius.md = h / 2. + 4.;
            menu.c.hover = selected_fill;
            let mut metrics = k
                .metrics
                .popup_row
                .unwrap_or_else(|| rune_kit::PopupRowMetrics::kit(k));
            metrics.height = h;
            metrics.radius = h / 2.;
            menu.metrics.popup_row = Some(metrics);
            let muted = k.c.text_muted;
            let small = k.ty.small;
            PopupList::<S>::new(format!("{id}-popup"), if phone { &bar } else { id })
                .placement(Placement::BottomStart)
                .gutter(if phone { 6. } else { 14. })
                .width(if phone { bar_width } else { 270. })
                .max_height(h * 6.)
                .surface_fill(k.c.surface_float)
                .non_blocking_dismiss(true)
                .exclude_dismiss_key(&bar)
                .active(b.selected(state, &choices))
                .from_count(rows.len(), move |index| {
                    let (i, j) = rows[index];
                    let field = &display.fields[i];
                    let Some(j) = j else {
                        return PopupItem::new(index.to_string(), format!("{}:", field.key));
                    };
                    let option = &field.options[j];
                    let mut item = PopupItem::new(index.to_string(), &option.label);
                    if let Some(glyph) = mark.as_ref().and_then(|f| f(&field.key, option)) {
                        item = item.leading(icon(glyph, 15.).color(muted));
                    }
                    if editing.as_ref() == Some(&option.id) {
                        item = item
                            .selected(true)
                            .trailing(icon(&icons::CHECK, 15.).color(muted));
                    } else if !option.detail.is_empty() {
                        item = item.trailing(
                            text(&option.detail)
                                .font(small)
                                .color(muted)
                                .max_w(100.)
                                .truncate(),
                        );
                    }
                    item
                })
                .on_active(move |s, i| (active.access)(s).active = Some(i))
                .on_choose(move |s, id, tx| {
                    if let Ok(i) = id.parse::<usize>()
                        && let Some(&pair) = choices.get(i)
                    {
                        choose.pick(s, tx, pair);
                    }
                })
                .on_close(move |s| (close.access)(s).cancel())
                .build(&menu, layer);
        }
        let view = col().w_full().child(shell.child(line));
        if b.fields.is_empty() && !has_trailing {
            view
        } else {
            view.child(hints)
        }
    }
}
