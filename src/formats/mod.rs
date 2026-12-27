//! Lockfile parsers. Each parser turns one lockfile into the common [`Lockfile`] model.

use std::path::Path;

use crate::model::Lockfile;

pub mod bundler;
pub mod cargo;
pub mod julia;
pub mod mix;
pub mod npm;
pub mod pnpm;
pub mod poetry;
pub mod uv;
pub mod yarn;

/// A lockfile format this tool understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Npm,
    Cargo,
    Uv,
    Julia,
    Poetry,
    Yarn,
    Pnpm,
    Mix,
    Bundler,
}

impl Format {
    /// Detects the format from the file name, or `None` if the name is not a known lockfile.
    pub fn detect(path: &Path) -> Option<Format> {
        let name = path.file_name()?.to_str()?;
        match name {
            "package-lock.json" | "npm-shrinkwrap.json" => Some(Format::Npm),
            "Cargo.lock" => Some(Format::Cargo),
            "uv.lock" => Some(Format::Uv),
            "Manifest.toml" | "JuliaManifest.toml" => Some(Format::Julia),
            "poetry.lock" => Some(Format::Poetry),
            "yarn.lock" => Some(Format::Yarn),
            "pnpm-lock.yaml" => Some(Format::Pnpm),
            "mix.lock" => Some(Format::Mix),
            "Gemfile.lock" | "gems.locked" => Some(Format::Bundler),
            _ if (name.starts_with("Manifest-v") || name.starts_with("JuliaManifest-v"))
                && name.ends_with(".toml") =>
            {
                Some(Format::Julia)
            }
            _ => None,
        }
    }

    /// Parses `text`, the content of the lockfile at `path`.
    pub fn parse(self, path: &Path, text: &str) -> Result<Lockfile, String> {
        let packages = match self {
            Format::Npm => npm::parse(text)?,
            Format::Cargo => cargo::parse(text)?,
            Format::Uv => uv::parse(text)?,
            Format::Julia => julia::parse(text)?,
            Format::Poetry => poetry::parse(text)?,
            Format::Yarn => yarn::parse(text)?,
            Format::Pnpm => pnpm::parse(text)?,
            Format::Mix => mix::parse(text)?,
            Format::Bundler => bundler::parse(text)?,
        };
        Ok(Lockfile {
            path: path.to_path_buf(),
            ecosystem: self.ecosystem(),
            packages,
        })
    }

    pub fn ecosystem(self) -> &'static str {
        match self {
            Format::Npm => "npm",
            Format::Cargo => "cargo",
            Format::Uv => "pypi",
            Format::Julia => "julia",
            Format::Poetry => "pypi",
            Format::Yarn => "npm",
            Format::Pnpm => "npm",
            Format::Mix => "hex",
            Format::Bundler => "rubygems",
        }
    }
}

/// Splits `url#fragment` into the URL and the fragment.
pub(crate) fn split_fragment(spec: &str) -> (String, Option<String>) {
    match spec.split_once('#') {
        Some((url, frag)) if !frag.is_empty() => (url.to_string(), Some(frag.to_string())),
        Some((url, _)) => (url.to_string(), None),
        None => (spec.to_string(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_known_names() {
        assert_eq!(
            Format::detect(Path::new("a/package-lock.json")),
            Some(Format::Npm)
        );
        assert_eq!(Format::detect(Path::new("Cargo.lock")), Some(Format::Cargo));
        assert_eq!(Format::detect(Path::new("uv.lock")), Some(Format::Uv));
        assert_eq!(
            Format::detect(Path::new("Manifest-v1.11.toml")),
            Some(Format::Julia)
        );
        assert_eq!(
            Format::detect(Path::new("poetry.lock")),
            Some(Format::Poetry)
        );
        assert_eq!(Format::detect(Path::new("yarn.lock")), Some(Format::Yarn));
        assert_eq!(
            Format::detect(Path::new("pnpm-lock.yaml")),
            Some(Format::Pnpm)
        );
        assert_eq!(Format::detect(Path::new("mix.lock")), Some(Format::Mix));
        assert_eq!(
            Format::detect(Path::new("Gemfile.lock")),
            Some(Format::Bundler)
        );
        assert_eq!(Format::detect(Path::new("Cargo.toml")), None);
    }

    #[test]
    fn splits_fragment() {
        assert_eq!(split_fragment("u#abc"), ("u".into(), Some("abc".into())));
        assert_eq!(split_fragment("u#"), ("u".into(), None));
        assert_eq!(split_fragment("u"), ("u".into(), None));
    }
}
