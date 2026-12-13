use rune::{El, icon, row, text};
use rune_kit::{
    Combobox, ComboboxOption, ComboboxState, FieldMetrics, Kit, Placement, PopupRowMetrics,
};

use crate::icons;

const HEIGHT: f32 = 30.0;

/// A searchable picker with a pill trigger and concentric menu corners.
pub struct Dropdown<S>(Combobox<S>);

impl<S: 'static> Dropdown<S> {
    pub fn configure(self, customize: impl FnOnce(Combobox<S>) -> Combobox<S>) -> Self {
        Self(customize(self.0))
    }

    pub fn build(self, k: &Kit, layer: &mut Vec<El>) -> El {
        // Rune's combobox insets the rows by four points. Keep the two curves concentric
        // without changing the radius of other popovers.
        const INSET: f32 = 4.0;
        let mut menu = k.clone();
        let mut row = k
            .metrics
            .popup_row
            .unwrap_or_else(|| PopupRowMetrics::kit(k));
        row.radius = row.height / 2.0;
        menu.radius.md = row.radius + INSET;
        menu.metrics.popup_row = Some(row);

        // The stock lens is at (11, 11) in a 24-point view. Center it in the icon
        // so its midpoint can share the menu's top-left arc center.
        static SEARCH: rune::Icon = rune::Icon {
            name: "dropdown-search-centered",
            view: 24.0,
            body: r#"<g fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m22 22-4.34-4.34"/><circle cx="12" cy="12" r="8"/></g>"#,
        };
        menu.glyph.search = &SEARCH;
        let mut field = k.metrics.field.unwrap_or_else(|| FieldMetrics::kit(k));
        field.padding_x = (row.radius - k.text_size(16.0) / 2.0).max(0.0);
        menu.metrics.field = Some(field);
        self.0.build(&menu, layer)
    }
}

/// Standard searchable value picker.
pub fn dropdown<S: 'static>(
    k: &Kit,
    key: &str,
    label: &str,
    current: Option<&str>,
    state: &ComboboxState,
    options: &[ComboboxOption],
    access: impl Fn(&mut S) -> &mut ComboboxState + 'static,
) -> Dropdown<S> {
    let shown = current.map_or("Choose", |id| {
        options
            .iter()
            .find(|o| o.id == id)
            .map_or(id, |o| o.label.as_str())
    });
    let picker = Combobox::new(key, state, options, access)
        .label(label)
        .current(current)
        .trigger(dropdown_trigger(
            &format!("{key}-pill"),
            label,
            shown,
            None,
            k,
        ))
        .filter(|option, query| {
            option
                .label
                .to_ascii_lowercase()
                .contains(&query.trim().to_ascii_lowercase())
        })
        .placement(Placement::BottomEnd)
        .surface_fill(k.c.surface_float);
    Dropdown(picker)
}

/// The same pill for a custom popover or a picker with an icon or action label.
pub fn dropdown_trigger(
    key: &str,
    a11y: &str,
    label: impl Into<String>,
    leading: Option<El>,
    k: &Kit,
) -> El {
    let mut t = row()
        .key(key)
        .role("button")
        .label(a11y)
        .focusable(true)
        .center_y()
        .gap(6.0)
        .h(HEIGHT)
        .px(12.0)
        .radius(HEIGHT / 2.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_base)
        .hover_fill(k.c.hover);
    if let Some(glyph) = leading {
        t = t.child(glyph);
    }
    t.child(
        text(label.into())
            .font(k.ty.text_small)
            .color(k.c.text_base)
            .max_w(220.0)
            .truncate(),
    )
    .child(icon(&icons::CHEVRON_DOWN, 12.0).color(k.c.icon_muted))
}
