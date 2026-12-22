# Astra

Astra is an application GUI framework for Rust, in the class of Qt: windows, widgets, layout, text, theming, application chrome, a node editor and embedded GPU views, in one coherent toolkit. It is performance-first, customizable down to every visual value, and native on Windows, macOS and Linux. Applications describe their interface and its styling in ordinary typed Rust. There is no CSS, no markup language and no embedded browser.

Astra covers the GUI side of Qt (Qt Widgets and Qt GUI). It does not duplicate what the Rust standard library and ecosystem already provide well, such as networking, file I/O, serialization and threading.

**Status** — M4 is implemented and tested on macOS. M5 shell controls are in the gallery with native window checks outstanding. M6 and M7 are in the studio and the gallery, and M8 has begun with accessibility. The reactive widget tree supports typed themes, standard controls, multiline editing, rich documents and application chrome. The default showcase opens a terrain studio with the M6 graph editor. Use `--chat` for the offline chat demo, `--gallery` for the controls, shell and layout examples, and `--terrain` for Astra Terrain, the node editor modelled on Hesiod. Windows and Linux windowed behaviour still needs verification.

## What Astra has to be able to build, and how that is proven

The yardstick is the interface of [Hesiod](https://github.com/ottolink-dev/Hesiod), a C++/Qt6 application for node-based procedural terrain generation. It is a demanding, modern desktop UI: a custom title bar, docked panel cards, a searchable node palette, a pan/zoom node graph with animated links and soft shadows, dense inspector panels with sliders, curves and gradients, and an embedded 3D viewport, all themeable from seven colours.

The claim to prove is twofold:

1. **Next-generation interfaces are easy to build with Astra.** Astra Terrain in `apps/showcase`, which does what Hesiod does, is written only against Astra's public API, the way any application would be. It may not reach into internals or special-case the renderer. If something is hard to express, that is a defect in Astra, fixed in Astra.
2. **The result looks exactly as designed.** Astra Terrain is compared with its specification in `docs/astra-terrain/`, pixel by pixel, with `tools/parity`. Until December 2026 the same was done against captures of Hesiod itself, whose look remains available as `Theme::reference_dark`; see [Visual parity](docs/hesiod-gui-reference.md#visual-parity).

Astra is done with its first major version when Astra Terrain matches its design and runs faster than the original. The full inventory and the parity checklist are in [docs/hesiod-gui-reference.md](docs/hesiod-gui-reference.md).

Astra is a general-purpose framework. Hesiod sets the bar for capability; it does not limit what Astra is for.

## Non-goals

- CSS, selectors, stylesheets or any string-based styling language.
- A markup or templating language for views.
- Web views. Rich content is drawn natively or opened in the system browser.
- Bindings to Qt, GTK or another toolkit. Astra draws every pixel itself.
- Mobile and web targets, for now. Nothing in the design should rule them out later.
- A terrain engine, 3D engine or graph evaluation engine. Astra hosts those; it does not provide them.

## Principles

1. **Idle means idle.** The event loop sleeps until input, a signal change or an animation needs a frame. A window that nobody touches draws nothing.
2. **Pay only for what changed.** Signals mark exactly the widgets that depend on them. Layout and paint run on dirty subtrees; everything else reuses its recorded display list.
3. **The GPU draws in batches.** Rounded rectangles, borders, shadows and glyphs are instanced primitives. Draw calls scale with layers and primitive kinds, not with widget count.
4. **Styling is data, in Rust.** A theme is a small set of anchor colours. Tones, metrics and per-widget styles are derived from it by plain functions, and any of them can be overridden. Widgets never hard-code a colour or a size.
5. **Logical units everywhere.** Code works in logical pixels. One effective scale, monitor scale multiplied by the user's interface scale, is applied at the renderer. Widget metrics are never mutated to scale the UI.
6. **Motion is part of the model.** Hover, press, open, close and selection changes animate by default, driven by one animation clock that stops when nothing moves.
7. **The application owns its data.** Complex widgets such as the node graph emit edit requests instead of mutating application state, so undo, validation and persistence stay in the application.
8. **Accessible and international by construction.** Every widget carries a semantic role from the first version of the tree, and text input is designed around IME composition, even where the platform bridges land later.
9. **Layers stay honest.** Each crate has one job and may depend only on the layers below it. A test enforces this.

## Architecture in brief

Thirteen crates in a strict dependency order. Details, the frame pipeline and the performance budgets are in [docs/architecture.md](docs/architecture.md).

| Crate | Job |
|---|---|
| `astra-core` | Geometry, colour and mixing, ids, logical units, easing. No dependencies. |
| `astra-reactive` | Signals, memos, effects, scopes. |
| `astra-style` | Theme anchors, derived palette, metrics, typography, per-widget style structs, interface scale. |
| `astra-layout` | Flex, grid, stack and split layout solver. |
| `astra-text` | Shaping, paragraph layout, glyph cache, editing model. |
| `astra-render` | Display list and the batched GPU backend. |
| `astra-platform` | Windows, event loop, input, DPI, clipboard, window chrome. |
| `astra-ui` | Widget tree, frame pipeline, event routing, focus, layers, animation, damage tracking. |
| `astra-widgets` | Controls, containers, application chrome, inspector editors. |
| `astra-canvas` | Infinite pan/zoom scene with culling and level of detail. |
| `astra-nodegraph` | Node graph editor on top of the canvas. |
| `astra-viewport` | Application-driven GPU rendering embedded in the UI. |
| `astra` | Facade: re-exports behind features, application runner. |

Outside the crate layers: `apps/showcase` (the studio, Astra Terrain and the widget gallery) and `tools/parity` (the visual comparison tool).

```
core ◄─ reactive, style, layout, text, platform
core, text ◄─ render
core, reactive, style, layout, text, render ◄─ ui ◄─ widgets ◄─ canvas ◄─ nodegraph
                                               ui ◄─ viewport
everything ◄─ astra ◄─ apps/showcase
```

`astra-ui` does not depend on `astra-platform`. The UI can therefore be driven by synthetic events in tests, with no window and no GPU.

## Clean-room policy

Astra is licensed `MIT OR Apache-2.0`. Hesiod and QTerrainRenderer are GPL-3.0; GNodeGUI, Meta and HighMap are LGPL-2.1; GNode is LGPL-3.0. Astra therefore treats them as a reference for behaviour and appearance only.

- No source code, stylesheet text, shader, or asset from those projects is copied or translated into this repository.
- Reference notes describe what the interface does, in our own words. Colour values and measurements are recorded as data.
- Icons are taken from an upstream set under a permissive licence, never from Hesiod's tree.

The working rules are in the `astra-clean-room` skill. This policy is an engineering practice, not legal advice; get a licence review before the first public release.

## Roadmap

| Milestone | Outcome |
|---|---|
| **M0 Scaffold** | Workspace, layering test, docs, skills, CI definition. *Done.* |
| **M1 Window and renderer core** | A window on all three platforms. Display list, instanced rounded rectangles, borders, layered soft shadows, clipping. Per-monitor DPI and interface scale. Headless snapshot tests and the first benchmarks. *Done on macOS; the windowed path on Windows and Linux is still to be run.* |
| **M2 Text** | Text stack chosen by a spike. Shaping, paragraph layout, glyph atlas, crisp text at fractional scales. *Done on macOS.* |
| **M3 UI core** | Signals, widget tree, layout, damage tracking, event routing, focus, layers, animation driver, semantic roles. Tests driven by synthetic events. *Done on macOS.* |
| **M4 Base widgets and theme** | Theme anchors and derivation, dark and light presets, user themes. Label, button, toggle, checkbox, slider, text field, combo, scroll area, tooltip. Widget gallery in the showcase. *Implemented on macOS. The gallery includes Grid and Form, masked input, horizontal and vertical scroll areas, long lists, multiline tooltips and colour emoji.* |
| **M5 Application shell** | Custom title bar with native drag and snap, menu bar and menus, splitters, panel cards, tabs, tool rail, status bar, toasts, dialogs. *The gallery exercises all shell widgets, including searchable settings, the command palette, splash screen and progress bar. The release UI benchmark is below the 4 ms budget. Native checks on Windows and Linux and final macOS title bar verification remain.* |
| **M6 Canvas and node graph** | Pan/zoom scene, spatial index, culling, level of detail. Nodes, ports, links, groups, comments, node picker, edit requests. *Interactive in Studio. The editor supports typed connections, nested picker categories, group frames, comments, clipboard transfer, a floating toolbar and per-map undo. See remaining checks below.* |
| **M7 Inspector and viewport** | Number fields including direct slider entry, linked sliders, sections, curve, gradient, point and colour editors. Embedded GPU viewport on the shared device. *The Inspector gallery includes NumberField, direct entry in Slider, LinkedSliders, RangeBar, ColorPicker, GradientEditor with six presets, CurveEditor, PointEditor, XYPad, VectorEditor, ArrayEditor, FilePathField and PropertyPanel. The shared-device Viewport shows a live terrain mesh in Studio and the gallery. The renderer and gesture tests run offscreen on macOS with Metal.* |
| **M8 Parity and release** | Astra Terrain matches its design. Accessibility bridge, IME, benchmarks against budgets, API docs, first published release. *In progress: the accessibility bridge is in and has been read back through macOS. Astra Terrain is a working application, measured against its design; see [its status](docs/hesiod-gui-reference.md#astra-terrain).* |

Each milestone ends with the showcase demonstrating what it added and with its budgets measured.

## Decision log

| Date | Decision | Reason |
|---|---|---|
| 2026-12-20 | Licence is `MIT OR Apache-2.0`; clean-room with respect to Hesiod. | Usable in any application; the Rust ecosystem default. |
| 2026-12-20 | `winit` for windowing, `wgpu` for GPU, and an Astra-owned 2D renderer. | Full control of performance and appearance; the 3D viewport shares the device. |
| 2026-12-20 | Retained widget tree with fine-grained reactive signals. | Redraws only what changed; suits animation, docking and undo; styling stays typed. |
| 2026-12-20 | M0 has no external dependencies. | Versions are pinned in the milestone that first uses them, so none is stale on arrival. |
| 2026-12-20 | Layering is enforced by a test, not by pre-declared dependencies. | Cargo warns on unused dependencies, so stub crates declare nothing until they use it. |
| 2026-12-21 | Astra is positioned as a Qt-class GUI framework; the Hesiod replica must match the original visually, measured by `tools/parity`. | The user's goal: prove that Hesiod-like interfaces are easy to build and look identical. |
| 2026-12-21 | `wgpu` 31.0.1 and `winit` 0.30.13. | Latest stable releases. `winit` 0.31 is still in beta; move when it is stable. |
| 2026-12-21 | MSRV is the highest `rust-version` among direct dependencies, currently 1.96 (from `parley`; it was 1.87 from `wgpu` in M1). Raised only when a dependency upgrade requires it. | Resolver 3 picks dependency versions that fit the MSRV, so a stale MSRV silently holds dependencies back. |
| 2026-12-21 | Colours are blended in sRGB-encoded space into a non-sRGB target. | Matches Qt, browsers and design tools, so translucency and shadows look like the reference. |
| 2026-12-21 | All M1 shapes go through one instanced pipeline with a per-instance rounded clip. | One draw call per frame and paint order for free; clips need no stencil or extra pass. |
| 2026-12-21 | Shapes and clips are snapped to the physical pixel grid; borders are at least one physical pixel. | Crisp edges at every scale, matching how the reference renders. |
| 2026-12-21 | Reference captures of Hesiod are kept outside the repository. | They show GPL-licensed software; `tools/parity` takes their paths instead. |
| 2026-12-21 | Text: `parley` 0.14 for shaping and layout, `swash` 0.2 for rasterising, neither in the public API. | Spike, same 2,000 labels on this Mac: parley 4.4 µs per label against 27 µs for `cosmic-text` 0.19, with rich-text spans and inline boxes the widgets will need. Its system font scan is slower (0.2 s against 0.03 s); applications can register fonts instead, or scan off the critical path. |
| 2026-12-21 | Glyphs are a third instance kind in the same pipeline, reading an 8-bit coverage atlas with `textureLoad`. | Text keeps the single draw call and paint order needs no batching rules. Glyph quads sit on whole pixels, so no sampler or filtering is needed. |
| 2026-12-21 | Glyph x positions use 4 subpixel steps; baselines snap to whole physical pixels. Line metrics are rounded to whole logical pixels. | Designed spacing without a cache entry per position; crisp baselines at fractional scales; integer line metrics as in Qt. |
| 2026-12-21 | Hinting is off by default and an option (`Renderer::set_text_hinting`, `AppOptions::text_hinting`). The Hesiod replica turns it on. | Unhinted keeps designed shapes, as macOS renders. The reference was rendered hinted on Linux; with hinting, cap heights and stems match it exactly. |
| 2026-12-21 | Noto Sans 2.015 (hinted, Regular and Bold, OFL) is bundled in `assets/fonts` and used by tests, benchmarks and the showcase. | It is Hesiod's interface font in the reference captures, and renders must not depend on installed fonts. Provenance in `assets/README.md`. |
| 2026-12-21 | Astra has its own reactive runtime, with no dependency. Push-pull invalidation, a thread-local arena with generation-checked handles, scopes that own nodes. | It is small (about 600 lines) and the UI needs two things general-purpose crates do not give: trackers that report once and then unsubscribe, which is how widgets get marked dirty, and disposal tied to the widget tree. |
| 2026-12-21 | Widgets declare no dependencies. What a widget reads while measuring or arranging relayouts it; what it reads while painting repaints it. | No subscription code in widgets, and nothing to forget. Measured: one changed signal among 10,101 widgets repaints one widget (`astra-ui` bench `frame`). |
| 2026-12-21 | A signal belongs to the scope that created it. Signals created in `Widget::mounted` die with the widget; signals created outside, for example in a model, outlive the widgets that read them. | Shared state must not disappear when one of its views is removed; per-widget state must not leak. |
| 2026-12-21 | Own layout solver in `astra-layout`, on Qt's model (minimum, preferred, maximum and stretch per axis), not `taffy`. | The parity target is a Qt application, and Qt's distribution rules (stretch only takes spare room; shortfalls shrink toward minimums; whole-pixel results) differ from flexbox in ways that would show in a pixel comparison. Box and stack layouts are about 300 lines. |
| 2026-12-21 | Each widget keeps its own display-list fragment; the frame list is assembled from them. | Repainting one widget re-records only its commands. Assembly is linear in widget count (about 0.1 ms for 10,101 widgets) and is the next thing to optimise if it shows. |
| 2026-12-21 | `astra::run_ui` loads fonts on a worker thread while the window and GPU start. | Scanning installed fonts takes about 0.2 s; it no longer has to come before the first frame's other work. |
| 2026-12-21 | The theme lives in a signal on the `Ui`; widgets read it through their context. | Changing the theme then relayouts or repaints exactly the widgets that used it, with no theme-specific invalidation code. |
| 2026-12-21 | Tones the reference does not document are mixes of anchors with fractions fitted to measurements (for example the slider row interior, `surface` 15.1% toward white, measures `#4B4B4B` exactly). | They follow any user theme, instead of being dark-preset constants. |
| 2026-12-21 | The reference's dark hover tone is kept although body text on it is 4.19:1, below WCAG's 4.5. | Parity; hover is transient. A test stops it from getting worse. |
| 2026-12-21 | A widget property is either fixed or a signal (`Prop<T>`); values the application owns, such as a slider's value, are always signals it passes in. | One widget type serves static and live content, and the widget never holds a copy that could disagree with the application. |
| 2026-12-21 | Buttons may grow across a layout's axis but take no spare room along it, as Qt push buttons do. | Found by parity: the reference's full-width "Invert Output" row. |
| 2026-12-21 | Transitions are `Tween` values a widget keeps and samples while painting; `PaintCx::animate` asks for the next frame only while one is running. | No animation objects in the tree and no timer: a settled widget costs nothing, and measured hover eases settle in 6 to 9 frames and then stop. |
| 2026-12-21 | Popups are layers that widgets open and close from an event (`EventCx::open_layer`, `close_own_layer`); closing waits until the event is handled. | A popup list can close itself while handling its own click, focus returns to its owner in the same step, and the widget tree is never changed in the middle of routing. |
| 2026-12-21 | Small glyphs the reference antialiases, such as the combo box arrow, are drawn as exact per-pixel coverage until the renderer draws paths. | Parity now (within ±4 per channel of the reference arrow), and the code goes away with paths. |
| 2026-12-21 | The `Ui` keeps a clock the runner sets before each input, and widgets start timers on it; the runner sleeps until the next timer instead of drawing frames while waiting. | A tooltip's 700 ms wait must cost nothing (the idle showcase and gallery still draw 2 frames in 3 s), and transitions started by input must start at the input's time, not the last frame's, or they jump after an idle spell. Found by the scroll area's wheel test. |
| 2026-12-21 | Widgets outside the visible region (the window narrowed by clipping ancestors) are neither painted nor assembled, and stay dirty until they come into view. | A scroll area over 1,000 rows paints and draws 6. The UI frame benchmark is unchanged (first frame 2.5 ms, resize 1.2 ms for 10,101 widgets). |
| 2026-12-21 | Transient layers (tooltips) close on any press, key or scroll before the input is routed, and take no pointer or focus. | A press on a widget with a tooltip stops at the widget, so the tooltip could not see it; and a tooltip must never steal hover or Tab order. |
| 2026-12-21 | Slider text keeps its colour over the value fill where it reaches 3:1, and otherwise takes the on-accent colour over the fill, each part drawn once, clipped at the fill's edge. | The dark preset keeps the reference's look (3.75:1); the light preset's dark text on the accent was 2.9:1 and is now 5.8:1 there. |
| 2026-12-21 | The text editing model (`TextEditor` in `astra-text`) is Astra's own, on Parley's cursor and selection, not Parley's editor. | Parley's editor owns the layout and has no undo; Astra's widgets lay text out themselves and need undo, one-line rules and composition kept apart from the value. |
| 2026-12-21 | `arboard` for the clipboard, in `astra-platform`, text only, with native Wayland support. Widgets reach it through a `Clipboard` trait in `astra-ui`; a `Ui` on its own keeps copies in memory. | winit has no clipboard. `arboard` covers all three platforms and is MIT or Apache-2.0. The trait keeps widgets off the platform layer and keeps tests away from the user's clipboard. |
| 2026-12-21 | A caret blinks on a timer and stays shown after 10 s without input. | An idle window draws nothing, even with a text field focused. |
| 2026-12-21 | The UI core counts clicks and reports the count with each press. | Double and triple clicks need one definition of time and distance for every widget. |
| 2026-12-21 | Astra has its own look and it is the default: near-black surfaces in the dark theme and pale slate in the light one, an amber accent, filled cards, raised buttons, recessed fields, and sliders whose value is a quiet fill ending in a bright line; 13 px text in the system's interface font. The look measured from Hesiod is a second one, `Theme::reference_dark` and `reference_light`. | The owner judged the measured look, as a default, closer to a Python GUI kit than to a next-generation framework. `Look` in the theme switches the few parts that are not a colour or a size; resolvers branch on it and widgets do not. The replica still renders exactly as before (`tools/parity`: maximum difference 0). |
| 2026-12-21 | The renderer draws lines with round ends in the same pipeline, and curves as short lines. | Check marks, chevrons, node links and contour lines need strokes; a line is one more shape kind, so a frame stays one draw call. Filled paths are still to come. |
| 2026-12-21 | Custom title bars: on macOS the content runs under a transparent system title bar and the system keeps its own buttons; on Windows and Linux the window has no frame and Astra draws the buttons. Dragging, maximising and resizing are always handed to the operating system. The native title bar stays the default. | Each platform keeps the behaviour its users expect, snapping included, and the application writes one title bar. |
| 2026-12-21 | `objc2` and `objc2-app-kit` in `astra-platform`, on macOS only. | winit cannot make the title bar tall enough for controls or say where the window buttons are. An empty toolbar does the first and AppKit answers the second. Both crates were already in the tree through `arboard`. |
| 2026-12-21 | Icons are strokes on a 16 px grid, defined in Rust and drawn by the renderer's lines. | Sharp at every scale, any colour, no asset files or parser, and no licence to track: the set is drawn for Astra. |
| 2026-12-21 | Focus outlines show only after a key press, except on text fields. | A ring around everything clicked with the mouse is noise; browsers and current desktop toolkits do the same. |
| 2026-12-21 | `pulldown-cmark` 0.13 (MIT) without default features in `astra-widgets`. | CommonMark parsing produces events. Astra shapes the supported blocks and inline runs directly. HTML stays literal and applications own link handling. |
| 2026-12-21 | Chat messages are application-owned. The list keeps a visible row index and pixel offset, or follows the end. | New tokens can extend the last message without measuring earlier history or moving a reader who scrolled up. |
| 2026-12-21 | Use `unicode-segmentation` 1.14 in `astra-widgets` to mask one extended grapheme per bullet. | Password caret movement, deletion, pointer selection and IME ranges need Unicode boundaries without sending the value to shaping or painting. |
| 2026-12-21 | Keep masks in R8 and allocate a separate RGBA atlas for colour glyphs, starting with a single row. | Ordinary glyphs retain their small footprint. Both formats share the text pipeline and draw order. |
| 2026-12-21 | Canvas queries immutable spatial indices in scene coordinates. GraphEditor sends one edit per completed drop. | Navigation reuses the index. Applications can reject an invalid connection before replacing the existing wire or recording history. |
| 2026-12-21 | Studio owns terrain evaluation, graph history and contour previews. | GraphEditor has no terrain dependency. Cached preview segments can be projected again during panning and zooming. |
| 2026-12-21 | Use `serde` with derive and `serde_json` (MIT or Apache-2.0) in `astra-nodegraph`. | A versioned JSON fragment carries nodes, internal links, groups and notes through the existing text clipboard. The editor validates topology and the application checks its own node schemas before accepting a paste. |
| 2026-12-21 | Numeric controls share range, snapping and keyboard rules. NumberField and Slider create a scoped TextField while editing. | The app keeps a numeric signal throughout partial input. Clipboard, selection, IME and text undo use the existing editor. |
| 2026-12-21 | Draw horizontal and vertical colour gradients in the shape shader. The gradient model samples straight sRGB and alpha. | The renderer interpolates before premultiplication, so an inserted stop can preserve the original ramp even with translucent colours. |
| 2026-12-21 | Use the same limited tangents for cubic curve evaluation and the editor’s Bézier segments. | The displayed curve matches the sampled function and stays within each pair of adjacent values. |
| 2026-12-21 | Bind spatial controls to Point, Vec2, a list of independent points or a fixed rectangular mask. | A drag publishes a complete value. Escape can restore the original value and a newer application edit supersedes the drag. |
| 2026-12-21 | Add `rfd` 0.18 (MIT) to `astra-platform` for native open, save and folder pickers. | The application attaches the chooser to its parent window. Headless tests supply a chooser through `Ui` without a platform dependency. |
| 2026-12-21 | Build grouped property panels from typed signal bindings and explicit numeric domains. | The same editors handle standalone and generated controls. Application types can supply their own editor through `PropertyValue`. |
| 2026-12-21 | Composite application GPU layers in display list order and cache their textures by visible slot, layer identity and physical size. | The UI and application share a device and command encoder. An unchanged scene can reuse its pixels when the UI repaints. |
| 2026-12-21 | Separate the reactive Viewport snapshot from the application GPU callback. | UI state stays on the UI thread. The showcase owns its terrain mesh, camera, depth buffer and shader. |
| 2026-12-21 | Use `bytemuck` 1.25.2 (MIT option) directly in the showcase. | Its safe slice casts upload the application's numeric vertex, index and uniform arrays. |
| 2026-12-21 | `accesskit` 0.25 (MIT or Apache-2.0) and `accesskit_winit` 0.34 (Apache-2.0) in `astra-platform`. The tree crosses the layers as plain data from `astra-core`; no other crate knows AccessKit. | It covers VoiceOver, Narrator and Orca behind one interface, and its winit adapter matches the winit in use. On Linux it adds a D-Bus client. |
| 2026-12-21 | Assistive technology acts through the events a user causes: a press is a click on the widget, a step is an arrow key. Only setting a value has an event of its own. | A widget that works with the mouse and the keyboard works here without more code, and a disabled one stays disabled. |
| 2026-12-21 | The replica targets the June 2026 documentation captures and is a working application instead of a painted mock-up. The reference look's metrics follow those captures. | A picture proves the renderer; an editor that opens, computes, undoes and saves proves the framework. |
| 2026-12-21 | The replica's terrain algorithms, viewer and shaders are its own and live in the showcase. | Clean room, and terrain is an application's job. |
| 2026-12-21 | `stats_alloc` 0.1 (MIT) as a development dependency of `astra`. | Counting allocations needs an allocator, which needs `unsafe`; the count guards a budget and does not depend on how busy the machine is. |
| 2026-12-21 | In Astra's own look, strips such as tool rails and status bars are rounded cards, tabs stand apart from their page, splitters show a short handle, and trees mark a colour with a dot. The reference look keeps its coloured rows and lines. | One visual language: everything between two gaps is a card. Seen in both presets, page by page. |
| 2026-12-21 | Every node kind of the replica computes, with every setting it shows, and a test keeps it so. Where Hesiod's formula is not visible from outside, Astra chooses its own. | A setting that does nothing makes the replica a picture again. |
| 2026-12-21 | Ports have a kind and a label. Only the kind decides what connects. | Cards that list their ports need a name for each of several inputs of one kind. |
| 2026-12-21 | `Dynamic` rebuilds its content when a key changes. | A property panel shows other widgets for each selected node; everything else in the tree stays static. |
| 2026-12-21 | The replica of Hesiod becomes Astra Terrain: the same functions in a design of its own, specified in `docs/astra-terrain/`. Its panels and node cards follow the conventions of game engine editors; names, icons, logo and pictures are its own. | The owner's direction. Hesiod's look proved the renderer; a professional editor of our own design proves the framework. |
| 2026-12-21 | The editor look (`Look::Editor`, `Theme::editor_dark` and `editor_light`) is a third look in `astra-style`, with its tones public as `EditorTones`. | Applications draw some parts themselves and need the tones that the widgets have. |
| 2026-12-21 | Bundle Inter 4.001 (OFL) for Astra Terrain. | The design is set in it, and an interface measured by pixels cannot depend on installed fonts. |
| 2026-12-21 | Links can be led through points, kept in the graph as `Route`s beside the links and not as nodes. | A point only changes how a link looks. As a node it would reach the application's evaluation and its counts. |
| 2026-12-21 | A card's folding is a field of `Node`, and the application sets the size. | Sizes are part of the graph, so that links and hit tests need no theme. |
| 2026-12-22 | The node library shows tiles with a picture of what each node does, and a card with its description and ports. The nodes compute the pictures themselves, on a thread, when they are first shown; what a picture shows (a cut, a block of land, a mask, points) depends on the kind of node. | 246 names in a list say little. Plain output pictures do not help either: half of the nodes would show the same grey cloud. |
| 2026-12-22 | A project has a world size and a height in metres, saved with it. Nodes still count in shares of the map; the toolbar, the settings, the viewport's proportions, `ExportAsset` and the notes about written heightmaps turn them into metres. | A graph keeps working when the world grows, and results stay cached because heights do not depend on the size. Projects without a size open as 4 km and 900 m. |
| 2026-12-22 | A "World" category of Astra's own: `WorldSketch`, `RegionMap`, `RegionBlend`, `RegionMask`. A map of regions is a heightmap that holds region numbers in sixths. | Large game maps start from a layout and need a different terrain per region. An existing port type lets every other node read the map. |
| 2026-12-22 | `RiverNetwork`, `PlaceSites` and `RoadNetwork` find their layout on a fixed grid of 256 cells, and cut beds at full size. A network is a mask, a texture and a carved ground; the path output has its longest line only. | Drafts and all resolutions have the same rivers and roads, and the search takes the same time at each. A path is one line, and a port type for many lines would need support in every path node. |
| 2026-12-22 | `BiomeMap` tells nine biomes apart by temperature and moisture. `LayerWeights` gives four materials that add up to one, also as the channels of one texture. `ExportInstances` writes scattered objects in the axes and units of Unity, Unreal, Godot or Blender, as two engines with the same axis up still count the other two differently. | Engines take ground materials as weights in RGBA and objects as places with a turn and a size, so the results need no conversion. Roads keep a mask of their own, as four channels are full. |
| 2026-12-22 | `ExportWorld` writes worlds of up to 16 × 16 tiles by enlarging the computed map and adding detail, not by computing the graph for each tile. | Rivers, erosion and roads need the whole map, so tiles computed alone would not meet. A sample depends only on its place in the world, so edges are equal to the last bit and only the tiles being written are in memory. The cost: erosion is as fine as the map, and what lies between its samples is noise. |
| 2026-12-22 | The viewport draws the points of `ScatterObjects` as simple trees, bushes or rocks of six sides. `ExportWorld` stands its objects on the detailed ground. | A forest shows whether its density and place are right, which dots do not. Heights from the map would leave objects above or below the ground of the tiles. |
| 2026-12-22 | Undo covers settings. The history keeps every node's settings as text and compares them when something changed; changes of one setting within 0.7 s of each other are one step. | Every control is undoable without code of its own, and a stroke or a drag is one step. |
| 2026-12-22 | A wheel notch zooms by at least one step (`ScrollDelta::zoom_steps`), and the 3D view zooms to the ground under the pointer. | macOS reports a slowly turned wheel as a tenth of a line, so zooming by lines looked broken. |
| 2026-12-22 | `RiverNetwork` lays lakes on its rivers, where valleys have the most room, and makes them smaller where the size asked for does not fit. A lake is dug and never dammed. | A lake has to meet its rivers at their level, so a node of its own would have to find the rivers again. Without raised ground the slopes around it stay as they were. |
| 2026-12-22 | A bridge is three points of a cloud: both ends of its deck and the middle of its side. Bridges are straight, clear the water by a setting, and the road rises to them. | The points hold place, direction, length and width without a port type of their own, and stay right when a cloud is moved or turned. |
| 2026-12-22 | A world remembers the relief its slope limits were chosen for, and nodes get their numbers scaled from it, so limits keep their angle when the size changes. New projects do so; older ones do not until told to. | Nodes still know nothing of the world and results stay cached. Turning it on changes no terrain, and old projects look as they did. Only limits are held: the strength of water erosion still counts in shares of the map. |
| 2026-12-22 | Roads bend evenly through towns, sway a little, and are painted as trodden earth with ragged edges, half as wide as before. The size of the world is a step in the history of the open graph, and only such steps restore it. | Even bands with corners looked drawn on. All graphs of a project share one world, so undoing something else must not change it. |
| 2026-12-22 | The viewer continues the surface of water under its banks and draws the shore where depth is zero between samples. Rivers take their level from the nearest piece and get a bank where the ground beside them is lower. | The edge of the water followed the samples in steps. On steep rivers the valley was cut to the level further down, so the water stood above its shore and tilted. Rivers can now raise the ground beside them. |
| 2026-12-22 | `TownLayout` makes a square, streets in rings and spokes that take up the roads that come in, and plots along them. Houses are three points each, like bridges, and are drawn and exported the same way. | Towns were empty places where roads ended. The plan is data for an engine, which brings its own houses; those in the viewport only show size, place and direction. |
| 2026-12-22 | `ExportWorld` writes a grey picture for each layer and tile: grass, rock, sand, snow, water, roads, built ground and forest. No city walls, waterfall models or scripts that place models. | The terrain and its masks are what Astra Terrain gives; what stands on them belongs to whoever makes the game. Rivers, roads, towns and forests did not leave the program as masks before. |
| 2026-12-22 | Rivers bend less the steeper the ground is, and are at least 2.2 samples wide. | Bends moved them out of their valleys, so they cut through the hills beside them: in the open world a corner of a river moved to ground 14 m higher or lower on average, now 3 m. The bed of narrower ones went up and down between the samples. Saved worlds get slightly different rivers. |
| 2026-12-22 | A covered window tries to draw twice a second, not continuously. | A frame that could not be drawn was asked for again at once, which kept a processor busy while nobody saw the window. |
| 2026-12-22 | A hollow that a river passes fills up to a plain 0.02 of the height range below its rim, and no lake lies where its river falls down a cliff. | Rivers cut the rim of a hollow down to its bottom. In the open world that made chasms of up to 143 m, now 41 m at 1024 samples, and raises 0.6% of the map. A lake under a cliff had spikes of water above it. Hollows with water in them stay as they are. |
| 2026-12-22 | `FlattenSite` goes down to the shore in a slope. | It levelled the ground up to the water and stopped there, which left a wall between two samples that looked like the teeth of a comb. Widening the walls of the rivers instead was tried and dropped: it did not touch these, and left small bumps elsewhere. |

## Open items

- **Accessibility gaps.** The tree was read back on macOS through the system's accessibility interface; nobody has yet used it with VoiceOver, and Windows and Linux are unverified. Text fields give and take their whole text but do not report the caret, selection or words. Rows of menus, lists and conversations are present only while on screen, and Markdown is read with its marks. The curve, gradient, point and array editors are single elements.

- **M6 follow-up.** The Studio demonstration keeps maps in memory. Native pointer gestures and system clipboard exchange still need hands-on checks. The navigation benchmark on Apple M1 Pro (Metal, 1440 × 860, 5,000 nodes, 10,000 local links) measured p95 frame times of 2.97 ms for pan, 4.29 ms for zoom and 4.24 ms for overview. It includes GPU completion and excludes application previews and window presentation.

- **Chat and shell.** The chat demo uses local examples. The code highlighter recognises common tokens with a small lexer. The shared dropdown supports nested menus and filters the top level. The Download Updates button shows the offline demo version. The message list test covers a 10,000-entry history, with no latency or throughput claim. A growing reply still needs shaping when its contents change.
- **Astra Terrain.** The node library left the design pictures in `docs/astra-terrain/` on 2026-12-22; `main.png` and the HTML still show the list, no world size in the toolbar and six larger example cards, so parity figures differ there. The light version of the editor look is derived and has no design to measure against. Layouts for windows below 1500 px were judged by eye. Still open for large worlds: erosion finer than the map, which ends at 4096 samples (`ExportWorld` adds only noise between them); no exported world has been opened in an engine yet, so the turn of bridges is only tested against the axes as documented here, and which way Unreal and Unity count rows is from memory, not from their documentation. Slope limits can keep their angle when the world changes, but the strength of the water erosion nodes still depends on its relief.
- **Crate name.** Whether `astra` and the `astra-*` names are free on crates.io has not been checked. `publish = false` is set workspace-wide until it is.
- **Text parity details.** The reference uses LCD subpixel antialiasing and its glyphs look slightly heavier (gamma), and Qt rounds each glyph's advance to whole pixels when hinting, which makes long labels up to 2 px wider than ours. Each is a renderer or layout option still to add. The font itself is inferred (Noto Sans), not confirmed from Hesiod's build.
- **Font scan at start-up.** Scanning installed fonts takes about 0.2 s on a Mac. `run_ui` now runs it in parallel with window and GPU start-up, but the release gallery has taken 296–595 ms from runner startup to first presentation in two local samples, above the 200 ms goal.
- **Layout gaps.** General height-for-width negotiation remains open. Documents wrap and scroll within the space assigned to them. No relayout boundaries: a size change climbs to the root, though unchanged siblings are not revisited.
- **Interaction tested headlessly only.** The tiles example has been opened and measured idle (2 frames in 4 s), but hover, press and focus have only been exercised by the synthetic-event tests, not by hand in the window.
- **Emoji font availability.** The macOS Metal test uses Apple Color Emoji. Colour rendering requires a compatible font, and the bundled Noto Sans test fixture provides no colour strikes.
- **Reference captures.** Hesiod's macOS build has serious GUI problems (reported by the project owner), so it is not used as a pixel reference; new captures must come from a Linux build, for example headless in a container. Until then the June 2026 images in Hesiod's documentation, which were rendered on Linux, are the reference. Their font is DejaVu Sans; the replica bundles only Noto Sans. States they do not show, such as an open combo list, are unverified. See [Reference captures](docs/hesiod-gui-reference.md#reference-captures).
- **Native path selection.** Tests use an injected picker for acceptance and cancellation. The native dialogs still need interactive checks on each desktop.
- **Native input checks.** Typing, clipboard shortcuts, password masking, focus and IME composition have synthetic input coverage. Native IME candidate windows and clipboard behaviour still need hands-on checks.
- **Reasoned looks.** The toggle switch and tooltip have no measurement in the reference; their sizes and tones are derived from the theme and marked as such in `astra-style`.
- **Popup appearance unverified.** The combo box's closed state is measured against the reference; its open list is not, because no reference capture shows it open. Its colours and spacing are reasoned from the theme until a capture exists.
- **Windows and Linux windowed runs.** Only macOS (Metal) has been run. The code is platform-neutral, but nothing counts as working there until it has been seen working.
- **Custom title bar.** On macOS the layout has been seen in a real window, but double-clicking the bar has not been confirmed by hand. A hand test found that dragging a button in the bar moved the window; winit's view now tells AppKit that it does not move the window, which has been checked by asking the view, and the hand test is to be repeated. The full workspace passed `cargo check` for Windows GNU and Linux GNU on x86-64. Linux used the host Fontconfig metadata for the type check. Neither target was linked or run. Windows 11's snap menu over the maximise button is not offered, and on Linux the frameless window has no shadow or rounded corners of its own.
- **CI.** The workflow is written but has never run; the repository has no remote yet.
