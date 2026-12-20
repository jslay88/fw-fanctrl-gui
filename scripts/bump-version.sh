#!/usr/bin/env bash
# Set the project version in Cargo.toml and Cargo.lock, then print the follow-up
# release commands.
set -euo pipefail

version="${1:-}"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "Usage: make bump VERSION=<semver>  (e.g. 0.2.0)" >&2
  exit 1
fi

cd "$(dirname "${BASH_SOURCE[0]}")/.."
sed -i "0,/^version = \".*\"/s//version = \"$version\"/" Cargo.toml
cargo update --package fw-fanctrl-gui --offline

cat <<MSG

Version bumped to $version. To release:

  git add -A && git commit -m "Release v$version"
  git tag -s v$version -m "v$version"
  git push origin main v$version
MSG
