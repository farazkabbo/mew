#!/bin/sh
# Synthetic local processes only; no Safari, App Groups, installation or desktop access.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
fixture=$(mktemp -d /tmp/neb-safari-auth.XXXXXX)
trap 'rm -rf -- "$fixture"' EXIT HUP INT TERM
macos="$fixture/Neb.app/Contents/MacOS"
extension="$fixture/Neb.app/Contents/PlugIns/NebSafariExtension.appex/Contents/MacOS"
mkdir -p "$macos" "$extension"
rustc --edition 2021 "$here/safari_auth.rs" -o "$macos/mew-desktop"
cp "$macos/mew-desktop" "$extension/NebSafariExtension"
cp "$macos/mew-desktop" "$macos/impostor"
cp "$macos/mew-desktop" "$macos/fake-safari"
codesign --force --sign - --identifier app.mew.desktop "$macos/mew-desktop"
codesign --force --sign - --identifier app.mew.desktop.safari "$extension/NebSafariExtension"
codesign --force --sign - --identifier app.mew.desktop.safari "$macos/impostor"
codesign --force --sign - --identifier com.apple.Safari "$macos/fake-safari"
"$macos/mew-desktop" accept "$extension/NebSafariExtension" "$fixture/s"
"$macos/mew-desktop" refuse "$macos/impostor" "$fixture/s"
"$macos/fake-safari" forged-safari "$extension/NebSafariExtension" "$fixture/s"
# Right embedded path with the wrong code identity still refuses.
codesign --force --sign - --identifier app.mew.desktop.impostor "$extension/NebSafariExtension"
"$macos/mew-desktop" refuse "$extension/NebSafariExtension" "$fixture/s"
