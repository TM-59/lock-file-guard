# Contributing

Thanks for your interest in improving lock-file-guard.

## Development

Requirements: a stable Rust toolchain (`rustup`).

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

All three must pass before a pull request is merged. Do not silence lints with `#[allow(...)]`
attributes; fix the code instead.

## Adding a lockfile format

1. Add a parser module under `src/formats/` that turns the lockfile into the common `Package` model.
2. Add realistic, minimal fixtures under `tests/fixtures/` that include both clean entries and each
   kind of problem the format can express.
3. Add tests that assert the exact findings for those fixtures.

## Pull requests

- Keep each commit to one intent and describe the before/after and the reason in the message.
- Open an issue first for larger changes so the design can be discussed.
- By contributing you agree that your contributions are licensed under the Apache-2.0 license.
