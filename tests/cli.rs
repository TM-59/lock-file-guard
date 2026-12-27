//! End-to-end tests of the command-line interface.

use std::path::Path;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lock-file-guard"))
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"))
        .args(args)
        .output()
        .expect("binary runs")
}

#[test]
fn findings_fail_by_default() {
    let out = run(&["cargo/bad/Cargo.lock"]);
    assert_eq!(out.status.code(), Some(1));
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("cargo/bad/Cargo.lock:"));
    assert!(stdout.contains("error[LFG003] nochk@1.0.0 has no integrity hash"));
    assert!(stdout.contains("7 finding(s) in 1 lockfile(s), 7 package(s) checked"));
}

#[test]
fn clean_directory_passes() {
    let out = run(&["cargo/clean", "uv/clean", "npm/clean", "julia/clean"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn fail_on_controls_exit_code() {
    // npm/bad has errors; npm/warn-only has a single warning (a git source pinned to a commit).
    assert_eq!(
        run(&["--fail-on", "never", "npm/bad"]).status.code(),
        Some(0)
    );
    assert_eq!(
        run(&["--fail-on", "error", "npm/warn-only"]).status.code(),
        Some(0)
    );
    assert_eq!(
        run(&["--fail-on", "warning", "npm/warn-only"])
            .status
            .code(),
        Some(1)
    );
}

#[test]
fn allow_source_suppresses_untrusted_source() {
    let out = run(&[
        "--allow-source",
        "https://github.com/acme/",
        "--format",
        "json",
        "julia/bad",
    ]);
    assert_eq!(out.status.code(), Some(1)); // the unpinned git dependency is still an error
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let rules: Vec<&str> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule"].as_str().unwrap())
        .collect();
    assert_eq!(rules, ["LFG004"]);
}

#[test]
fn sarif_output_is_valid_shape() {
    let out = run(&["--format", "sarif", "--fail-on", "never", "uv/bad/uv.lock"]);
    assert_eq!(out.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["version"], "2.1.0");
    let run0 = &v["runs"][0];
    assert_eq!(run0["tool"]["driver"]["name"], "lock-file-guard");
    assert_eq!(run0["tool"]["driver"]["rules"].as_array().unwrap().len(), 5);
    let results = run0["results"].as_array().unwrap();
    assert_eq!(results.len(), 4);
    for r in results {
        let index = r["ruleIndex"].as_u64().unwrap() as usize;
        assert_eq!(run0["tool"]["driver"]["rules"][index]["id"], r["ruleId"]);
        let loc = &r["locations"][0]["physicalLocation"];
        assert_eq!(loc["artifactLocation"]["uri"], "uv/bad/uv.lock");
        assert!(loc["region"]["startLine"].as_u64().unwrap() >= 1);
    }
}

#[test]
fn unsupported_file_is_a_usage_error() {
    let out = run(&["../cli.rs"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("not a supported lockfile name"));
}

#[test]
fn unknown_pnpm_lockfile_version_is_a_parse_error() {
    let out = run(&["pnpm-future"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("lockfileVersion 99.0"));
}

#[test]
fn output_file_is_written() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let path = dir.join("report.sarif");
    let out = run(&[
        "--format",
        "sarif",
        "-o",
        path.to_str().unwrap(),
        "--fail-on",
        "never",
        "cargo/clean",
    ]);
    assert_eq!(out.status.code(), Some(0));
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(v["runs"][0]["results"].as_array().unwrap().len(), 0);
}
