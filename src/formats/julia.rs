//! Julia `Manifest.toml` (manifest format 1.0 and 2.0).

use toml::Value;

use crate::model::{Package, Source, line_of};

pub fn parse(text: &str) -> Result<Vec<Package>, String> {
    let root: toml::Table = text.parse().map_err(|e| format!("invalid TOML: {e}"))?;
    let v2 = root.contains_key("manifest_format");
    let deps: &toml::Table = if v2 {
        match root.get("deps").and_then(Value::as_table) {
            Some(d) => d,
            None => return Ok(Vec::new()),
        }
    } else {
        &root
    };
    let mut out = Vec::new();
    for (name, entries) in deps {
        let Some(entries) = entries.as_array() else {
            continue;
        };
        let header = if v2 {
            format!("[[deps.{name}]]")
        } else {
            format!("[[{name}]]")
        };
        for entry in entries {
            let get = |k: &str| entry.get(k).and_then(Value::as_str);
            let tree = get("git-tree-sha1");
            let source = if get("path").is_some() {
                Source::Local
            } else if let Some(url) = get("repo-url") {
                // Pkg verifies the tree hash, so it pins the content like a commit does.
                Source::Git {
                    url: url.to_string(),
                    commit: tree.map(str::to_string),
                }
            } else if tree.is_some() {
                Source::Registry { url: None }
            } else {
                Source::Local // standard library
            };
            let mut pkg = Package::new(name.clone(), get("version").map(str::to_string), source);
            pkg.line = line_of(text, &header);
            pkg.has_integrity = tree.is_some();
            pkg.integrity_expected = matches!(pkg.source, Source::Registry { .. });
            out.push(pkg);
        }
    }
    Ok(out)
}
