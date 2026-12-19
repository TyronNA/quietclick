#!/bin/sh
set -eu
cd "$(dirname "$0")"
dir=$(mktemp -d)
trap 'rm -f "$dir/probe"; rmdir "$dir"' EXIT
clang -fobjc-arc -O2 frame_memory.m -framework ScreenCaptureKit -framework CoreMedia -framework CoreVideo -framework ImageIO -framework AppKit -framework ApplicationServices -o "$dir/probe"
"$dir/probe"
