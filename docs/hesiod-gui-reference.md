# Hesiod GUI reference

What Astra has to be able to build, written as a functional description of the interface of [Hesiod](https://github.com/ottolink-dev/Hesiod).

This document follows the clean-room policy in `PROJECT.md`. It describes behaviour and appearance in our own words and records colours and measurements as data. It contains no Hesiod source, stylesheet text or assets, and none may be added.

## How this was gathered

Surveyed on 2026-12-20 at Hesiod commit `a049cd7bbe1f`, from the repository's README, build files, file layout and a small number of public headers.

| Marker | Meaning |
|---|---|
| *(read)* | Taken from a header, a definition or the README that was read directly. |
| *(inferred)* | Deduced from file and type names only. Treat as a hypothesis. |

Two limits apply to everything below. The application was not run and its screenshots were not examined, so layout proportions, spacing and motion are not captured here. And most implementation files were not read. Confirm each item against a running build before the milestone that implements it, and update this document with what you find.

## The application

Hesiod is a desktop application for node-based procedural terrain generation: the user wires nodes into a graph, each node produces or transforms a heightmap, and the result is previewed in 2D and 3D. It is C++ on Qt6 (Core, Widgets, OpenGL, OpenGLWidgets, WebEngineWidgets) and is licensed GPL-3.0. *(read)*

Its interface is assembled from five parts.

| Part | Project | Licence | Role |
|---|---|---|---|
| Base controls and stylesheet | Qt Widgets + Qt style sheets | — | Buttons, menus, inputs, layouts, global look |
| Application shell | Hesiod `gui/` | GPL-3.0 | Window chrome, panels, rails, dialogs, theme |
| Node editor | GNodeGUI | LGPL-2.1 | Graph canvas on Qt's graphics-view framework |
| Attribute panels | Meta, MetaUI | LGPL-2.1 | Typed attributes and the widgets generated for them |
| Terrain views | QTerrainRenderer | GPL-3.0 | OpenGL terrain renderer with ImGui controls |

## Theme

*(read)*

The whole look derives from seven anchor colours plus a dark/light flag.

| Anchor | Dark preset | Light preset |
|---|---|---|
| background | `#191919` | `#E1E2E4` |
| surface | `#2B2B2B` | `#EDEDED` |
| text | `#F4F4F5` | `#1C1E21` |
| muted text | `#949495` | `#5E636A` |
| accent | `#5E81AC` | `#3B679B` |
| border | `#5B5B5B` | `#C3C7CE` |
| node editor background | `#2B2B2B` | `#E1E2E4` |

Every other tone is computed by mixing two colours by a fraction.

| Derived tone | Dark | Light |
|---|---|---|
| Secondary surface | surface, 12% toward white | surface, 70% toward white |
| Hover | surface, 35% toward white | surface, 40% toward border |
| Pressed | surface, 50% toward white | surface, 75% toward border |
| Disabled text | muted text, 65% toward background | muted text, 55% toward surface |
| Separator | border, 30% toward muted text | border |
| On-accent contrast | white | text |
| "Building" status | `#FFB86C` | `#D9822B` |
| Warning | `#FF5555` | `#D9383A` |

The node palette sidebar derives its own small set the same way: its surface, hover and selected surfaces (selected leans toward the accent), a flyout background and border, and resting and active text.

Groups of nodes get a stable accent colour computed from a hash of the group's name, mapped to a hue at fixed saturation and lightness.

Themes serialize to JSON. A registry holds the built-in presets, scans for user themes, and saves new ones.

The stylesheet itself is a template: named colour placeholders are replaced with theme values at runtime, then the result is applied application-wide. Separate smaller stylesheets exist for the settings window, the example selector, message dialogs, the preset editor and the title bar. This is the mechanism Astra replaces with typed style structs.

## Interface scale

*(read)*

One application-wide scale factor, default 1.0, range 0.5 to 3.0 in steps of 0.05. It multiplies the per-monitor device pixel ratio, so every logical metric follows without any widget being aware of it. The design explicitly rejects walking widgets and multiplying their metrics, because repeated changes compound and fixed sizes are missed. Invalid stored values fall back to the default; out-of-range values are clamped. Changes apply live.

## Window and shell

- **Main window.** A single main window that saves and restores its geometry and shows the project name, path and unsaved state. *(read)*
- **Title bar.** On Windows the window is frameless and a custom bar replaces the native caption: menu bar on the left, a project chip centred, optional controls and minimise, maximise and close buttons on the right. The caption buttons are painted as vector glyphs so that they sit exactly centred. Dragging, double-click maximise and snapping are left to the OS: the window reports which of the bar's pixels are empty caption. On Linux and macOS the native caption stays and the bar is only the menu row beneath it. *(read)*
- **Project chip.** A click opens the project menu; a double-click renames the project in place. *(read)*
- **Workspace base and panel cards.** Panels are cards on the surface colour, sitting on a darker base that uses the background colour. *(read)*
- **Splitters** with a visible grip between panels. *(inferred)*
- **Graph tabs.** A tab strip to switch between graphs, and a graph manager for the set of graphs in a project. *(inferred)*
- **Tool rail.** A vertical strip of tool buttons, with snap guides. *(inferred)*
- **Node palette sidebar.** A browsable, searchable library of node types, grouped by category, with a strip to show or hide it at the left of the workspace. Fuzzy matching is used for search. *(inferred, the toggle strip is read)*
- **Status bar.** A slim bar on the base colour with muted text, at least 26 logical pixels high. Transient notifications are shown with a timeout. *(read)*
- **Menus.** A menu bar and custom-drawn popup and context menus. *(inferred)*
- **Custom controls.** Colour swatch, toggle switch, icon checkbox, step button, grip splitter. *(inferred)*
- **Dialogs.** About, application settings, project settings, message and error dialogs, string input and selection, colour picker, node information, node inspector, node preset configuration, batch export progress, example selector with preview images, a documentation popup, and a splash screen. *(inferred)*
- **Undo.** Graph topology changes and attribute changes are commands on an undo stack. *(inferred)*
- **Motion.** Value animations with easing curves are used widely across the shell. *(inferred from how often the animation types appear)*

## Node editor

*(read, unless marked)*

A zoomable, pannable canvas. Zoom is limited to 0.15× – 3×.

**Nodes.** A rounded card with a header (caption, category colour, optional icon tinted toward the category colour), input and output ports with labels, and an optional embedded widget such as a data preview *(the preview is inferred)*. Optional reload and settings buttons. Shows compute time, and a running state while computing. States: hovered, selected, pinned; selection draws an aura and pinning a halo around the card. A footer colour can flag state.

**Shadows.** Each node casts a soft shadow built from four stacked layers that grow and drop progressively. Hovered, selected and dragged nodes "lift": the shadow spreads and drops further. Shadows are skipped below about 0.35× zoom.

**Ports.** Typed, with a colour per data type and a default colour for unknown types. Ports marked as not selectable are drawn smaller and dimmed. Hovered and selected ports are highlighted.

**Links.** Curves between an output and an input, with a second link style that can be toggled. Hovered and selected links thicken and get a soft, wider underlay.

**Groups.** A rounded frame around a set of nodes with a caption, a translucent fill, and a colour chosen from a fixed list of named colours.

**Comments.** A text card with a translucent background.

**Interaction.** Rubber-band selection, select all, copy, paste, duplicate, delete, drag-to-connect, a "persistent connection" mode, dropping a link on empty canvas to create a node, dropping a node type from the palette, fit view to content, automatic layout request, screenshot, and export of the graph structure.

**Node picker.** A popup card for adding nodes: a search field, a category list with breadcrumb navigation, a highlighted active row, match highlighting, a footer with counts and key hints, a list that fades at its scrolling edges, a thin auto-hiding scrollbar, and slide and fade transitions.

**Toolbar.** A small floating icon toolbar on the canvas: new, load, save, import, clear, fit, select all, group, link style, lock, reload, screenshot, settings, viewport.

**Edit requests.** The viewer can delegate connection and deletion to the application: it emits a request before changing anything, the application accepts or rejects it. An occupied input keeps its link until a replacement is accepted. Deleting a selection is one batched request.

Reference measurements, in logical pixels at zoom 1:

| Item | Value |
|---|---|
| Node width | 128 |
| Node corner radius, padding | 8, 6 |
| Port radius | 6 (5 when not selectable) |
| Node border width: rest, hovered, selected | 1.5, 2, 2 |
| Link width: rest, hovered, selected | 1, 2, 3 |
| Link curvature factor | 0.5 |
| Group corner radius, default size | 16, 256 × 256 |
| Group and comment fill opacity | 0.1 |
| Comment corner radius, width | 4, 256 |
| Picker width, corner radius | 312, 10 |
| Picker header, row, footer height | 40, 29, 26 |
| Picker visible rows before scrolling | 9.5 |
| Selection colour | `rgb(80, 250, 123)` |
| Pinned colour | `rgb(139, 233, 253)` |
| Named group colours | white, cyan `rgb(139,233,253)`, green `rgb(80,250,123)`, orange `rgb(255,184,108)`, pink `rgb(255,121,198)`, purple `rgb(189,147,249)`, red `rgb(255,85,85)`, yellow `rgb(241,250,140)`, black |

## Attribute panels

*(inferred from the file layout of Meta and MetaUI)*

Nodes expose typed attributes: numbers, booleans, choices, text, file paths, vectors, colours, colour gradients, curves and arrays. A panel is generated from an attribute container; widgets are bound to attributes, changes are undoable commands, and attributes can be grouped and synchronised.

Two visual designs exist behind a registry, a "stock" one and an "industrial" one. The industrial design is the one to match. Its pieces:

- Parameter slider: a slider and number field in one control, for floats and integers.
- Linked sliders, for values that can be locked together.
- Range bar, for a minimum and maximum.
- Check row, combo box with an animated popup, text row.
- Collapsible section with an animated open and close.
- Power-of-two spin box.
- Preset combo box.
- Canvases: curve editor, gradient picker with a gradient library, point set editor, XY pad, vector editor, small array (brush) canvas.
- Colour picker.
- Responsive rows that reflow when the panel is narrow.

## Viewers

*(inferred)*

A 2D viewer and a 3D viewer for the output of the selected node, with a rail of viewport controls and per-node view parameters. Icon names suggest controls for layers, material, sun, water and tuning. The 3D view is an OpenGL widget inside the Qt layout.

## Icons

The application ships its own set of monochrome SVG icons. Their names appear to follow Material Symbols naming; this has not been verified. Several toolbar and caption glyphs are drawn in code as vector shapes instead of being loaded from files. *(read for the drawn glyphs, inferred for the rest)*

Astra does not take icons from Hesiod. See the `astra-clean-room` skill.

## Parts Astra will not reproduce as-is

- **Embedded browser.** Hesiod uses a web view for some content, such as its HTML quick-start page and an optional online heightmap tool. Astra has no web view. Such content is drawn with native rich text or opened in the system browser.
- **ImGui overlays** inside the terrain view. In Astra these are ordinary widgets layered over the viewport.
- **The terrain renderer and the graph engine.** The replica has its own viewer, its own graph evaluation and its own, simpler algorithms; see [Astra Terrain](#astra-terrain).

## Parity checklist

| Capability | Astra crate | Milestone |
|---|---|---|
| Seven-anchor theme, derived palette, dark and light presets, user themes | `astra-style` | M4 |
| Global interface scale, live change, per-monitor DPI | `astra-style`, `astra-render`, `astra-platform` | M1 |
| Rounded cards, borders, layered soft shadows | `astra-render` | M1 |
| Text rendering and text input | `astra-text`, `astra-widgets` | M2, M4 |
| Base controls: button, toggle, checkbox, slider, text field, combo, scroll area, tooltip | `astra-widgets` | M4 |
| Value animation with easing for state changes | `astra-ui` | M3 |
| Custom title bar with native drag, snap and maximise | `astra-platform`, `astra-widgets` | M5 |
| Menu bar, popup and context menus | `astra-widgets` | M5 |
| Panel cards on a base, grip splitters, tabs | `astra-widgets` | M5 |
| Tool rail, status bar, toasts | `astra-widgets` | M5 |
| Dialogs, modal layer, splash screen | `astra-ui`, `astra-widgets` | M5 |
| Searchable, categorised node palette with fuzzy matching | `astra-widgets` | M5 |
| Pan/zoom canvas, culling, level of detail, rubber band | `astra-canvas` | M6 |
| Nodes, typed ports, links, groups, comments, states | `astra-nodegraph` | M6 |
| Node picker popup with search, categories and transitions | `astra-nodegraph` | M6 |
| Edit requests owned by the application; undo in the showcase | `astra-nodegraph` | M6 |
| Inspector: parameter and linked sliders, range bar, sections, combo | `astra-widgets` | M7 |
| Curve, gradient, point, XY, vector and array editors; colour picker | `astra-widgets` | M7 |
| Embedded 3D viewport with a control rail | `astra-viewport` | M7 |
| Showcase reproduces the full shell; side-by-side review against Hesiod | `apps/showcase` | M8 |

## Visual parity

> Since 21 December 2026 the application in `apps/showcase` has a design of its own and is measured against that; see [Astra Terrain](#astra-terrain). This section records how the reference look was measured, which stays available as `Theme::reference_dark`. The commands below worked up to commit `6ea24b5`.

The replica in `apps/showcase` must look the same as Hesiod. "The same" is measured, not judged by eye, with `tools/parity`:

```sh
cargo run --release -p showcase -- --replica --screenshot astra.png --size 1525x1068 --scale 1
cargo run -p parity -- hesiod.png astra.png --diff diff.png [--exclude X,Y,W,H]...
```

The tool reports the share of pixels whose largest channel difference is within a tolerance (default 2/255), the mean and maximum difference, the worst grid cells, and a heatmap.

### Targets

Strict pixel identity everywhere is not achievable, so the targets are set per kind of content:

| Content | Target |
|---|---|
| Geometry and colour: panels, cards, rows, borders, fills, chips, node bodies | Within ±2/255 per channel, edges within 1 px |
| Shadows and other soft effects | Within ±4/255 |
| Text | Same font, size, weight, position and colour. Glyph antialiasing may differ, because Qt uses the platform rasteriser (FreeType, CoreText or DirectWrite). Compared with a looser tolerance in text regions |
| Icons | Same shapes and positions from an equivalent permissively licensed icon set; compared like text |
| Application content: the 3D terrain, heightmap thumbnails | Excluded from the comparison, and listed in the report as excluded. It is the application's job, not the framework's |

### Reference captures

Captures stay outside the repository: they show GPL-licensed software. What is needed is a set of captures from a pinned Hesiod commit, with a fixed window size (1918 × 1031), interface scale 1.0, a fixed project and selection, and the same states for each screen: idle, hover, a menu open, the node picker open. Until such a set exists, the two screenshots in Hesiod's README serve as provisional references. Both predate the current interface.

**Local build, 2026-12-21.** Hesiod 0.6.0 (commit `a049cd7`, 2026-12-20) builds on this Mac with its documented macOS script and Homebrew dependencies; the checkout and build live next to the Astra repository, never inside it. Launched with `QT_SCALE_FACTOR=0.5` on a 2× display, Qt's device pixel ratio is 1.0 and window captures (`screencapture -l`) come out at the reference's pixel scale. On macOS the interface font is the system's, not Noto Sans, so text from a Mac capture cannot be compared glyph for glyph; layout, colour and geometry can. The example project `HydraulicStreamLog`, bundled with the build, is the project shown in the provisional reference, so a capture of it at 1918 × 1031 can replace the README screenshot. That capture has not been taken yet: reaching the main window means clicking through the welcome window below.

**The macOS build is not a parity reference** *(2026-12-21)*. The project owner reports serious GUI problems in Hesiod's macOS build (buttons, window sizes and more look wrong) that its Windows build does not have; the reference screenshots were rendered on Linux. A Mac capture may still answer behavioural questions (what opens where, which states exist), but no colour, metric or pixel comparison is taken from it. Reference captures must come from a Linux build, for example one run headless in a container. Observed on the Mac while trying: the example picker in the welcome window lists 8 curated projects, and `HydraulicStreamLog` is not among them; it is one of the per-node examples and opens through "Open From File...". The main window then opened at about 1010 × 545 Qt pixels.

**Welcome window** *(observed, 0.6.0)*. On start, before the main window, a 900 × 740 window titled "Welcome to Hesiod 0.6.0", in its own frameless chrome with a close mark at the top right. Left half: the wordmark and subtitle over a large faint logo, the version at the bottom, a "Show at startup" check box below. Right half: a primary "New Project" button (accent-tinted outline), an "Open From File..." button, a search field for recent projects with a magnifier icon, a "RECENT PROJECTS" caption in spaced capitals with an empty-state line, and at the bottom an "Open Examples" card with a terrain image, a title and a "8 starting points to explore" subtitle. Opening a project file from the command line or by a file-open event does not skip it.

**Current target: the June 2026 documentation images.** Hesiod's documentation (commit `b5f3a018`, 2026-06-05) contains 1525 × 1068 captures of the current interface, rendered on Linux: `gs-04-erosion.png` (a noise node feeding an erosion node, with the property panel open) and `gs-02-workspace.png` (the Render settings panel open). The replica opens in the state of the first one. These images replace the README screenshots as the target; the April measurements below remain only as history where the two disagree.

### Measurements from the June 2026 captures

| Item | Value |
|---|---|
| Slider rows, push buttons, combo boxes | 22, 24 and 26 high, 4 apart |
| Section title | Baseline 15 above the card |
| Scroll bar | 13 wide with a place of its own; a hollow raised frame instead of a filled thumb, and a square button at each end |
| Node library | Rows 14 high, each level 12 further right. Category rows carry their colour at about half strength, the rows below them at about 15% |
| Node card | 128.4 wide; title above the card; a header in the category colour; one row per port, inputs first, then outputs, with their names; a square picture and a 9.2 footer |
| Selection | Card outline and title in the selection green |
| Category colours | Primitive `#2AA198`, Erosion `#CB4B16`, Filter and Operator `#6C71C4`, Debug `#C80000`, Hydrology `#268BD2`, Converter `#BBB5A3`, Math and Terrain Features `#859900`, Geometry `#B58900`, Routing `#D33682`, Texture black, Boundaries and Export `#6C6C6C` |
| Tool rail | 10 tools on `#141414` at the left edge of the graph |

The library lists 246 node kinds. Their names, categories, ports and setting names were taken as facts from the documentation of the same commit; its descriptions were not.

### Measurements from the provisional reference

From the README screenshot of 2026-04 (1918 × 1031, dark theme):

| Item | Value |
|---|---|
| Menu row height | 30 |
| Window and panel surface | `#2B2B2B` |
| Viewer header strip | 20 high, about `#545454` → `#5B5B5B` vertical gradient |
| Viewer background | about `#767676` at the top → `#707070` at the bottom, a vertical gradient |
| Right-hand property panel | 363 wide, starting at x = 1555 |
| Section cards | 1 px `#5B5B5B` outline, from x = 1566 to about 1903 |
| Slider rows | 25 high, `#4B4B4B`, 1 px lighter edge `#535353`, accent fill `#5E81AC` for the value (details under "Text and row details") |
| Row pitch | Rows are 4 px apart. Slider rows are 25 high, push buttons 27 and combo boxes 29 (re-measured 2026-12-21; earlier read as 25-high rows with extra margins) |
| Section spacing | first rows of the four sections at y = 110, 241, 372, 474; card top edges at 105, 236, 367, 469; rows start 5 px below a card's top edge and end 5 px above its bottom edge |
| Node panel | from y = 812 to the status row at y ≈ 1005 |
| Tool rail | `#111111`, about 42 × 131, with 32 px buttons every 38 px |

### Text and row details, measured from the provisional reference

| Item | Value |
|---|---|
| Interface font | Noto Sans, regular weight (inferred: single-storey g, humanist shapes, widths match to 1 px at 12 px; KDE's default) |
| Size | 12 px (9 pt at 96 dpi) for menus, the node name, section titles, labels, values, combos and buttons |
| Preview layer list | 10.67 px (8 pt) |
| Resolution chips | 10 px, centred; the active chip's label is in the accent colour |
| Rendering | Hinted, with LCD subpixel antialiasing (colour fringes on stems) |
| Text colour | `#F4F4F5`; section titles `#FFFFFF` |
| Menu | Baseline at y = 17; text starts at x = 40, 74, 129.3, 179; mnemonic underlines are always shown, 1 px, 2 px below the baseline, as wide as the first letter's advance |
| Rules under the menu | 1 px `#5B5B5B` at y = 26 (x 1 to 1914) and y = 29 (x 5 to 1908) |
| Property rows | 25 high with a 1 px `#535353` border and `#4B4B4B` interior; the value fill is accent, inside the border, 1 px corner radius, no minimum width; baseline 17 px below the row top |
| Row text | Labels start 10.5 px into the row, values end 10 px before its right edge; combo labels start at the row edge, the combo value 5 px into the box; button labels are centred |
| Section titles | Baseline 13 px above the card's top edge, starting 2 px right of the card's edge |
| Push buttons | 27 high, `#4B4B4B` with a 1 px `#5B5B5B` outline (the border tone, not the slider rows' `#535353`) |
| Combo boxes | 29 high, `#4B4B4B` with a 1 px `#5B5B5B` outline. A labelled combo's box starts 1 px right of the row's middle. At its right end a raised 15 px drop-down button, from 2 px below the box's top to 1 px above its bottom, ending 1 px before the box's right edge: a light `#565656` top and left edge, a `#323232` inner and `#191919` outer shadow on the bottom and right. In it an antialiased downward triangle, 8 px wide and 4 px tall, top edge on a half pixel, in `#B5B5B6` |
| Viewer header | Horizontal gradient, from about `#3F3F3F` at the left to `#5F5F5F` at the right, under a 1 px `#2E2E2E` line |

### Progress

| Date | Replica | Within ±2/255 (3D view excluded) | Main remaining differences |
|---|---|---|---|
| 2026-12-21 | M1 mock-up: rectangles, borders, shadows and clips only | 85.4% | Text, icons, node links and thumbnails, viewer gradient, slider value fractions |
| 2026-12-21 | M2: text added, hinted Noto Sans; menu rules; slider rows corrected to 25 px with inset fills | 86.95% (property panel 90.9%, menu bar 98.0%) | Icons, LCD antialiasing and text gamma, viewer gradients, node links and thumbnails, rotated side-tab text |
| 2026-12-21 | M4: property panel built from widgets; combo box with drop-down button; button and combo heights, card padding and outlines re-measured | 87.80% (property panel 92.1%; every card and row edge in it now on the reference's pixel) | As above; in the panel, only glyph antialiasing (LCD and gamma) remains |
| 2026-12-21 | Working replica against the June capture `gs-04-erosion.png`, at 1525 × 1068 | 93.39%, also leaving out the node pictures and the library tree, which is scrolled elsewhere in the capture (77.89% with the tree; property panel 90.91%) | The font: the capture uses DejaVu Sans, the replica Noto Sans. Icon weights, node outline antialiasing |
| 2026-12-21 | All nodes, several graphs, 2D map and welcome window; same capture and exclusions | 93.28% (77.86% with the tree) | As above |

### Astra Terrain

`cargo run --release -p showcase -- --terrain` opens it. It does what the parts of Hesiod described above do, in a design of its own (`docs/astra-terrain/`), so the captures of Hesiod are no longer what it is measured against. It is an application, not a painted picture: everything in the window is an Astra widget bound to a document.

- **Works.** Adding nodes from the library (search, double-click, drag) and from the add-node picker; connecting, moving, folding, deleting, copying, undo and redo, which include settings; links led through points; the details of every node kind, with search, a filter for changed settings, reset of one setting, backup, revert, reset, saving and a description; a preview of a node's outputs with a histogram; pinning; resolutions from 512 to 4096; a world with a size in kilometres and metres, in which slope limits can keep their angle; several graphs in one project, as tabs, with `Broadcast` and `Receive` between them; saving and opening projects; a welcome window with recent projects and seven examples, whose pictures are drawn from their terrain; the 3D viewer with orbit, zoom to the pointer, pan, normals, layers and light; the 2D map with pan, zoom, colours, hill shading and a value under the pointer; points and paths drawn over both, scattered objects as trees, bushes or rocks and bridges as bridges in 3D. Panels can be resized and hidden.
- **Computation.** Runs on a worker thread, first at 128 and 256 pixels and then at full size. All 261 kinds compute (246 from Hesiod's list, and 15 of Astra's own: `ExportInstances` and `ExportWorld`, and under "World" `WorldSketch`, `RegionMap`, `RegionBlend`, `RegionMask`, `RiverNetwork`, `PlaceSites`, `FlattenSite`, `RoadNetwork`, `TownLayout`, `BiomeMap`, `BiomeMask`, `LayerWeights` and `ScatterObjects`) with their own settings, including clouds, paths, stamps, vectors, imports and exports. A test runs every kind and checks that each of its settings changes the result; the few exceptions are listed in the test with a reason (tag names, for example). The algorithms are Astra's own, and so are the defaults that no capture shows, so a terrain looks similar to Hesiod's, not the same.
- **Files.** Imports read PNG pictures, and CSV for points and paths. Exports write when their Export button is pressed, which asks for a file if none is chosen, with *File > Run all export nodes*, or on every change if the node says so. Projects are Astra's own text format; Hesiod's project files cannot be opened.
- **Differs from its design.** The example project, so names, values and pictures; the title bar on macOS keeps the system's buttons at the left. The design shows no terrain in the viewport.

Measured at 1920 × 1080 against `docs/astra-terrain/main.png`, without the 3D view:

```sh
cargo run --release -p showcase -- --terrain --screenshot a.png --size 1920x1080 --scale 1 --window-buttons
cargo run --release -p parity -- docs/astra-terrain/main.png a.png --exclude 252,108,1312,464
```

| Date | Within ±2 | Within ±24 | Main remaining differences |
|---|---|---|---|
| 2026-12-21 | 89.65% | 93.84% | The example project, its pictures among them; glyph antialiasing |
