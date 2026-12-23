# Neb on macOS

Current Mac handoff: [core implementation, checks and acceptance](MAC_CORE_COMPLETION.md).
The basic media release scope is **Spotify, Apple Music and supported browser media**. Existing
optional adapters remain available. Source editing includes new writing, local literal replacement
and an explicitly approved bounded rewrite; MacVim also has default-off automatic Apply.
Use [setup and exact contracts](MAC_DEDICATED_INTEGRATIONS.md) for installation.
Automated checks, installed-app acceptance and Apple publisher signing are separate.
The [automated verification report](MAC_AUTOMATED_VERIFICATION.md) records current results,
repeatable commands and the isolated native-window test boundary.

Background feasibility record: [OS and privacy boundaries](MAC_FINAL_FEASIBILITY.md). The core handoff above records the latest app-control and source-editing changes.

Current source update: [verified crop attribution](MAC_SOURCE_ATTRIBUTION.md). Display crops use exact ownership and pinned browser identities; mixed sources stay generic.

For the completed adapter scope, supported media players and specific remaining differences, read [the closeout](MAC_ADAPTER_CLOSEOUT.md).

The 2026-12-11 continuation adds [explicit native app approvals](MAC_NATIVE_APPS.md), including additional read-only apps and guarded editing in nine document producers. Start there for setup and the exact compatibility boundary.

Neb's Mac app is built in the **same Tauri project as Windows**. It is a normal downloadable
`.app`/DMG distribution, not a separate Mac App Store product. The shared notebook, account,
API routes, model contracts and product UI stay in this repository. Mac-specific Rust and
Swift adapters handle operating-system integration.

This page describes the current `feature/macbook` implementation. The original Windows-only
porting proposal is historical and remains available in Git history. Source implementation,
automated verification and real installed-app acceptance are separate statuses.

## Read these first

1. [Current feature parity and limits](MAC_PARITY.md): what is implemented and where Windows
   and Mac still differ.
2. [Manual testing guide](../desktop/MAC_TESTING.md): open the correct build, sign in, grant
   permissions and exercise each feature with disposable test data.
3. [Dedicated source/media setup](MAC_DEDICATED_INTEGRATIONS.md): MarkEdit direct insertion,
   Nova/MacVim explicit Apply, private media provisioning and Roon zone selection.
4. [IDE companion setup](../ide-companion/README.md): JetBrains automatic/explicit editing and
   Xcode's explicit source command, including local builds and owner activation.
5. [App-control closeout](MAC_AUTOMATIC_CONTROL.md): automatic source ownership, folder navigation,
   review findings and verification boundaries.
6. [Desktop release guide](DESKTOP_RELEASE.md): signing, notarization, updates and distribution.

## Architecture in plain terms

The notebook is the same web application used in a browser. Tauri places it inside a native
Mac window using WKWebView, and Rust supplies narrowly scoped local capabilities. The backend
is still hosted or run separately in development; installing the Mac app does not install a
FastAPI server or move provider API keys into the user's app.

Shared modules define model messages, validation, study state, drawing/ink, clips, Handoff and
cursor behavior. The Mac runtime under `desktop/src-tauri/src/screen/mac/` supplies capture,
privacy, native panels, input, media adapters and account-bound orchestration. Windows keeps
its Win32/WinRT adapters under the same desktop project. New shared features can therefore
reach both apps without copying the web app into a second repository.

| Layer               | Mac implementation                                                                                 |
| ------------------- | -------------------------------------------------------------------------------------------------- |
| Desktop shell       | Tauri2, Rust, WKWebView, shared notebook and bundled local overlay pages                           |
| Capture/privacy     | ScreenCaptureKit, public Accessibility metadata, Vision OCR, local redaction                       |
| Credentials/sign-in | Browser sign-in, native account binding and origin-scoped Keychain storage                         |
| Native tools        | Island, drawing, Circle/Ask, clips, studies, Hand, cursor modes and chores                         |
| Media               | Eight built-in adapters, four configured local providers and approved browser companions           |
| JetBrains editing   | Optional Java17 plugin, pinned signed helper, guarded source transaction; automatic mode is opt-in |
| Xcode editing       | Optional Swift/XcodeKit user-invoked source command and shared App Group                           |
| Packaging           | `.app`/DMG through Tauri; owner signing/notarization and extension provisioning                    |

## Local development

Use the repository's existing root environment files for the web/API services. The IDE
companions have no provider keys or backend of their own. Never copy server secrets into
bundled frontend variables or extension packages.

From the repository root, build the Mac app with:

```sh
MACOSX_DEPLOYMENT_TARGET=14.0 pnpm --config.verifyDepsBeforeRun=false --filter @mew/desktop exec tauri build \
  --debug --bundles app --config src-tauri/tauri.macos.conf.json
```

The local app is `desktop/src-tauri/target/debug/bundle/macos/Neb.app`. A local build may need
its helper and outer app development signatures refreshed after rebuilding; follow the
release/testing guides. Local verification signatures are not Apple publisher signing.

Use Control+Shift+N to summon the notebook, Control+Shift+I for tools, and hold
Control+Shift+Space to talk. Settings expose permission, privacy and shortcut status. Escape
stops pending work. The owner's physical summon-key check is distinct from simulated tests.

## Release and compatibility boundaries

Apple signing, registered App Groups, Safari/Xcode activation, notarization, real updates and
installed-version acceptance remain owner release work. Their source/build implementation does
not prove those deployment steps. The app requires macOS14+; supported browser/IDE versions and
actual Accessibility trees still need installed-app testing.

Generic foreign system media enumeration, unavailable native skip-state flags and universal
third-party recorder exclusion have no verified public implementation here. Xcode still needs
a user-invoked source command. Unknown/private app contexts and arbitrary terminal/build/run
commands are refused by the product's authority policy. These limits are listed separately in
the parity ledger rather than disguised as manual-test checkboxes.
