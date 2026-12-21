---
name: astra-check
description: The checks that must pass before committing to Astra, and the commit conventions. Use before every commit, when CI fails, or when asked to verify the workspace.
---

# Checking and committing Astra changes

## The gate

Run these from the repository root. All must pass before a commit.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

Then confirm the build itself is quiet. Cargo's own manifest lints, such as unused dependencies, are warnings that the clippy command does not turn into errors:

```sh
cargo build --workspace --all-features 2>&1 | grep -c warning   # expect 0
```

GPU tests skip with a message when no adapter exists. Check the test output for "skipping GPU tests": a run that skipped them is not evidence about rendering. `ASTRA_REQUIRE_GPU=1` turns the skip into a failure.

If the change touched anything visible, also look at it. Passing tests do not show that something looks or feels right.

```sh
cargo run -p showcase                                   # in a window
cargo run -p showcase -- --screenshot /tmp/astra.png    # offscreen, then open the PNG
```

The GPU tests write their images to `target/tmp/astra-render-snapshots/`. If the change affects Astra Terrain, run `tools/parity` against `docs/astra-terrain/main.png` and report the before and after figures (see `docs/hesiod-gui-reference.md`, "Astra Terrain").

## When a check fails

- **Formatting.** Run `cargo fmt --all`. Do not hand-format around it.
- **Clippy or a warning.** Fix the cause. Add `#[allow(...)]` only with a comment saying why the lint is wrong here, and never at crate level to silence a class of warnings.
- **`missing_docs`.** Write the documentation. Say what the item is for and anything a caller could get wrong; do not restate the name.
- **Layering test.** The code is in the wrong crate, or an edge was added that the architecture does not allow. Use the `astra-architecture` skill. Do not edit the table to make the test pass.
- **Unused dependency.** Remove it. Dependencies are declared when first used.
- **A test you did not touch.** Find out why before changing it. Do not weaken, skip or delete a test to get a green run; if the test is wrong, say so and explain.

## What a change must include

- Tests for new behaviour, in the form the relevant skill describes.
- Documentation for every new public item.
- Updates to `docs/` and `PROJECT.md` when the change alters the architecture, completes a roadmap item, makes a decision, or resolves an open item.
- An update to `docs/hesiod-gui-reference.md` when you learned something new about the reference interface.

## Commits

Conventional Commits, with the crate's short name as an optional scope:

```
feat(render): instanced rounded rectangles with borders
fix(ui): release pointer capture when the widget is removed
perf(canvas): cull links by bounding box before tessellation
docs: record text stack decision
```

Types: `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `chore`, `ci`.

- One logical change per commit. The workspace builds and the gate passes at every commit.
- The subject says what changed; the body says why, when that is not obvious.
- A `perf` commit states the benchmark and the before and after numbers in its body.
- Do not commit generated output, build artifacts, or a checkout of any reference project.
- Commit and push only when the user asks. Never push to a remote or publish a crate on your own initiative.

## Reporting

After running the gate, report what ran and what it showed. If a check was skipped or could not run, say so. CI has been written but, as of M0, has never run, because the repository has no remote; local results are the only evidence until that changes.
