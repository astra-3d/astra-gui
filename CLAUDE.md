# Astra

A pure-Rust, Qt-class GUI framework: `winit` + `wgpu`, an Astra-owned 2D renderer, a retained widget tree driven by reactive signals, and typed styling with no CSS. The proof of the framework is Astra Terrain, a node editor that does what the Qt application Hesiod does, built only with Astra's public API. Its design is in `docs/astra-terrain/` and is measured pixel by pixel with `tools/parity`.

Read `PROJECT.md` first: it has the goals, principles, roadmap, decision log and open items. `docs/architecture.md` has the design. `docs/hesiod-gui-reference.md` has what the Hesiod interface does.

## Commands

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo run -p showcase                         # the studio; --gallery, --terrain, --light, --screenshot out.png
cargo run -p parity -- reference.png out.png  # visual parity against a capture
```

All three checks must pass before a commit. The `astra-check` skill has the details.

## Rules that are easy to break

- **Layering.** A crate may depend only on the layers below it. `crates/astra/tests/layering.rs` enforces the table in `docs/architecture.md`. Do not edit that table to make a change fit; move the code to the right crate.
- **Clean room.** Hesiod, GNodeGUI, Meta and QTerrainRenderer are GPL or LGPL. Never copy or translate their code, stylesheets, shaders or assets into this repository. Use the `astra-clean-room` skill before consulting them.
- **No hard-coded looks.** Widgets take every colour and metric from `astra-style`.
- **Dependencies.** Add an external crate only in the milestone that needs it, with `cargo add` so the version is current, and record why in the decision log in `PROJECT.md`.
- **Unsafe.** Denied workspace-wide. Only `astra-render` and `astra-platform` may opt in, per module, with a `// SAFETY:` comment on each block.
- **Claims.** Performance numbers in the docs are targets until a benchmark in the repository measures them. Say which one it is.

## Skills

| Skill | Use it when |
|---|---|
| `astra-architecture` | Deciding where code belongs, adding a crate or a dependency edge |
| `astra-new-widget` | Adding or reworking a widget |
| `astra-styling` | Touching themes, palettes, metrics or widget styles |
| `astra-render-perf` | Working in the renderer, the frame pipeline, or anything on a hot path |
| `astra-clean-room` | Looking at Hesiod or its libraries for reference; sourcing icons |
| `astra-check` | Before every commit |
