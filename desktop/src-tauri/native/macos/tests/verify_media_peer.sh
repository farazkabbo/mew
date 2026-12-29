#!/bin/sh
set -eu
base=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
out=$(mktemp -d "${TMPDIR:-/tmp}/neb-media-peer-test.XXXXXX")
trap 'rm -rf "$out"' EXIT HUP INT TERM
xcrun clang -Wall -Wextra -Werror "$base/tests/media_peer.c" -framework ApplicationServices -o "$out/test"
"$out/test"
xcrun clang -target x86_64-apple-macosx14.0 -Wall -Wextra -Werror -c "$base/MediaPeer.c" -o "$out/intel.o"
printf '%s\n' 'Synthetic loopback peer and invalid geometry checks passed; no apps queried.'
