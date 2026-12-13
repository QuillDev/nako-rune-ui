# nako-rune-ui

Shared controls and a light and dark theme for [Rune](https://github.com/anomalyco/rune) and rune-kit.

### Buttons

<img src="images/buttons.png" width="388" alt="Dark buttons: Cancel, Settings and New folder"> <img src="images/buttons-light.png" width="388" alt="Light buttons: Cancel, Settings and New folder">

### Dropdown

Use `nako_rune_ui::dropdown` for value pickers. It provides a pill and a searchable menu. Each row has a radius of half its height. The menu adds the row inset to that radius so the bottom corners share a center. Use `dropdown_trigger` for a custom popover that needs the same pill. Try `cargo run --example gallery -- --scene dropdown` or `--scene dropdown-light`.

### Slide to confirm

<img src="images/slide.png" width="388" alt="Slide to confirm with a pink arrow handle">

### Dialog

<img src="images/dialog.png" width="500" alt="Notifications dialog with a weekly summary switch">

### Bottom sheet

<img src="images/sheet.png" width="388" alt="The same notifications dialog as a draggable sheet on a phone">

[Run the examples](examples/gallery.rs) with `cargo run --example gallery -- --scene dialog`.
