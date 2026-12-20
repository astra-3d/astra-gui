# Astra

An application GUI framework for Rust, in the class of Qt: performance-first, fully typed, native on Windows, macOS and Linux. Interfaces and their styling are written in Rust; there is no CSS, markup or web view.

The goal it is measured against: rebuild the interface of the Qt application [Hesiod](https://github.com/ottolink-dev/Hesiod) with Astra's public API, and match it pixel for pixel.

**Status: M1.** A GPU-rendered window with rounded rectangles, borders, soft shadows and clips, at any DPI and interface scale, drawing only when needed. No text or widgets yet. See [PROJECT.md](PROJECT.md) for the goals and the roadmap.

## Layout

| Path | Contents |
|---|---|
| `crates/astra` | The facade crate applications depend on |
| `crates/astra-*` | One crate per layer; see [docs/architecture.md](docs/architecture.md) |
| `apps/showcase` | The Hesiod replica, and later the widget gallery |
| `tools/parity` | Pixel comparison of a render against a reference capture |
| `docs/` | Architecture and the [Hesiod GUI reference](docs/hesiod-gui-reference.md) that defines the parity target |
| `.claude/skills/` | Working rules for AI-assisted development |

## Build and run

Requires a stable Rust toolchain; `rust-toolchain.toml` selects it.

```sh
cargo run -p showcase                                   # open the replica in a window
cargo run -p showcase -- --screenshot out.png           # render it offscreen to a PNG
cargo run -p showcase -- --idle 10                      # count frames drawn while idle
cargo run -p parity -- reference.png out.png --diff d.png
cargo bench -p astra-render --bench shapes
```

`ASTRA_UI_SCALE=1.25` sets the interface scale; `WGPU_BACKEND` picks a GPU backend.

Before committing:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

GPU tests render on a real adapter, or a software one when none is present, and skip when there is no adapter at all. Set `ASTRA_REQUIRE_GPU=1` to make that a failure. Their images are written to `target/tmp/astra-render-snapshots/`.

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT licence](LICENSE-MIT), at your option.
