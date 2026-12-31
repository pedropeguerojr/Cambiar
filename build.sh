#!/bin/bash
# Builds Cambiar.app into ./build
set -euo pipefail
cd "$(dirname "$0")"
coffee build --release
mkdir -p build
rm -rf build/Cambiar.app
cp -R "$(find target/release -maxdepth 3 -name Cambiar.app -print -quit)" build/Cambiar.app
echo "Built $(pwd)/build/Cambiar.app"
