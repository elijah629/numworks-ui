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
    theme::DEFAULT_ACCENT,
    Surface,
};

fn draw_notebook(screen: &mut impl Surface) {
    header(screen, "Notebook", "Recent pages");
    menu_row(screen, 0, "Field notes", true, DEFAULT_ACCENT);
    menu_row(screen, 1, "Sketchbook", false, DEFAULT_ACCENT);
    key_footer(
        screen,
        "",
        &[(KeyGlyph::Dpad, "Move"), (KeyGlyph::Ok, "Open")],
    );
}
```

Use ordinary embedded-graphics shapes and text with the same frame. The
`editor` and `math` modules add fixed-size text editing and visual math
entry, including stacked fractions, powers, radicals, and a cursor that
follows the expression.

## Features

| Feature | What it adds |
| --- | --- |
| No optional features | Themes, screen helpers, key icons, and math editing with your own drawing surface. |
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

## Nix USB upload

The optional `nix/` helper is for calculator apps, not part of the Rust crate.
Use a pinned GitHub input with `flake = false`, import the helper with your
app's `pkgs`, and wire the artifact your existing build produces:

```nix
# In the app's per-system outputs:
let usb = import (numworks-ui + "/nix") { inherit pkgs; }; in {
  install = usb.makeInstall "${appPackage}/my-app.nwa";
  inherit (usb) doctor;
}
```

That exposes the same commands in each app:

```sh
nix run .#install -- --dry-run
nix run .#doctor
nix run .#install -- -- another-app.nwa
```

A real upload replaces the calculator's external app set. Include the other
`.nwa` files you want to keep. No firmware installation is involved. On
NixOS, apps can export `import (numworks-ui + "/nix/nixos-usb.nix")` as
`nixosModules.numworks-usb` to grant USB access to the logged-in local user.
