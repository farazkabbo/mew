#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
out=$(mktemp -d /tmp/neb-ide-auth.XXXXXX)
trap 'rm -rf -- "$out"' EXIT HUP INT TERM
macos="$out/Neb.app/Contents/MacOS"
extension="$out/Neb.app/Contents/PlugIns/NebXcodeExtension.appex/Contents/MacOS/NebXcodeExtension"
mkdir -p "$macos" "$(dirname "$extension")"
rustc --edition 2021 "$here/ide_auth.rs" -o "$macos/mew-desktop"
cp "$macos/mew-desktop" "$macos/neb-browser-host"
cp "$macos/mew-desktop" "$macos/impostor"
cp "$macos/mew-desktop" "$extension"
codesign --force --sign - --identifier app.mew.desktop "$macos/mew-desktop"
codesign --force --sign - --identifier app.mew.desktop.browser-host "$macos/neb-browser-host"
codesign --force --sign - --identifier impostor "$macos/impostor"
codesign --force --sign - --identifier app.mew.desktop.xcode "$extension"
"$macos/mew-desktop" server
codesign --force --sign - --identifier impostor "$extension"
"$macos/mew-desktop" server deny-extension
