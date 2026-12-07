# NumWorks UI

Reusable Rust `no_std` UI for the NumWorks 320×240 display. No heap, firmware
bindings, or app-specific solver data.

- **Theme:** Catppuccin Mocha RGB565 colors and seeded session accents.
- **Components:** headers, footers, focused tiles, menu rows and input frames.
- **Icons:** vector method tiles and NumWorks keypad legends.
- **Math input:** fixed-size editor with selections, paired insertion and NumWorks
  key bindings; bounded layout for fractions, powers, radicals, and caret
  geometry. Also includes a decimal-only key adapter for numeric forms.
- **Rendering:** implement `Surface` for menus and icons; implement
  `math::MathCanvas` for clipped math rendering. The app keeps hardware I/O,
  validation, and application-specific controllers.

Use a pinned Git revision in Cargo. Run `cargo test` for host tests. The themed
device and web builds are tested in the consuming apps.
