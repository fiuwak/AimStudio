#!/bin/sh
set -eu
cd "$(dirname "$0")"
target=x86_64-pc-windows-gnu
cargo build --locked --release --target "$target"
mkdir -p ../v110
cp "${CARGO_TARGET_DIR:-target}/$target/release/AimStudio.exe" ../v110/AimStudio.exe
makensis setup.nsi
