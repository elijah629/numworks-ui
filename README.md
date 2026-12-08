# numworks-ui

A `no_std` UI toolkit for NumWorks calculators running Epsilon. Draw with
[embedded-graphics][eg], arrange views with [embedded-layout][layout], and
send the frame to the calculator through [numworks-eadk][eadk]. No heap allocator or widget
runtime is required.

<table>
  <tr><th>Menu</th><th>Math entry</th></tr>
  <tr>
    <td><img src="docs/images/menu.png" width="320" alt="Notebook menu with four illustrated tiles and NumWorks key labels"></td>
    <td><img src="docs/images/math-entry.png" width="320" alt="Math entry field with a fraction, exponent, radical, and editing cursor"></td>
  </tr>
</table>

<sub>320 × 240 previews rendered with the library on a host computer.</sub>

## Start on a calculator

Use the [NumWorks Rust template][template] for the application entry point,
linker setup, and USB upload. Add the UI crate:

```toml
[dependencies]
numworks-ui = { git = "https://github.com/elijah629/numworks-ui", default-features = false, features = ["eadk"] }
```

For reproducible builds, pin this dependency to a commit with `rev`. See the
[Epsilon example](examples/epsilon/) for drawing and presenting a frame.
The template targets `thumbv7em-none-eabihf`; its `cargo run` uploads to a
connected calculator.

## Draw a screen

Screen helpers work with any `Surface`. This function draws a menu row and
labels the keys printed on the calculator:

```rust
use numworks_ui::{
    components::{header, key_footer, menu_row},
    icons::KeyGlyph,
    selection::{Action, Selection, Update},
    theme::DEFAULT_ACCENT,
    Surface,
};

const NOTEBOOKS: [&str; 2] = ["Field notes", "Sketchbook"];

fn draw_notebook(screen: &mut impl Surface, menu: &Selection) {
    header(screen, "Notebook", "Recent pages");
    for (row, name) in NOTEBOOKS.iter().enumerate() {
        menu_row(screen, row, name, menu.focused() == Some(row), DEFAULT_ACCENT);
    }
    key_footer(
        screen,
        "",
        &[(KeyGlyph::Dpad, "Move"), (KeyGlyph::Ok, "Open")],
    );
}

fn on_key(menu: &mut Selection, event: u16) -> Update {
    Action::from_event(event).map_or(Update::None, |action| menu.apply(action))
}
```

Start with `Selection::new(NOTEBOOKS.len())`. Redraw only the old and new
rows on `Update::FocusChanged`; open the selected notebook on
`Update::Activated`. If you scan the keyboard instead of polling Epsilon
events, pass newly pressed bits to `Action::from_pressed`.

Use ordinary embedded-graphics shapes and text with the same frame. The
`editor` and `math` modules add fixed-size text editing and visual math
entry, including stacked fractions, powers, radicals, and a cursor that
follows the expression.

## Compose your own layouts

Use `widgets::Bounds` to divide any region into rows, columns or a sidebar.
Draw buttons, toggles and meters into those bounds, or use the same geometry
to lay out a custom component such as a graph or triangle. `widgets::move_focus`
uses the actual rectangles, so directional keys can navigate two-dimensional
layouts and skip disabled targets.

Selection and widgets work with the smallest feature set and do not own the
event loop, allocate memory, or register any global components. Optimized
device builds can discard the controls the app never calls.

## Features

| Feature | What it adds |
| --- | --- |
| No optional features | Themes, layout, buttons, toggles, meters, menu and spatial focus, key icons, and math editing with your own drawing surface. |
| `graphics` | A frame that works as an RGB565 `DrawTarget`, plus embedded-layout for composing views. |
| `eadk` | The graphics feature plus a public EADK dependency, pinned for native ARM only. Pass its `Epsilon` handle directly to `Frame::present`. |

Use `cargo test --all-features` for host tests and
`cargo doc --all-features --no-deps --open` for the API reference.

## License

Original code is available under [MIT](LICENSE-MIT) or
[Apache 2.0](LICENSE-APACHE), at your option. Inherited NumWorks code retains
its [BSD 3-Clause notice](LICENSE-BSD-3-CLAUSE).

[eg]: https://github.com/embedded-graphics/embedded-graphics
[layout]: https://docs.rs/embedded-layout/
[template]: https://github.com/numworks/epsilon/tree/master/epsilon/external_apps/sample_rust

[eadk]: https://github.com/elijah629/numworks-eadk

## Nix build and install

Point your app flake at this repository, then pass the Cargo binary name:

```nix
{
  inputs.numworks-ui.url = "github:elijah629/numworks-ui";
  outputs = { self, numworks-ui }: numworks-ui.lib.mkApp {
    inherit self;
    binary = "my-app";
  };
}
```

The shared flake supplies the toolchain, build, install, USB check, and NixOS
USB rules. The Cargo `device` feature is the default; pass `features` or
`artifactName` to change it. Apps with custom outputs can pass an `extend`
Nix file. Matching device dependencies reuse one build in the Nix store.

```sh
nix build
nix run .#doctor
nix run .#install -- --dry-run
nix run .#install -- --list
nix run .#install -- --replace-set --dry-run -- another-app.nwa
```

The official loader always transfers the entire external-app set. This installer
records the last set sent from this computer, saves copies of the files, and
replaces entries by their launcher names. A normal install resends the saved
apps together with your new build. It cannot discover apps installed from
another computer or via the web uploader. Keep a separate `NUMWORKS_PROFILE`
for each calculator you use on the same computer.

The first real install requires `--replace-set` plus every other app you want
to preserve, after `--`. Preview it with `--dry-run`. After a successful transfer,
`--list` shows the saved names. Use `--replace-set` again if you changed the
calculator's app set outside this installer. A failed transfer does not replace
the saved list. Dry runs link each listed app without touching USB or the list.

On NixOS, import your app's `nixosModules.numworks-usb` if USB permissions are
missing. The installer does not flash calculator firmware.

### Custom screens

A screen does not need a header, footer, or menu. Start with a pixel
rectangle and split it with `widgets::Bounds`, or use `layout::Grid`
for things like keypads, timelines, and dashboards. Cells can span multiple
rows or columns. A component can be a `layout::View` or a plain draw closure.
Use the same rectangles for drawing and `widgets::move_focus` so navigation
matches the screen.

```rust
use numworks_ui::{layout::Grid, widgets::Bounds, Surface};

fn draw_preview(surface: &mut impl Surface) {
    let (preview, controls) = Bounds::new(0, 0, 320, 240).split_bottom(44, 4);
    preview.fill(surface, 0x0000);
    let grid = Grid::new(controls, 2, 1, 4);
    grid.paint(surface, 0, 0, |s: &mut _, cell: Bounds| cell.fill(s, 0x07e0));
    grid.paint(surface, 1, 0, |s: &mut _, cell: Bounds| cell.fill(s, 0xf800));
}
```

No runtime owns the screen. Your app decides when to draw, which rectangles
to repaint, and which view handles a key.
