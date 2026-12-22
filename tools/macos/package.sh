#!/bin/sh
# Run on an Apple Silicon Mac with Xcode Command Line Tools and Rust stable.
set -eu
cd "$(dirname "$0")/../.."
test "$(uname -s)" = Darwin
test "$(uname -m)" = arm64
mkdir -p artifacts
if [ "${1:-}" != "--package-only" ]; then
    tools/macos/build-engine.sh
    tools/macos/icon.sh
fi
target=aarch64-apple-darwin
work="$(mktemp -d "$PWD/artifacts/pack.XXXXXXXX")"
volume="$work/volume"
app="$volume/RERA21.app"
out="$app/Contents"
mkdir -p "$out/Resources" "$out/MacOS"
# Build a fresh allowlisted volume. Never copy a game directory, development
# symlinks, preferences, save files or a previous application into the image.
install -m 644 tools/macos/Info.plist "$out/Info.plist"
plutil -lint "$out/Info.plist"
install -m 644 artifacts/RedAlert2.icns "$out/Resources/RedAlert2.icns"
install -m 644 LICENSE "$out/Resources/LICENSE.txt"
git rev-parse HEAD > "$out/Resources/revision.txt"
cargo +stable metadata --locked --offline --filter-platform "$target" --format-version 1 > "$work/metadata.json"
python3 tools/macos/notices.py < "$work/metadata.json" > "$out/Resources/ThirdPartyNotices.txt"
install -m 755 "target/$target/release/rera21-desktop" "$out/MacOS/rera21-desktop"
install -m 755 "target/$target/release/rera21-asset-tool" "$out/MacOS/rera21-asset-tool"
xcrun clang -arch arm64 -mmacosx-version-min=11.0 -O2 -fobjc-arc -Wall -Wextra \
    -framework AppKit -framework UniformTypeIdentifiers tools/macos/launcher.m \
    tools/macos/AssetDownload.m -o "$out/MacOS/RERA21"
for exe in "$out/MacOS/RERA21" "$out/MacOS/rera21-desktop" "$out/MacOS/rera21-asset-tool"; do
    test "$(lipo -archs "$exe")" = arm64
    if otool -L "$exe" | sed '1d' | grep -Ev '^[[:space:]]+(/System/Library|/usr/lib)/'; then
        echo "Non-system dynamic dependency in $exe" >&2
        exit 1
    fi
done
if LC_ALL=C grep -r -a -l -F "$HOME/" "$app"; then
    echo "Local path found in bundle" >&2
    exit 1
fi
codesign --force --sign - "$out/MacOS/rera21-desktop"
codesign --force --sign - "$out/MacOS/rera21-asset-tool"
codesign --force --sign - "$app"
codesign --verify --deep --strict --verbose=2 "$app"
ln -s /Applications "$volume/Applications"
image=RERA21-arm64.dmg
hdiutil create -quiet -volname RERA21 -fs HFS+ -format UDZO -srcfolder "$volume" "$work/$image"
hdiutil verify -quiet "$work/$image"
# Preserve previous local builds when this script is run again.
if [ -d artifacts/RERA21.app ]; then mv artifacts/RERA21.app "$work/previous.app"; fi
if [ -f "artifacts/$image" ]; then mv "artifacts/$image" "$work/previous.dmg"; fi
mv "$app" artifacts/RERA21.app
mv "$work/$image" "artifacts/$image"
(cd artifacts && shasum -a 256 "$image" > "$image.sha256")
printf 'Built %s/artifacts/%s\n' "$PWD" "$image"
