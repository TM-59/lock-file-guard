//! Ruby Bundler `Gemfile.lock`.
//!
//! Integrity is only expected when the lockfile has a `CHECKSUMS` section (Bundler 2.6+,
//! `bundle lock --add-checksums`); older lockfiles do not record hashes at all.

use std::collections::HashSet;

use crate::model::{Package, Source};

pub fn parse(text: &str) -> Result<Vec<Package>, String> {
    let mut checksums: Option<HashSet<String>> = None;
    let mut out = Vec::new();
    let mut section = "";
    let mut remote: Option<String> = None;
    let mut revision: Option<String> = None;
    let mut in_specs = false;
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if !line.starts_with(' ') {
            section = line.trim();
            remote = None;
            revision = None;
            in_specs = false;
            if section == "CHECKSUMS" {
                checksums.get_or_insert_with(HashSet::new);
            }
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let body = line.trim();
        if section == "CHECKSUMS" {
            // `  rake (13.0.6) sha256=...`; an entry without a hash has no "sha256=" part.
            if indent == 2
                && body.contains("sha256=")
                && let Some((spec, _)) = body.split_once(") ")
            {
                checksums
                    .get_or_insert_with(HashSet::new)
                    .insert(format!("{spec})"));
            }
            continue;
        }
        if !matches!(section, "GEM" | "GIT" | "PATH" | "PLUGIN SOURCE") {
            continue;
        }
        match indent {
            2 => {
                in_specs = body == "specs:";
                if let Some(v) = body.strip_prefix("remote: ") {
                    remote = Some(v.to_string());
                } else if let Some(v) = body.strip_prefix("revision: ") {
                    revision = Some(v.to_string());
                }
            }
            4 if in_specs => {
                let (name, version) = match body.split_once(" (") {
                    Some((n, v)) => (n, Some(v.trim_end_matches(')').to_string())),
                    None => (body, None),
                };
                let source = match (section, &remote) {
                    ("GEM", Some(r)) => Source::Registry {
                        url: Some(r.clone()),
                    },
                    ("GEM", None) => Source::Registry { url: None },
                    ("GIT", r) => Source::Git {
                        url: r.clone().unwrap_or_default(),
                        commit: revision.clone(),
                    },
                    _ => Source::Local,
                };
                let mut pkg = Package::new(name, version, source);
                pkg.line = i + 1;
                out.push(pkg);
            }
            _ => {} // dependency lines of a spec
        }
    }
    for pkg in &mut out {
        if let (Some(sums), Source::Registry { .. }) = (&checksums, &pkg.source) {
            pkg.integrity_expected = true;
            pkg.has_integrity = sums.contains(&format!(
                "{} ({})",
                pkg.name,
                pkg.version.as_deref().unwrap_or("")
            ));
        }
    }
    Ok(out)
}
