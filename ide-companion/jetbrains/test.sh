#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
if [ -n "${JAVA_HOME:-}" ]; then jdk="$JAVA_HOME/bin";
elif [ -d '/Applications/IntelliJ IDEA CE.app/Contents/jbr/Contents/Home' ]; then jdk='/Applications/IntelliJ IDEA CE.app/Contents/jbr/Contents/Home/bin';
else jdk=''; fi
javac_bin="${jdk:+$jdk/}javac"
java_bin="${jdk:+$jdk/}java"
out=$(mktemp -d "${TMPDIR:-/tmp}/neb-ide-java.XXXXXX")
trap 'rm -rf "$out"' EXIT
"$javac_bin" -encoding UTF-8 --release 17 -d "$out" src/app/neb/ide/AutomaticState.java src/app/neb/ide/WatchProtocol.java src/app/neb/ide/Core.java src/app/neb/ide/Wire.java src/app/neb/ide/Transaction.java test/app/neb/ide/*.java
"$java_bin" -cp "$out" app.neb.ide.CoreTest
"$java_bin" -cp "$out" app.neb.ide.TransactionTest

"$java_bin" -cp "$out" app.neb.ide.AutomaticStateTest

"$java_bin" -cp "$out" app.neb.ide.WatchProtocolTest
