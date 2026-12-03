#!/usr/bin/env bash
# Install a pinned cargo-nextest release into DIR after verifying its SHA-256 checksum.
# usage: install-nextest.sh <version> <dir>
set -euo pipefail
version="$1"; dir="$2"
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) target=x86_64-unknown-linux-gnu ;;
  Linux-aarch64) target=aarch64-unknown-linux-gnu ;;
  *) echo "unsupported host $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac
stem="cargo-nextest-${version}-${target}"
name="${stem}.tar.gz"
base="https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-${version}"
work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
curl -fsSL --retry 3 -o "$work/$name" "$base/$name"
curl -fsSL --retry 3 -o "$work/$stem.sha256" "$base/$stem.sha256"
expected="$(awk '{print $1}' "$work/$stem.sha256")"
[ -n "$expected" ] || { echo "no checksum for $name" >&2; exit 1; }
actual="$(sha256sum "$work/$name" | awk '{print $1}')"
[ "$expected" = "$actual" ] || { echo "checksum mismatch for $name: $actual != $expected" >&2; exit 1; }
mkdir -p "$dir"
tar -xzf "$work/$name" -C "$dir" cargo-nextest
"$dir/cargo-nextest" --version
