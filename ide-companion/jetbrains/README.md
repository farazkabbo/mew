# JetBrains companion

## Build

From the repository root:

```sh
bash ide-companion/jetbrains/test.sh
INTELLIJ_HOME='/Applications/IntelliJ IDEA CE.app/Contents' bash ide-companion/jetbrains/build.sh
```

The build uses that IDE's bundled JBR and public platform JARs. `INTELLIJ_HOME` defaults to the
path above. No Gradle download is needed. The output is `ide-companion/jetbrains/build/neb-ide.zip`;
build outputs are ignored. Only this plugin's classes/resources are packaged, not JetBrains JARs.
The test script also runs without an IDE when JAVA_HOME points at a JDK17+ installation.

For release, the owner must set `NEB_APPLE_TEAM_ID` to Neb's actual 10-character Apple Team ID
when building. This injects a publisher requirement into the generated Trust class. Never ship
an unconfigured development plugin as a publisher-verified release. The default local build
instead requires an explicit development-trust warning and pins both app/helper CDHashes.

## Install and use (manual)

1. In the IDE's Plugins settings choose Install Plugin from Disk and select the ZIP. Restart if
   requested. This repository does not install or enable it automatically.
2. Keep Neb running. Prepare an edit using Neb as described in the parent guide.
3. Focus one writable, local file's main editor and select its destination range. Tools →
   **Apply Neb's Prepared Edit** (also Find Action) starts the explicit transaction.
4. First use asks you to choose **Neb.app** and confirm its verified build. Only select the app
   you built or obtained from your trusted publisher. After this dialog, invoke the action
   again if focus has not returned to the source editor before preparation expires.
5. After rebuilding/updating Neb, Tools → **Reset Neb Companion Trust** clears the old pin.
   The next Apply command asks for the replacement; reset alone grants nothing.

The action refuses consoles, terminals, previews, viewers, remote/nonlocal documents, multiple
carets, changed selections/revisions, modal windows and a different active frame. It uses one
public WriteCommandAction and one document replacement, leaving the IDE's normal Undo history.
It does not save, run, open files or execute arbitrary IDE actions.

Exact native products: IntelliJ IDEA/CE, PyCharm/CE, WebStorm, CLion, GoLand, Rider, RustRover,
PhpStorm, RubyMine, DataGrip and AppCode. The plugin declares platform build232 minimum;
retired products or IDE versions lacking that platform do not become supported merely because
the native identity is listed. Plugin API compatibility beyond the locally compiled SDK still
needs the owner's installed-version acceptance.
