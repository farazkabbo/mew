# Additional native Mac applications

Updated 2026-12-11 on `feature/macbook`. Windows baseline: `origin/main` through `52c6e66`.
This adds a device-local approval path to the existing app, rather than a separate Mac product.

## What you can use

Open Neb Settings → Privacy → Other native apps. Start the app you want to use, choose
**List running apps**, select it and approve the native confirmation. Reading is the default.
For CotEditor, TextMate, BBEdit and LibreOffice, a separate checkbox enables the supported
editing controls. Removal cancels active work. An app update changes its code hash and requires
approval again. A saved approval is permission to attempt verification, not permission to read
any window belonging to that app.

Existing built-in document apps, browser profiles, Finder and IDE companions keep their own
adapters. Xcode uses its explicit source command; JetBrains has opt-in automatic source editing.
Additional eligible signed apps can be approved for screen questions, OCR, Circle/Clip, verified
multi-window composition and cursor observation under their existing feature consent. Editing
supports ordinary writable native text controls, conservative document navigation, scrolling and
named primary clicks. It does not provide arbitrary menus, terminal commands or arbitrary key chords.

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
to the four document producers above. Known terminal, system, sensitive and browser families are
excluded from this optional route. Bundle metadata cannot identify every possible unknown app's
purpose: an unrecognized terminal could qualify for read-only approval if it exposes an otherwise
eligible native tree. It cannot receive control through this path. Browser approval still requires
the browser companion/profile evidence; a native approval does not authorize embedded web content.

This is a conservative compatibility contract, not a promise that every version of these apps
exposes suitable Accessibility controls. Actual installed-app acceptance remains owner testing.
macOS public APIs still do not offer unrestricted foreign media-session enumeration, universal
skip flags, guaranteed invisibility to every recorder or unattended Xcode source-buffer ownership.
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

## Final branch verification, 2026-12-11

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
