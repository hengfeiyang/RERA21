#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
# Do not include the developer's home or checkout path in panic locations.
sep="$(printf '\037')"
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/home/build${sep}--remap-path-prefix=$PWD=/src/RERA21"
export MACOSX_DEPLOYMENT_TARGET=11.0
export CARGO_PROFILE_RELEASE_STRIP=symbols
cargo +stable build --release --locked --offline --target aarch64-apple-darwin \
    --target-dir target --package rera21-desktop --package rera21-asset-tool -j "${CARGO_BUILD_JOBS:-5}"
