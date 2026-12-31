#!/bin/bash
# Builds Cambiar.app into ./build; --zip also packs it for sharing.
set -euo pipefail
cd "$(dirname "$0")"
coffee build --release
mkdir -p build
rm -rf build/Cambiar.app
cp -R "$(find target/release -maxdepth 3 -name Cambiar.app -print -quit)" build/Cambiar.app
# The helper AI agents run lives inside the app; adding it means signing again.
# Built without this Mac's folder names, which Rust otherwise leaves in the program.
RUSTFLAGS="--remap-path-prefix=$HOME=/build" cargo build --release --features mcp --bin cambiar-mcp
strip -o build/Cambiar.app/Contents/MacOS/cambiar-mcp target/release/cambiar-mcp
codesign --force --sign - build/Cambiar.app/Contents/MacOS/cambiar-mcp
codesign --force --sign - build/Cambiar.app
echo "Built $(pwd)/build/Cambiar.app"
if [ "${1:-}" = "--zip" ]; then
  version=$(plutil -extract CFBundleShortVersionString raw build/Cambiar.app/Contents/Info.plist)
  ditto -c -k --keepParent build/Cambiar.app "build/Cambiar-$version.zip"
  echo "Packed $(pwd)/build/Cambiar-$version.zip"
fi
