# Astra

A performance-first, fully typed, native GUI library for Rust, for Windows, macOS and Linux. Interfaces and their styling are written in Rust; there is no CSS, markup or web view.

**Status: scaffold.** The crate layers exist and compile. Nothing renders yet. See [PROJECT.md](PROJECT.md) for the goals and the roadmap.

## Layout

| Path | Contents |
|---|---|
| `crates/astra` | The facade crate applications depend on |
| `crates/astra-*` | One crate per layer; see [docs/architecture.md](docs/architecture.md) |
| `apps/showcase` | The demo application |
| `docs/` | Architecture and the [Hesiod GUI reference](docs/hesiod-gui-reference.md) that defines the parity target |
| `.claude/skills/` | Working rules for AI-assisted development |

## Build

Requires a stable Rust toolchain; `rust-toolchain.toml` selects it.

```sh
cargo test --workspace
cargo run -p showcase
```

Before committing:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT licence](LICENSE-MIT), at your option.
