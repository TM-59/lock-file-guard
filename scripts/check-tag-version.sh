#!/usr/bin/env bash
# Usage: scripts/check-tag-version.sh <tag>
# Fails unless <tag> is "v" followed by the package version in Cargo.toml.
set -euo pipefail
tag=${1:?usage: check-tag-version.sh <tag>}
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
if [[ -z "$version" ]]; then
  echo "could not read the package version from Cargo.toml" >&2
  exit 1
fi
if [[ "$tag" != "v$version" ]]; then
  echo "tag $tag does not match Cargo.toml version $version (expected v$version)" >&2
  exit 1
fi
echo "tag $tag matches Cargo.toml version $version"
