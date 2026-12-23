# Xcode source command companion

The public XcodeKit API gives the extension a buffer when the user invokes its command.
Neb prepares the replacement first; **Editor → Neb Xcode companion → Apply Neb’s Prepared Edit**
applies it to the command's current selection after fresh checks. There is no unrestricted
background source editing, terminal control, save/run command or simulated keyboard fallback.

## Automated local checks

```sh
bash ide-companion/xcode/test.sh
node --test desktop/scripts/build-xcode-companion.test.mjs
```

The Swift script runs synthetic Unicode/range/revision/protocol/cancellation/socket tests,
then typechecks the real command against the installed XcodeKit framework with the application
extension restriction enabled. It never opens an Xcode document or activates the extension.

## Package an unsigned artifact

Build Neb.app first, then pass its absolute canonical path:

```sh
node desktop/scripts/build-xcode-companion.mjs --app /absolute/path/Neb.app
```

This creates a new temporary copy with `Contents/PlugIns/NebXcodeExtension.appex`, its executable,
XcodeKit framework and command Info.plist. It leaves the input app untouched. The output JSON
names the copy and entitlements files and states `signed:false`, `activated:false`. This form
is deliberately unconfigured; it proves compilation/linking, not an activatable App Group.

Once the owner has an Apple Team and registered group, rerun with both options:

```sh
node desktop/scripts/build-xcode-companion.mjs --app /absolute/path/Neb.app \
  --team OWNERTEAM1 --app-group OWNERTEAM1.app.mew.desktop.shared
```

Replace these illustrative values with the owner's actual matching configuration. The packager
emits the parent and extension entitlements and sets `NebIDEAppGroup` in both Info.plists.
It does not create a Team, register a group, obtain profiles, sign, notarize or install anything.
Use the generated `app.entitlements` and `extension.entitlements` in the owner signing workflow;
sign embedded framework, extension, helper and outer app in dependency order and verify the
final bundle. A changed bundle invalidates its old signature until it is signed again.

The owner must provision the same allowed App Group for both binaries. The extension is
sandboxed and connects only inside that shared container. Both endpoints authenticate exact
live processes and the same publisher; missing group permission or signatures refuse service.
Do not relax authentication to make an unsigned test package load.

## Owner activation and acceptance

After signing/installing the app, enable its Xcode Source Editor extension in macOS extension
settings and restart Xcode if required. Confirm the command appears in Xcode's Editor menu.
Prepare in Neb, select one destination range in a source editor, invoke Apply and inspect the
document. Use normal Undo. Test stale revision/selection, cancellation and expiry using the
[manual checklist](../../docs/MAC_IDE_COMPANIONS.md). Menu placement varies by macOS/Xcode version.
