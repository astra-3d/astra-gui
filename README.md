# Astra

An application GUI framework for Rust, in the class of Qt: performance-first, fully typed, native on Windows, macOS and Linux. Interfaces and their styling are written in Rust; there is no CSS, markup or web view.

The goal it is measured against: rebuild the interface of the Qt application [Hesiod](https://github.com/ottolink-dev/Hesiod) with Astra's public API, and match it pixel for pixel.

![The studio: a contour map, the graph that makes it, and an inspector of Astra widgets](docs/images/studio-dark.png)

**Status: M4 and M5 under way.** A GPU-rendered window with shapes, shadows, clips and text, and the UI core under it: reactive signals, a Qt-style layout solver, a retained widget tree that relayouts and repaints only what changed, and input routing with hover, pointer capture, focus and overlay layers. A typed theme with dark and light presets and the standard widgets are in, along with the first parts of an application's frame: a custom title bar, a sidebar, sliding panels and icons. See [PROJECT.md](PROJECT.md) for the goals and the roadmap.

## Layout

| Path | Contents |
|---|---|
| `crates/astra` | The facade crate applications depend on |
| `crates/astra-*` | One crate per layer; see [docs/architecture.md](docs/architecture.md) |
| `apps/showcase` | The studio (a small terrain tool), the widget gallery and the Hesiod replica |
| `tools/parity` | Pixel comparison of a render against a reference capture |
| `assets/` | Bundled third-party files (the Noto Sans font), with provenance and licences |
| `docs/` | Architecture and the [Hesiod GUI reference](docs/hesiod-gui-reference.md) that defines the parity target |
| `.claude/skills/` | Working rules for AI-assisted development |

## Build and run

Requires a stable Rust toolchain; `rust-toolchain.toml` selects it.

```sh
cargo run --release -p showcase                                   # open the studio; add --light for the light theme
cargo run -p showcase -- --gallery                      # every widget in its states
cargo run -p showcase -- --replica                      # the Hesiod replica
cargo run -p showcase -- --screenshot out.png           # render it offscreen to a PNG
cargo run -p showcase -- --idle 10                      # count frames drawn while idle
cargo run -p parity -- reference.png out.png --diff d.png
cargo bench -p astra-render --bench shapes
cargo bench -p astra-render --bench text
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

The bundled Noto Sans font is under the SIL Open Font License 1.1; see [assets/README.md](assets/README.md).
