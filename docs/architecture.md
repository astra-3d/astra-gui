# Astra architecture

This document describes the intended design. As of M0 none of it is implemented; the crates are stubs. Where a number or a library is a target or a candidate rather than a measured or chosen fact, it says so.

## Layers

| Crate | Owns | May depend on |
|---|---|---|
| `astra-core` | Geometry, colour, ids, units, easing | nothing |
| `astra-reactive` | Signals, memos, effects, scopes | core |
| `astra-style` | Theme, palette, metrics, typography, widget style structs, scale | core |
| `astra-layout` | Layout solver | core |
| `astra-text` | Shaping, paragraph layout, glyph cache, editing model | core |
| `astra-platform` | Windows, event loop, input, DPI, clipboard, chrome | core |
| `astra-render` | Display list, GPU backend, surfaces, shared device | core, text |
| `astra-ui` | Widget tree, frame pipeline, events, focus, layers, animation | core, reactive, style, layout, text, render |
| `astra-widgets` | Controls, containers, chrome, inspector editors | everything `ui` may, plus ui |
| `astra-canvas` | Pan/zoom scene, spatial index, culling, LOD | everything `widgets` may, plus widgets |
| `astra-nodegraph` | Node graph editor | everything `canvas` may, plus canvas |
| `astra-viewport` | Embedded application rendering | everything `ui` may, plus ui |
| `astra` | Facade, application runner | all of the above |

The table is enforced by `crates/astra/tests/layering.rs`. A crate declares a dependency when it first uses it; the test fails on any edge that is not allowed here and on any crate missing from its table. Change the test and this document together.

Three consequences of this shape are deliberate:

- **`ui` does not see `platform`.** Events enter the UI as Astra types. Tests drive the tree with synthetic events and inspect the display list, with no window and no GPU.
- **`render` does not see `platform`.** It receives raw window handles from the facade. The renderer can run headless for snapshot tests.
- **Only `astra` knows all the layers.** The application runner that wires platform, renderer and UI lives in the facade.

## Frame pipeline

A frame happens only when something asks for one.

1. **Event.** The platform delivers input, a resize, a wake-up from another thread, or an animation tick. `astra-platform` translates it to an Astra event.
2. **Route.** `astra-ui` hit-tests, applies pointer capture and focus, and calls widget handlers.
3. **React.** Handlers write signals. The reactive runtime flushes once: memos recompute, effects run. Effects owned by widgets set `needs_layout` or `needs_paint` on exactly those widgets. Dirty flags propagate to ancestors as "a descendant is dirty".
4. **Decide.** If nothing is dirty and no animation is running, no frame is produced and the loop goes back to waiting.
5. **Layout.** Dirty subtrees are laid out. A widget whose size cannot change as a result of its children (a relayout boundary) stops the walk from climbing further.
6. **Paint.** Each dirty widget re-records its fragment of the display list. Clean fragments are reused as recorded.
7. **Render.** The renderer flattens fragments into batches, uploads changed instance data, draws, and presents.
8. **Continue.** If animations are active, the next frame is requested for the next display refresh. Otherwise the loop waits.

## Reactive model

State lives in signals. Reading a signal inside a memo, an effect or a widget's build or paint closure subscribes that computation to it. Writing a signal schedules its dependents; a flush runs each at most once, in dependency order, so no computation sees a half-updated state.

Scopes own reactive nodes. Removing a subtree disposes its scope, which drops its signals, memos and effects.

The runtime is single-threaded. Signals are not `Send`. Background work, such as an application evaluating its graph, runs on its own threads and posts results through the event loop, where they are written to signals on the UI thread.

## Styling model

There is no stylesheet. Styling is three steps of plain Rust.

1. **Theme.** A small struct of anchor colours (background, surface, text, muted text, accent, border, canvas background), a dark/light flag, metrics and typography.
2. **Palette.** Derived from the theme by colour mixing: secondary surfaces, hover and pressed tones, disabled text, separators, status colours. Derived once per theme change, not per frame.
3. **Widget style.** Each widget has a style struct (for example `ButtonStyle`) and a resolver: a function from the palette, the metrics and the widget's interaction state (hovered, pressed, focused, selected, disabled) to concrete values. Applications override a resolver or individual fields per widget instance, per subtree, or globally.

Transitions between resolved styles are animated by the UI core; widgets do not animate colours by hand.

Themes are data and can be loaded and saved by the application. Serialization is an optional feature so that the core has no mandatory serialization dependency.

## Units and scale

All coordinates above the renderer are logical pixels in `f32`. The renderer multiplies by the effective scale:

```
effective scale = monitor scale factor × user interface scale
```

The user interface scale is one global value with a sanitized range. Changing it re-renders at the new scale; no widget metric is rewritten, so repeated changes cannot compound. Hairlines and text are snapped to the physical pixel grid at the renderer.

## Renderer

The display list is a compact, backend-independent sequence of commands. It is the only renderer API the UI and widget crates use.

Primitives:

- Rounded rectangle with per-corner radii, fill and border, evaluated as a signed-distance function in the fragment shader. One instance per rectangle.
- Soft shadow, evaluated analytically for rounded rectangles, so blur costs no extra passes. Multi-layer shadows are several instances.
- Stroke and cubic curve with round caps, for links and glyph-like icons.
- Arbitrary path, tessellated and cached by content, for icons and curve editors.
- Glyph run from the atlas.
- Image and nine-patch.
- Clip (rectangle or rounded rectangle) and opacity layer.
- External texture, for `astra-viewport`.

Batching sorts by layer and pipeline while preserving paint order wherever primitives overlap. Instance buffers persist across frames; unchanged ranges are not re-uploaded.

The backend is `wgpu`, which targets Metal, Direct3D 12 and Vulkan, with OpenGL as a fallback. Surface loss, device loss and resize are handled inside the renderer and never panic.

## Text

`astra-text` is renderer-independent. It shapes and lays out text and rasterises glyphs into a CPU cache; the renderer uploads them to its atlas. The editing model (cursor, selection, word and line movement, composition ranges for IME) is also here, so that text fields in `astra-widgets` stay thin.

The shaping and font stack is chosen by a spike at the start of M2.

## Canvas and node graph

`astra-canvas` is a generic scene: items in scene coordinates, a view transform with zoom limits, a spatial index for hit-testing and culling, and a level-of-detail value that items read to drop expensive detail such as shadows or labels when zoomed out.

`astra-nodegraph` adds nodes, typed ports, links, groups and comments. It does not own the graph. The application provides a description of its nodes and links; gestures become edit requests (connect, disconnect, delete, move, duplicate, paste) which the application applies or rejects and then reflects back. This is what makes application-level undo, validation and persistence straightforward.

## Viewport

`astra-viewport` gives the application a rectangle in the UI and access to the same GPU device and queue the UI uses. The application renders into a texture that the UI composites as an external-texture primitive. Its redraws are scheduled separately from UI damage, so a spinning 3D view does not re-record the interface around it, and a static 3D view costs nothing.

## Platform

`astra-platform` is the only crate with per-OS code. Besides windows and input, it owns window chrome: a frameless window reports which regions are caption, resize border or client area, so the OS still performs drag, snap and maximise.

What a custom title bar means per platform is decided in M5. The reference application only removes the native caption on Windows and keeps it on Linux and macOS; Astra should support that arrangement at minimum.

## Threading

- The UI thread owns the widget tree, the reactive runtime and, initially, the renderer.
- The display list is plain data and is designed to be `Send`, so rendering can move to its own thread later without changing the widget API.
- Application work runs wherever the application likes and reports back through the event loop.

## Accessibility and input methods

Each widget exposes a semantic role, name, value and state from M3, even before a platform bridge exists, so the tree does not need to be redesigned for it. The bridge to platform accessibility APIs and full IME support land in M8.

## Errors and unsafe

Library crates return typed errors for conditions an application can meet in normal operation: no suitable GPU adapter, a lost device, a missing font. Panics are for broken invariants only.

`unsafe_code` is denied for the workspace. `astra-render` and `astra-platform` may allow it on individual modules where the GPU or the OS requires it, with a `// SAFETY:` comment on every block. No other crate uses `unsafe`.

## Testing

| Kind | Where | From |
|---|---|---|
| Layering | `crates/astra/tests/layering.rs` | M0 |
| Unit tests | each crate | M0 |
| Renderer snapshots: headless render compared with a reference image within a tolerance | `astra-render` | M1 |
| Benchmarks against the budgets below | `astra-render`, later `astra-ui`, `astra-canvas` | M1 |
| Layout golden tests | `astra-layout` | M3 |
| Interaction tests with synthetic events, asserting on state and display list | `astra-ui`, `astra-widgets` | M3 |

## Performance budgets

These are targets. Nothing has been measured yet. Each is checked by a benchmark or a counter as soon as the code it describes exists, and revised with evidence.

| Budget | Target |
|---|---|
| Idle | No frames and no periodic wake-ups while nothing changes |
| Interactive frame, showcase shell | UI-thread work under 4 ms, half of a 120 Hz frame |
| Steady-state frame | No heap allocation when painting an unchanged tree |
| Draw calls | Proportional to layers × primitive kinds, independent of widget count |
| Node graph | 5,000 nodes and 10,000 links pan and zoom at 60 fps on an integrated GPU |
| Cold start | First frame under 200 ms in a release build |

## Candidate dependencies

None is in the workspace yet. Each is evaluated and pinned, with `cargo add`, in the milestone that first needs it.

| Need | Candidates | Milestone |
|---|---|---|
| Windowing and input | `winit` (decided) | M1 |
| GPU | `wgpu` (decided) | M1 |
| Text shaping and layout | `cosmic-text`, `parley` | M2 |
| Path tessellation | `lyon` | M1 or M4 |
| Clipboard | `arboard` | M4 |
| Native file dialogs | `rfd` | M5 |
| Accessibility bridge | `accesskit` | M8 |
| Theme serialization | `serde`, optional | M4 |
