#!/usr/bin/env sh
# Bump the project version in Cargo.toml, desktop/Cargo.toml, and npm/package.json, then refresh lockfiles.
# Usage: scripts/bump-version.sh 0.2.0
set -eu

if [ "$#" -ne 1 ]; then
  echo "usage: $0 <x.y.z>" >&2
  exit 1
fi

new_version="${1#v}"
if ! printf '%s' "$new_version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$'; then
  echo "error: '$1' is not a semantic version (expected x.y.z or x.y.z-prerelease)" >&2
  exit 1
fi

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
cd "$ROOT"

old_version="$(awk -F'"' '/^version = "/ { print $2; exit }' Cargo.toml)"

# Update only the [workspace.package] version line in Cargo.toml.
awk -v old="$old_version" -v new="$new_version" '
  !done && $0 == "version = \"" old "\"" { $0 = "version = \"" new "\""; done = 1 }
  { print }
' Cargo.toml > Cargo.toml.tmp
mv Cargo.toml.tmp Cargo.toml

# Update the top-level "version" field in desktop/Cargo.toml.
awk -v old="$old_version" -v new="$new_version" '
  !done && $0 == "version = \"" old "\"" { $0 = "version = \"" new "\""; done = 1 }
  { print }
' desktop/Cargo.toml > desktop/Cargo.toml.tmp
mv desktop/Cargo.toml.tmp desktop/Cargo.toml

# Update the top-level "version" field in npm/package.json.
awk -v old="$old_version" -v new="$new_version" '
  !done && $0 ~ /^[[:space:]]*"version":[[:space:]]*"/ {
    sub("\"" old "\"", "\"" new "\"")
    done = 1
  }
  { print }
' npm/package.json > npm/package.json.tmp
mv npm/package.json.tmp npm/package.json

# Refresh lockfiles for the workspace and the desktop app.
if command -v cargo >/dev/null 2>&1; then
  cargo check --workspace --quiet
  cargo check --manifest-path desktop/Cargo.toml --quiet
fi

bash scripts/check-versions.sh "$new_version"
echo "Bumped version v$old_version -> v$new_version. Remember to update CHANGELOG.md."
