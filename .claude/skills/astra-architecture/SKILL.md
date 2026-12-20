---
name: astra-architecture
description: Astra's crate layering and ownership rules. Use when deciding which crate new code belongs in, adding a crate or module, adding a dependency between Astra crates, adding an external dependency, or when the layering test fails.
---

# Astra architecture rules

Astra is thirteen crates in a strict dependency order. The order is what keeps the UI testable without a window, the renderer usable headless, and the widget set replaceable. The full design is in `docs/architecture.md`; read it before a change that spans crates.

## Where code goes

Ask what the code needs in order to work, then pick the lowest crate that has it.

| The code needs | Crate |
|---|---|
| Nothing: maths, geometry, colour, ids, easing | `astra-core` |
| Dependency tracking between pieces of state | `astra-reactive` |
| A theme, palette, metric, or a description of how a widget looks | `astra-style` |
| To compute sizes and positions from constraints | `astra-layout` |
| Fonts, shaping, line breaking, cursor and selection logic | `astra-text` |
| The OS: windows, input, clipboard, monitors, cursors | `astra-platform` |
| To describe or perform drawing | `astra-render` |
| The widget tree, events, focus, layers, animation, damage | `astra-ui` |
| To be a concrete control, container, chrome element or editor | `astra-widgets` |
| A pan/zoom scene, independent of what is in it | `astra-canvas` |
| Nodes, ports, links | `astra-nodegraph` |
| To let the application render with the GPU inside the UI | `astra-viewport` |
| To wire platform, renderer and UI into a running application | `astra` |

Two placements are often wrong on the first try:

- A widget's colours and sizes are not the widget's. The style struct and its resolver live in `astra-style`; the widget in `astra-widgets` only reads them.
- Anything with `cfg(target_os = ...)` belongs in `astra-platform`, even when only one widget uses it. Expose it as a platform capability and call that.

## The dependency table

`crates/astra/tests/layering.rs` holds the allowed edges and fails on any other. `docs/architecture.md` has the same table in prose.

- A crate declares a dependency in its `Cargo.toml` when it first uses it, never ahead of time. Cargo warns about unused dependencies.
- If the test rejects an edge, the default conclusion is that the code is in the wrong crate. Move the code down, or split it so the part that needs the higher layer lives there.
- `astra-ui` must not depend on `astra-platform`, and `astra-render` must not depend on `astra-platform`. Events and window handles are passed in by the facade. Breaking either removes headless testing.
- `astra-core` has no dependencies at all, internal or external.

Changing the table is an architecture decision. Do it only when the user agrees, and then update the test, `docs/architecture.md`, the summary in `PROJECT.md`, and add a line to the decision log, in one commit.

## Adding a crate

1. Confirm the job does not fit an existing crate. A new module is cheaper than a new crate.
2. Create `crates/astra-<name>/` with a `Cargo.toml` that inherits `version`, `edition`, `rust-version`, `license` and `publish` from the workspace and sets `[lints] workspace = true`.
3. Start `src/lib.rs` with crate docs in the house form: one sentence, then `# Owns` and `# Does not own`.
4. Add it to `[workspace.dependencies]` in the root `Cargo.toml`, to the layering test, to both architecture tables, and to the facade behind a feature if applications should see it.

## Adding an external dependency

- Add it in the milestone that needs it, not before. Use `cargo add` so the version is the current one; do not write a version from memory.
- Prefer pure Rust. Astra must build on Windows, macOS and Linux without a C toolchain where that is achievable.
- Check its licence is compatible with `MIT OR Apache-2.0`.
- Keep it behind the lowest crate that needs it, and do not re-export its types from Astra's public API unless that is a deliberate decision. A re-exported type makes the dependency's version part of Astra's API.
- Record the choice and the reason in the decision log in `PROJECT.md`.

## Public API habits

- The facade re-exports `astra-core` at its root and every other crate as a module. Add new crates there.
- Every public item has documentation; `missing_docs` is a warning and CI denies warnings.
- No `unsafe` outside `astra-render` and `astra-platform`. There it is allowed per module with a `// SAFETY:` comment on each block.
