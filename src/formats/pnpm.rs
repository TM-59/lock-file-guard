//! pnpm `pnpm-lock.yaml`, lockfile versions 6.x and 9.x.
//!
//! Only `packages:` is read: it holds one entry per downloaded package with its `resolution`.
//! `snapshots:` (9.x) repeats the same packages per peer combination, and `importers:` lists the
//! project's own manifests.

use std::collections::HashSet;

use saphyr::{LoadableYamlNode, MarkedYaml, SafelyIndex, Scalar, YamlData};

use super::npm;
use crate::model::{Package, Source};

pub fn parse(text: &str) -> Result<Vec<Package>, String> {
    let documents = MarkedYaml::load_from_str(text).map_err(|e| format!("invalid YAML: {e}"))?;
    if documents.is_empty() {
        return Err("no lockfileVersion found".into());
    }
    let mut out = Vec::new();
    for document in &documents {
        check_version(document)?;
        let Some(packages) = document.get("packages") else {
            continue; // a project without dependencies
        };
        let entries = packages
            .data
            .as_mapping()
            .ok_or("\"packages\" is not a mapping")?;
        let mut seen = HashSet::new();
        for (key, entry) in entries {
            let spec = key.data.as_str().ok_or("a package key is not a string")?;
            // 6.x locks one entry per peer combination: `/name@1.0.0(peer@2.0.0)`.
            let spec = spec.split('(').next().unwrap_or(spec);
            let pkg = entry_to_package(spec, entry, key.span.start.line());
            // Entries that differ only in their peers are reported once, any other difference is kept.
            if seen.insert(Package {
                line: 0,
                ..pkg.clone()
            }) {
                out.push(pkg);
            }
        }
    }
    Ok(out)
}

fn check_version(document: &MarkedYaml) -> Result<(), String> {
    let version = document
        .get("lockfileVersion")
        .and_then(scalar)
        .ok_or("no lockfileVersion found")?;
    match version.split('.').next() {
        Some("6" | "9") => Ok(()),
        _ => Err(format!(
            "pnpm lockfileVersion {version} is not supported (supported: 6.x and 9.x)"
        )),
    }
}

fn entry_to_package(spec: &str, entry: &MarkedYaml, line: usize) -> Package {
    let field = |key: &str| entry.get(key).and_then(scalar);
    let resolution = |key: &str| entry.get("resolution")?.get(key).and_then(scalar);

    let spec = spec.strip_prefix('/').unwrap_or(spec);
    // `name@version`; the name of a scoped package starts with its own `@`.
    let (key_name, key_version) = match spec.get(1..).and_then(|rest| rest.find('@')) {
        Some(i) => (&spec[..i + 1], Some(&spec[i + 2..])),
        None => (spec, None),
    };
    let name = field("name").unwrap_or_else(|| key_name.to_string());
    // For anything but a registry package the key holds the URL and the entry holds the version.
    let version = field("version").or_else(|| {
        key_version
            .filter(|v| !v.contains([':', '/']))
            .map(str::to_string)
    });
    let source = match resolution("type").as_deref() {
        Some("directory") => Source::Local,
        Some("git") => Source::Git {
            url: resolution("repo").unwrap_or_default(),
            commit: resolution("commit"),
        },
        _ => npm::classify(resolution("tarball").as_deref()),
    };

    let mut pkg = Package::new(name, version, source);
    pkg.line = line;
    pkg.has_integrity = resolution("integrity").is_some();
    // A tarball of a git host is pinned by its commit; pnpm 8 to 10 record no hash for it.
    pkg.integrity_expected = matches!(pkg.source, Source::Registry { .. } | Source::Url { .. });
    pkg.has_install_script = entry
        .get("requiresBuild")
        .and_then(|v| v.data.as_bool())
        .unwrap_or(false);
    pkg
}

/// The text of a scalar. An unquoted version such as `6.0` is a number in YAML.
fn scalar(node: &MarkedYaml) -> Option<String> {
    match &node.data {
        YamlData::Value(Scalar::String(s)) => Some(s.to_string()),
        YamlData::Value(Scalar::Integer(n)) => Some(n.to_string()),
        YamlData::Value(Scalar::FloatingPoint(n)) => Some(format!("{:?}", n.into_inner())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peer_variants_are_merged_only_when_they_agree() {
        let text = "lockfileVersion: '6.0'\npackages:\n\
            \x20 /a@1.0.0(p@1.0.0):\n    resolution: {integrity: sha512-x}\n\
            \x20 /a@1.0.0(p@2.0.0):\n    resolution: {integrity: sha512-x}\n\
            \x20 /a@1.0.0(p@3.0.0):\n    resolution: {tarball: 'https://example.com/a.tgz'}\n";
        let found = parse(text).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[1].line, 7);
        assert_eq!(
            found[1].source,
            Source::Url {
                url: "https://example.com/a.tgz".into()
            }
        );
    }

    #[test]
    fn every_document_is_read() {
        let one = "lockfileVersion: '9.0'\npackages:\n  a@1.0.0:\n    resolution: {}\n";
        let two = "lockfileVersion: 9.0\npackages:\n  b@2.0.0:\n    resolution: {}\n";
        let found = parse(&format!("{one}---\n{two}")).unwrap();
        let names: Vec<_> = found.iter().map(Package::display).collect();
        assert_eq!(names, ["a@1.0.0", "b@2.0.0"]);
    }

    #[test]
    fn unsupported_and_broken_files_are_errors() {
        for text in [
            "",
            "packages: {}",
            "lockfileVersion: 5.4\n",
            "lockfileVersion: '10.0'\n",
            "lockfileVersion: '9.0'\npackages: [a]\n",
            "a: [",
        ] {
            assert!(parse(text).is_err(), "{text:?}");
        }
        assert_eq!(parse("lockfileVersion: '9.0'\n"), Ok(Vec::new()));
    }
}
