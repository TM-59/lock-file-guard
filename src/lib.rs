//! lock-file-guard: checks where locked dependencies come from and whether they are pinned.
//!
//! The library never executes code from, or makes network requests based on, the files it reads.

pub mod checks;
pub mod formats;
pub mod model;
pub mod report;

use std::fs;
use std::path::{Path, PathBuf};

use formats::Format;
use model::Lockfile;

/// Directories that are never descended into when scanning a directory.
const SKIP_DIRS: [&str; 6] = [
    ".git",
    "node_modules",
    "target",
    ".venv",
    "venv",
    "__pycache__",
];

/// Finds lockfiles under `root`. A file is returned as-is if its name is a known lockfile;
/// a directory is walked recursively (in sorted order, skipping dependency and VCS directories).
pub fn discover(root: &Path) -> Result<Vec<PathBuf>, String> {
    let meta = fs::metadata(root).map_err(|e| format!("{}: {e}", root.display()))?;
    if meta.is_file() {
        return match Format::detect(root) {
            Some(_) => Ok(vec![root.to_path_buf()]),
            None => Err(format!("{}: not a supported lockfile name", root.display())),
        };
    }
    let mut found = Vec::new();
    walk(root, &mut found)?;
    Ok(found)
}

fn walk(dir: &Path, found: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            let skip = entry
                .file_name()
                .to_str()
                .is_some_and(|n| SKIP_DIRS.contains(&n));
            if !skip {
                walk(&path, found)?;
            }
        } else if kind.is_file() && Format::detect(&path).is_some() {
            found.push(path);
        }
    }
    Ok(())
}

/// Reads and parses the lockfile at `path`.
pub fn load(path: &Path) -> Result<Lockfile, String> {
    let format = Format::detect(path)
        .ok_or_else(|| format!("{}: not a supported lockfile name", path.display()))?;
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    format
        .parse(path, &text)
        .map_err(|e| format!("{}: {e}", path.display()))
}
