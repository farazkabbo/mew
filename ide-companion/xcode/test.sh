#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
out=$(mktemp -d "${TMPDIR:-/tmp}/neb-ide-swift.XXXXXX")
trap 'rm -rf "$out"' EXIT
sources=(SourcePolicy.swift Protocol.swift SocketClient.swift PeerIdentity.swift)
xcrun swiftc -module-cache-path "$out/modules" "${sources[@]}" tests/main.swift -o "$out/tests"
"$out/tests"
frameworks="$(xcode-select -p)/Library/Frameworks"
xcrun swiftc -parse-as-library -application-extension -typecheck -F "$frameworks" -framework XcodeKit -module-cache-path "$out/modules" "${sources[@]}" SourceEditorCommand.swift
