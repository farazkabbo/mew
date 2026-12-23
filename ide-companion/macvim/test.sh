#!/bin/sh
set -eu
cd "$(dirname "$0")"
out=$(mktemp "${TMPDIR:-/tmp}/neb-macvim-test.XXXXXX")
trap 'rm -f "$out"' EXIT HUP INT TERM
# Ex mode cannot exercise actual Visual mappings. Normal mode is isolated and has no UI/TTY.
for test in source rewrite performance; do
  if ! vim -Nu NONE -i NONE -n --not-a-term -S "tests/$test.vim" < /dev/null > "$out" 2>&1; then
    cat "$out"
    exit 1
  fi
done
vim -Nu NONE -i NONE -n -es -S tests/protocol.vim
