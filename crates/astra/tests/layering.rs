//! Enforces the crate layering described in `docs/architecture.md`.
//!
//! Each crate may depend only on the crates listed for it in [`ALLOWED`]. The test reads
//! every manifest under `crates/` and fails on an edge that is not in the table, or on a
//! crate that is missing from it. To change the layering, change this table and the
//! architecture document together.

use std::fs;
use std::path::Path;

const FOUNDATION: &[&str] = &["astra-core"];
const UI: &[&str] = &[
    "astra-core",
    "astra-reactive",
    "astra-style",
    "astra-layout",
    "astra-text",
    "astra-render",
];
const WIDGETS: &[&str] = &[
    "astra-core",
    "astra-reactive",
    "astra-style",
    "astra-layout",
    "astra-text",
    "astra-render",
    "astra-ui",
];
const CANVAS: &[&str] = &[
    "astra-core",
    "astra-reactive",
    "astra-style",
    "astra-layout",
    "astra-text",
    "astra-render",
    "astra-ui",
    "astra-widgets",
];
const NODEGRAPH: &[&str] = &[
    "astra-core",
    "astra-reactive",
    "astra-style",
    "astra-layout",
    "astra-text",
    "astra-render",
    "astra-ui",
    "astra-widgets",
    "astra-canvas",
];
const FACADE: &[&str] = &[
    "astra-core",
    "astra-reactive",
    "astra-style",
    "astra-layout",
    "astra-text",
    "astra-render",
    "astra-platform",
    "astra-ui",
    "astra-widgets",
    "astra-canvas",
    "astra-nodegraph",
    "astra-viewport",
];

/// Crate name, then the workspace crates it is allowed to depend on.
const ALLOWED: &[(&str, &[&str])] = &[
    ("astra-core", &[]),
    ("astra-reactive", FOUNDATION),
    ("astra-style", FOUNDATION),
    ("astra-layout", FOUNDATION),
    ("astra-text", FOUNDATION),
    ("astra-platform", FOUNDATION),
    ("astra-render", &["astra-core", "astra-text"]),
    ("astra-ui", UI),
    ("astra-widgets", WIDGETS),
    ("astra-canvas", CANVAS),
    ("astra-nodegraph", NODEGRAPH),
    // The viewport sits beside the widget set, not on top of it.
    ("astra-viewport", WIDGETS),
    ("astra", FACADE),
];

/// Returns the workspace crates named in any dependency table of a manifest.
fn workspace_dependencies(manifest: &str) -> Vec<String> {
    let mut in_dependency_table = false;
    let mut found = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            let header = line.trim_matches(['[', ']']);
            in_dependency_table = header.ends_with("dependencies");
            // `[dependencies.astra-core]` names the dependency in the header itself.
            if let Some((table, name)) = header.rsplit_once('.')
                && table.ends_with("dependencies")
                && name.starts_with("astra")
            {
                found.push(name.to_owned());
            }
            continue;
        }
        if !in_dependency_table || !line.starts_with("astra") {
            continue;
        }
        let name: String = line
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        found.push(name);
    }
    found
}

#[test]
fn crates_only_depend_on_the_layers_below_them() {
    let crates_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut violations = Vec::new();
    let mut seen = Vec::new();

    for entry in fs::read_dir(&crates_dir).expect("crates directory is readable") {
        let dir = entry.expect("directory entry is readable").path();
        let manifest_path = dir.join("Cargo.toml");
        if !manifest_path.is_file() {
            continue;
        }
        let name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .expect("crate directory has a UTF-8 name")
            .to_owned();
        let manifest = fs::read_to_string(&manifest_path).expect("manifest is readable");

        match ALLOWED.iter().find(|(krate, _)| *krate == name) {
            None => violations.push(format!("{name} is not registered in the layering table")),
            Some((_, allowed)) => {
                for dependency in workspace_dependencies(&manifest) {
                    if !allowed.contains(&dependency.as_str()) {
                        violations.push(format!("{name} must not depend on {dependency}"));
                    }
                }
            }
        }
        seen.push(name);
    }

    for (krate, _) in ALLOWED {
        if !seen.iter().any(|name| name == krate) {
            violations.push(format!(
                "{krate} is in the layering table but has no directory"
            ));
        }
    }

    assert!(
        violations.is_empty(),
        "layering violations:\n{}",
        violations.join("\n")
    );
}

#[test]
fn dependency_parser_reads_every_table_kind() {
    let manifest = "\
[package]
name = \"astra-example\"

[dependencies]
astra-core.workspace = true
astra-text = { workspace = true, optional = true }
other = \"1\"

[target.'cfg(windows)'.dependencies]
astra-platform.workspace = true

[dev-dependencies]
astra-ui.workspace = true

[dependencies.astra-render]
workspace = true

[features]
astra-fake = []
";
    assert_eq!(
        workspace_dependencies(manifest),
        [
            "astra-core",
            "astra-text",
            "astra-platform",
            "astra-ui",
            "astra-render"
        ]
    );
}
