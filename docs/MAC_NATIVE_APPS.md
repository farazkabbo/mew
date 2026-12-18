# Additional native Mac applications

Current Mac handoff: [core implementation, checks and acceptance](MAC_CORE_COMPLETION.md).
The basic media release scope is **Spotify, Apple Music and supported browser media**. Existing
optional adapters remain available. Source editing includes new writing, local literal replacement
and an explicitly approved bounded rewrite; MacVim also has default-off automatic Apply.
Use [setup and exact contracts](MAC_DEDICATED_INTEGRATIONS.md) for installation.
Automated checks, installed-app acceptance and Apple publisher signing are separate.

Background feasibility record: [OS and privacy boundaries](MAC_FINAL_FEASIBILITY.md). The core handoff above records the latest app-control and source-editing changes.

Current source update: [verified crop attribution](MAC_SOURCE_ATTRIBUTION.md). Display crops use exact ownership and pinned browser identities; mixed sources stay generic.

iA Writer (`pro.writer.mac`) now joins the explicit control catalogue. Its exact identity and macOS accessibility support are documented by [iA troubleshooting](https://ia.net/writer/support/help/trouble-shooting) and [iA accessibility](https://ia.net/writer/support/help/accessibility?platform=mac). Named focused native tables/outlines/lists accept vertical navigation only; see [the adapter closeout](MAC_ADAPTER_CLOSEOUT.md).

Updated 2026-12-11 on `feature/macbook`. Windows baseline: `origin/main` through `52c6e66`.
This adds a device-local approval path to the existing app, rather than a separate Mac product.

## What you can use

Open Neb Settings → Privacy → Other native apps. Start the app you want to use, choose
**List running apps**, select it and approve the native confirmation. Reading is the default.
For CotEditor, TextMate, BBEdit, LibreOffice, Bean, Scrivener 3, iA Writer, FSNotes and Ulysses, a separate checkbox enables the supported
editing controls. Removal cancels active work. An app update changes its code hash and requires
approval again. A saved approval is permission to attempt verification, not permission to read
any window belonging to that app.

Existing built-in document apps, browser profiles, Finder and IDE companions keep their own
adapters. Xcode uses its explicit source command; JetBrains has opt-in automatic source editing.
Additional eligible signed apps can be approved for screen questions, OCR, Circle/Clip, verified
multi-window composition and cursor observation under their existing feature consent. Editing
supports ordinary writable native text controls, conservative document navigation, scrolling and
named primary clicks. Named document rows/cells and disclosure triangles support single-click
selection. Double-click word selection requires a named writable text control that already holds
focus; double-clicking a row, link, button or readonly text is refused. It does not provide arbitrary menus, terminal commands or arbitrary key chords.

The additional approval catalogue is separate from the built-in adapters. TextEdit, Preview,
Pages, Numbers, Keynote, Word, Excel and PowerPoint retain their existing standard native paths.
Finder, VS Code/Cursor and their supported variants, JetBrains and Xcode retain their dedicated
capture/control or companion contracts. Nine optional document producers is not the total app list.

## Dedicated source-only producers

MarkEdit, Nova and MacVim now use the same explicit signed **read** approval with independent
source-producer proofs. They do not join the nine optional generic native control producers or
automatic capture classification. New-writing generation sends the user instruction alone and
inserts at an empty caret. A separate literal flow preserves the exact replacement without source
upload. Selected-source rewrite requires Neb's native exact-excerpt approval and a selection of at
most 2,000 UTF-16 units; unchanged original-source proofs remain mandatory. MarkEdit applies through
its fixed bridge; Nova requires explicit Apply; MacVim can opt in to process-scoped automatic Apply
for prepared edits. Automatic Apply never approves excerpt sharing. Nova additionally requires
workspace Apply confirmation and an independent canonical native AXDocument match before
disclosure/commit; this is document binding, not XPC parent attestation.
The read approval grants no pixels; whole-window capture policy remains unchanged and can refuse
these apps. See [setup, data boundaries and limits](MAC_DEDICATED_INTEGRATIONS.md).

## How permission stays tied to the app

`screen/mac/native_apps/` stores an empty-by-default local registry. Approval pins the executable
path, code identifier, publisher and code hash from the live signed process. The native dialog
starts on Cancel. Only the exact bundled settings webview can request changes; hosted pages and
model output cannot grant permission. Storage is bounded, owner-only and atomically replaced.
Corrupt or unsafe storage disables this optional path without disabling the built-in adapters.

`native_support.rs` combines that grant with a fresh, bounded whole-window check. The native
window must match its process, identity and geometry and expose a complete standard nonmodal
Accessibility tree. Secure fields, embedded web content, DOM markers, unknown roles and incomplete
metadata cause refusal. Capture, background composition and retained crops repeat these checks.

`native_controls.rs` checks the target, ancestry, focus, hit location, names and writable state
for each input. A short native lease follows independent whole-window verification; input then
rechecks identity, consent, account generation and revocation before delivery. Updating approvals
invalidates pending work. Nothing treats a bundle ID or a settings checkbox as live authority.

## Support limits

Unknown signed apps receive read-only approval. The control catalogue is positively restricted
to the nine document producers above. Known terminal, system, sensitive and browser families are
excluded from this optional route. Bundle metadata cannot identify every possible unknown app's
purpose: an unrecognized terminal could qualify for read-only approval if it exposes an otherwise
eligible native tree. It cannot receive control through this path. Browser approval still requires
the browser companion/profile evidence; a native approval does not authorize embedded web content.

This is a conservative compatibility contract, not a promise that every version of these apps
exposes suitable Accessibility controls. Actual installed-app acceptance remains owner testing.
No verified public generic foreign media-session adapter, universal native skip flags,
recorder-invisibility guarantee or unattended Xcode source-buffer contract is implemented.
Unsupported contexts refuse rather than silently weakening the check.

## Review and automated verification

Independent flow and security reviews traced capture, retained use, cursor observation and input.
The security review found that unknown signed apps could otherwise inherit editing; the positive
control catalogue now applies during approval, lookup, grant refresh and input. Follow-up review
confirmed that fix. A further regression test rejects DOM markers hidden behind ordinary AX roles.
Tests also cover strict requests, registry permissions, revocation/identity checks, ad-hoc peer
refusal, window proof, control paths and safe settings rendering.

The final verification record is in the branch delivery notes below. Automated fixtures use
synthetic processes, images, controls and mocked providers. They do not establish real input
receipt, third-party application compatibility, paid-provider behavior or publisher signing.
See [the manual guide](../desktop/MAC_TESTING.md) for the owner-run checks.

## Public API references

- [Apple Accessibility elements](https://developer.apple.com/documentation/applicationservices/axuielement)
- [Apple running application inventory](https://developer.apple.com/documentation/appkit/nsworkspace/runningapplications)
- [CotEditor identifier](https://github.com/coteditor/CotEditor/discussions/2112)
- [TextMate preferences](https://macromates.com/textmate/manual/updating)
- [BBEdit preferences](https://barebones.com/support/bbedit/ExpertPreferences.html)
- [LibreOffice build identifier](https://github.com/LibreOffice/core/blob/master/configure.ac)

## Initial native approval verification, commit `5d257c0` (2026-12-11)

- Workspace lint/type checks and 2,464 package tests passed (including 415 backend tests).
- Rust: 754 app tests and 21 helper tests passed; two opt-in tests ignored. Strict all-target
  Clippy and Rust formatting passed.
- Desktop UI: all 28 model-free overlay tests passed, including the new approval entry point.
  The seven dedicated native-app settings tests also passed.
- Synthetic capture/OCR/FFI and signed browser/Safari/IDE peer fixtures passed. ARM execution
  and Intel bridge cross-compilation are distinct from installed Intel app acceptance.
- JetBrains compiled/packaged against the installed SDK; 64 Java policy, transport, transaction,
  lifecycle and watch assertions passed. Xcode's 36 synthetic checks passed.
- The current Mac debug `.app` built and passed deep/strict local ad-hoc signature verification.
  No Apple publisher signature or notarization was performed.
- Shipped-output secret scanning and Git whitespace checks passed. Test servers stopped.
- Fresh main fetch remained `52c6e66`, already included. Remote CI for the new commit is checked
  separately after push; earlier green runs do not establish the new commit's result.

## Document and browser compatibility continuation

VS Code Insiders (`com.microsoft.VSCodeInsiders`), VSCodium (`com.vscodium`) and VSCodium Insiders
(`com.vscodium.VSCodiumInsiders`) now share the existing VS Code/Cursor main-source adapter.
They require the same complete Monaco textarea/EditContext ancestry, writable value and exact
focused native window. Terminals, REPLs, debug/chat, previews, webviews, missing ancestors and
secure fields do not inherit editing permission. `code.exe` blocks all these variants; precise
channel and VSCodium family aliases are also supported. Wire labels identify provenance only.

Bean uses explicit local app approval, not this Electron source contract. Its public help
identifies the exact preference domain and standard Cocoa text/document controls. Every signed
runtime process, window and control must still pass the existing checks. SubEthaEdit remains excluded: its released identity is now verified, but no positive
source-only control binding separates its editor from script execution surfaces. See the
[current producer sweep](MAC_APP_MEDIA_COMPLETION.md#app-control-sweep).

Paired browsers now support multiple profiles in one browser process. A fresh capture/Hand
probe queries at most eight trusted exact-PID/bundle connections under one two-second deadline.
Exactly one focused normal window must match native geometry, and its exact tab/document is
refreshed after querying siblings. Duplicate, changed or ambiguous evidence refuses. Retained
and display checks use their exact existing profile binding; a sibling cannot substitute.
See [browser companion architecture](MAC_BROWSER_COMPANION.md).

Producer references:

- [Microsoft channel domains](https://github.com/microsoft/vscode/blob/main/copilot_shim/REQUIREMENTS.md)
- [VSCodium product identities](https://github.com/VSCodium/vscodium/blob/master/prepare_vscode.sh)
- [Bean native controls and identifier](https://www.bean-osx.com/bean_help/index.html)

The review also identified an existing retained browser provenance defect: refreshing the mutable
window cache after navigation could attach page B's source to page A's captured image. Frames now
own the exact companion source identity and refresh it independently of discovery. Source-less
legacy browser captures omit title/URL attribution. This is separate from their existing capture
privacy adapter and does not grant new page access. VSCodium Handoff metadata also uses the
existing guarded VS Code producer path, with the same account, blocklist and native-window checks.

## Compatibility review and verification

The follow-up independent review traced browser profile selection through the native broker,
extension and retained/display consumers; editor variants through source ancestry and family
blocks; native selections through repeated target/focus/hit proofs; and VSCodium Handoff through
its existing metadata-only consent/account/native-window checks. It identified the retained
provenance defect above and rechecked the frame-owned fix with no remaining actionable finding.
The source module is separate (`browser_source.rs`) from discovery and display authority.

The continuation's final checks are recorded in the implementation plan and PR. These checks
remain synthetic/source/build verification. Unknown-app control, arbitrary browser/site automation,
unrestricted monitor pixels, generic foreign media sessions, unavailable native skip flags,
unattended Xcode buffers and universal recorder invisibility remain explicit boundaries.

Final continuation verification: **769 app + 21 helper Rust tests** passed (two opt-in tests
ignored), strict all-target Clippy, workspace lint/type checks, **2,464 package tests** and
**28 desktop UI tests** passed. Native bridges/signed peers, 64 JetBrains and 36 Xcode synthetic
assertions passed. The rebuilt Mac debug bundle passed deep/strict local ad-hoc signature
verification; shipped-output secrets, formatting and whitespace checks passed. Test servers
stopped. The [implementation record](superpowers/plans/2026-12-11-mac-compatibility.md) separates
these results from remote CI and installed-app acceptance.
