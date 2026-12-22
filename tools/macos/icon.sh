#!/bin/sh
# Input is a transparent square master, output is a multi-size macOS icon.
set -eu
cd "$(dirname "$0")/../.."
mkdir -p artifacts
icons="$(mktemp -d "$PWD/artifacts/icons.XXXXXXXX")/Tank.iconset"
mkdir -p "$icons"
for points in 16 32 128 256 512; do
    px=$((points * 2))
    sips -z "$points" "$points" tools/macos/Tank.png --out "$icons/icon_${points}x${points}.png" >/dev/null
    sips -z "$px" "$px" tools/macos/Tank.png --out "$icons/icon_${points}x${points}@2x.png" >/dev/null
done
iconutil -c icns -o artifacts/Tank.icns "$icons"
