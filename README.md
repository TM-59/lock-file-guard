# lock-file-guard

**Status: early development.** The first usable version (v0.1.0) is being built; see the open milestone issue.

`lock-file-guard` checks *where your dependencies come from and whether they are pinned*,
across lockfiles of many language ecosystems, with one static binary and no network access.

## What it protects against

Supply-chain attacks often do not need a known vulnerability. A lockfile that quietly points at a
tarball on an unknown host, a git branch instead of a commit, a plain-HTTP URL, or an entry without
an integrity hash lets an attacker change what you install without changing your manifest.
`lock-file-guard` reads lockfiles and reports:

- dependencies resolved from somewhere other than an allowed registry (git, arbitrary URLs, other registries)
- insecure transport (`http://`, `git://`)
- missing integrity hashes / checksums
- git dependencies not pinned to a full commit hash
- packages that run install scripts (npm)

## How it differs from existing tools

| Tool | What it does | Difference |
|---|---|---|
| osv-scanner, Dependabot, Trivy | Match dependency versions against vulnerability databases | They answer "is this version known-vulnerable?"; lock-file-guard answers "is this dependency from a trusted source and pinned?" — complementary, use both |
| lockfile-lint | Host / HTTPS / integrity validation | npm and Yarn lockfiles only; lock-file-guard applies the same idea across ecosystems |
| cargo-deny (`sources`) | Allowed registries / git sources | Cargo only |
| OpenSSF Scorecard (Pinned-Dependencies) | Pinning in CI workflows, Dockerfiles, scripts | Repository-level heuristics, not per-entry lockfile provenance |

## Usage

Usage will be documented with the first release.

## License

Apache-2.0. See [LICENSE](LICENSE).
