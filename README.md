# Astra

An application GUI framework for Rust, in the class of Qt: performance-first, fully typed, native on Windows, macOS and Linux. Interfaces and their styling are written in Rust; there is no CSS, markup or web view.

The goal it is measured against: rebuild the interface of the Qt application [Hesiod](https://github.com/ottolink-dev/Hesiod) with Astra's public API, and match it pixel for pixel.

![The studio: a contour map, the graph that makes it, and an inspector of Astra widgets](docs/images/studio-dark.png)

**M4 is implemented and tested on macOS.** Astra provides a retained widget tree, reactive signals, GPU rendering, dark and light themes, and Flex, Grid and Form layouts. In the widget gallery, open **Layout & input** to try masked fields, long lists, horizontal scrolling, tooltips and colour emoji. The M5 shell controls are also available. Native window checks remain open in the [roadmap](PROJECT.md).

## Inspector

![The gradient, colour and curve editors beside a live radial pattern](docs/images/inspector-dark.png)

Run `cargo run -p showcase -- --gallery` and open **Inspector**. In **Color & curve**, the gradient sets the colour of each layer and the curve sets its radius. Switch to **Shape** to change the geometry and the range of visible layers. Open **Spatial** to move the centre, shift successive layers, add attractors or paint a transparency mask. All four tabs edit the same pattern.

The **Properties** tab uses a generated property panel. Click **Load palette** to try the [sample palette](apps/showcase/palette.txt) when running from the workspace root. Alternatively, type a path or use the folder button to choose a text file. The demo accepts up to 8 KiB of UTF-8 text with 2 to 64 HEX colours, one per line. Invalid input leaves the previous gradient intact.

![Generated property panel and the loaded five-colour palette](docs/images/inspector-properties.png)

![Astra spatial controls with a live pattern and a brush mask](docs/images/inspector-spatial.png)

| Control | Input |
|---|---|
| FilePathField | Type a path or focus the folder button and press Enter or Space. Cancelling the chooser keeps the current path. |
| XYPad | Drag or use the arrow keys to move the centre. Home returns it to the middle. |
| VectorEditor | Drag the arrow to set the direction and amount of drift. Arrow keys adjust the components. Home resets the vector to zero. |
| PointEditor | Click to add an attractor or drag to move one. Space cycles through the points. Insert adds one at the centre. Delete or right-click removes one. |
| ArrayEditor | Choose the brush opacity and drag to paint. Right-drag to erase. Arrows select a cell, Space paints and Delete erases. Escape cancels the whole stroke. |
| GradientEditor | Click the ramp to add a stop. Drag a stop to move it or double-click to edit its colour. Up and Down select a stop, Left and Right move it. Keys 1–6 apply presets. |
| ColorPicker | Drag in the colour field or on the hue and opacity strips. Space switches between them for arrow-key adjustment. Click the HEX value or press Enter to type a colour. Copy and paste support HEX. |
| CurveEditor | Click to add a point and drag to move it. Space selects the next point, arrows move it and Enter toggles linear or smooth interpolation. |
| NumberField | Type a number with a decimal point or comma. Enter commits, Escape cancels. Leaving the field commits valid input and discards invalid text. |
| Slider | Drag or use the arrow keys. Double-click, press Enter or F2, or start typing to edit the number directly. This also works in Studio. |
| LinkedSliders | Turn on **Link axes** to copy the first value across the group. Editing any linked row updates the others. |
| RangeBar | Drag either end or move the interval as a unit. Space switches ends for keyboard adjustment. Escape cancels a drag. |

In both the gradient and curve editors, Insert adds a midpoint, Delete or right-click removes an interior point, and Escape cancels a drag.

Shift multiplies arrow steps by ten. Alt allows finer movement on continuous controls. The displayed precision is independent of the snap increment.

## 3D viewport

![A terrain mesh with lakes, snow and a live property panel](docs/images/viewport-dark.png)

Run `cargo run -p showcase` and switch from **Contours** to **3D View**. Both views follow the same terrain graph, water level and contour interval. For a standalone example, run `cargo run -p showcase -- --gallery` and open **3D View**. The property panel adjusts the terrain, vertical scale, sun angle and water level.

| Action | Input |
|---|---|
| Orbit | Drag or use the arrow keys |
| Pan | Shift-drag, middle-drag or right-drag |
| Zoom | Wheel, **+** or **−** |
| Reset the camera | Double-click or press **Home** |
| Look straight down | **Top view** in the toolbar |
| Toggle contour lines or automatic rotation | **C** or **Space** |
| Cancel a drag | **Escape** |

Click the view to give it keyboard focus. For the reusable widget API, see [Viewport](docs/architecture.md#viewport).

## Studio graph

The bottom panel edits a live terrain graph. The last Contour map node drives the main map. Its inputs must be connected to see a result. Each map retains its own graph and up to 100 edits in memory while Studio is open.

| Action | Input |
|---|---|
| Zoom at the pointer or fit | Wheel, **F** or **Home** |
| Pan | Middle drag or hold **Space** and drag with the graph focused |
| Select and move | Drag on empty space to select an area, Shift-click to toggle, drag a selected node to move the set |
| Add a node | **+** in the toolbar, **Insert**, right-click or double-click empty space |
| Browse categories | Click a folder or press **Enter** or **→**. Click a breadcrumb or press **←** to go back. Type to search all categories |
| Connect or replace an input | Drag between compatible ports in either direction |
| Add and connect | Drop a wire on empty space and choose a compatible node. Undo removes both in one step |
| Connect several inputs | **Shift**-click an output, click each destination, then press **Escape** |
| Disconnect | Right-click a wire or an input, or select a wire and press **Delete** |
| Switch between curves and straight links | **L** or the link button in the toolbar |
| Copy and paste across maps | **Cmd/Ctrl+C** and **Cmd/Ctrl+V** include selected notes, complete groups and internal links |
| Group or ungroup | Select nodes and press **Cmd/Ctrl+G**. Drag the caption to move them together. Right-click the caption to ungroup |
| Comment | **C** to add at the pointer, double-click a note to edit |
| Duplicate or delete | **Cmd/Ctrl+D**, **Delete** or **Backspace** |
| Undo or redo | **Cmd/Ctrl+Z**, **Cmd/Ctrl+Shift+Z** |
| Cancel a gesture | **Escape** |

## Astra Terrain

![Astra Terrain: node library, 3D viewport, node graph and details](docs/images/astra-terrain.png)

A working node editor for landscapes, modelled on what Hesiod does and built only from Astra's public API: 260 node kinds that all compute, several graphs in a project, undo, imports and exports, background evaluation, and a 3D and a 2D viewer. The terrain algorithms are Astra's own. Its [design](docs/astra-terrain/) uses the **editor look**, `Theme::editor_dark`, which any Astra application can choose. What works is listed in the [reference document](docs/hesiod-gui-reference.md#astra-terrain).

| In its graph | Input |
|---|---|
| Add a node | Drag it from the library, double-click it there or on empty canvas, or drop a link on empty canvas |
| Lead a link around something | Double-click the link, then drag the point; right-click removes it |
| Fold a card | Click the arrow in its title |
| Rename or dissolve a group | Click the dots in its title |
| Change a number | Drag across it, or click it to type |

## Layout

| Path | Contents |
|---|---|
| `crates/astra` | The facade crate applications depend on |
| `crates/astra-*` | One crate per layer; see [docs/architecture.md](docs/architecture.md) |
| `apps/showcase` | The studio, offline chat demo, widget gallery and Astra Terrain |
| `tools/parity` | Pixel comparison of a render against a reference capture |
| `assets/` | Bundled third-party files (fonts), with provenance and licences |
| `docs/` | Architecture, the design of Astra Terrain and the [Hesiod GUI reference](docs/hesiod-gui-reference.md) that defines the parity target |
| `.claude/skills/` | Working rules for AI-assisted development |

## Build and run

Requires a stable Rust toolchain; `rust-toolchain.toml` selects it.

```sh
cargo run --release -p showcase                         # open the studio in the default theme
cargo run -p showcase -- --chat                         # offline chat with streaming Markdown replies
cargo run -p showcase -- --gallery                      # controls, documents and shell widgets
cargo run --release -p showcase -- --terrain            # Astra Terrain, the node editor
cargo run -p showcase -- --screenshot out.png           # render it offscreen to a PNG
cargo run -p showcase -- --idle 10                      # count frames drawn while idle
cargo run -p parity -- reference.png out.png --diff d.png
cargo bench -p astra-render --bench shapes
cargo bench -p astra-render --bench text
cargo bench -p astra-nodegraph --bench navigation
```

`ASTRA_UI_SCALE=1.25` sets the interface scale; `WGPU_BACKEND` picks a GPU backend.

## Chat demo

![Astra chat with a project sidebar and multiline composer](docs/images/chat-dark.png)

Run `cargo run -p showcase -- --chat` and choose **Build a chat interface** for a Markdown and code example. Type a message and press Enter to send it. Shift+Enter inserts a line break. The demo streams canned replies on a timer. Conversations live in memory for the current run. **Search conversations** finds both project examples and your own threads by title.

Hover a conversation to reveal **Archive** and its menu. Hover a project for its menu and new chat button. The composer has a searchable project list and a model menu with a **Thinking effort** submenu. The model presets change the sample reply. **Remote** and **SSH Host** are previews and never connect to a server. **Settings** adjusts the same presets, the send shortcut and the welcome screen. **Download Updates** opens a version dialog. The offline demo has no update service.

To capture an interaction, use logical screen coordinates. For example, this opens the model menu and hovers the code preset.

```sh
cargo run -p showcase -- --chat --size 1440x860 --click 622,803 --hover 652,614 --screenshot target/chat-model.png
```

Scroll up to pause following a reply. With the message list focused, End resumes following. Left and Right move among visible link and copy actions, and Enter activates the selected action. Open `--gallery` and select **Documents & shell** for independent controls.

## Control states and menus

Run `cargo run -p showcase -- --gallery` and toggle **Loading** and **Disabled** in **Control states**. Both properties accept a boolean or a reactive value on `Button`, `IconButton`, `TextField` and `TextArea`. Both block interaction. Disabled takes precedence when both are set. A standalone `Spinner` keeps its space when inactive.

```rust
let loading = signal(false);
let disabled = signal(false);
let search = Button::new("Search", move || loading.set(true))
    .loading(loading)
    .disabled(disabled);
let field = TextField::new(signal(String::new())).loading(loading).disabled(disabled);
let indicator = Spinner::new().running(loading);
```

In **Documents & shell**, open **Document** to filter commands or hover **File format** to see a submenu. Use the arrow keys to navigate and Escape to return one level. The same commands are available from the document's context menu.

Drag the divider to resize the panes. The magnifying glass in the tool rail opens the command palette. **Settings** opens a searchable sheet built with `SettingsDialog` and `SettingsGroup`. Try locking the title, changing the file format or resetting the divider. Changes last for the current run.

Run `cargo bench -p showcase --bench shell` to measure the gallery’s UI thread. For a windowed idle check, use `cargo run -p showcase --release -- --gallery --idle 5`.

## Checks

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
