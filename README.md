# lock-file-guard

`lock-file-guard` checks *where your dependencies come from and whether they are pinned*,
across lockfiles of several language ecosystems, with one static binary and no network access.

## What it protects against

Supply-chain attacks often do not need a known vulnerability. A lockfile that quietly points at a
tarball on an unknown host, a git branch instead of a commit, a plain-HTTP URL, or an entry without
an integrity hash lets an attacker change what you install without changing your manifest — and
lockfile diffs are rarely reviewed line by line. `lock-file-guard` reads the lockfile and reports:

| Rule | Default level | Finding |
|---|---|---|
| `LFG001` untrusted-source | warning | Dependency resolved from a git repository, a direct URL, or a registry that is not in the allowlist |
| `LFG002` insecure-transport | error | Dependency fetched over `http://` or `git://` |
| `LFG003` missing-integrity | error | No integrity hash / checksum recorded for a downloaded artifact |
| `LFG004` unpinned-git | error | Git dependency not pinned to a full commit hash (branch, tag or short hash) |
| `LFG005` install-script | note | Package runs a script at install time (npm `hasInstallScript`, pnpm 6.x `requiresBuild`) |

It never executes code from, or makes network requests based on, the files it reads.

### Supported lockfiles

| Ecosystem | Files |
|---|---|
| npm | `package-lock.json`, `npm-shrinkwrap.json` (lockfile versions 1, 2, 3) |
| Rust | `Cargo.lock` (versions 1–4) |
| Python (uv) | `uv.lock` |
| Julia | `Manifest.toml`, `JuliaManifest.toml`, `Manifest-v*.toml` (manifest format 1.0 and 2.0) |
| Python (Poetry) | `poetry.lock` (lock format 1.x and 2.x) |
| Yarn classic | `yarn.lock` (v1 format; Yarn 2+ "Berry" lockfiles are reported as unsupported) |
| pnpm | `pnpm-lock.yaml` (lockfile versions 6.x and 9.x, written by pnpm 8 and later) |
| Elixir | `mix.lock` |
| Ruby | `Gemfile.lock`, `gems.locked` |

Go lockfiles are planned.

## How it differs from existing tools

| Tool | What it does | Difference |
|---|---|---|
| osv-scanner, Dependabot alerts, Trivy, Grype | Match dependency versions against vulnerability databases | They answer "is this version known to be vulnerable?". lock-file-guard answers "is this entry from a trusted source, fetched securely and pinned?". Use both. |
| [lockfile-lint](https://github.com/lirantal/lockfile-lint) | Allowed hosts, HTTPS, integrity for lockfiles | npm and Yarn only, no SARIF. lock-file-guard applies the same idea to Cargo, uv, Poetry, Julia, Mix and Bundler as well, with SARIF output. |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) `sources` | Allowed registries and git sources | Rust only. |
| [OpenSSF Scorecard](https://github.com/ossf/scorecard) Pinned-Dependencies | Pinning in workflows, Dockerfiles and scripts | Does not read lockfile entries. |
| Package-manager settings (npm `allow-git`, pnpm `blockExoticSubdeps`, uv `require-build-hashes`, …) | Enforce rules at install time | Per tool and per machine; lock-file-guard checks the committed lockfile in review and CI, the same way for every ecosystem. |

## Installation

Download the archive for your platform from the
[releases page](https://github.com/TM-59/lock-file-guard/releases), verify it against the
`.sha256` file next to it, and put `lock-file-guard` (`lock-file-guard.exe` on Windows) on your `PATH`.
Builds are provided for Linux (x86_64, aarch64; statically linked), macOS (Apple silicon, Intel)
and Windows (x86_64).

From source (recent stable Rust toolchain):

```sh
cargo install --locked --git https://github.com/TM-59/lock-file-guard
```

## Usage

```sh
lock-file-guard                      # scan the current directory recursively
lock-file-guard path/to/Cargo.lock   # scan one file
lock-file-guard --format sarif -o lock-file-guard.sarif
lock-file-guard --allow-source https://npm.example.com/ --allow-source https://github.com/my-org/
```

Example output:

```text
cargo/bad/Cargo.lock:22: error[LFG003] nochk@1.0.0 has no integrity hash
cargo/bad/Cargo.lock:39: warning[LFG001] shortgit@0.1.0 comes from a git repository: https://github.com/acme/shortgit
cargo/bad/Cargo.lock:39: error[LFG004] shortgit@0.1.0 is pinned to "abc1234", not a full commit hash (https://github.com/acme/shortgit)
7 finding(s) in 1 lockfile(s), 7 package(s) checked
```

| Option | Meaning |
|---|---|
| `--format text\|json\|sarif` | Output format (default `text`). SARIF follows version 2.1.0. |
| `-o, --output <FILE>` | Write the report to a file instead of standard output. |
| `--fail-on note\|warning\|error\|never` | Exit with status 1 when a finding at or above this level exists (default `warning`). |
| `--allow-source <URL_PREFIX>` | Trust an additional source. Matching is a plain prefix comparison, so end host prefixes with `/`. |
| `--no-default-sources` | Do not trust the public registries (registry.npmjs.org, registry.yarnpkg.com, crates.io, pypi.org / files.pythonhosted.org, rubygems.org, repo.hex.pm) by default. |

Exit status: `0` no finding at or above `--fail-on`, `1` findings, `2` usage or parse error.

Directories named `.git`, `node_modules`, `target`, `.venv`, `venv` and `__pycache__` are skipped
when scanning a directory.

### GitHub code scanning

Save this file as `.github/workflows/lockfile-scan.yml`. It downloads one released binary, checks it against
the published checksum, scans every lockfile of the repository and uploads the findings to code scanning
(Security → Code scanning, filter `pr:<number>`). The job itself passes; the findings are the result.

```yaml
name: lockfile scan

on:
  pull_request:
    paths:
      - "**/package-lock.json"
      - "**/npm-shrinkwrap.json"
      - "**/yarn.lock"
      - "**/Cargo.lock"
      - "**/uv.lock"
      - "**/poetry.lock"
      - "**/mix.lock"
      - "**/Gemfile.lock"
      - "**/gems.locked"
      - "**/*Manifest*.toml"
      - ".github/workflows/lockfile-scan.yml"

permissions:
  contents: read
  security-events: write

jobs:
  scan:
    runs-on: ubuntu-latest
    timeout-minutes: 5
    env:
      ARCHIVE: lock-file-guard-v0.1.0-x86_64-unknown-linux-musl
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - name: Install lock-file-guard
        working-directory: ${{ runner.temp }}
        run: |
          url="https://github.com/TM-59/lock-file-guard/releases/download/v0.1.0/$ARCHIVE.tar.gz"
          curl -fsSL --retry 3 -O "$url" -O "$url.sha256"
          sha256sum -c "$ARCHIVE.tar.gz.sha256"
          tar xzf "$ARCHIVE.tar.gz"
          echo "$PWD/$ARCHIVE" >> "$GITHUB_PATH"
      - run: lock-file-guard --format sarif -o lock-file-guard.sarif --fail-on never .
      - uses: github/codeql-action/upload-sarif@536ab0cf61cdc964bbc218ac93b5274e7c297b2c # v4.39.7
        with:
          sarif_file: lock-file-guard.sarif
          category: lock-file-guard
```

`security-events: write` is what `upload-sarif` needs; nothing else here can write. Remove the `paths` you
do not use, and take the newest version from the
[releases page](https://github.com/TM-59/lock-file-guard/releases) in both places where `v0.1.0` appears.
Version 0.1.0 does not read `pnpm-lock.yaml` yet.

### A pull request check without code scanning

For a repository without code scanning, save this file as `.github/workflows/lockfile-gate.yml`. The job
fails when a finding is an error, and lists the findings in its log.

```yaml
name: lockfile gate

on:
  pull_request:
    paths:
      - "**/package-lock.json"
      - "**/npm-shrinkwrap.json"
      - "**/yarn.lock"
      - "**/Cargo.lock"
      - "**/uv.lock"
      - "**/poetry.lock"
      - "**/mix.lock"
      - "**/Gemfile.lock"
      - "**/gems.locked"
      - "**/*Manifest*.toml"
      - ".github/workflows/lockfile-gate.yml"

permissions:
  contents: read

jobs:
  gate:
    runs-on: ubuntu-latest
    timeout-minutes: 5
    env:
      ARCHIVE: lock-file-guard-v0.1.0-x86_64-unknown-linux-musl
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - name: Install lock-file-guard
        working-directory: ${{ runner.temp }}
        run: |
          url="https://github.com/TM-59/lock-file-guard/releases/download/v0.1.0/$ARCHIVE.tar.gz"
          curl -fsSL --retry 3 -O "$url" -O "$url.sha256"
          sha256sum -c "$ARCHIVE.tar.gz.sha256"
          tar xzf "$ARCHIVE.tar.gz"
          echo "$PWD/$ARCHIVE" >> "$GITHUB_PATH"
      - run: lock-file-guard --fail-on error .
```

## Limits

- Lockfile content is trusted to describe what will be installed; the tool does not download
  artifacts to verify hashes.
- pnpm lockfile version 9.x no longer records whether a package runs an install script, so `LFG005`
  applies to version 6.x only.
- pnpm records a registry URL only for a registry with an unusual tarball layout; a package from
  another registry configured in `.npmrc` looks like one from the default registry.
- A Julia registry package is recognised by its `git-tree-sha1`; the registry it came from is not
  recorded in the manifest, so `LFG001` cannot be applied to it.
- Hex packages from a repository other than `hexpm` are reported as `hex+<repo>`; allow them with
  `--allow-source hex+<repo>`.
- `Gemfile.lock` records hashes only in a `CHECKSUMS` section (Bundler 2.6+, `bundle lock --add-checksums`).
  Without that section integrity is not checked; with it, every gem from a `GEM` source must have a hash.
- Rules about release age ("published too recently") need registry metadata and are not part of
  this offline version.

## Contributing and security

See [CONTRIBUTING.md](CONTRIBUTING.md). Report vulnerabilities privately as described in
[SECURITY.md](SECURITY.md).

## License

Apache-2.0. See [LICENSE](LICENSE).
