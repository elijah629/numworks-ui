# Notebook for Epsilon

An external app that draws three native-size menu rows, highlights the selected
row, and updates the screen over the EADK display ABI. Use Up and Down to
move and Back or Home to exit.

```sh
rustup target add thumbv7em-none-eabihf
cargo build --release --locked
cargo run --release --locked
```

Run these commands in this directory. The last one needs Node.js, nwlink,
and a connected calculator. It installs an external app; use a multi-app
install if you want to keep other external apps on your device. The entry
point, icon and panic handler belong to this executable, not the UI crate.
See the [official Rust sample](https://github.com/numworks/epsilon/tree/master/epsilon/external_apps/sample_rust)
for the platform setup.
