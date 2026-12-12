#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-$root/target/opengoc-linux.tar.gz}"
if [[ "$out" != /* ]]; then out="$PWD/$out"; fi
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
pkg="$stage/opengoc-linux"
mkdir -p "$pkg"

# Make the build and the packaging copy use the same directory, including a caller's shared/cache target.
# A relative CARGO_TARGET_DIR is relative to the invocation cwd, not the repository containing the manifest.
target_dir="${CARGO_TARGET_DIR:-$root/target}"
if [[ "$target_dir" != /* ]]; then target_dir="$PWD/$target_dir"; fi
cargo build --manifest-path "$root/Cargo.toml" --target-dir "$target_dir" --release -p game
install -m 0755 "$target_dir/release/game" "$pkg/opengoc"
install -m 0755 "$root/tools/linux/opengoc.sh" "$pkg/opengoc.sh"
install -m 0644 "$root/README.md" "$pkg/README.md"
install -m 0644 "$root/THIRD_PARTY.md" "$pkg/THIRD_PARTY.md"
install -m 0644 "$root/LICENSE" "$pkg/LICENSE"
install -m 0644 "$root/NOTICE" "$pkg/NOTICE"
mkdir -p "$(dirname "$out")"
tar -C "$stage" -czf "$out" opengoc-linux
printf 'Created %s\n' "$out"
