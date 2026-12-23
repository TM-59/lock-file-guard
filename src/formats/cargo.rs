//! Rust `Cargo.lock` (versions 1 to 4).

use toml::Value;

use super::split_fragment;
use crate::model::{Package, Source, line_of};

pub fn parse(text: &str) -> Result<Vec<Package>, String> {
    let root: toml::Table = text.parse().map_err(|e| format!("invalid TOML: {e}"))?;
    // Version 1 lockfiles keep checksums in a [metadata] table instead of on each package.
    let metadata = root.get("metadata").and_then(Value::as_table);
    let mut out = Vec::new();
    for entry in root
        .get("package")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(name) = entry.get("name").and_then(Value::as_str) else {
            continue;
        };
        let version = entry.get("version").and_then(Value::as_str);
        let source = classify(entry.get("source").and_then(Value::as_str));
        let mut pkg = Package::new(name, version.map(str::to_string), source);
        pkg.line = match version {
            Some(v) => line_of(text, &format!("name = \"{name}\"\nversion = \"{v}\"")),
            None => line_of(text, &format!("name = \"{name}\"")),
        };
        let in_metadata = metadata.is_some_and(|m| {
            let prefix = format!("checksum {name} {} (", version.unwrap_or_default());
            m.keys().any(|k| k.starts_with(&prefix))
        });
        pkg.has_integrity = entry.get("checksum").and_then(Value::as_str).is_some() || in_metadata;
        pkg.integrity_expected = matches!(pkg.source, Source::Registry { .. });
        out.push(pkg);
    }
    Ok(out)
}

fn classify(source: Option<&str>) -> Source {
    let Some(s) = source else {
        return Source::Local; // workspace member or path dependency
    };
    if let Some(url) = s
        .strip_prefix("registry+")
        .or_else(|| s.strip_prefix("sparse+"))
    {
        return Source::Registry {
            url: Some(url.to_string()),
        };
    }
    if let Some(rest) = s.strip_prefix("git+") {
        let (url, commit) = split_fragment(rest);
        return Source::Git { url, commit };
    }
    Source::Url { url: s.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_sources() {
        assert_eq!(classify(None), Source::Local);
        assert_eq!(
            classify(Some("sparse+https://index.crates.io/")),
            Source::Registry {
                url: Some("https://index.crates.io/".into())
            }
        );
        assert_eq!(
            classify(Some("git+https://github.com/o/r?branch=main#0123")),
            Source::Git {
                url: "https://github.com/o/r?branch=main".into(),
                commit: Some("0123".into())
            }
        );
    }
}
