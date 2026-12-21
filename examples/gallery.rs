//! Run with `nako-cargo run --example gallery -- --scene dialog` (or replace `nako-cargo` with `cargo`).
use nako_rune_ui::{
    Modal, SearchBar, SearchField, SearchState, TextArea, TextInput, dropdown, icons, input_app,
    modal::ModalHost, nako_kit, slide_to_confirm,
};
use nako_rune_ui::lightbox::{GalleryKind, LightboxHost, LightboxState};
use rune::{AppSpec, Cx, El, TextEdit, col, row, text};
use rune_kit::{Button, ButtonVariant, ComboboxOption, ComboboxState, Switch};

#[derive(Default)]
struct Gallery {
    gallery: Option<usize>,
    lightbox: LightboxState,
    inputs: bool,
    search: Option<SearchState>,
    name: TextEdit,
    notes: TextEdit,
    light: bool,
    dialog: bool,
    summary: bool,
    notifications: bool,
    slide: bool,
    confirmed: bool,
    dropdown: bool,
    picker: ComboboxState,
    frequency: Option<String>,
}

impl LightboxHost for Gallery {
    fn lightbox_mut(&mut self) -> &mut LightboxState {
        &mut self.lightbox
    }

    fn step_lightbox(&mut self, delta: isize) {
        if let Some(index) = &mut self.gallery {
            *index = index.saturating_add_signed(delta).min(2);
            self.lightbox.reset();
        }
    }
}

impl ModalHost for Gallery {
    fn close_modal(&mut self) {
        self.dialog = false;
    }
}

fn view(s: &Gallery, cx: &mut Cx<Gallery>) -> El {
    let k = &nako_kit(!s.light);
    let mut page = col().w_full().h_full().center().fill(k.c.page);
    let mut layer = Vec::new();
    if let Some(index) = s.gallery {
        let slide = page.child(text(format!("{} / 3", index + 1)).color(k.c.text_base));
        page = s.lightbox.gallery_arrows(slide, cx, GalleryKind::Image, index, 3);
    } else if let Some(search) = &s.search {
        let bar = SearchBar::new("projects", search, |s: &mut Gallery| s.search.as_mut().unwrap())
            .placeholder("Search projects...")
            .phone(nako_rune_ui::is_phone(cx))
            .fields([
                SearchField::new("status", vec![
                    ComboboxOption::new("open", "Open"),
                    ComboboxOption::new("done", "Done"),
                ]),
                SearchField::new("team", vec![
                    ComboboxOption::new("ui", "Design"),
                    ComboboxOption::new("eng", "Engineering"),
                ]).multiple(),
            ])
            .build(k, &mut layer);
        page = page.child(col().w_full().max_w(660.).px(16.).child(bar));
    } else if s.inputs || cfg!(target_arch = "wasm32") {
        page = page.child(
            col()
                .w(300.)
                .gap(12.)
                .child(
                    TextInput::new("name", &s.name)
                        .width(None)
                        .label("Name")
                        .placeholder("Name")
                        .autofill(rune::Autofill::Name)
                        .on_edit(|s: &mut Gallery| &mut s.name)
                        .build(k),
                )
                .child(
                    TextArea::new("notes", &s.notes)
                        .width(None)
                        .pills(rune::PillStyle::new().icon(&icons::USER).radius(999.), |_| None)
                        .label("Notes")
                        .placeholder("Notes")
                        .auto_grow(3, 6)
                        .on_edit(|s: &mut Gallery| &mut s.notes)
                        .build(k),
                ),
        );
    } else if s.dropdown {
        let choices = [
            ComboboxOption::new("day", "Daily"),
            ComboboxOption::new("week", "Weekly"),
            ComboboxOption::new("month", "Monthly"),
        ];
        page = page.child(
            dropdown(
                k,
                "frequency",
                "Frequency",
                s.frequency.as_deref(),
                &s.picker,
                &choices,
                |s: &mut Gallery| &mut s.picker,
            )
            .configure(|menu| menu.on_choose(|s, id, _| s.frequency = Some(id.to_owned())))
            .build(k, &mut layer),
        );
    } else if s.summary {
        Modal::new("summary", "Weekly summary")
            .back_button()
            .on_close(|s: &mut Gallery| s.summary = false)
            .child(
                text("Get a recap every Monday.")
                    .font(k.ty.ui)
                    .color(k.c.text_base),
            )
            .build(k, cx, &mut layer);
    } else if s.dialog {
        Modal::new("preferences", "Notifications")
            .description("Choose when to receive updates.")
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(12.0)
                    .child(
                        text("Weekly summary")
                            .font(k.ty.ui)
                            .color(k.c.text_base)
                            .grow(1.0),
                    )
                    .child(
                        Switch::new(s.notifications)
                            .on_toggle(|s: &mut Gallery| s.notifications = !s.notifications)
                            .build(k),
                    ),
            )
            .footer(
                Button::new("Done")
                    .variant(ButtonVariant::Submit)
                    .on_press(Gallery::close_modal)
                    .build(k),
            )
            .build(k, cx, &mut layer);
    } else if s.slide {
        page = page.child(slide_to_confirm(
            "confirm",
            "Slide to confirm",
            s.confirmed,
            300.0,
            k,
            cx,
            |s| s.confirmed = true,
        ));
    } else {
        page = page.child(
            row()
                .gap(10.0)
                .center_y()
                .child(Button::new("Cancel").variant(ButtonVariant::Ghost).build(k))
                .child(
                    Button::new("Settings")
                        .icon(&icons::SETTINGS)
                        .on_press(|s: &mut Gallery| s.dialog = true)
                        .build(k),
                )
                .child(
                    Button::new("New folder")
                        .icon(&icons::PLUS)
                        .variant(ButtonVariant::Submit)
                        .build(k),
                ),
        );
    }
    rune_kit::root(page, layer)
}

fn main() {
    input_app(AppSpec::<Gallery> {
        scenes: &[
            ("arrows", |s| s.gallery = Some(1)),
            ("search", |s| s.search = Some(SearchState::default())),
            ("inputs", |s| {
                s.inputs = true;
                s.notes = TextEdit::new("Share with ");
                if TextArea::<Gallery>::supports_pills() {
                    s.notes.insert_pill("@team", "Design team");
                } else {
                    s.notes.insert("@team");
                }
            }),
            ("buttons", |_| {}),
            ("buttons-light", |s| s.light = true),
            ("dropdown", |s| s.dropdown = true),
            ("dropdown-light", |s| {
                s.light = true;
                s.dropdown = true;
            }),
            ("slide", |s| s.slide = true),
            ("dialog", |s| {
                s.dialog = true;
                s.notifications = true;
            }),
            ("dialog-back", |s| {
                s.dialog = true;
                s.summary = true;
            }),
            ("sheet", |s| {
                s.dialog = true;
                s.notifications = true;
                s.light = true;
            }),
        ],
        ..AppSpec::new("Gallery", (840.0, 360.0), Gallery::default, view)
    })
    .run();
}
