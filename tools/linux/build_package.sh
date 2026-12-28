#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
out="${1:-$root/target/opengoc-linux.tar.gz}"
if [[ "$out" != /* ]]; then out="$PWD/$out"; fi
target_dir="${CARGO_TARGET_DIR:-$root/target}"
if [[ "$target_dir" != /* ]]; then target_dir="$PWD/$target_dir"; fi

version="$(awk -F '\"' '/^version[[:space:]]*=/ { print $2; exit }' "$root/Cargo.toml")"
[[ -n "$version" ]] || { echo 'Could not read workspace version' >&2; exit 1; }
touch "$root/crates/game/src/main.rs"
cargo build --locked --manifest-path "$root/Cargo.toml" --target-dir "$target_dir" --release -p game
binary="$target_dir/release/game"
version_line="$("$binary" --version)"
if [[ "$version_line" != *"$version"* ]]; then
    printf 'Version mismatch: expected %s in --version output, got: %s\n' "$version" "$version_line" >&2
    exit 1
fi

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
pkg="$stage/opengoc-linux"
mkdir -p "$pkg"
install -m 0755 "$binary" "$pkg/opengoc"
strip "$pkg/opengoc"
version_line="$("$pkg/opengoc" --version)"
if [[ "$version_line" != *"$version"* ]]; then
    printf 'Packaged binary version mismatch: expected %s, got: %s\n' "$version" "$version_line" >&2
    exit 1
fi
install -m 0755 "$root/tools/linux/opengoc.sh" "$pkg/opengoc.sh"
install -m 0644 "$root/tools/linux/opengoc.desktop" "$pkg/opengoc.desktop"
install -m 0644 "$root/assets/opengoc-256.png" "$pkg/opengoc-256.png"
install -m 0644 "$root/assets/opengoc-512.png" "$pkg/opengoc-512.png"
install -m 0644 "$root/README.md" "$pkg/README.md"
install -m 0644 "$root/THIRD_PARTY.md" "$pkg/THIRD_PARTY.md"
install -m 0644 "$root/LICENSE" "$pkg/LICENSE"
install -m 0644 "$root/NOTICE" "$pkg/NOTICE"
install -D -m 0644 "$root/LICENSES/OFL-1.1-fonts.txt" "$pkg/LICENSES/OFL-1.1-fonts.txt"
install -D -m 0644 "$root/LICENSES/BSD-3-Clause-crypto.txt" "$pkg/LICENSES/BSD-3-Clause-crypto.txt"
mkdir -p "$(dirname "$out")"
tar -C "$stage" -czf "$out" opengoc-linux
printf 'Created %s (%s)\n' "$out" "$version_line"
