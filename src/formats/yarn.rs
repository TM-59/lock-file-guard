//! Yarn classic (v1) `yarn.lock`. Yarn 2+ (Berry) lockfiles are rejected with a clear error.

use super::npm;
use crate::model::{Package, Source, is_full_commit};

pub fn parse(text: &str) -> Result<Vec<Package>, String> {
    if text.lines().any(|l| l.starts_with("__metadata:")) {
        return Err("Yarn 2+ (Berry) lockfiles are not supported yet".into());
    }
    let mut out = Vec::new();
    let mut current: Option<Entry> = None;
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if !line.starts_with(' ') {
            if let Some(e) = current.take() {
                out.push(e.finish());
            }
            current = Some(Entry::new(line, i + 1));
            continue;
        }
        // Only direct fields (two-space indent) matter; deeper lines are dependency lists.
        let Some(field) = line.strip_prefix("  ").filter(|l| !l.starts_with(' ')) else {
            continue;
        };
        if let (Some(e), Some((key, value))) = (current.as_mut(), field.split_once(' ')) {
            let value = value.trim().trim_matches('"').to_string();
            match key.trim_matches('"') {
                "version" => e.version = Some(value),
                "resolved" => e.resolved = Some(value),
                "integrity" => e.integrity = true,
                _ => {}
            }
        }
    }
    if let Some(e) = current.take() {
        out.push(e.finish());
    }
    Ok(out)
}

struct Entry {
    name: String,
    line: usize,
    version: Option<String>,
    resolved: Option<String>,
    integrity: bool,
}

impl Entry {
    fn new(header: &str, line: usize) -> Self {
        // `"@scope/name@^1.0.0", "@scope/name@^1.2.0":` -> `@scope/name`
        let first = header
            .trim_end_matches(':')
            .split(',')
            .next()
            .unwrap_or_default()
            .trim()
            .trim_matches('"');
        let name = match first.get(1..).and_then(|rest| rest.find('@')) {
            Some(i) => &first[..i + 1],
            None => first,
        };
        Entry {
            name: name.to_string(),
            line,
            version: None,
            resolved: None,
            integrity: false,
        }
    }

    fn finish(self) -> Package {
        let source = match &self.resolved {
            Some(r) => npm::classify(Some(r)),
            None => Source::Local, // workspace, link: and file: entries have no "resolved"
        };
        // Older Yarn records only a SHA-1 of the tarball as the URL fragment.
        let fragment_hash = matches!(source, Source::Registry { .. } | Source::Url { .. })
            && self
                .resolved
                .as_deref()
                .and_then(|r| r.split_once('#'))
                .is_some_and(|(_, h)| is_full_commit(h));
        let source = match source {
            Source::Registry { url: Some(u) } => Source::Registry {
                url: Some(strip_fragment(&u)),
            },
            Source::Url { url } => Source::Url {
                url: strip_fragment(&url),
            },
            other => other,
        };
        let mut pkg = Package::new(self.name, self.version, source);
        pkg.line = self.line;
        pkg.has_integrity = self.integrity || fragment_hash;
        pkg.integrity_expected = matches!(pkg.source, Source::Registry { .. } | Source::Url { .. });
        pkg
    }
}

fn strip_fragment(url: &str) -> String {
    url.split('#').next().unwrap_or(url).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_headers() {
        assert_eq!(
            Entry::new("\"@babel/core@^7.0.0\", \"@babel/core@^7.1.0\":", 1).name,
            "@babel/core"
        );
        assert_eq!(Entry::new("left-pad@^1.3.0:", 1).name, "left-pad");
    }
}
