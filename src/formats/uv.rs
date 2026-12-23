//! Python `uv.lock`.

use toml::Value;

use super::split_fragment;
use crate::model::{Package, Source, line_of};

pub fn parse(text: &str) -> Result<Vec<Package>, String> {
    let root: toml::Table = text.parse().map_err(|e| format!("invalid TOML: {e}"))?;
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
        let source = classify(entry.get("source").and_then(Value::as_table));
        let mut pkg = Package::new(name, version.map(str::to_string), source);
        pkg.line = match version {
            Some(v) => line_of(text, &format!("name = \"{name}\"\nversion = \"{v}\"")),
            None => line_of(text, &format!("name = \"{name}\"")),
        };
        // Every downloadable artifact (sdist and wheels) should carry a hash.
        let artifacts: Vec<&toml::Table> = entry
            .get("sdist")
            .and_then(Value::as_table)
            .into_iter()
            .chain(
                entry
                    .get("wheels")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_table),
            )
            .collect();
        pkg.extra_urls = artifacts
            .iter()
            .filter_map(|a| a.get("url").and_then(Value::as_str))
            .map(str::to_string)
            .collect();
        pkg.integrity_expected = matches!(pkg.source, Source::Registry { .. } | Source::Url { .. });
        pkg.has_integrity = !artifacts.is_empty()
            && artifacts
                .iter()
                .all(|a| a.get("hash").and_then(Value::as_str).is_some());
        out.push(pkg);
    }
    Ok(out)
}

fn classify(source: Option<&toml::Table>) -> Source {
    let Some(s) = source else {
        return Source::Local;
    };
    let get = |k: &str| s.get(k).and_then(Value::as_str);
    if let Some(url) = get("registry") {
        return Source::Registry {
            url: Some(url.to_string()),
        };
    }
    if let Some(spec) = get("git") {
        let (url, commit) = split_fragment(spec);
        return Source::Git { url, commit };
    }
    if let Some(url) = get("url") {
        return Source::Url {
            url: url.to_string(),
        };
    }
    Source::Local // path, directory, editable, virtual
}
