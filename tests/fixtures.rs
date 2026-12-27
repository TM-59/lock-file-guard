//! Each fixture asserts the exact set of (rule, package) findings.

use std::path::{Path, PathBuf};

use lock_file_guard::checks::{Config, check};
use lock_file_guard::load;

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(rel)
}

fn findings(rel: &str) -> Vec<(String, String)> {
    let lockfile = load(&fixture(rel)).expect("fixture parses");
    let mut v: Vec<(String, String)> = check(&lockfile, &Config::default())
        .into_iter()
        .map(|f| (f.rule.id.to_string(), f.package))
        .collect();
    v.sort();
    v
}

fn expect(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = pairs
        .iter()
        .map(|(r, p)| (r.to_string(), p.to_string()))
        .collect();
    v.sort();
    v
}

#[test]
fn npm_v3_bad() {
    assert_eq!(
        findings("npm/bad/package-lock.json"),
        expect(&[
            ("LFG003", "nohash@1.0.0"),
            ("LFG001", "tarball@1.0.0"),
            ("LFG001", "plain@1.0.0"),
            ("LFG002", "plain@1.0.0"),
            ("LFG001", "gitdep@1.0.0"),
            ("LFG004", "gitdep@1.0.0"),
            ("LFG001", "pinned@1.0.0"),
            ("LFG005", "scripted@2.0.0"),
        ])
    );
}

#[test]
fn npm_v1_bad() {
    assert_eq!(
        findings("npm-v1/bad/package-lock.json"),
        expect(&[
            ("LFG003", "inner@0.1.0"),
            ("LFG001", "fromgit"),
            ("LFG004", "fromgit"),
        ])
    );
}

#[test]
fn cargo_bad() {
    assert_eq!(
        findings("cargo/bad/Cargo.lock"),
        expect(&[
            ("LFG001", "gitdep@0.2.0"),
            ("LFG001", "insecure@1.0.0"),
            ("LFG002", "insecure@1.0.0"),
            ("LFG003", "nochk@1.0.0"),
            ("LFG001", "other@1.0.0"),
            ("LFG001", "shortgit@0.1.0"),
            ("LFG004", "shortgit@0.1.0"),
        ])
    );
}

#[test]
fn uv_bad() {
    assert_eq!(
        findings("uv/bad/uv.lock"),
        expect(&[
            ("LFG001", "gitpkg@0.3.0"),
            ("LFG003", "nohash@1.0.0"),
            ("LFG001", "urlpkg@1.0.0"),
            ("LFG002", "urlpkg@1.0.0"),
        ])
    );
}

#[test]
fn julia_v2_bad() {
    assert_eq!(
        findings("julia/bad/Manifest.toml"),
        expect(&[
            ("LFG001", "MyPkg@0.2.0"),
            ("LFG001", "Unpinned@0.1.0"),
            ("LFG004", "Unpinned@0.1.0"),
        ])
    );
}

#[test]
fn julia_v1_bad() {
    assert_eq!(
        findings("julia-v1/bad/Manifest.toml"),
        expect(&[
            ("LFG001", "Unpinned"),
            ("LFG002", "Unpinned"),
            ("LFG004", "Unpinned")
        ])
    );
}

#[test]
fn poetry_bad() {
    assert_eq!(
        findings("poetry/bad/poetry.lock"),
        expect(&[
            ("LFG003", "nohash@1.0.0"),
            ("LFG001", "gitpkg@0.3.0"),
            ("LFG004", "gitpkg@0.3.0"),
            ("LFG001", "private@2.0.0"),
            ("LFG002", "private@2.0.0"),
        ])
    );
}

#[test]
fn poetry_v1_reads_metadata_files_with_normalized_names() {
    assert_eq!(
        findings("poetry-v1/bad/poetry.lock"),
        expect(&[("LFG003", "missing@1.0.0")])
    );
}

#[test]
fn yarn_bad() {
    assert_eq!(
        findings("yarn/bad/yarn.lock"),
        expect(&[
            ("LFG003", "nohash@2.0.0"),
            ("LFG001", "gitdep@1.0.0"),
            ("LFG004", "gitdep@1.0.0"),
            ("LFG001", "pinned@1.0.0"),
            ("LFG001", "plain@1.0.0"),
            ("LFG002", "plain@1.0.0"),
        ])
    );
}

#[test]
fn yarn_berry_is_rejected_with_a_clear_error() {
    let err = load(&fixture("yarn-berry/yarn.lock")).unwrap_err();
    assert!(err.contains("Berry"), "{err}");
}

#[test]
fn pnpm_v9_bad() {
    assert_eq!(
        findings("pnpm/bad/pnpm-lock.yaml"),
        expect(&[
            ("LFG003", "nohash@1.0.0"),
            ("LFG001", "mirror@1.0.0"),
            ("LFG001", "tarball@1.0.0"),
            ("LFG003", "tarball@1.0.0"),
            ("LFG001", "plain@1.0.0"),
            ("LFG002", "plain@1.0.0"),
            ("LFG001", "hosted@1.0.0"),
            ("LFG001", "branch@1.0.0"),
            ("LFG004", "branch@1.0.0"),
            ("LFG001", "gitdep@1.0.0"),
            ("LFG001", "shorty@1.0.0"),
            ("LFG002", "shorty@1.0.0"),
            ("LFG004", "shorty@1.0.0"),
            ("LFG005", "scripted@2.0.0"),
        ])
    );
}

#[test]
fn pnpm_v6_bad() {
    assert_eq!(
        findings("pnpm-v6/bad/pnpm-lock.yaml"),
        expect(&[
            ("LFG003", "@scope/peers@1.0.0"), // once, although two peer combinations are locked
            ("LFG005", "scripted@2.0.0"),
            ("LFG001", "plain@1.0.0"),
            ("LFG002", "plain@1.0.0"),
            ("LFG001", "shorty@0.1.0"),
            ("LFG004", "shorty@0.1.0"),
            ("LFG001", "hosted@1.0.0"),
        ])
    );
}

#[test]
fn pnpm_unknown_version_is_rejected() {
    let err = load(&fixture("pnpm-future/pnpm-lock.yaml")).unwrap_err();
    assert!(err.contains("99.0"), "{err}");
    assert!(err.contains("not supported"), "{err}");
}

#[test]
fn mix_bad() {
    assert_eq!(
        findings("mix/bad/mix.lock"),
        expect(&[
            ("LFG003", "nohash@1.0.0"),
            ("LFG001", "private@0.2.0"),
            ("LFG001", "phoenix"),
            ("LFG001", "shorty"),
            ("LFG002", "shorty"),
            ("LFG004", "shorty"),
        ])
    );
}

#[test]
fn bundler_bad() {
    assert_eq!(
        findings("bundler/bad/Gemfile.lock"),
        expect(&[
            ("LFG001", "widget@0.5.0"),
            ("LFG001", "short@0.1.0"),
            ("LFG004", "short@0.1.0"),
            ("LFG003", "racc@1.7.3"),
            ("LFG001", "internal@2.0.0"),
            ("LFG002", "internal@2.0.0"),
        ])
    );
}

#[test]
fn bundler_without_checksums_section_expects_no_hashes() {
    let lockfile = load(&fixture("bundler-nochecksums/Gemfile.lock")).unwrap();
    assert_eq!(lockfile.packages.len(), 1);
    assert!(!lockfile.packages[0].integrity_expected);
}

#[test]
fn clean_fixtures_have_no_findings() {
    for rel in [
        "npm/clean/package-lock.json",
        "npm-v1/clean/package-lock.json",
        "cargo/clean/Cargo.lock",
        "uv/clean/uv.lock",
        "julia/clean/Manifest.toml",
        "julia-v1/clean/Manifest.toml",
        "poetry/clean/poetry.lock",
        "yarn/clean/yarn.lock",
        "pnpm/clean/pnpm-lock.yaml",
        "pnpm-v6/clean/pnpm-lock.yaml",
        "mix/clean/mix.lock",
        "bundler/clean/Gemfile.lock",
    ] {
        assert_eq!(findings(rel), Vec::new(), "{rel}");
    }
}

#[test]
fn own_cargo_lock_is_clean() {
    let lockfile = load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.lock")).expect("parses");
    assert!(lockfile.packages.len() > 10);
    assert!(check(&lockfile, &Config::default()).is_empty());
}

#[test]
fn parsed_counts_and_lines() {
    let npm = load(&fixture("npm/bad/package-lock.json")).unwrap();
    assert_eq!(npm.packages.len(), 8); // root and the bundled entry are skipped
    let nohash = npm.packages.iter().find(|p| p.name == "nohash").unwrap();
    assert_eq!(nohash.line, 16);
    let cargo = load(&fixture("cargo/bad/Cargo.lock")).unwrap();
    assert_eq!(cargo.packages.len(), 7);
    let julia = load(&fixture("julia/bad/Manifest.toml")).unwrap();
    assert_eq!(julia.packages.len(), 5);
    let yarn = load(&fixture("yarn/bad/yarn.lock")).unwrap();
    assert_eq!(yarn.packages.len(), 7);
    assert_eq!(yarn.packages[0].name, "@babel/code-frame");
    assert_eq!(yarn.packages[0].line, 5);
    let pnpm = load(&fixture("pnpm/bad/pnpm-lock.yaml")).unwrap();
    assert_eq!(pnpm.packages.len(), 11);
    let nohash = pnpm.packages.iter().find(|p| p.name == "nohash").unwrap();
    assert_eq!(nohash.line, 26);
    let pnpm_v6 = load(&fixture("pnpm-v6/bad/pnpm-lock.yaml")).unwrap();
    assert_eq!(pnpm_v6.packages.len(), 6);
    let gems = load(&fixture("bundler/bad/Gemfile.lock")).unwrap();
    assert_eq!(gems.packages.len(), 7); // widget, short, nokogiri, racc, rake, internal, myapp
    let mix = load(&fixture("mix/bad/mix.lock")).unwrap();
    assert_eq!(mix.packages.len(), 6);
}

#[test]
fn allowlisted_source_is_not_reported() {
    let lockfile = load(&fixture("cargo/bad/Cargo.lock")).unwrap();
    let mut config = Config::default();
    config
        .allowed_sources
        .push("https://my.registry.example/".into());
    let others: Vec<_> = check(&lockfile, &config)
        .into_iter()
        .filter(|f| f.package == "other@1.0.0")
        .collect();
    assert!(others.is_empty());
}
