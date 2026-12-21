---
name: astra-styling
description: How Astra's typed theming works and the rules for using it. Use when adding or changing a theme, palette tone, metric, typography role or widget style struct in astra-style, when a widget needs a colour or size, or when tempted to hard-code a visual value.
---

# Styling in Astra

Astra has no CSS, no selectors and no stylesheet parser, by design. The reference application styles Qt with a stylesheet template whose colour placeholders are substituted at runtime; Astra replaces that whole mechanism with typed values and plain functions. Do not reintroduce string-keyed styling in any form, including maps from names to colours as the primary interface.

## The three steps

```
Theme (anchors)  ──derive──►  Palette (tones)  ──resolve(state)──►  Widget style (concrete values)
```

1. **Theme.** A small struct: the anchor colours (background, surface, text, muted text, accent, border, canvas background), a dark/light flag, metrics and typography. This is what a user edits and what gets saved.
2. **Palette.** Every other tone, computed from the anchors by mixing two colours by a fraction: secondary surface, hover, pressed, disabled text, separator, status colours. Dark and light themes use different mixing rules. Computed once when the theme changes.
3. **Widget style.** One struct per widget, with a resolver: a function from palette, metrics and interaction state to the concrete values the widget paints with.

The anchor values and mixing fractions to match are in the Theme section of `docs/hesiod-gui-reference.md`.

## Rules

- **No literal looks outside `astra-style`.** A colour, size, radius, stroke width, duration or font in a widget is a bug, even as a default. If a value is missing, add it to the style struct.
- **Derive, do not enumerate.** A new tone is a mix of existing ones wherever possible. Add an anchor only when no derivation can produce the tone, because every anchor is something each theme author must choose.
- **Mix in one place.** Colour mixing lives in `astra-core`. Decide the mixing colour space once, document it there, and use that function everywhere, so derived tones match across the codebase.
- **State goes through the resolver.** Hover, pressed, focused, selected and disabled are inputs to the resolver. Widgets do not adjust colours themselves.
- **Both presets, always.** Any change to derivation is checked in the dark and the light preset. A tone that works by lightening in dark mode usually needs a different rule in light mode.
- **Contrast.** Text tones must stay readable against the surfaces they are used on in both presets. When adding a text or icon tone, check it against each surface it appears on.
- **Scale is not styling.** Metrics are logical pixels. Never multiply a metric by the scale factor; the renderer applies the scale. The interface scale is one global value and is not stored in any widget.
- **Overrides are typed.** Applications customise by replacing a resolver or setting fields on a style struct, for one widget, a subtree, or everything. The override API must not require knowing how the default was derived.

## The looks

`Theme::look` chooses between three: Astra's own, which is the default; the reference look, measured from Hesiod; and the editor look, specified in `docs/astra-terrain/tokens.json`. Resolvers branch on it and widgets do not. A change to one look must leave the pictures of the others as they are: compare screenshots from before and after with `tools/parity --tolerance 0`. Applications that draw parts of an editor themselves take the tones from `EditorTones::resolve`.

## Adding a style for a new widget

1. List what the widget draws and which of those vary with state.
2. Write the struct with one field per value. Name fields by role (`track`, `thumb`, `label`), not by colour.
3. Write the default resolver from the palette and metrics. Reuse existing tones before deriving new ones.
4. Add durations and easing for its transitions to the theme's motion metrics, not to the widget.
5. Add a snapshot test of the widget in every state, in both presets.

## Themes as data

A theme can be saved and loaded by an application. Loading must tolerate missing and unknown fields and out-of-range values by falling back to the preset, and must report that it did so, so a hand-edited theme never prevents the application from starting. Serialization sits behind an optional feature.

## Reference colours

Group and category accents in the reference application are generated from a hash of a name, mapped to a hue at fixed saturation and lightness, so that an unknown category still gets a stable, distinct colour. Offer the same facility as a function instead of asking applications to supply a colour table.
