//! Run with `cargo run --example gallery -- --scene dialog`.
use nako_rune_ui::{Modal, icons, modal::ModalHost, nako_kit, slide_to_confirm};
use rune::{App, AppSpec, Cx, El, col, row, text};
use rune_kit::{Button, ButtonVariant, Switch};

#[derive(Default)]
struct Gallery {
    light: bool,
    dialog: bool,
    notifications: bool,
    slide: bool,
    confirmed: bool,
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
    if s.dialog {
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
    App::new(AppSpec::<Gallery> {
        scenes: &[
            ("buttons", |_| {}),
            ("buttons-light", |s| s.light = true),
            ("slide", |s| s.slide = true),
            ("dialog", |s| {
                s.dialog = true;
                s.notifications = true;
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
