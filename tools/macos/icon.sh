#!/bin/sh
# At small pixel sizes the winged numeral replaces the full title.
set -eu
cd "$(dirname "$0")/../.."
mkdir -p artifacts
icons="$(mktemp -d "$PWD/artifacts/icons.XXXXXXXX")/RedAlert2.iconset"
mkdir -p "$icons"
render_icon() {
    pixels=$1
    source=tools/macos/RedAlert2.png
    if [ "$pixels" -le 32 ]; then source=tools/macos/RedAlert2-small.png; fi
    sips -z "$pixels" "$pixels" "$source" --out "$icons/$2.png" >/dev/null
}
for points in 16 32 128 256 512; do
    render_icon "$points" "icon_${points}x${points}"
    render_icon "$((points * 2))" "icon_${points}x${points}@2x"
done
iconutil -c icns -o artifacts/RedAlert2.icns "$icons"
