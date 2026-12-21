//! Standard editors. Rune owns the field except on touch browsers, where a hosted
//! HTML editor lets the system handle selection, paste, IME and autofill.
use rune::{
    App, AppSpec, Autofill, ClipboardContent, El, FileHandle, Icon, InputMode, KeyEvent, PillStyle,
    Pixels, Span, TextEdit, TextStyle, Tx,
};
use rune_kit::Kit;

#[cfg(target_arch = "wasm32")]
mod web;

/// Construct the app with native editing enabled on touch browsers.
pub fn input_app<S: 'static>(spec: AppSpec<S>) -> App<S> {
    #[cfg(target_arch = "wasm32")]
    if web::touch() {
        return web::app(spec);
    }
    App::new(spec)
}

pub type TextInput<'a, S> = Field<'a, S, false>;
pub type TextArea<'a, S> = Field<'a, S, true>;

struct Pills {
    style: PillStyle,
    image: Box<dyn Fn(&str) -> Option<Pixels>>,
}

type Action<S> = Box<dyn Fn(&mut S, &mut Tx)>;
type KeyHandler<S> = Box<dyn Fn(&mut S, &KeyEvent, &mut Tx) -> bool>;
type PasteHandler<S> = Box<dyn Fn(&mut S, &ClipboardContent, &mut Tx) -> bool>;
type Files<S> = Box<dyn Fn(&mut S, &[FileHandle])>;
type Lens<S> = Box<dyn Fn(&mut S) -> &mut TextEdit>;

struct Events<S> {
    edit: Option<Lens<S>>,
    change: Option<Action<S>>,
    submit: Option<Action<S>>,
    blur: Option<Action<S>>,
    key: Option<KeyHandler<S>>,
    files: Option<Files<S>>,
}

/// Use `TextInput` for single lines and `TextArea` for growing editors.
pub struct Field<'a, S, const AREA: bool> {
    edit: &'a TextEdit,
    id: String,
    label: String,
    placeholder: String,
    width: Option<Option<f32>>,
    height: Option<f32>,
    style: Option<TextStyle>,
    leading: Option<El>,
    trailing: Option<El>,
    icon: Option<&'static Icon>,
    large: bool,
    plain: bool,
    disabled: bool,
    read_only: bool,
    invalid: bool,
    secure: bool,
    revealed: bool,
    mode: InputMode,
    autofill: Autofill,
    rows: (usize, usize),
    scroll_bar: bool,
    #[cfg(target_arch = "wasm32")]
    complete_on_tab: bool,
    pills: Option<Pills>,
    paste: Option<PasteHandler<S>>,
    events: Events<S>,
}

macro_rules! setters {
    ($($name:ident: $t:ty),*) => {$(
        pub fn $name(mut self, value: $t) -> Self { self.$name = value; self }
    )*};
}

impl<'a, S: 'static, const AREA: bool> Field<'a, S, AREA> {
    /// Give each mounted field a stable key, including the item ID in lists.
    pub fn new(id: impl Into<String>, edit: &'a TextEdit) -> Self {
        Self {
            edit,
            id: id.into(),
            label: String::new(),
            placeholder: String::new(),
            width: None,
            height: None,
            style: None,
            leading: None,
            trailing: None,
            icon: None,
            large: false,
            plain: false,
            disabled: false,
            read_only: false,
            invalid: false,
            secure: edit.is_secure(),
            revealed: edit.is_revealed(),
            mode: InputMode::Text,
            autofill: Autofill::Off,
            rows: (3, 3),
            scroll_bar: false,
            #[cfg(target_arch = "wasm32")]
            complete_on_tab: false,
            pills: None,
            paste: None,
            events: Events {
                edit: None,
                change: None,
                submit: None,
                blur: None,
                key: None,
                files: None,
            },
        }
    }
    setters!(read_only:bool, disabled:bool, invalid:bool, autofill:Autofill);
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
    pub fn placeholder(mut self, value: impl Into<String>) -> Self {
        self.placeholder = value.into();
        self
    }
    pub fn width(mut self, width: Option<f32>) -> Self {
        self.width = Some(width);
        self
    }
    pub fn plain(mut self) -> Self {
        self.plain = true;
        self
    }
    pub fn input_mode(mut self, mode: InputMode) -> Self {
        self.mode = mode;
        self
    }
    pub fn on_edit(mut self, f: impl Fn(&mut S) -> &mut TextEdit + 'static) -> Self {
        self.events.edit = Some(Box::new(f));
        self
    }
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.events.change = Some(Box::new(f));
        self
    }
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.events.submit = Some(Box::new(f));
        self
    }
    pub fn on_blur(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.events.blur = Some(Box::new(f));
        self
    }
}

macro_rules! build {
    ($self:ident, $kit:ident, $builder:expr) => {{
        #[cfg(target_arch = "wasm32")]
        if web::enabled::<S>() {
            return web::build($self, $kit);
        }
        let mut field = $builder
            .label($self.label)
            .placeholder($self.placeholder)
            .disabled($self.disabled)
            .read_only($self.read_only)
            .invalid($self.invalid)
            .input_mode($self.mode)
            .autofill($self.autofill);
        if let Some(width) = $self.width {
            field = field.width(width);
        }
        if $self.plain {
            field = field.plain();
        }
        if let Some(edit) = $self.events.edit {
            field = field.on_edit(edit);
        }
        if let Some(change) = $self.events.change {
            field = field.on_change(change);
        }
        if let Some(submit) = $self.events.submit {
            field = field.on_submit(submit);
        }
        if let Some(blur) = $self.events.blur {
            field = field.on_blur(blur);
        }
        field.build($kit).key($self.id)
    }};
}

impl<S: 'static> TextInput<'_, S> {
    setters!(revealed:bool);
    pub fn secure(mut self) -> Self {
        self.secure = true;
        self
    }
    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }
    pub fn text_style(mut self, style: TextStyle) -> Self {
        self.style = Some(style);
        self
    }
    pub fn leading_icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn leading(mut self, el: El) -> Self {
        self.leading = Some(el);
        self
    }
    pub fn trailing(mut self, el: El) -> Self {
        self.trailing = Some(el);
        self
    }
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn complete_on_tab(mut self, enabled: bool) -> Self {
        self.complete_on_tab = enabled;
        self
    }
    pub fn on_key(mut self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self {
        self.events.key = Some(Box::new(f));
        self
    }
    pub fn build(self, k: &Kit) -> El {
        build!(self, k, {
            let mut field = rune_kit::TextInput::new(self.edit).revealed(self.revealed);
            if self.secure {
                field = field.secure();
            }
            if self.large {
                field = field.large();
            }
            if let Some(h) = self.height {
                field = field.height(h);
            }
            if let Some(style) = self.style {
                field = field.text_style(style);
            }
            if let Some(icon) = self.icon {
                field = field.leading_icon(icon);
            }
            if let Some(el) = self.leading {
                field = field.leading(el);
            }
            if let Some(el) = self.trailing {
                field = field.trailing(el);
            }
            if let Some(key) = self.events.key {
                field = field.on_key(key);
            }
            field
        })
    }
}

impl<S: 'static> TextArea<'_, S> {
    setters!(scroll_bar:bool);
    /// Hosted browser textareas can only edit plain text. Keep tokens literal there.
    pub fn supports_pills() -> bool {
        #[cfg(target_arch = "wasm32")]
        if web::enabled::<S>() {
            return false;
        }
        true
    }
    /// Style `TextEdit` pills and copy their IDs as plain text. A per-ID image
    /// overrides the style's icon.
    pub fn pills(
        mut self,
        style: PillStyle,
        image: impl Fn(&str) -> Option<Pixels> + 'static,
    ) -> Self {
        self.pills = Some(Pills {
            style,
            image: Box::new(image),
        });
        self
    }
    pub fn auto_grow(mut self, min: usize, max: usize) -> Self {
        self.rows = (min.max(1), max.max(min).max(1));
        self
    }
    pub fn max_height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }
    pub fn on_key_preview(
        mut self,
        f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static,
    ) -> Self {
        self.events.key = Some(Box::new(f));
        self
    }
    pub fn on_input_paste(
        mut self,
        f: impl Fn(&mut S, &ClipboardContent, &mut Tx) -> bool + 'static,
    ) -> Self {
        self.paste = Some(Box::new(f));
        self
    }
    /// Browser File objects pasted into a hosted editor. Plain text stays with the editor.
    pub fn on_paste_files(mut self, f: impl Fn(&mut S, &[FileHandle]) + 'static) -> Self {
        self.events.files = Some(Box::new(f));
        self
    }
    pub fn build(self, k: &Kit) -> El {
        build!(self, k, {
            let mut field = rune_kit::TextArea::new(self.edit)
                .auto_grow(self.rows.0, self.rows.1)
                .scroll_bar(self.scroll_bar);
            if let Some(h) = self.height {
                field = field.max_height(h);
            }
            if let Some(pills) = self.pills {
                let spans: Vec<_> = self
                    .edit
                    .pills()
                    .map(|(r, _)| Span::new(r.start, r.end).weight(500.))
                    .collect();
                field = field
                    .spans(spans)
                    .pill_style(move |_| pills.style)
                    .pill_image(pills.image)
                    .pill_copy_text(|id| Some(id.to_owned()));
            }
            if let Some(paste) = self.paste {
                field = field.on_input_paste(paste);
            }
            if let Some(key) = self.events.key {
                field = field.on_key_preview(key);
            }
            field
        })
    }
}
