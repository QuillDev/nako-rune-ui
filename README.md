# nako-rune-ui

Shared controls and a light and dark theme for [Rune](https://github.com/anomalyco/rune) and rune-kit.

For local gallery previews, use `nako-cargo run --example gallery -- --scene dialog` with [nako-cargo](https://github.com/QuillDev/nako/blob/develop/clients/README.md#run-locally) on `PATH`. It uses Cranelift for local code on x86-64 Linux and Kache to reuse dependencies. Plain `cargo` still works for all examples. On headless Linux, set `NODEVICE_SELECT=1` if Mesa crashes during GPU selection.

### Text fields

Start the app with `nako_rune_ui::input_app(spec)` instead of `App::new(spec)`. Use `TextInput::new("name", &s.name)` or `TextArea::new("notes", &s.notes)` from this crate with a unique, stable key per mounted editor. See `nako-cargo run --example gallery -- --scene inputs`.

Touch browsers get a native editor inside a Rune `NativeView`. Other targets keep rune-kit editing. Use `.autofill(Autofill::Username)` and `.secure().autofill(Autofill::CurrentPassword)` for a sign-in pair. Other fields default to autofill off. For attachment editors, use `.on_paste_files(...)` for browser files alongside Rune's `.on_input_paste(...)`.

### Tag search

Keep a `SearchState` per bar. Supply a lowercase key and `ComboboxOption` values for each filter. Use `.multiple()` for fields that accept several values. `on_change` gets free text and committed tags (key, stable ID, display label), not the unfinished filter being typed. `on_submit` runs on Enter outside the picker. Call `state.set_query(saved)` to restore or reset without firing callbacks. The screen owns the catalog, query execution and debounce.

```rust
let bar = SearchBar::new("issues", &s.search, |s: &mut App| &mut s.search)
    .fields([SearchField::new("status", vec![ComboboxOption::new("wip", "In progress")])])
    .phone(nako_rune_ui::is_phone(cx))
    .on_change(|s, query, _| s.filter(&query.text, query.value("status")))
    .build(k, layer);
```

Try `nako-cargo run --example gallery -- --scene search`. Type `team:des` or tap a shortcut, pick with arrows and Enter, click a tag to edit, or press Escape to cancel. Quote multi-word values when pasting a search.

### Buttons

<img src="images/buttons.png" width="388" alt="Dark buttons: Cancel, Settings and New folder"> <img src="images/buttons-light.png" width="388" alt="Light buttons: Cancel, Settings and New folder">

### Dropdown

Use `nako_rune_ui::dropdown` for value pickers. It provides a pill and a searchable menu. Each row has a radius of half its height. The menu adds the row inset to that radius so the bottom corners share a center. Use `dropdown_trigger` for a custom popover that needs the same pill. Try `nako-cargo run --example gallery -- --scene dropdown` or `--scene dropdown-light`.

### Slide to confirm

<img src="images/slide.png" width="388" alt="Slide to confirm with a pink arrow handle">

### Dialog

<img src="images/dialog.png" width="500" alt="Notifications dialog with a weekly summary switch">

### Bottom sheet

<img src="images/sheet.png" width="388" alt="The same notifications dialog as a draggable sheet on a phone">

[Run the examples](examples/gallery.rs) with `nako-cargo run --example gallery -- --scene dialog`.
