---
name: astra-render-perf
description: Astra's performance budgets and the rules that protect them. Use when working in astra-render, the frame pipeline in astra-ui, astra-canvas or astra-nodegraph, when writing paint or layout code for a widget, when adding a benchmark, or before making any performance claim.
---

# Rendering and performance in Astra

Performance is the first reason Astra exists, so it is treated as a correctness property: a change that breaks a budget is a regression even if every test passes. The budgets and the frame pipeline are defined in `docs/architecture.md`.

## Measure, then claim

The budgets in `docs/architecture.md` are targets. A number is a fact only when a benchmark or counter in this repository produced it.

- Before optimising, write the benchmark and record the baseline.
- When reporting, give the number, the scene, the build profile, the machine and the backend. "Faster" without those is not a result.
- Measure release builds. Debug timings say nothing about either absolute or relative cost.
- If you did not measure, say that the change is expected to help and why. Do not present an expectation as a result.
- When a measurement contradicts a budget, report it and update the budget table with the evidence. Do not quietly edit the target.

## Rules for the frame pipeline

**Idle draws nothing.** The loop waits for events. No timer, poll or animation may keep frames coming when nothing on screen changes. A caret blink or a progress spinner requests frames only while visible.

**Dirty is precise.** A signal change marks the widgets that read it. Do not invalidate a parent, a panel or the window as a shortcut; it turns a one-widget repaint into a full one and hides in small test scenes.

**Layout stops at boundaries.** A widget whose own size does not depend on its children ends the upward walk. Scroll areas, splitter panes and the canvas are such boundaries.

**Display lists are retained.** A clean widget's recorded fragment is reused untouched. Recording is the only time widget paint code runs.

**No allocation in steady state.** Painting an unchanged tree allocates nothing. Reuse buffers across frames. Avoid building strings, vectors or boxed closures inside paint and layout.

## Rules for the renderer

**Batch by primitive kind.** Rounded rectangles, shadows, strokes and glyphs are instanced. Draw calls grow with the number of layers and primitive kinds, never with the number of widgets. If a change adds a draw call per widget, redesign it.

**Shapes are evaluated, not textured.** Rounded rectangles, borders and their soft shadows are signed-distance functions in the shader. That keeps them sharp at any scale and makes a blurred shadow cost one quad. Multi-layer shadows are several instances, not several passes.

**Order matters only where things overlap.** Batches may be reordered when primitives do not overlap; paint order must be preserved where they do. Getting this wrong shows as flickering z-order, so snapshot-test overlapping cases.

**Clips are cheap or absent.** Rectangular clips use scissor state. Rounded clips are evaluated in the shader. Avoid a stencil or offscreen pass per clip.

**Upload what changed.** Instance buffers persist. A frame in which one button changed should not re-upload the scene.

**Text.** Glyphs come from an atlas keyed by font, size at physical scale, and subpixel position. Never rasterise per frame. The atlas must cope with a scale change and with eviction without a visible hitch.

**Robustness is part of performance.** A lost device, a lost or outdated surface and a zero-sized window are normal events. Handle them inside the renderer; never panic.

## Rules for the canvas and node graph

- **Cull by the view.** Use the spatial index to visit only items that intersect the visible region. Cost depends on what is on screen, not on graph size.
- **Honour level of detail.** Below a zoom threshold, skip shadows, then labels and port details, then draw nodes as plain cards. The reference application skips node shadows below roughly 0.35× zoom.
- **Pan and zoom change a transform.** They must not re-record node display lists. Only the view matrix changes.
- **Dragging moves a few items.** Moving a selection updates those items and their links, not the scene.
- **Links are the many case.** Design link drawing for tens of thousands of instances from the start.

## Benchmarks to keep alive

Once the code exists, each of these has a benchmark, and a change in its area reports before and after:

- Idle: frames produced over several seconds with no input. Expected: zero.
- A full repaint of the showcase shell, and a single-widget repaint in the same scene.
- Recording and rendering 10,000 rounded rectangles with shadows.
- A page of text at several scales, cold and warm atlas.
- Pan and zoom across a graph of 5,000 nodes and 10,000 links.
- Cold start to first frame.

Test on an integrated GPU as well as a discrete one, and on at least one backend per platform. A result from one fast machine does not establish a budget.
