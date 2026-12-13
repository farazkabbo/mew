#!/bin/sh
set -eu
cd "$(dirname "$0")"
out=$(mktemp "${TMPDIR:-/tmp}/neb-macvim-test.XXXXXX")
trap 'rm -f "$out"' EXIT HUP INT TERM
# Ex mode cannot exercise actual Visual mappings. Normal mode is isolated and has no UI/TTY.
if ! vim -Nu NONE -i NONE -n --not-a-term -S tests/source.vim < /dev/null > "$out" 2>&1; then
  cat "$out"
  exit 1
fi
vim -Nu NONE -i NONE -n -es -S tests/protocol.vim
