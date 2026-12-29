#!/bin/sh
set -eu
base=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
out=$(mktemp -d "${TMPDIR:-/tmp}/neb-source-consent-tests.XXXXXX")
trap 'rm -rf "$out"' EXIT HUP INT TERM
target="$(uname -m)-apple-macosx14.0"
xcrun clang -target "$target" -fobjc-arc -Wall -Wextra -Werror -c "$base/SourceConsent.m" -o "$out/consent.o"
xcrun clang -target "$target" -Wall -Wextra -Werror "$base/tests/source_consent.c" "$out/consent.o" -framework AppKit -framework ApplicationServices -framework Foundation -o "$out/test"
"$out/test"
xcrun clang -target x86_64-apple-macosx14.0 -fobjc-arc -Wall -Wextra -Werror -c "$base/SourceConsent.m" -o "$out/intel.o"
printf '%s\n' 'Synthetic source consent phase/focus checks and Intel bridge compilation passed; no app queried.'
