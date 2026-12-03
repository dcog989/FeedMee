#!/usr/bin/env bash
set -euo pipefail

usage="usage: sync_version.sh [--check] <version>"
mode=sync
if [ "${1:-}" = "--check" ]; then
  mode=check
  shift
fi
version="${1:?$usage}"

failed=0

verify() {
  local file="$1" current="$2"
  if [ "$current" != "$version" ]; then
    printf 'version mismatch: %s has "%s", expected "%s"\n' "$file" "$current" "$version" >&2
    failed=1
  fi
}

apply() {
  local file="$1"
  shift
  local tmp
  tmp="$(mktemp)"
  sed "$@" "$file" > "$tmp"
  if cmp -s "$file" "$tmp"; then
    echo "error: no version replacement matched in $file" >&2
    rm -f "$tmp"
    exit 1
  fi
  cp "$tmp" "$file"
  rm -f "$tmp"
}

if [ "$mode" = check ]; then
  verify package.json "$(grep -m1 -oE '"version"[[:space:]]*:[[:space:]]*"[^"]*"' package.json | sed -E 's/.*"([^"]*)"$/\1/')"
  verify src-tauri/tauri.conf.json "$(grep -m1 -oE '"version"[[:space:]]*:[[:space:]]*"[^"]*"' src-tauri/tauri.conf.json | sed -E 's/.*"([^"]*)"$/\1/')"
  verify src-tauri/Cargo.toml "$(sed -n -E 's/^version[[:space:]]*=[[:space:]]*"([^"]*)".*/\1/p' src-tauri/Cargo.toml | head -n 1)"
  verify src-tauri/Cargo.lock "$(awk '
    $0 == "name = \"FeedMee\"" { found = 1; next }
    found && /^version = "/ { gsub(/^version = "|"$/, ""); print; exit }
  ' src-tauri/Cargo.lock)"
  verify PKGBUILD "$(sed -n 's/^pkgver=//p' PKGBUILD | head -n 1)"
  verify README.md "$(sed -n -E 's/.*version-([0-9.]+)-blue.*/\1/p' README.md | head -n 1)"
  if [ "$failed" -ne 0 ]; then
    exit 1
  fi
  echo "versions match $version"
  exit 0
fi

apply package.json "s|\"version\": \"[0-9][0-9.]*\"|\"version\": \"$version\"|"
apply src-tauri/tauri.conf.json "s|\"version\": \"[0-9][0-9.]*\"|\"version\": \"$version\"|"
apply src-tauri/Cargo.toml "s|^version = \".*\"|version = \"$version\"|"
apply src-tauri/Cargo.lock "/^name = \"FeedMee\"/{n;s|^version = \".*\"|version = \"$version\"|}"
apply PKGBUILD -e "s|^pkgver=.*|pkgver=$version|" -e "s|^pkgrel=.*|pkgrel=1|"
apply README.md "s|version-[0-9.]*-blue|version-$version-blue|"
