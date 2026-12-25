# lock-file-guard — notes for contributors and coding agents

- Rust CLI. Before a PR: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
  Do not silence lints with `#[allow(...)]`; fix the code.
- The tool must never execute code from, or make network requests based on, the files it reads.
- Model: every parser in `src/formats/` produces `model::Package`; rules in `src/checks.rs` only see that model.
  Rule IDs (`LFG001`…) are stable public identifiers: never renumber or reuse one.
- A new format or rule needs fixtures under `tests/fixtures/` with both clean and problem entries, and a
  test in `tests/fixtures.rs` that asserts the exact set of findings.
- `tests/fixtures/**` lockfiles are test inputs, not real projects: Dependabot does not update them.
- Releases: bump `version` in `Cargo.toml`, then push the matching `v*` tag; `.github/workflows/release.yml`
  checks the tag against the version (`scripts/check-tag-version.sh`), then builds and attaches the binaries.
  The crate is not published to crates.io.
- Public repository: commit messages and PR descriptions carry no AI attribution lines.

## Branches

- Work branch → pull request into `dev` (development and checks) → production only through a pull request from `dev` into `main` (merge commit). `main` is protected: pull request required, no force push, no deletion. Do not push to `main` directly.
