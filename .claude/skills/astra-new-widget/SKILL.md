---
name: astra-new-widget
description: Requirements and checklist for adding or reworking an Astra widget (control, container, chrome element, inspector editor, canvas item). Use when implementing a widget in astra-widgets, astra-canvas or astra-nodegraph, or when reviewing one.
---

# Adding a widget to Astra

A widget is finished when it is correct in every interaction state, takes its entire look from the theme, costs nothing while idle, and appears in the showcase. Most widget bugs come from a state nobody tried, so the checklist below is mostly about states.

The widget trait and its supporting types are defined in `astra-ui` during milestone M3. Until then there is no API to implement against. Once it exists, read the trait's documentation and one existing widget of similar shape before writing a new one, and update this skill with the concrete names.

## Before writing code

1. Find the widget in `docs/hesiod-gui-reference.md`. If the entry is marked *(inferred)*, or says nothing about spacing and motion, observe the real behaviour first and update the document. Follow the `astra-clean-room` skill while doing so.
2. Decide the crate with the `astra-architecture` skill. General-purpose widgets go in `astra-widgets`. Only node-graph-specific items go in `astra-nodegraph`.
3. Write down the widget's states and inputs before its appearance: what the user can do to it, and what it shows in each case.

## What every widget must have

**Style.** A style struct and a resolver in `astra-style`, per the `astra-styling` skill. The widget contains no literal colour, size, radius, duration or font.

**State.** Values the application cares about are signals passed in by the application; the widget does not keep its own copy of them. Purely visual state (hover, press, open, scroll offset) is internal.

**Layout.** It reports a sensible size under any constraint, including zero and unbounded. Text that does not fit is elided or wrapped by rule, never clipped mid-glyph by accident. It works at interface scales from 0.5 to 3.0.

**Paint.** It records display-list commands and nothing else. It does not allocate on repaint when nothing changed, and it repaints only when something it draws changed. See the `astra-render-perf` skill.

**Pointer.** Hover, press, release inside, release outside (which cancels), drag with pointer capture where relevant, scroll, and the right cursor.

**Keyboard.** Reachable by focus traversal if interactive, with a visible focus indicator. Take it from `PaintCx::shows_focus`, which is true only once the user has turned to the keyboard; widgets that take text use `has_focus`. Activation and adjustment keys follow platform convention. Escape cancels an in-progress interaction.

**Disabled.** A disabled widget ignores input, leaves the focus order, and looks disabled.

**Motion.** State changes animate through the UI core's transition mechanism with durations from the theme. The widget requests no frames once it has settled.

**Semantics.** `role`, `label`, `value` where it has one, and `access_state`. If the widget draws rows or items itself, list the visible ones in `access_items`; if only part of it responds to a click, override `press_point`. Offer `named(...)` where the widget can be used without a visible label. Test it in `crates/astra-widgets/tests/access.rs`.

## What often goes wrong

- **Popups** (combo lists, menus, tooltips, pickers) belong on a layer above the tree, not inside the widget's own bounds. They must flip or shift at screen edges, close on outside click and on Escape, and return focus to where it was.
- **Text input** must be built on the editing model in `astra-text`, so that selection, clipboard, undo within the field, and IME composition behave the same everywhere.
- **Sliders and number fields** need a rule for precision, stepping, modifier keys for fine and coarse adjustment, and direct numeric entry. The reference application's parameter slider combines the slider and the field in one control.
- **Widgets inside the canvas** are drawn under a zoom transform. Check them at the minimum and maximum zoom, and honour the level-of-detail value by dropping detail when small.

## Tests

Tests drive the widget with synthetic events and need no window.

- One test per interaction path listed above, asserting on the resulting signal values.
- A test that an unchanged widget records no new display-list commands on the next frame.
- A layout test at narrow, natural and wide constraints.
- A renderer snapshot for each visual state, in the dark and the light preset.

## Showcase

Add the widget to the gallery in `apps/showcase` with every state visible at once: rest, hover, pressed, focused, selected, disabled. Run the showcase and try it by hand, with mouse and with keyboard only, at interface scales 1.0 and 2.0, in both presets. Use the `run` skill to launch it. A widget that has only been tested by unit tests is not done.

## Finish

Run the `astra-check` skill. If the widget completes a line in the parity checklist of `docs/hesiod-gui-reference.md`, say so in the commit message.
