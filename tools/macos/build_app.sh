#!/usr/bin/env bash
# Run on macOS with Xcode command line tools and both Rust targets installed.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"
[[ "$target" = /* ]] || target="$PWD/$target"
out="${1:-$target/OpenGOC-macos.zip}"
version="$(awk -F '"' '/^version[[:space:]]*=/ {print $2; exit}' "$root/Cargo.toml")"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo 'Expected a numeric workspace version' >&2; exit 1; }

for arch in aarch64 x86_64; do
    cargo build --locked --release --manifest-path "$root/Cargo.toml" --target-dir "$target" \
        --target "$arch-apple-darwin" -p game
done

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
app="$stage/OpenGOC.app"
res="$app/Contents/Resources"
bin="$app/Contents/MacOS/OpenGOC"
icons="$stage/OpenGOC.iconset"
mkdir -p "$res/LICENSES" "$(dirname "$bin")" "$icons"
lipo -create "$target/aarch64-apple-darwin/release/game" "$target/x86_64-apple-darwin/release/game" -output "$bin"
lipo "$bin" -verify_arch arm64 x86_64
chmod 755 "$bin"

# Use only the project's own artwork. iconutil expects both 1x and 2x names.
for size in 16 32 128 256 512; do
    for scale in 1 2; do
        suffix=""
        if [[ "$scale" = 2 ]]; then suffix="@2x"; fi
        pixels=$((size * scale))
        sips -z "$pixels" "$pixels" "$root/assets/opengoc-512.png" \
            --out "$icons/icon_${size}x${size}$suffix.png" >/dev/null
    done
done
iconutil -c icns "$icons" -o "$res/OpenGOC.icns"
plist="$app/Contents/Info.plist"
cp "$root/tools/macos/Info.plist" "$plist"
plutil -replace CFBundleVersion -string "$version" "$plist"
plutil -replace CFBundleShortVersionString -string "$version" "$plist"
plutil -lint "$plist"

# Linux package notices plus the Windows package's original source credit.
for file in README.md THIRD_PARTY.md LICENSE NOTICE AUTHORS.md \
            LICENSES/OFL-1.1-fonts.txt LICENSES/BSD-3-Clause-crypto.txt LICENSES/MIT-original-source.txt; do
    install -m 0644 "$root/$file" "$res/$file"
done
install -m 0644 "$root/docs/platforms/macos.md" "$res/macos.md"

codesign --force -s - "$app"
codesign --verify --strict "$app"
[[ "$("$bin" --version)" == *"$version"* ]] || { echo 'Wrong version in bundle' >&2; exit 1; }
mkdir -p "$(dirname "$out")"
ditto -c -k --keepParent "$app" "$stage/OpenGOC.zip"
mv -f "$stage/OpenGOC.zip" "$out"
printf 'Created %s (%s)\n' "$out" "$version"
