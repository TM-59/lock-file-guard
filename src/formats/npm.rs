//! npm `package-lock.json` / `npm-shrinkwrap.json`, lockfile versions 1, 2 and 3.

use serde_json::{Map, Value};

use super::split_fragment;
use crate::model::{Package, Source, line_of};

pub fn parse(text: &str) -> Result<Vec<Package>, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| format!("invalid JSON: {e}"))?;
    let mut out = Vec::new();
    if let Some(packages) = root.get("packages").and_then(Value::as_object) {
        for (key, entry) in packages {
            if key.is_empty() {
                continue; // the project itself
            }
            let name = entry
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| package_name_from_key(key));
            let line = line_of(text, &format!("\"{key}\":"));
            if let Some(pkg) = entry_to_package(name, entry, line) {
                out.push(pkg);
            }
        }
    } else if let Some(deps) = root.get("dependencies").and_then(Value::as_object) {
        walk_v1(text, deps, &mut out);
    } else {
        return Err("neither \"packages\" nor \"dependencies\" found".into());
    }
    Ok(out)
}

fn walk_v1(text: &str, deps: &Map<String, Value>, out: &mut Vec<Package>) {
    for (name, entry) in deps {
        let line = line_of(text, &format!("\"{name}\": {{"));
        if let Some(pkg) = entry_to_package(name.clone(), entry, line) {
            out.push(pkg);
        }
        if let Some(children) = entry.get("dependencies").and_then(Value::as_object) {
            walk_v1(text, children, out);
        }
    }
}

fn package_name_from_key(key: &str) -> String {
    match key.rfind("node_modules/") {
        Some(i) => key[i + "node_modules/".len()..].to_string(),
        None => key.to_string(),
    }
}

fn entry_to_package(name: String, entry: &Value, line: usize) -> Option<Package> {
    let flag = |k: &str| entry.get(k).and_then(Value::as_bool).unwrap_or(false);
    if flag("inBundle") || flag("bundled") {
        // Shipped inside the parent's tarball, which is covered by the parent's integrity.
        return None;
    }
    let version = entry.get("version").and_then(Value::as_str);
    let resolved = entry.get("resolved").and_then(Value::as_str).or_else(|| {
        // Lockfile v1 stores git and file specs in "version" without "resolved".
        version.filter(|v| looks_like_spec(v))
    });
    let source = if flag("link") {
        Source::Local
    } else {
        classify(resolved)
    };
    let mut pkg = Package::new(
        name,
        version.filter(|v| !looks_like_spec(v)).map(str::to_string),
        source,
    );
    pkg.line = line;
    pkg.has_integrity = entry.get("integrity").and_then(Value::as_str).is_some();
    // npm records integrity for registry and remote tarballs, not for git or local sources.
    pkg.integrity_expected = matches!(pkg.source, Source::Registry { .. } | Source::Url { .. });
    pkg.has_install_script = flag("hasInstallScript");
    Some(pkg)
}

fn looks_like_spec(v: &str) -> bool {
    v.contains(':') || v.contains('/')
}

pub(crate) fn classify(resolved: Option<&str>) -> Source {
    let Some(r) = resolved else {
        return Source::Registry { url: None };
    };
    if r.starts_with("file:") || r.starts_with("link:") {
        return Source::Local;
    }
    let is_git = r.starts_with("git+")
        || r.starts_with("git://")
        || ["github:", "gitlab:", "bitbucket:", "gist:"]
            .iter()
            .any(|p| r.starts_with(p));
    if is_git {
        let (url, commit) = split_fragment(r);
        return Source::Git { url, commit };
    }
    if let Some((repo, git_ref)) = r
        .strip_prefix("https://codeload.github.com/")
        .and_then(|rest| rest.split_once("/tar.gz/"))
    {
        // GitHub tarball of a git ref, as written by Yarn classic for `github:` dependencies.
        return Source::Git {
            url: format!("https://github.com/{repo}"),
            commit: Some(git_ref.to_string()),
        };
    }
    if (r.starts_with("https://") || r.starts_with("http://")) && r.contains("/-/") {
        // Registry tarball layout: <registry>/<name>/-/<name>-<version>.tgz
        return Source::Registry {
            url: Some(r.to_string()),
        };
    }
    Source::Url { url: r.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_resolved_values() {
        assert_eq!(
            classify(Some("https://registry.npmjs.org/a/-/a-1.0.0.tgz")),
            Source::Registry {
                url: Some("https://registry.npmjs.org/a/-/a-1.0.0.tgz".into())
            }
        );
        assert_eq!(
            classify(Some("git+ssh://git@github.com/o/r.git#abc")),
            Source::Git {
                url: "git+ssh://git@github.com/o/r.git".into(),
                commit: Some("abc".into())
            }
        );
        assert_eq!(
            classify(Some("https://example.com/x.tgz")),
            Source::Url {
                url: "https://example.com/x.tgz".into()
            }
        );
        assert_eq!(
            classify(Some("https://codeload.github.com/o/r/tar.gz/main")),
            Source::Git {
                url: "https://github.com/o/r".into(),
                commit: Some("main".into())
            }
        );
        assert_eq!(classify(Some("file:../x")), Source::Local);
        assert_eq!(classify(None), Source::Registry { url: None });
    }

    #[test]
    fn name_from_nested_key() {
        assert_eq!(
            package_name_from_key("node_modules/a/node_modules/@s/b"),
            "@s/b"
        );
    }
}
