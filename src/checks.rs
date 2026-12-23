//! The rules and the checker that applies them to a parsed lockfile.

use crate::model::{Lockfile, Package, Source, is_full_commit};

/// Severity of a finding, ordered from least to most severe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Note,
    Warning,
    Error,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Note => "note",
            Level::Warning => "warning",
            Level::Error => "error",
        }
    }
}

/// A rule with a stable identifier.
#[derive(Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: &'static str,
    pub name: &'static str,
    pub short: &'static str,
    pub help: &'static str,
    pub level: Level,
}

pub const UNTRUSTED_SOURCE: Rule = Rule {
    id: "LFG001",
    name: "untrusted-source",
    short: "Dependency resolved from a source that is not in the allowlist",
    help: "The entry is fetched from a git repository, an arbitrary URL or a registry that is not allowed. \
           Replace it with a package from an allowed registry, or add the source with --allow-source if it is trusted.",
    level: Level::Warning,
};

pub const INSECURE_TRANSPORT: Rule = Rule {
    id: "LFG002",
    name: "insecure-transport",
    short: "Dependency is fetched over an unencrypted protocol",
    help: "http:// and git:// can be modified in transit. Use https:// (or ssh for git).",
    level: Level::Error,
};

pub const MISSING_INTEGRITY: Rule = Rule {
    id: "LFG003",
    name: "missing-integrity",
    short: "Dependency has no integrity hash in the lockfile",
    help: "Without a hash, a changed artifact is installed silently. Regenerate the lockfile with a package manager \
           version that records hashes, and make sure the entry is not hand-edited.",
    level: Level::Error,
};

pub const UNPINNED_GIT: Rule = Rule {
    id: "LFG004",
    name: "unpinned-git",
    short: "Git dependency is not pinned to a full commit hash",
    help: "A branch, tag or short hash can be moved to different code. Pin the dependency to a full commit hash.",
    level: Level::Error,
};

pub const INSTALL_SCRIPT: Rule = Rule {
    id: "LFG005",
    name: "install-script",
    short: "Dependency runs a script at install time",
    help: "Install scripts run with your user's permissions during installation. Review the package, or install with \
           scripts disabled (for npm: --ignore-scripts) and allow only the packages that need them.",
    level: Level::Note,
};

/// All rules, in identifier order.
pub const RULES: [&Rule; 5] = [
    &UNTRUSTED_SOURCE,
    &INSECURE_TRANSPORT,
    &MISSING_INTEGRITY,
    &UNPINNED_GIT,
    &INSTALL_SCRIPT,
];

/// Default allowed source prefixes: the public registries of each supported ecosystem.
pub const DEFAULT_ALLOWED_SOURCES: [&str; 8] = [
    "https://registry.npmjs.org/",
    "https://registry.yarnpkg.com/",
    "https://index.crates.io/",
    "https://github.com/rust-lang/crates.io-index",
    "https://pypi.org/simple",
    "https://files.pythonhosted.org/",
    "https://rubygems.org/",
    "https://repo.hex.pm/",
];

#[derive(Debug, Clone)]
pub struct Config {
    /// URL prefixes that are trusted sources. Matching is a plain prefix comparison.
    pub allowed_sources: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            allowed_sources: DEFAULT_ALLOWED_SOURCES
                .iter()
                .map(|s| s.to_string())
                .collect(),
        }
    }
}

impl Config {
    fn is_allowed(&self, url: &str) -> bool {
        let bare = url.strip_prefix("git+").unwrap_or(url);
        self.allowed_sources
            .iter()
            .any(|p| url.starts_with(p.as_str()) || bare.starts_with(p.as_str()))
    }
}

/// One problem found in a lockfile.
#[derive(Debug, Clone)]
pub struct Finding {
    pub rule: &'static Rule,
    pub path: String,
    pub line: usize,
    pub package: String,
    pub message: String,
}

/// Applies every rule to every package in `lockfile`.
pub fn check(lockfile: &Lockfile, config: &Config) -> Vec<Finding> {
    let path = lockfile.path.to_string_lossy().replace('\\', "/");
    let mut out = Vec::new();
    for pkg in &lockfile.packages {
        let mut add = |rule: &'static Rule, message: String| {
            out.push(Finding {
                rule,
                path: path.clone(),
                line: pkg.line,
                package: pkg.display(),
                message,
            })
        };
        if let Some(msg) = untrusted(pkg, config) {
            add(&UNTRUSTED_SOURCE, msg);
        }
        for url in urls(pkg) {
            if is_insecure(url) {
                add(
                    &INSECURE_TRANSPORT,
                    format!(
                        "{} is fetched over an insecure protocol: {url}",
                        pkg.display()
                    ),
                );
            }
        }
        if pkg.integrity_expected && !pkg.has_integrity {
            add(
                &MISSING_INTEGRITY,
                format!("{} has no integrity hash", pkg.display()),
            );
        }
        if let Source::Git { url, commit } = &pkg.source {
            match commit {
                Some(c) if is_full_commit(c) => {}
                Some(c) => add(
                    &UNPINNED_GIT,
                    format!(
                        "{} is pinned to \"{c}\", not a full commit hash ({url})",
                        pkg.display()
                    ),
                ),
                None => add(
                    &UNPINNED_GIT,
                    format!("{} has no commit pinned ({url})", pkg.display()),
                ),
            }
        }
        if pkg.has_install_script {
            add(
                &INSTALL_SCRIPT,
                format!("{} declares an install script", pkg.display()),
            );
        }
    }
    out
}

fn untrusted(pkg: &Package, config: &Config) -> Option<String> {
    let name = pkg.display();
    match &pkg.source {
        Source::Local | Source::Registry { url: None } => None,
        Source::Registry { url: Some(u) } if config.is_allowed(u) => None,
        Source::Registry { url: Some(u) } => Some(format!(
            "{name} comes from a registry that is not allowed: {u}"
        )),
        Source::Git { url, .. } if config.is_allowed(url) => None,
        Source::Git { url, .. } => Some(format!("{name} comes from a git repository: {url}")),
        Source::Url { url } if config.is_allowed(url) => None,
        Source::Url { url } => Some(format!("{name} comes from a direct URL: {url}")),
    }
}

fn urls(pkg: &Package) -> Vec<&str> {
    let mut v: Vec<&str> = match &pkg.source {
        Source::Registry { url: Some(u) } | Source::Git { url: u, .. } | Source::Url { url: u } => {
            vec![u.as_str()]
        }
        _ => Vec::new(),
    };
    for u in &pkg.extra_urls {
        if !v.contains(&u.as_str()) {
            v.push(u.as_str());
        }
    }
    v
}

fn is_insecure(url: &str) -> bool {
    let bare = url.strip_prefix("git+").unwrap_or(url);
    bare.starts_with("http://") || bare.starts_with("git://")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insecure_protocols() {
        assert!(is_insecure("http://example.com/a.tgz"));
        assert!(is_insecure("git+git://example.com/r.git"));
        assert!(!is_insecure("https://example.com/a.tgz"));
        assert!(!is_insecure("git+ssh://git@github.com/o/r.git"));
    }

    #[test]
    fn allowlist_is_prefix_based() {
        let c = Config::default();
        assert!(c.is_allowed("https://registry.npmjs.org/a/-/a-1.0.0.tgz"));
        assert!(!c.is_allowed("https://registry.npmjs.org.evil.example/a/-/a-1.0.0.tgz"));
    }

    #[test]
    fn rule_ids_are_unique_and_ordered() {
        let ids: Vec<&str> = RULES.iter().map(|r| r.id).collect();
        assert_eq!(ids, ["LFG001", "LFG002", "LFG003", "LFG004", "LFG005"]);
    }
}
