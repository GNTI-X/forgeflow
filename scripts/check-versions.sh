#!/usr/bin/env sh
# Verify that Cargo workspace, desktop, npm package, and (optionally) the release tag agree on one version.
set -eu

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
cd "$ROOT"

expected="${1:-}"
expected="${expected#v}"

cargo_version="$(awk -F'"' '/^version = "/ { print $2; exit }' Cargo.toml)"
desktop_version="$(awk -F'"' '/^version = "/ { print $2; exit }' desktop/Cargo.toml)"
npm_version="$(sed -n 's/^[[:space:]]*"version":[[:space:]]*"\([^"]*\)".*/\1/p' npm/package.json | head -n 1)"

if [ -z "$cargo_version" ] || [ -z "$desktop_version" ] || [ -z "$npm_version" ]; then
  echo "error: could not read Cargo workspace, desktop, or npm package version" >&2
  exit 1
fi

if [ "$cargo_version" != "$desktop_version" ] || [ "$cargo_version" != "$npm_version" ]; then
  echo "error: version mismatch: Cargo.toml=$cargo_version desktop/Cargo.toml=$desktop_version npm/package.json=$npm_version" >&2
  exit 1
fi

if [ -n "$expected" ] && [ "$cargo_version" != "$expected" ]; then
  echo "error: tag/requested version v$expected does not match project version v$cargo_version" >&2
  exit 1
fi

tag_note=""
if [ -n "$expected" ]; then
  tag_note=", tag=v$expected"
fi
echo "Versions aligned: Cargo=$cargo_version desktop=$desktop_version npm=$npm_version$tag_note"
