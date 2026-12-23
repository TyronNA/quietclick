#!/bin/zsh
# Build + ký + cài ~/Applications/macpilot-notify.app (guard.rs gọi theo đường dẫn này).
# MACPILOT_SIGN = tên chứng chỉ ký; không có thì ký ad-hoc.
set -e; cd "${0:a:h}"
A="$HOME/Applications/macpilot-notify.app"; T=$(mktemp -d); B="$T/macpilot-notify.app"
mkdir -p "$B/Contents/MacOS"; cp Info.plist "$B/Contents/"
xcrun swiftc -O -o "$B/Contents/MacOS/macpilot-notify" main.swift
ID=${MACPILOT_SIGN:-$(cat ~/.config/devhub/sign-identity 2>/dev/null || true)}
# "echo -" của zsh in ra rỗng ⇒ gán "-" (ad-hoc) trực tiếp.
codesign --force -s "${ID:--}" "$B"
mkdir -p "$HOME/Applications"; rm -rf "$A"; mv "$B" "$A"; rm -rf "$T"; echo "installed: $A"
