//! Ecosystem-neutral model of a parsed lockfile.

use std::path::PathBuf;

/// Where a locked package is fetched from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Source {
    /// A package registry. `url` is the registry or download URL when the lockfile records it;
    /// `None` means the ecosystem's default registry is implied.
    Registry { url: Option<String> },
    /// A git repository. `commit` is the revision recorded in the lockfile, if any.
    Git { url: String, commit: Option<String> },
    /// A direct URL (for example a tarball on an arbitrary host).
    Url { url: String },
    /// A local path or workspace member. Not checked.
    Local,
}

/// One locked package.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Package {
    pub name: String,
    pub version: Option<String>,
    pub source: Source,
    /// Whether the lockfile records an integrity hash / checksum for the downloaded content.
    pub has_integrity: bool,
    /// Whether this ecosystem records integrity for this kind of source, so a missing hash is a finding.
    pub integrity_expected: bool,
    /// Additional URLs that will be downloaded (for example wheel and sdist URLs in uv.lock).
    pub extra_urls: Vec<String>,
    /// Whether the package declares install-time scripts (npm `hasInstallScript`).
    pub has_install_script: bool,
    /// 1-based line in the lockfile where the entry starts (best effort).
    pub line: usize,
}

impl Package {
    pub fn new(name: impl Into<String>, version: Option<String>, source: Source) -> Self {
        Package {
            name: name.into(),
            version,
            source,
            has_integrity: false,
            integrity_expected: false,
            extra_urls: Vec::new(),
            has_install_script: false,
            line: 1,
        }
    }

    /// `name@version`, or just the name when no version is recorded.
    pub fn display(&self) -> String {
        match &self.version {
            Some(v) => format!("{}@{}", self.name, v),
            None => self.name.clone(),
        }
    }
}

/// A parsed lockfile.
#[derive(Debug, Clone)]
pub struct Lockfile {
    pub path: PathBuf,
    pub ecosystem: &'static str,
    pub packages: Vec<Package>,
}

/// Returns the 1-based line of the first occurrence of `needle` in `text`, or 1 if absent.
pub fn line_of(text: &str, needle: &str) -> usize {
    match text.find(needle) {
        Some(pos) => text[..pos].matches('\n').count() + 1,
        None => 1,
    }
}

/// Whether `rev` looks like a full commit hash (SHA-1: 40 hex digits, SHA-256: 64 hex digits).
pub fn is_full_commit(rev: &str) -> bool {
    (rev.len() == 40 || rev.len() == 64) && rev.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_of_counts_from_one() {
        let text = "a\nb\nc\n";
        assert_eq!(line_of(text, "a"), 1);
        assert_eq!(line_of(text, "c"), 3);
        assert_eq!(line_of(text, "z"), 1);
    }

    #[test]
    fn full_commit_detection() {
        assert!(is_full_commit("0123456789abcdef0123456789abcdef01234567"));
        assert!(!is_full_commit("main"));
        assert!(!is_full_commit("0123456"));
        assert!(!is_full_commit("g123456789abcdef0123456789abcdef01234567"));
    }
}
