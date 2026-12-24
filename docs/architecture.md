# Astra architecture

This document describes the intended design. As of M2 the renderer core with text, the text engine, the platform layer's window lifecycle and a paint-closure application runner exist; everything above them is still a stub. Where a number or a library is a target or a candidate rather than a measured or chosen fact, it says so.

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

### As built in M3

**Reactive runtime** (`astra-reactive`). Signals, memos, effects, trackers and scopes live in a thread-local arena; handles are `Copy` and carry a generation, so a handle to a disposed node panics instead of reading another node's value. Writing a signal marks direct subscribers dirty and their dependents "check"; a memo recomputes only when pulled and only if a source really changed, and stops propagation when its new value equals the old. Effects run after the write, once each, in a queue; `batch` defers them to the end of a group of writes. A tracker runs a closure, records what it read, and calls its callback the first time any of that changes, then forgets its sources until it tracks again.

**Layout** (`astra-layout`). Pure functions. `distribute` gives each item its preferred size, then hands spare room to items with stretch in proportion to it, up to their maximum and redistributing what a capped item could not take; when room is short it takes from each item in proportion to how far it can shrink, never below the minimum. Sizes are rounded so that running totals round consistently, which keeps every boundary on a whole pixel with no gaps. `BoxLayout` (row or column, spacing, padding, alignment along and across) and `StackLayout` are built on it.

**Widget tree** (`astra-ui`). A `Ui` holds widgets in an arena of nodes with generation-checked `WidgetId`s. Each node has its own reactive scope, a layout tracker, a paint tracker, its size hint, rectangle and display-list fragment, and four flags: needs layout, a descendant needs layout, needs paint, a descendant needs paint. Trackers do not touch the tree; they push the widget's id into a shared list that the `Ui` drains before each pass, so marking dirty never re-enters the tree.

A frame delivers the timers that have run out and the animation callbacks, then:

1. **Measure**, children before parents, visiting only paths to widgets that need layout. A parent is measured again only if it is dirty itself or a child's hint changed.
2. **Arrange**, parents before children. A widget is arranged again if it is dirty or its rectangle changed; a child whose rectangle did not change is not visited.
3. **Paint**, visiting only paths to widgets that need paint. A widget that moved repaints. A widget entirely outside the window, or outside a clipping ancestor such as a scroll area, is skipped and stays dirty until it comes into view, so a long scrolled list costs what its visible rows cost.
4. **Assemble** the frame's display list from the fragments, in tree order, root then layers, wrapping clipped children in a clip and leaving out widgets outside the visible region by the same rule. Skipped when nothing was painted.

Input arrives as `InputEvent`s in logical pixels. Pointer events go to the topmost widget hit, or to the widget that captured the pointer by handling a press, and bubble to ancestors until one stops them. Hover is the path from the root to the widget under the pointer; widgets entering or leaving it get `PointerEnter` or `PointerLeave` and repaint. A primary press focuses the nearest focusable widget on the path; Tab and Shift-Tab move focus in tree order, confined to the topmost layer when one is open. Keys go to the focused widget and bubble; while a press holds the pointer, the capturing widget sees them first, so Escape cancels any drag. Layers are extra roots above the main tree, hit and drawn after it. Widgets open and close them from events; closing waits until the event is handled. Transient layers, such as tooltips, are drawn but neither hit nor part of Tab order, and any press, key or scroll closes them.

The `Ui` has a clock, set by the runner before each input (`Ui::set_time`) and by each frame. Transitions and timers start from it. A widget's timer (`EventCx::start_timer`) costs nothing while it runs: `Ui::next_timer` tells the runner when to wake.

`Ui::semantics` lists every widget with its role, label, rectangle, depth and focus state, for tests. `Ui::access_tree` is the fuller view for assistive technology; see [Accessibility](#accessibility-and-input-methods).

**Runner** (`astra::run_ui`). Converts platform events to `InputEvent`s, redraws only when `Ui::needs_frame` says so, keeps redrawing while a widget asks for animation frames, sleeps until the next timer otherwise (`Platform::wake_at` from `Application::about_to_wait`), and updates the window's cursor. It gives the `Ui` the system clipboard, and allows input methods while the focused widget declares a caret area (`EventCx::set_text_input`), placing their candidate window by it. While a widget has the pointer locked (`EventCx::lock_pointer`, for views in the first person), it hides the pointer, holds it in place and passes on what the mouse reports as `InputEvent::PointerMotion`; the lock lapses when the widget or the window loses the focus.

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

### As built in M1

- Rounded rectangles, soft shadows, gradients, lines, glyphs and embedded layers share **one instanced pipeline**. An ordinary UI frame takes one draw call. Each visible GPU layer splits the batch at its position in the display list so the renderer can bind the layer texture. Paint order and the rounded clip apply to all primitives.
- Each instance carries **one rounded clip**, evaluated in the fragment shader. Nested clips are intersected on the CPU. When one clip contains the other, the inner clip's radii are exact; when two rounded clips only partly overlap, their intersection is drawn with square corners.
- Preparation (scaling, snapping to the physical pixel grid, clip resolution, culling) is pure CPU code in `prepare.rs`, unit-tested without a GPU, and allocation-free once its buffers have grown.
- Shadows apply the Gaussian's cumulative distribution to the shape's signed distance. That is exact for straight edges and slightly soft at corners and for shapes much smaller than the blur.
- Colours are blended in sRGB-encoded space into a non-sRGB target view, like Qt and browsers.
- Not yet: retained per-widget fragments and partial uploads (the whole instance buffer is uploaded each frame), damage-limited presentation, filled paths, joined strokes with one opacity, images, gradients, colour glyphs, opacity layers and device-loss recovery.

## Text

`astra-text` is renderer-independent. It shapes and lays out text and rasterises glyphs into a CPU cache; the renderer uploads them to its atlases. The editing model (cursor, selection, word and line movement, composition ranges for IME) is also here, so that text fields in `astra-widgets` stay thin.

### As built in M2

- **Engine.** `parley` shapes and lays out (HarfRust shaping, fontique font discovery and fallback); `swash` rasterises. Both stay behind `astra-text`'s own types. Font descriptions (`TextStyle`, `FontFamily`, `FontWeight`, `TextAlign`, `LineHeight`) are plain data in `astra-core`, so `astra-style` can define typography without depending on the engine.
- **`FontSystem`** owns the fonts and the shaping scratch space. `FontSystem::new()` scans installed fonts; `FontSystem::without_system_fonts()` knows only registered fonts, which tests and reference renders use.
- **`TextLayout`** is an immutable, shaped paragraph in logical pixels, independent of the display scale. Line metrics are rounded to whole logical pixels, as Qt's are. Widgets will keep their layouts and rebuild them only when text, style or width changes; the display list holds them by `Arc`, so recording text each frame costs a reference count.
- **Rasterising.** At draw time the renderer rasterises each glyph at its physical size (`size × scale` pixels per em) into an 8-bit coverage mask or a premultiplied RGBA image for supported colour glyphs. Keys include the font, glyph, size, one of four horizontal subpixel steps, and any variation or synthesis. Baselines snap to whole physical pixels, which keeps text crisp at fractional scales. Hinting is optional and off by default.
- **Atlas.** Separate 1024-texel-wide R8 and RGBA textures use shelf packing. Each grows independently up to 4096 rows. The colour texture starts with one row. Growth copies previous entries on the GPU before uploading new images. If a frame needs more than fits next to the glyphs cached from earlier frames, the cache starts over and the frame is prepared again; whatever still does not fit is left out.
- **Drawing.** A glyph is an instance whose quad sits on whole pixels. The shader uses `textureLoad` to read a coverage mask or a colour texel. Colour glyphs preserve their own RGB and inherit text opacity. Clips and paint order work as for shapes.
- **Not yet:** colour glyphs, LCD subpixel antialiasing, gamma or contrast adjustment for text, and eviction smarter than starting over.

### Documents and chat

`FontSystem::layout_spans` accepts UTF-8 byte ranges. Each paragraph shares one layout for wrapping, glyph placement and link geometry. Glyph runs carry optional foreground overrides. `TextField` and `TextArea` use the same editor and clipboard actions. The multiline editor tracks which side of a soft wrap owns the caret.

`RichText`, `MarkdownView`, `CodeBlock` and `MessageList` share paragraph drawing and action handling in `astra-widgets`. The Markdown view supports headings, paragraphs, lists, emphasis, links and code. Links call an application callback. Images do not load remote content. Highlighting leaves the source used for copying intact.

A conversation is a `Signal<Vec<Message>>`. Use `Signal::update` to append a user message, start an assistant message or append a chunk to its string. The list borrows the vector, lays out rows from its visible anchor and drops layouts outside the viewport. Width and style changes invalidate the cache. The demo uses `PaintCx::request_animation` to schedule the initial event, then timers to deliver chunks. It stops scheduling when the reply ends.

### Application shell

`Menu`, `MenuBar` and `ContextMenu` use `Dropdown` for command menus. Each column has its own selection and scroll offset. An optional text field filters top-level labels and details, and the letters that match are marked. Popups appear at once, without a transition. A command runs with the opener’s event context so a new dialog can restore focus after the menu disappears. Combo boxes use a separate list for choosing a value.

Buttons and text inputs read `loading` and `disabled` independently. Either state blocks input and removes the control from focus traversal. Explicitly disabled controls hide the spinner. `Spinner` uses the frame clock and stays still when motion is off.

Keyboard focus calls `Ui::scroll_into_view`. Each ancestor can reveal the target and return its new bounds for the next viewport. Applications can also reveal a laid-out control explicitly.

`SettingsDialog::open` builds a searchable sheet in a temporary scope. A section can contain any element, including a `SettingsGroup` of labelled rows. Filtering and category changes keep the child tree alive and reset the content scroll offset. Applications own persistent values and decide how to store them.

The dialog layer owns a scope for temporary values. Text and choice dialogs commit on confirmation, while the settings panel accepts live controls. The search palette matches ordered characters across category and title and returns the original item index. Inactive tab pages retain their state in the tree with empty bounds.

## Inspector controls

`NumberField` and `Slider` bind to `Signal<f64>`. A temporary text field holds the editable string. Enter and focus loss validate the draft before applying bounds and step snapping. Changing the bound signal externally supersedes the draft. Opening and closing a field preserves the full precision of an unchanged value.

`LinkedSliders` mounts an effect with the group. Locking uses the first row as the initial value. Subsequent changes propagate from the first changed row in display order. Removing the group disposes the effect. `RangeBar` binds to a single `Signal<(f64, f64)>` so dragging the whole interval publishes both endpoints together.

`GradientEditor` edits a `Signal<Gradient>`. Pass a shared `Signal<usize>` to its `selection` builder and to `ColorPicker::for_stop` to edit a stop directly. A standalone picker accepts a `Signal<Color>`. The picker preserves the last hue on the grey axis. `ColorPopup` is the chooser for a single colour field: it reports every change, the end of each drag for undo, and the colour it closes with. `Dialog::color` opens it and only reports the last.

Gradient stops and curve points span the unit interval with strictly increasing positions. The endpoint positions are fixed. Adding a gradient stop samples the existing ramp. The GPU interpolates straight sRGB and alpha over the original rectangle before premultiplication and clipping. `Curve::sample` supports linear and cubic Hermite interpolation. The editor uses the same tangents to draw cubic Bézier segments, limiting each slope to the smaller adjacent magnitude and flattening extrema.

`XYPad` binds to `Signal<Point>` and `PointEditor` to `Signal<Vec<Point>>`. Positions span the unit square with positive Y pointing up, as in the curve editor. Points retain insertion order and may share coordinates. `VectorEditor` binds to `Signal<Vec2>` on the unit disk and preserves the direction when limiting length. All three project to screen coordinates only at the control boundary.

`ArrayEditor` binds to a small `Signal<[[f32; COLS]; ROWS]>` mask. Row zero is at the top and column zero is at the left. Values range from zero to one. A stroke samples the brush intensity once and fills the cells between pointer samples in a single signal write per move. `brush_size` makes the brush a disc of several cells, and `square` keeps cells square for masks that stand for an area. Spatial gestures restore the original value on Escape or focus loss unless the application has since replaced the value.

### Property panels and paths

`PropertyPanel::section` groups ordered `Property` descriptors. Each descriptor builds its control once when converted to an element. `Property::new` resolves a `PropertyValue` implementation from the signal type. Numeric, slider, interval and choice descriptors take explicit bounds or options. Custom rows receive the panel's reactive disabled state. An enclosing scroll area determines how much of the generated column is visible.

`FilePathField` uses a `Signal<PathBuf>` for both direct input and browsing. The text editor converts a native path to display text, preserving the original path until the user edits the text or accepts a selection. The picker receives a `FileDialogRequest` with the current path, mode, title and extension filters. `Ui::set_file_picker` supplies the synchronous chooser. The default headless implementation cancels. `run_ui` installs the parent window's native chooser from `astra-platform`. The application decides when to read or write a selected path.

## Canvas and node graph

`astra-canvas` is a generic scene: items in scene coordinates, a view transform with zoom limits, a spatial index for hit-testing and culling, and a level-of-detail value that items read to drop expensive detail such as shadows or labels when zoomed out.

`astra-nodegraph` adds nodes, typed ports, links, groups and comments. It does not own the graph. The application provides a description of its nodes and links; gestures become edit requests (connect, disconnect, delete, move, duplicate, paste) which the application applies or rejects and then reflects back. This is what makes application-level undo, validation and persistence straightforward.

The `Camera` centres a world point on the viewport. Its zoom is limited to 0.15 through 3. A missing camera signal value means automatic fit. A packed bounding volume tree indexes scene rectangles, with a separate tree for link bounds. Queries preserve insertion order for painting and topmost hit tests. During a drag the editor previews displacement, including incident links, until the application accepts a single move request. Window focus loss or Escape cancels the preview.

The editor uses the same line segments for painting and picking curved links. A drop over empty space opens a picker filtered by the opposite port type. The picker keeps the original type index through category navigation and fuzzy search. The application receives a single `Edit::AddConnected` after confirmation.

`Graph::fragment` extracts selected nodes, internal wires, fully selected groups and selected comments. The text clipboard uses an `astra-nodegraph/1` header followed by up to 4 MiB of JSON. The editor validates references, geometry and port compatibility before requesting a paste. Studio checks the node definitions, assigns fresh IDs and moves the fragment as a unit.

Studio validates input types and acyclicity, evaluates the terrain in topological order and stores up to 100 undo states per map. Changing node positions reuses cached contour segments. Comments have independent selectable IDs. A group frame follows the union of its member rectangles.

## Viewport

Enable the `viewport` feature and construct `astra::viewport::Viewport::new(label, snapshot, draw)`. The [showcase terrain](../apps/showcase/src/relief.rs) uses `on_event` for camera controls. A handled press captures the pointer. A view without an input handler stays out of keyboard traversal.

The snapshot callback reads reactive values and theme colours during UI painting. Its result must implement `PartialEq + Send + Sync + 'static`. Include all inputs that affect the image. Equal snapshots keep the same `GpuLayer` handle. For animation, use `PaintCx::animate` and include time in the snapshot, or request an animation event to update the camera.

The draw callback receives the snapshot and a `GpuFrame` with the UI device, queue, encoder and a single-sample target in physical pixels. Clear or fully cover the target with premultiplied sRGB values in `Rgba8Unorm`. Record commands into the supplied encoder. Astra submits the frame and composites the texture without CPU readback. Applications own pipelines, depth buffers and optional multisampling. Recreate device resources on device change and size-dependent attachments on resize.

The renderer keeps one texture per visible layer slot. A change in layer identity or physical size triggers a draw. Fully clipped layers take no slot, so revealing or reordering layers can cause a redraw. `RenderStats::layers_rendered` counts application callbacks. `draw_calls` counts only UI draws, including composites.

## Platform

`astra-platform` is the only crate with per-OS code. Besides windows and input, it owns window chrome.

A window created with `custom_title_bar` is filled by its content, and the application draws the title bar with the `TitleBar` widget:

| | macOS | Windows and Linux |
|---|---|---|
| Frame | A transparent system title bar over the content | None; Windows keeps the system's shadow |
| Window buttons | The system's own | Drawn by `TitleBar` |
| Resizing | The system's | The runner turns presses within 5 px of an edge into a system resize |

Information flows both ways as plain data from `astra-core`, so widgets never see the platform:

- `WindowChrome` says how much room the system's buttons take, how tall the bar should be, whether the interface has to draw the buttons, and whether the window is maximised. The runner reads it from the window after a resize and gives it to the `Ui`, where it is a signal that title bars follow.
- `WindowPlace` says where the window is and whether it has the keyboard (`EventCx::window_place`). With `run_ui_at` another window opens there, also in another process.
- `WindowAction` is what a widget asks for: drag, resize, maximise, minimise, close, window menu. The runner collects the requests after each input event and each frame and passes them to the window. Dragging and resizing are performed by the operating system, so snapping keeps working.

## Threading

- The UI thread owns the widget tree, the reactive runtime and, initially, the renderer.
- The display list is plain data and is designed to be `Send`, so rendering can move to its own thread later without changing the widget API.
- Application work runs wherever the application likes and reports back through the event loop.

## Accessibility and input methods

Each widget describes itself through the `Widget` trait: `role`, `label`, `value` and `access_state` (disabled, busy, on or off, selected, expanded, numeric range). A widget that draws several things itself, such as a menu's rows or a graph's nodes, lists the visible ones in `access_items`. A container that shows a control's name beside it passes the name on with `Element::named_by`, as `Form` does.

```
widgets ──► Ui::access_tree ──► AccessTree ──► Platform::update_access ──► AccessKit ──► the system
Ui::access ◄── AccessRequest ◄── WindowEvent::Access ◄──────────────────────┘
```

`AccessTree` and `AccessRequest` are plain data in `astra-core`; only `astra-platform` knows AccessKit. The runner offers a tree after each frame, and it is built only while something is listening. Widgets without area, such as the pages behind the open tab, are left out.

Requests become the events a user would cause: a press is a click at the widget's `press_point`, a step an arrow key. They cannot reach below an open dialog or menu. A new value arrives as `Event::SetValue`, written as the user would type it. A masked field never reveals its text.

A test in the showcase walks every page of every view and fails if a control has no name.

The text field composes through input methods; testing them on each platform is still to do.

## Errors and unsafe

Library crates return typed errors for conditions an application can meet in normal operation: no suitable GPU adapter, a lost device, a missing font. Panics are for broken invariants only.

`unsafe_code` is denied for the workspace. `astra-render` and `astra-platform` may allow it on individual modules where the GPU or the OS requires it, with a `// SAFETY:` comment on every block. No other crate uses `unsafe`.

## Testing

| Kind | Where | From |
|---|---|---|
| Layering | `crates/astra/tests/layering.rs` | M0 |
| Unit tests | each crate | M0 |
| Renderer snapshots: headless render checked at chosen pixels, and written as PNG for review. Comparison with stored reference images comes once the look stabilises | `astra-render` | M1 |
| Benchmarks against the budgets below | `astra-render`, later `astra-ui`, `astra-canvas` | M1 |
| Layout golden tests | `astra-layout` | M3 |
| Interaction tests with synthetic events, asserting on state and display list | `astra-ui`, `astra-widgets` | M3 |

## Performance budgets

These are targets. Each is checked by a benchmark or a counter as soon as the code it describes exists, and revised with evidence.

| Budget | Target | Measured |
|---|---|---|
| Idle | No frames and no periodic wake-ups while nothing changes | 2 frames in 10 s, both at window creation; none afterwards (`showcase --idle 10`, M1). With the widget tree: 2 frames in 4 s (`tiles --exit-after 4`, M3), and an idle `Ui::frame` visits nothing |
| Interactive frame, showcase shell | UI-thread work under 4 ms, half of a 120 Hz frame | The slowest p95 in the gallery benchmark was 0.276 ms for opening Settings. See the shell benchmark below. |
| Steady-state frame | No heap allocation when painting an unchanged tree | An unchanged tree allocates nothing. One changed widget costs the same small number of allocations (25) among 10 rows and among 400, and drawing a list again costs the same (15, wgpu's own) for both. `crates/astra/tests/allocations.rs` keeps it so |
| Draw calls | Proportional to layers × primitive kinds, independent of widget count | 1 draw call for any number of shapes (M1) |
| Node graph | 5,000 nodes and 10,000 links pan and zoom at 60 fps on an integrated GPU | Run `cargo bench -p astra-nodegraph --bench navigation` for the offscreen benchmark. It includes GPU completion and excludes window presentation and application previews. |
| Cold start | First frame under 200 ms in a release build | `RunReport::startup` lists the steps. In the runs so far, most of the time passes before the operating system hands over the event loop and the window; GPU, renderer, fonts, layout and the first drawing are the smaller part. To be measured on a quiet machine. Earlier, two gallery runs took 296 and 595 ms to first presentation from runner startup. These samples include window and GPU setup, exclude process launch and do not control for system caches. |

### Viewport benchmark

Run `cargo bench -p showcase --bench viewport`. The benchmark renders the gallery's 3D View and property panel into a 1440 × 860 offscreen texture at 1× scale. It discards 10 warm-up frames and measures 100 frames per mode. Total time includes UI work, command recording, submission and waiting for GPU completion. It excludes window presentation and initial mesh construction.

Apple M1 Pro, Metal, release profile, 2026-12-21.

| Mode | UI p95 | Total median | Total p95 |
|---|---:|---:|---:|
| Composite a cached texture | 0.29 µs | 0.67 ms | 1.00 ms |
| Orbit by dragging | 10.79 µs | 1.35 ms | 1.49 ms |

The first mode forces the compositor to run for measurement. An idle window does not request these frames. The benchmark checks that each measured orbit frame runs the terrain callback once and each cached frame skips it.

### Application shell benchmark

Run `cargo bench -p showcase --bench shell`. The benchmark builds the gallery with system fonts and a 1440 × 860 logical window. Each sample measures input dispatch, reactive updates, layout, paint recording and display list assembly. GPU work, presentation and the time to reach the final animation frame are outside the measurement.

Apple M1 Pro, release profile, 100 samples per operation, 2026-12-21.

| Operation | Median | p95 |
|---|---:|---:|
| Idle | < 0.001 ms | < 0.001 ms |
| Switch tab | 0.066 ms | 0.107 ms |
| Drag splitter | 0.094 ms | 0.136 ms |
| Open menu | 0.032 ms | 0.034 ms |
| Open settings | 0.181 ms | 0.276 ms |
| Resize window | 0.031 ms | 0.082 ms |

The benchmark also slides the studio's drawer, which changes the width of the contour map with every frame. The map keeps its lines in units of its width and samples the terrain only when the size passes a stage. Old and new versions ran in turn, four times each, on a busy machine: the medians were 8.8 to 14.1 ms before and 0.58 to 0.74 ms after. The ratio holds; the absolute values are to be measured again on a quiet machine.

The benchmark checks that a settled shell requests no frame and has no pending timer. For a windowed check, `cargo run -p showcase --release -- --gallery --idle 5` prints the frame count and first and last presentation times. Pointer motion and window events can request more frames.

### Renderer benchmarks

Release builds on an Apple M1 Pro (Metal, integrated GPU), offscreen target 2560 × 1600 at scale 2, 2026-12-21.

Shapes (M1), `cargo bench -p astra-render --bench shapes`, median of 40 runs:

| Scene | Instances | Record | Prepare, upload, encode (CPU) | GPU |
|---|---|---|---|---|
| 1,000 cards, 1 shadow layer | 2,000 | 0.004 ms | 0.105 ms | 0.67 ms |
| 10,000 cards, 1 shadow layer | 20,000 | 0.043 ms | 0.65 ms | 2.9 ms |
| 10,000 cards, 4 shadow layers | 50,000 | 0.11 ms | 1.65 ms | 20.3 ms |

The last row is a known hotspot. Each shadow quad extends three standard deviations beyond its card, so a dense grid of cards with four layered shadows overdraws every pixel many times, and each shadow fragment evaluates an exponential. Real scenes are far less dense, and the canvas's level of detail drops shadows when zoomed out. Still, shadow fill cost is the first thing to optimise when a real scene needs it: skip the interior covered by an opaque card, merge layers into one evaluation, or cache static shadows.

Text (M2), `cargo bench -p astra-render --bench text`, median of 30 runs:

| Stage | Result |
|---|---|
| Font system with installed fonts scanned | 201 ms |
| Font system with two bundled fonts | 0.9 ms |
| Shape and lay out 1,000 interface labels (21,390 glyphs) | 4.3 ms |
| Draw 19,140 glyphs, first frame (104 glyph images rasterised and uploaded) | 2.0 ms CPU, 4.8 ms total |
| Draw 19,140 glyphs, warm frame | 1.0 ms CPU, 2.3 ms total, 1 draw call |

### UI core benchmark

`cargo bench -p astra-ui --bench frame`, release build, Apple M1 Pro, 2026-12-21, median of 40 runs. UI-thread work only (event routing, layout, paint recording, assembly); drawing is covered above. The tree is 100 columns of 100 rows, 10,101 widgets, each row reading a height signal while measuring and a colour signal while painting.

| Frame | Time | Measured | Arranged | Painted |
|---|---|---|---|---|
| Build the tree | 2.3 ms | | | |
| First frame | 2.7 ms | 10,101 | 10,101 | 10,101 |
| Nothing changed | under 1 µs | 0 | 0 | 0 |
| One colour signal changes | 0.11 ms | 0 | 0 | 1 |
| 100 colour signals change | 0.15 ms | 0 | 0 | 100 |
| One height signal changes | 0.11 ms | 3 | 52 | 51 |
| Pointer moves to another row | 0.10 ms | 0 | 0 | 2 |
| Window resized | 1.2 ms | 1 | 10,101 | 10,101 |

Almost all of the 0.1 ms in the middle rows is assembling the frame list from 10,000 fragments.

## Candidate dependencies

Each is evaluated and pinned, with `cargo add`, in the milestone that first needs it. In use so far: `winit`, `wgpu`, `bytemuck`, `pollster`, `parley` and `swash` in the library crates, and `png` in tests, the showcase and `tools/parity`.

| Need | Candidates | Milestone |
|---|---|---|
| Windowing and input | `winit` 0.30 (in use) | M1 |
| GPU | `wgpu` 31 (in use) | M1 |
| Text shaping and layout | `parley` 0.14 and `swash` 0.2 (in use; chosen over `cosmic-text` by the M2 spike) | M2 |
| Path tessellation | `lyon` | M1 or M4 |
| Clipboard | `arboard` | M4 |
| Graph clipboard fragments | `serde` and `serde_json` | M6 |
| Password grapheme boundaries | `unicode-segmentation` | M4 |
| Native file dialogs | `rfd` | M7 |
| Accessibility bridge | `accesskit` 0.25 with `accesskit_winit` 0.34 (in use) | M8 |
| Theme serialization | `serde`, optional | M4 |
