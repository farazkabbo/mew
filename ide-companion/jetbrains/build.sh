#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
SDK="${INTELLIJ_HOME:-/Applications/IntelliJ IDEA CE.app/Contents}"
JDK="$SDK/jbr/Contents/Home/bin"
rm -rf build
mkdir -p build/classes build/test build/neb-ide/lib build/generated/app/neb/ide
python3 - <<'PYBUILD'
import os,re
from pathlib import Path
team=os.environ.get("NEB_APPLE_TEAM_ID", "")
if team and not re.fullmatch("[A-Z0-9]{10}",team): raise SystemExit("Invalid NEB_APPLE_TEAM_ID")
source=Path("src/app/neb/ide/Trust.java").read_text()
source=re.sub(r'RELEASE_TEAM\s*=\s*""','RELEASE_TEAM="'+team+'"',source,count=1)
Path("build/generated/app/neb/ide/Trust.java").write_text(source)
PYBUILD
"$JDK/javac" -encoding UTF-8 --release 17 -cp "$SDK/lib/*" -d build/classes src/app/neb/ide/AutomaticSource.java src/app/neb/ide/AutomaticState.java src/app/neb/ide/WatchProtocol.java src/app/neb/ide/AutomaticEditing.java src/app/neb/ide/AutomaticStartup.java src/app/neb/ide/AutomaticToggle.java src/app/neb/ide/Core.java src/app/neb/ide/Wire.java src/app/neb/ide/Transaction.java src/app/neb/ide/ApplyPreparedEdit.java src/app/neb/ide/ResetTrust.java build/generated/app/neb/ide/Trust.java
"$JDK/javac" -encoding UTF-8 --release 17 -cp build/classes -d build/test test/app/neb/ide/*.java
"$JDK/java" -cp build/classes:build/test app.neb.ide.CoreTest
"$JDK/java" -cp build/classes:build/test app.neb.ide.TransactionTest
"$JDK/java" -cp build/classes:build/test app.neb.ide.AutomaticStateTest
cp -R resources/* build/classes/

python3 - <<'PY'
import zipfile
from pathlib import Path
root=Path('build')
with zipfile.ZipFile(root/'neb-ide/lib/neb-ide.jar','w',zipfile.ZIP_DEFLATED) as z:
 for p in sorted((root/'classes').rglob('*')):
  if p.is_file():
   info=zipfile.ZipInfo(str(p.relative_to(root/'classes')),(2026,1,1,0,0,0));info.external_attr=0o644<<16;info.compress_type=zipfile.ZIP_DEFLATED
   z.writestr(info,p.read_bytes())
with zipfile.ZipFile(root/'neb-ide.zip','w',zipfile.ZIP_DEFLATED) as z:
 p=root/'neb-ide/lib/neb-ide.jar'
 info=zipfile.ZipInfo('neb-ide/lib/neb-ide.jar',(2026,1,1,0,0,0));info.external_attr=0o644<<16;info.compress_type=zipfile.ZIP_DEFLATED
 z.writestr(info,p.read_bytes())
PY

"$JDK/java" -cp build/classes:build/test app.neb.ide.WatchProtocolTest
