#!/bin/zsh
# dist/quietclick-<version>-macos-arm64.zip: the binary, the notifier app and the licences.
# Signed ad hoc on purpose: a personal certificate would put its owner's email into every download.
set -euo pipefail; cd "${0:A:h}/.."
export MACOSX_DEPLOYMENT_TARGET=13.0 RUSTFLAGS="--remap-path-prefix=$HOME=~"
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); N="quietclick-$V-macos-arm64"
cargo build --release --locked --target aarch64-apple-darwin --target-dir target/dist
T=$(mktemp -d); mkdir -p "$T/$N" dist
cp target/dist/aarch64-apple-darwin/release/quietclick LICENSE THIRD_PARTY.md "$T/$N/"
HOME="$T/home" QUIETCLICK_SIGN=- notifier/build.sh
mv "$T/home/Applications/quietclick-notify.app" "$T/$N/"
if grep -rqaF "$HOME" "$T/$N"; then echo "the build contains the home path"; exit 1; fi
rm -f "dist/$N.zip"; ditto -c -k --norsrc --noextattr --keepParent "$T/$N" "dist/$N.zip"; rm -r "$T"
shasum -a 256 "dist/$N.zip"
