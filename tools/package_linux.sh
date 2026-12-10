#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-$root/target/opengoc-linux.tar.gz}"
if [[ "$out" != /* ]]; then out="$PWD/$out"; fi
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
pkg="$stage/opengoc-linux"
mkdir -p "$pkg"

cargo build --manifest-path "$root/Cargo.toml" --release -p game
install -m 0755 "$root/target/release/game" "$pkg/opengoc"
install -m 0755 "$root/tools/linux/opengoc.sh" "$pkg/opengoc.sh"
install -m 0644 "$root/README.md" "$pkg/README.md"
install -m 0644 "$root/THIRD_PARTY.md" "$pkg/THIRD_PARTY.md"
install -m 0644 "$root/LICENSE" "$pkg/LICENSE"
install -m 0644 "$root/NOTICE" "$pkg/NOTICE"
mkdir -p "$(dirname "$out")"
tar -C "$stage" -czf "$out" opengoc-linux
printf 'Created %s\n' "$out"
