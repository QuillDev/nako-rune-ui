# nako-rune-ui

Shared UI controls and light/dark theming for [Rune](https://github.com/anomalyco/rune) apps across the Nako suite, including [Nanime](https://github.com/QuillDev/Nanime), [nakopass](https://github.com/QuillDev/nakopass), and [nako-launcher](https://github.com/QuillDev/nako-launcher).

*(Building a newer Blood app? See [Nako UI](https://github.com/QuillDev/nako-ui) and [Nako Native](https://github.com/QuillDev/nako-native).)*

## What's included

- **Themed buttons and controls** in dark and light mode.
- **Cross-platform text fields** with touch-friendly editors and password/autofill hints.
- **Tag search bar** with editable filter chips and keyboard shortcuts.
- **Searchable dropdowns**, **slide-to-confirm**, and **responsive dialogs** that turn into draggable bottom sheets on phones.

### Buttons

<img src="images/buttons.png" width="388" alt="Dark buttons: Cancel, Settings and New folder"> <img src="images/buttons-light.png" width="388" alt="Light buttons: Cancel, Settings and New folder">

### Slide to confirm

<img src="images/slide.png" width="388" alt="Slide to confirm with a pink arrow handle">

### Dialog & mobile bottom sheet

<img src="images/dialog.png" width="500" alt="Notifications dialog with a weekly summary switch">

<img src="images/sheet.png" width="388" alt="The same notifications dialog as a draggable sheet on a phone">

## Try the gallery

```sh
cargo run --example gallery -- --scene dialog
```

Available scenes include `dialog`, `inputs`, `search`, `dropdown`, and `dropdown-light` (see [examples/gallery.rs](examples/gallery.rs)).
