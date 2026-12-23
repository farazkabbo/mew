# Mac automatic editing and app control closeout

Current continuation: [fixed app commands, selected-source rewriting and MacVim automatic Apply](MAC_CORE_COMPLETION.md).
MacVim automatic mode is disabled by default and scoped to its GUI process; it never approves
source sharing. Nova and Xcode retain explicit Apply. The record below describes the earlier
JetBrains/Finder implementation.

The broader document continuation adds named row/cell/disclosure selection, focused writable text word selection, Bean approval, VS Code Insiders and VSCodium variants. See [current native-app support](MAC_NATIVE_APPS.md).

For the 2026-12-11 broader-app continuation, see [native app approvals and controls](MAC_NATIVE_APPS.md). This page records the earlier JetBrains/Finder closeout.

This continuation builds on `50fb717`, with Windows baseline `52c6e66`. The owner requested
remaining supported public-API work, specifically automatic JetBrains editing, and reserved
manual acceptance and Apple signing.

## Automatic JetBrains editing

Install the rebuilt plugin ZIP, enable **Tools → Automatically Apply Neb Edits**, and explicitly
select/verify your trusted Neb.app. This default-off choice persists per IDE installation. The
startup hook restarts one application-wide service when a project opens. Disabling the toggle,
resetting trust or unloading the plugin invalidates its epoch and stops the waiting helper.

The service captures a focused, writable local main editor on EDT **before waiting**. It keeps
that exact document, source revision, modification stamp, selection and frame. Document/caret/
selection listeners and the project editor-selection topic invalidate this source lease, even
when the user switches away and back. No source text or file path travels through availability.
The background waiter only asks the signed helper whether an edit is available for its IDE.

Each preparation has a random ID. The native broker returns only that ID in availability.
The service retires an ID after one attempt and sends it as `prepared` in automatic Hello.
Native checks that exact pending ID before taking the slot. A newer preparation cannot be
consumed by an older callback. The automatic source snapshot must predate preparation and be
no more than three minutes old. Native also rechecks the original capture's passive input
stamp, post-preparation mouse-motion counter, account, consent generation, process launch,
window and privacy before Offer and Commit.

The existing transaction still validates Ready/Commit/result nonces and deadlines. One guarded
WriteCommandAction makes one replacement. All source and epoch checks repeat on EDT immediately
before mutation. The plugin does not save, build, run, invoke arbitrary IDE actions or type into
terminals. Existing user-configured editor behavior remains the IDE's responsibility. Ordinary
Undo reverses the source replacement. Lost acknowledgments never trigger automatic retry.

An editor that changed, a newly enabled/connected watcher without a preceding source snapshot,
an expired edit, or intervening input may refuse automatic application. The waiting replacement
can still be applied deliberately with **Apply Neb's Prepared Edit** if it has not been consumed
or cancelled. Explicit Apply chooses the user's current selection; automatic mode never retargets
an old edit into a newly selected source buffer.

There are at most four idle watchers and four edit workers, with twelve total connection slots
including authentication handshakes. Idle waiters neither consume edits nor reserve Escape.
Waits are twenty seconds, helpers have a twenty-five-second hard lifetime, and edit transactions
retain their five-second absolute deadline. No local listening HTTP server or provider is added.

## Finder app-control extension

Hand can select list items, scroll/navigate collections, go Back with the Mac Command-[ mapping,
and double-click a proven ordinary folder. Folder opening repeats native hit/window/ancestry,
focus and deadline checks, then verifies its local file URL and filesystem identity twice.
Only owned, canonical directories inside the user's home qualify. Files, symlinks, ancestor
escapes, packages/applications, unsupported URL metadata and changed inode/device identity refuse.
NSWorkspace's public package check supplements explicit executable-package path exclusions.

This is useful folder navigation, not a blanket file launcher. Existing confirmed renaming,
app/site opening and document editing retain their separate policies. Source editor commands
continue to require their main source surfaces. Browser controls retain profile/site/private-
state/native-window checks. Sensitive controls, unknown trees and arbitrary process execution
do not gain permission through this extension.

## Review and tests

Integration-owner review and separate independent correctness/security reviews traced the actual Hand → pending broker → signed helper →
plugin → EDT mutation path, plus the Finder event boundary. Review addressed these concrete cases:

- Bind automatic requests to an exact preparation ID; reject an older callback before taking a
  replacement slot. Retire seen IDs so stale or uncertain edits cannot be retried in another file.
- Capture the source before waiting, require it to predate preparation, and invalidate leases on
  document, caret, selection and tab changes. Snapshot equality alone would miss switch-and-return.
- Reuse complete-stream preparation; partial generation never becomes an automatic edit.
- Keep automatic enable/disable epochs separate from ordinary explicit Apply, dispose listeners,
  kill idle helpers and avoid source changes after trust reset or plugin unload.
- Reserve editing capacity separately from idle watchers and keep idle waits out of Escape ownership.
- Suppress a queued “prepared” notice after a fast automatic transaction already consumed the edit.
- An independent review found that a retained folder could move away from click coordinates
  during blocking filesystem reads. A failing regression reproduced stale-hit acceptance. The
  final path now repeats coordinate hit testing after the reads and compares target identity;
  it also rereads the native file URL to detect a reused row.
- Refuse Finder package/file/symlink/ownership/path-escape cases and repeat filesystem/AX identity
  checks after revalidation. No file names or paths enter IPC, providers or logs.

Regression evidence includes failing tests before adding Watch/automatic Hello and Finder double-
click support. Tests exercise production wire parsing, source policy, automatic epochs, exact IDs,
preparation ordering, input invalidation, stale/malformed responses, filesystem identity changes
and ordinary two-phase editing. Real SDK compilation is separate from installed extension testing.
The final local native suite passed 735 application tests and 20 helper tests (two opt-in tests
ignored); strict all-target Clippy passed. The Java synthetic suite passed 64 assertions and
the plugin built against the installed SDK. Workspace lint, typechecks and all package tests
passed. Bundle/UI/transport checks and final CI are recorded separately in the PR and delivery; no live IDE document edits or
extension activation are performed by these tests.

## Remaining differences, classified

| Difference                                                   | Current status                                                                                                                 |
| ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------ |
| Unattended Xcode buffer editing                              | XcodeKit integration is a user-invoked source command; no verified public background-buffer API is used.                       |
| System-wide foreign native media sessions                    | No public equivalent to the Windows GSMTC reader is implemented. Supported player/browser adapters remain the actual coverage. |
| Dynamic native skip-availability flags                       | Native dictionaries inspected by this project lack matching flags; real commands are retained without invented state.          |
| Hiding from arbitrary external recorders                     | No universal public guarantee is established; explicit visible-overlay consent remains required.                               |
| Unrestricted monitor pixels or unknown application control   | Intentionally outside the positive privacy/input policy. Approved windows are composed on black; unsupported contexts refuse.  |
| Signing, extension activation and installed-version behavior | Owner release/manual acceptance steps.                                                                                         |

These are not a claim that every conceivable macOS application has been integrated. The current
supported workflows, policy refusals and API limits are recorded separately so “code complete”
does not silently turn into a universal compatibility promise.

## Primary API references

- [JetBrains services](https://plugins.jetbrains.com/docs/intellij/plugin-services.html) and
  [threading model](https://plugins.jetbrains.com/docs/intellij/threading-model.html): disposable
  service lifetime, background work and EDT source mutation.
- [Apple Xcode source extensions](https://developer.apple.com/documentation/xcodekit/creating-a-source-editor-extension):
  command invocation and source buffers.
- [MPNowPlayingInfoCenter](https://developer.apple.com/documentation/mediaplayer/mpnowplayinginfocenter):
  the documented API describes the calling app's media information; it does not establish the
  foreign-session reader required by Windows parity.
- [NSWindow sharing type](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum):
  a legacy sharing mechanism is not a universal third-party capture-exclusion contract.
