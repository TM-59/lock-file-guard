//! Python `poetry.lock` (lock format 1.x and 2.x).

use toml::Value;

use crate::model::{Package, Source, line_of};

pub fn parse(text: &str) -> Result<Vec<Package>, String> {
    let root: toml::Table = text.parse().map_err(|e| format!("invalid TOML: {e}"))?;
    // Lock format 1.x keeps file hashes in [metadata.files], keyed by package name.
    let metadata_files = root
        .get("metadata")
        .and_then(|m| m.get("files"))
        .and_then(Value::as_table);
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
        let files = entry.get("files").and_then(Value::as_array).or_else(|| {
            metadata_files.and_then(|m| {
                m.get(name)
                    .or_else(|| m.get(&normalize(name)))
                    .and_then(Value::as_array)
            })
        });
        let files: Vec<&Value> = files.into_iter().flatten().collect();
        pkg.integrity_expected = matches!(pkg.source, Source::Registry { .. } | Source::Url { .. });
        pkg.has_integrity = !files.is_empty()
            && files.iter().all(|f| {
                f.get("hash")
                    .and_then(Value::as_str)
                    .is_some_and(|h| !h.is_empty())
            });
        out.push(pkg);
    }
    Ok(out)
}

/// PEP 503 name normalization (lowercase, runs of `-`, `_` and `.` become `-`).
fn normalize(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut sep = false;
    for c in name.chars() {
        if matches!(c, '-' | '_' | '.') {
            sep = true;
        } else {
            if sep && !out.is_empty() {
                out.push('-');
            }
            sep = false;
            out.extend(c.to_lowercase());
        }
    }
    out
}

fn classify(source: Option<&toml::Table>) -> Source {
    let Some(s) = source else {
        return Source::Registry { url: None }; // the default index (PyPI)
    };
    let get = |k: &str| s.get(k).and_then(Value::as_str);
    let url = get("url").unwrap_or_default().to_string();
    match get("type").unwrap_or_default() {
        "git" => Source::Git {
            url,
            commit: get("resolved_reference").map(str::to_string),
        },
        "url" => Source::Url { url },
        "legacy" => Source::Registry { url: Some(url) },
        _ => Source::Local, // file, directory
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_names() {
        assert_eq!(normalize("Foo_Bar.baz"), "foo-bar-baz");
        assert_eq!(normalize("a--b"), "a-b");
    }
}
