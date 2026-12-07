# Contributing to numworks-ui

- Use focused Conventional Commits. Split behavior, documentation, and licensing changes.
- Keep the public crate reusable, allocation-free and `no_std`. Leave application data, app entry points, and app metadata in consumer projects.
- Prefer embedded-graphics and embedded-layout for custom views. Keep firmware calls inside the EADK adapter. Do not introduce a second widget framework.
- Test host rendering with `cargo test --locked --all-features` and build `examples/epsilon` for ARM. For cross-app changes, run the consumers' host tests and previews.
- Report display transfers or host timing as such. Only report calculator FPS or key latency when measured on physical hardware.
- Use MIT OR Apache-2.0 for Eli's original public Rust code. Preserve required third-party copyright and license notices.
