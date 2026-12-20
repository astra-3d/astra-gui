---
name: astra-clean-room
description: Rules for using Hesiod, GNodeGUI, Meta, MetaUI, QTerrainRenderer or HighMap as a reference without contaminating Astra's licence. Use before opening any of those repositories, when writing or updating docs/hesiod-gui-reference.md, when matching Hesiod's look or behaviour, and when adding icons, fonts or other assets.
---

# Clean-room rules for Astra

Astra is licensed `MIT OR Apache-2.0`. The interface it is modelled on is not:

| Project | Licence |
|---|---|
| Hesiod | GPL-3.0 |
| QTerrainRenderer | GPL-3.0 |
| GNodeGUI, Meta and MetaUI, HighMap | LGPL-2.1 |
| GNode | LGPL-3.0 |

Code derived from those projects would have to carry their licence, which would make Astra unusable for most of the applications it is meant for. So Astra reproduces what the interface does and how it looks, and takes nothing of how it is written. This is an engineering practice, not legal advice, and it is only as good as how consistently it is followed.

## What is allowed

- Reading their README, documentation and file layout to understand what features exist.
- Running the application and observing it: layout, spacing, states, timing, behaviour at edges.
- Reading a definition to learn a fact: a colour value, a measurement, a range, the name of a feature, the order of a sequence of events.
- Writing down, in your own words, what the interface does. Recording colours and measurements as data in `docs/hesiod-gui-reference.md`.
- Designing Astra's API and implementation from that description.

## What is not allowed

- Copying any of their source into this repository, whether code, comments, stylesheet text, shaders or build scripts.
- Translating their code to Rust. Porting a function line by line is copying, whatever the language.
- Mirroring their internal structure: the same class breakdown, function sequence, or field-by-field copy of a struct with the names changed. Design each Astra type from what Astra needs.
- Copying their assets: icons, images, fonts, example files, documentation text.
- Pasting their code into a prompt, a comment, a commit message, an issue or a doc here, even as a "reference to rewrite later".
- Keeping a checkout of any of these projects inside this repository, including as a submodule or under an ignored directory.

## How to consult them

1. Decide the question first, as a question about behaviour: "what happens when a link is dropped on empty canvas?", not "how is the drop handler written?".
2. Prefer observing the running application. Read source only when observation cannot answer, and then read as little as answers the question.
3. Write the answer into `docs/hesiod-gui-reference.md` as a behavioural statement, marked *(read)* or *(inferred)* as that document defines, and note the commit it was observed at.
4. Close the source. Implement from the reference document, not from the source.

If you notice that something you wrote follows their code closely, stop, delete it, describe the behaviour in the reference document, and implement again from that description.

## Screenshots and visual comparison

Matching Hesiod's look is measured with `tools/parity` against reference captures (see "Visual parity" in `docs/hesiod-gui-reference.md`).

- Captures of Hesiod stay outside the repository, for example in a scratch directory. Pass their paths to the tool. Never commit them, and never add them to test fixtures.
- Measuring a capture (positions, sizes, colours) and recording the numbers in the reference document is allowed; that is observation.
- Record which capture a measurement came from, with its date or Hesiod commit, so it can be redone when the reference changes.

## Icons and other assets

Hesiod ships its own SVG icons. Do not take them from Hesiod's repository, even where they look generic.

- Use an icon set under a permissive licence, obtained from its own upstream source. Hesiod's icon names appear to follow Material Symbols, which is Apache-2.0 upstream; verify the licence at the source before adding any.
- Record each third-party asset set, its source and its licence in a notices file, and keep the licence text alongside the assets.
- Small glyphs such as caption buttons, chevrons and close marks are drawn as vector shapes in code. Design them yourself.
- The same applies to fonts, images, colour gradients and example content. The showcase uses original stand-in content.

## Third-party Rust code

The rule is the same in the other direction: any crate or snippet added to Astra must have a licence compatible with `MIT OR Apache-2.0`. Check before adding, and never paste code from a project whose licence you have not read.

## When unsure

Leave it out and ask the user. A missing feature is easy to add later; a licence problem in the history is not easy to remove.
