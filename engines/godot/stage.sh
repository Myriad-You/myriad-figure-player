#!/bin/sh
# Builds the plugin into the demo project (demo/addons/myriad_figure/bin/) and copies the test figure into demo/figure/:
#   engines/godot/stage.sh [--release]
set -eu
here=$(cd "$(dirname "$0")" && pwd)
profile=debug
if [ "${1:-}" = --release ]; then profile=release; fi
# From its own folder, for its rust-toolchain.toml.
cd "$here"
if [ "$profile" = release ]; then cargo build --locked --release; else cargo build --locked; fi
bin="$here/demo/addons/myriad_figure/bin"
mkdir -p "$bin"
for lib in libmyriad_figure_godot.so libmyriad_figure_godot.dylib myriad_figure_godot.dll; do
  if [ -f "$here/target/$profile/$lib" ]; then cp "$here/target/$profile/$lib" "$bin/"; fi
done
mkdir -p "$here/demo/figure"
cp "$here/../../src/fixtures/test-figure/manifest.json" "$here/../../src/fixtures/test-figure/atlas.png" "$here/demo/figure/"
echo "staged $profile: $bin, $here/demo/figure"
