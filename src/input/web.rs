use super::*;
use js_sys::{Array, Function, Uint8Array};
use rune::{AppHandle, Cx, Key, Mods, NativeView, icon, row};
use rune_kit::{FieldMetrics, TextAreaMetrics};
use std::{any::Any, cell::RefCell, collections::HashMap};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{File, HtmlElement, KeyboardEvent};

#[wasm_bindgen(module = "/src/input/field.js")]
extern "C" {
    fn credentials() -> HtmlElement;
    type Editor;
    fn editor(host: &HtmlElement, form: &HtmlElement, area: bool, send: &Function) -> Editor;
    #[wasm_bindgen(method)]
    fn dispose(this: &Editor);
    #[wasm_bindgen(method)]
    fn acknowledge(this: &Editor);
    #[wasm_bindgen(method, getter)]
    fn input(this: &Editor) -> Control;
    type Control;
    #[wasm_bindgen(method, getter)]
    fn value(this: &Control) -> String;
    #[wasm_bindgen(method, getter, js_name = selectionStart)]
    fn start(this: &Control) -> usize;
    #[wasm_bindgen(method, getter, js_name = selectionEnd)]
    fn end(this: &Control) -> usize;
    #[wasm_bindgen(method, getter, js_name = selectionDirection)]
    fn direction(this: &Control) -> String;
    #[wasm_bindgen(method)]
    fn update(
        this: &Editor,
        value: &str,
        placeholder: &str,
        label: &str,
        mode: &str,
        fill: &str,
        secure: bool,
        revealed: bool,
        disabled: bool,
        readonly: bool,
        invalid: bool,
        submit: bool,
        keys: bool,
        complete_on_tab: bool,
        files: bool,
        css: &str,
    );
}

// A full-window Rune app has one root on the browser UI thread. Each pass renews
// the live slots by key. Dropping a slot also releases its listeners and value.
thread_local! { static ROOT: RefCell<Option<Box<dyn Any>>> = const {RefCell::new(None)}; }
struct Root<S: 'static> {
    handle: AppHandle<S>,
    view: fn(&S, &mut Cx<S>) -> El,
    form: HtmlElement,
    slots: HashMap<String, Slot<S>>,
    next: u64,
}
struct Slot<S> {
    id: u64,
    view: NativeView,
    editor: Editor,
    _send: Closure<dyn Fn(String, JsValue)>,
    events: Events<S>,
    live: bool,
    secure: bool,
    readonly: bool,
    height: f32,
}
impl<S> Drop for Slot<S> {
    fn drop(&mut self) {
        self.editor.dispose();
    }
}
impl<S> Drop for Root<S> {
    fn drop(&mut self) {
        self.form.remove();
    }
}
fn root<S: 'static, R>(f: impl FnOnce(&mut Root<S>) -> R) -> R {
    // Callbacks can ask which editor is active while they mutate a slot.
    ROOT.with_borrow(|r| {
        let state = r
            .as_ref()
            .unwrap()
            .downcast_ref::<RefCell<Root<S>>>()
            .unwrap();
        f(&mut state.borrow_mut())
    })
}
pub(super) fn touch() -> bool {
    web_sys::window().is_some_and(|w| w.navigator().max_touch_points() > 0)
}
pub(super) fn enabled<S: 'static>() -> bool {
    ROOT.with_borrow(|r| r.as_ref().is_some_and(|r| r.is::<RefCell<Root<S>>>()))
}
pub(super) fn app<S: 'static>(mut spec: AppSpec<S>) -> App<S> {
    let view = spec.view;
    spec.view = |s, cx| {
        let render = root(|r: &mut Root<S>| r.view);
        let page = render(s, cx);
        root(|r: &mut Root<S>| r.slots.retain(|_, slot| std::mem::take(&mut slot.live)));
        page
    };
    let app = App::new(spec);
    ROOT.set(Some(Box::new(RefCell::new(Root {
        handle: app.handle(),
        view,
        form: credentials(),
        slots: HashMap::new(),
        next: 0,
    }))));
    app
}

fn byte_offset(text: &str, mut units: usize) -> usize {
    for (i, c) in text.char_indices() {
        if units < c.len_utf16() {
            return i;
        }
        units -= c.len_utf16();
    }
    text.len()
}

impl<S: 'static> Slot<S> {
    fn dispatch(
        &mut self,
        s: &mut S,
        tx: &mut Tx,
        event: &str,
        key: Option<KeyEvent>,
        height: f32,
    ) {
        if event == "resize" {
            self.height = height;
            return;
        }
        if event == "edit" {
            self.editor.acknowledge();
        }
        let Some(lens) = &self.events.edit else {
            return;
        };
        let edit = lens(s);
        if event == "focus" {
            edit.focused = true;
            return;
        }
        if event == "blur" {
            edit.focused = false;
        }
        if self.readonly {
            return;
        }
        let control = self.editor.input();
        let value = (event == "edit")
            .then(|| control.value())
            .filter(|v| *v != edit.text);
        let changed = value.is_some();
        if let Some(value) = value {
            edit.set_secure(self.secure);
            edit.replace_text(value);
        }
        let a = byte_offset(&edit.text, control.start());
        let b = byte_offset(&edit.text, control.end());
        if control.direction() == "backward" {
            edit.set_selection(b, a);
        } else {
            edit.set_selection(a, b);
        }
        if changed && let Some(change) = &self.events.change {
            change(s, tx);
        }
        if event == "blur"
            && let Some(blur) = &self.events.blur
        {
            blur(s, tx);
        }
        if let Some(key) = key {
            if self.events.key.as_ref().is_some_and(|f| f(s, &key, tx)) {
                return;
            }
            if key.key == Key::Enter
                && let Some(submit) = &self.events.submit
            {
                submit(s, tx);
            }
        }
    }
}
fn key_event(event: KeyboardEvent) -> Option<KeyEvent> {
    let key = match event.key().as_str() {
        "Enter" => Key::Enter,
        "Tab" => Key::Tab,
        "Escape" => Key::Escape,
        "Backspace" => Key::Backspace,
        "ArrowDown" => Key::Down,
        "ArrowUp" => Key::Up,
        _ => return None,
    };
    Some(KeyEvent {
        key,
        mods: Mods {
            shift: event.shift_key(),
            cmd: event.meta_key() || event.ctrl_key(),
            ctrl: event.ctrl_key(),
            logo: event.meta_key(),
            alt: event.alt_key(),
        },
    })
}
fn paste_files<S: 'static>(handle: AppHandle<S>, id: u64, files: Array) {
    spawn_local(async move {
        let mut handles = Vec::new();
        for item in files {
            let file: File = item.unchecked_into();
            if let Ok(buf) = JsFuture::from(file.array_buffer()).await {
                handles.push(
                    FileHandle::from_bytes(file.name(), Uint8Array::new(&buf).to_vec())
                        .with_mime(file.type_()),
                );
            }
        }
        handle.update(move |s, _| {
            root(|r: &mut Root<S>| {
                if let Some(slot) = r
                    .slots
                    .values()
                    .find(|slot| slot.id == id && !slot.readonly)
                    && let Some(add) = &slot.events.files
                {
                    add(s, &handles);
                }
            })
        });
    });
}

pub(super) fn build<S: 'static, const AREA: bool>(field: Field<'_, S, AREA>, k: &Kit) -> El {
    let m = k.metrics.field.unwrap_or_else(|| FieldMetrics::kit(k));
    let area = k
        .metrics
        .text_area
        .unwrap_or_else(|| TextAreaMetrics::kit(k));
    let style = if AREA {
        area.style
    } else {
        field.style.unwrap_or(k.ty.ui_compact)
    };
    let line = style.line_px().max(19.);
    let size = style.size.max(16.);
    let pad = if AREA { area.padding } else { m.padding_x };
    let mut row = row().center_y().gap(6.);
    let leading = field.leading.or_else(|| {
        field
            .icon
            .map(|i| icon(i, k.text_size(16.)).color(k.c.icon_muted))
    });
    let left = if let Some(el) = leading {
        row = row.pl(pad).child(el);
        0.
    } else {
        pad
    };
    let right = if field.trailing.is_some() { 0. } else { pad };
    let vertical = if AREA { pad } else { 0. };
    let css = format!(
        "font:{} {size}px/{line}px system-ui;color:{};--hint:{};padding:{vertical}px {right}px {vertical}px {left}px;",
        style.weight,
        k.c.text_base.hex(),
        k.field_placeholder_color().hex()
    );
    let (view, measured) = root(|r: &mut Root<S>| {
        let readonly = field.disabled || field.read_only || field.events.edit.is_none();
        let slot = if let Some(slot) = r.slots.get_mut(&field.id) {
            assert!(!slot.live, "duplicate input key");
            slot.events = field.events;
            slot
        } else {
            r.next += 1;
            let id = r.next;
            let handle = r.handle.clone();
            let send = Closure::new(move |event: String, data: JsValue| {
                if event == "files" {
                    paste_files(handle.clone(), id, data.unchecked_into());
                    return;
                }
                let h = data.as_f64().unwrap_or_default() as f32;
                let key = match event.as_str() {
                    "key" => key_event(data.unchecked_into()),
                    "submit" => Some(KeyEvent {
                        key: Key::Enter,
                        mods: Mods::default(),
                    }),
                    _ => None,
                };
                handle.update(move |s, tx| {
                    root(|r: &mut Root<S>| {
                        if let Some(slot) = r.slots.values_mut().find(|slot| slot.id == id) {
                            slot.dispatch(s, tx, &event, key, h);
                        }
                    })
                });
            });
            let view = NativeView::new();
            let editor = editor(
                &view.html_element().unwrap(),
                &r.form,
                AREA,
                send.as_ref().unchecked_ref(),
            );
            r.slots.entry(field.id.clone()).or_insert(Slot {
                id,
                view,
                editor,
                _send: send,
                events: field.events,
                live: false,
                readonly,
                secure: field.secure,
                height: 0.,
            })
        };
        slot.live = true;
        slot.readonly = readonly;
        slot.secure = field.secure;
        slot.editor.update(
            &field.edit.text,
            &field.placeholder,
            &field.label,
            field.mode.as_html(),
            field.autofill.as_html(),
            field.secure,
            field.revealed,
            field.disabled,
            readonly,
            field.invalid,
            slot.events.submit.is_some(),
            slot.events.key.is_some(),
            field.complete_on_tab,
            slot.events.files.is_some(),
            &css,
        );
        (slot.view.clone(), slot.height)
    });
    let height = if AREA {
        let min = field.rows.0 as f32 * line + 2. * pad;
        let max = (field.rows.1 as f32 * line + 2. * pad).min(field.height.unwrap_or(f32::MAX));
        measured.clamp(min, max.max(min))
    } else {
        field
            .height
            .unwrap_or(if field.large {
                m.large_height
            } else {
                m.height
            })
            .max(line)
    };
    row = row
        .h(height)
        .child(rune::el().grow(1.).min_w(0.).h_full().native_view(&view));
    if let Some(el) = field.trailing {
        row = row.pr(pad).child(el);
    }
    row = match field
        .width
        .unwrap_or_else(|| (!k.fill_fields()).then_some(280.))
    {
        Some(w) => row.w(w),
        None => row.w_full(),
    };
    if !field.plain {
        row = k.elevate(row.radius(m.radius).fill(k.c.bg_base), k.elevation.input());
        if field.invalid {
            row = row.outline(1., -1., k.c.danger.fg);
        }
    }
    if field.disabled {
        row = row.opacity(0.5);
    }
    row.key(field.id)
}
