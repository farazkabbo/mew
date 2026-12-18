# Mac source companions: implementation and acceptance

Current Mac handoff: [core implementation, checks and acceptance](MAC_CORE_COMPLETION.md).
The basic media release scope is **Spotify, Apple Music and supported browser media**. Existing
optional adapters remain available. Source editing includes new writing, local literal replacement
and an explicitly approved bounded rewrite; MacVim also has default-off automatic Apply.
Use [setup and exact contracts](MAC_DEDICATED_INTEGRATIONS.md) for installation.
Automated checks, installed-app acceptance and Apple publisher signing are separate.

Additional ordinary native applications have a separate [local approval path](MAC_NATIVE_APPS.md); it does not replace JetBrains or Xcode source ownership.

## Dedicated source-only continuation (2026-12-12)

Nova and MacVim reuse the broker for new text at an empty source caret and literal replacement
of one selected range. MarkEdit uses a fixed direct public EditorView/immutable-state bridge.
New-writing generation uploads the user instruction alone. A separate explicit selected-source
rewrite shares only a bounded excerpt after Neb's native preview/approval, then applies only to the
same unchanged source. MacVim has default-off process-scoped automatic Apply; Nova remains explicit.
These producers gain no capture classification or generic AX input authority.
Native signed read approval, one source window, focus/account/consent and fresh source guards
remain required. Nova additionally combines a workspace Apply confirmation with independent
canonical AXDocument matching before disclosure/Commit; it is a document-bound trusted producer contract,
not OS-attested XPC host ownership. Nova queued edits are explicitly not revision CAS.

App resources include installable Nova/MacVim ZIPs and standalone guides. Use
[canonical setup and limits](MAC_DEDICATED_INTEGRATIONS.md), [Nova](../ide-companion/nova/README.md),
[MacVim](../ide-companion/macvim/README.md), [MarkEdit](../ide-companion/markedit/README.md), and
[final verification](MAC_DEDICATED_VERIFICATION.md). The JetBrains/Xcode-specific history and
counts below describe their earlier implementation; their source-selection behavior is unchanged.

## What is implemented

Both IDE families now share Neb's existing Hand/Write generation path. Native Rust recognizes
exact supported bundle IDs and routes source replacements to a separate IDE broker. It buffers
Write streams until a valid Done message; partial/error/duplicate completion streams cannot queue
an edit. Hand stops planning after preparation. Ordinary browser/document streaming is unchanged.

The broker holds one wiping RAM slot, bound to the captured IDE process launch/window, current
account, consent generation and a two-minute expiry. It reserves Escape while work is waiting or
in flight. Escape, stop, sign-out/account replacement, privacy reset, pause and a new preparation
invalidate the epoch. One expiry worker clears unused slots. There are at most four editing workers, four metadata waiters and twelve total connections,
with one five-second absolute deadline per edit transaction. Idle waiters do not own Escape.

The user invokes **Apply Neb's Prepared Edit** in the source editor, or enables JetBrains automatic
mode as described in [the control closeout](MAC_AUTOMATIC_CONTROL.md). That command's current
selection is the explicit destination. The plugin authenticates Neb, snapshots its source buffer,
receives an offer, checks its context, and sends Ready. Neb rechecks native authority before
Commit. The plugin checks the same buffer revision, selection, lifetime and deadline immediately
before one replacement. One normal IDE Undo reverses the change. Acknowledgment determines
applied/refused; an absent or invalid acknowledgment is uncertain and never automatically retried.

This implements a source editing workflow in both IDE families. It does not claim the same
unrestricted background automation model as Windows. Public XcodeKit supplies source buffers
only in a user-invoked command. Generic IDE menus, terminals, run/save/build/debug actions and
arbitrary applications do not gain authority through these companions.

## Where the code lives

| Responsibility                                                   | Files                                                               |
| ---------------------------------------------------------------- | ------------------------------------------------------------------- |
| Pending ownership, expiry and cancellation                       | `desktop/src-tauri/src/ide_companion/mod.rs`                        |
| Socket endpoints, native target checks, truthful result feedback | `ide_companion/server.rs` under the same native directory           |
| Strict frames and actual two-phase transaction                   | Native `ide_companion/protocol.rs`, `transaction.rs`, `deadline.rs` |
| Exact signed peers, editor publisher and process lifetime        | `desktop/src-tauri/src/browser_companion/auth.rs`                   |
| One-shot authenticated JetBrains relay                           | `desktop/src-tauri/src/bin/neb-browser-host.rs --editor`            |
| Complete generation before preparation                           | `desktop/src-tauri/src/screen/mac/hand.rs`                          |
| Readiness notices and Escape ownership                           | `hand_controls.rs`, `mac_shortcut.rs`, local Mac settings help      |
| JetBrains public source editor action and trust                  | `ide-companion/jetbrains/src/app/neb/ide/`                          |
| Xcode public source command and shared-container client          | `ide-companion/xcode/`                                              |
| Unsigned embedded appex packaging                                | `desktop/scripts/build-xcode-companion.mjs`                         |

The [protocol](../ide-companion/PROTOCOL.md) specifies exact fields and rejection conditions.
The [setup guide](../ide-companion/README.md) explains installation and owner configuration.
Neither companion adds a backend, runtime model service or API-key file.

## Review findings addressed

The implementation workers produced initial code but hit their usage limit before final review.
The integration owner completed and reviewed the final code; this is not an independent final
review. The review found and fixed these issues with regression coverage where applicable:

- Deferred Write initially needed a dedicated complete-stream path. New tests demonstrate that
  text is queued only after valid completion and cannot be taken twice.
- The transaction needed a fresh authority/deadline check before disclosing an Offer, in addition
  to its pre-Commit check. A failing fixture demonstrated disclosure after invalidation; it now
  sends no replacement in either cancellation or expiry cases.
- Xcode replacement needed an independent same-revision check, and completion needed to refuse
  cancellation during staging. Both synthetic regressions failed before their fixes.
- A waiting edit needed shared global Escape ownership after the Hand panel finished. Cancellation,
  replacement and expiry release the slot; active workers retain the key until cleanup.
- Native workers now authenticate the exact signed sender before reading the context frame and
  share one absolute deadline across Hello, authentication, Offer, Ready, Commit and acknowledgment.
- A wrong IDE cannot consume another IDE's pending slot. A consumed transaction is never requeued.
- The applied-edit log must not enter Neb's unrelated file-rename Undo queue. It instructs normal
  IDE Undo instead. Late feedback is bound to account/generation and cannot overwrite a new epoch.
- Partial native payload reads and serialization/relay failure paths clear temporary byte buffers.
  Java/Swift immutable runtime strings are ordinary in-memory objects, not a guaranteed secure heap.
- JetBrains app updates invalidate build pins. A visible Reset Neb Companion Trust action now
  clears old pins without automatically trusting a replacement.
- Unsigned packaging copies framework symlinks verbatim and preserves input app entitlements in
  separate owner-signing files; it modifies a temporary copy, not the working app.

## Automated verification boundary

The checks run actual production policy/transaction code with synthetic Unicode source buffers,
framed transports, stale contexts, cancellation, deadlines, malformed messages and uncertain ACKs.
The JetBrains plugin is compiled and packaged against the locally installed IntelliJ SDK. Swift
uses the installed XcodeKit SDK for command typechecking and executable linking. Native signed
peer fixtures exercise expected helper identity and reject impostors, endpoint confusion and a
non-JetBrains parent. They do not forge an Apple or JetBrains publisher certificate.

The initial explicit-companion verification passed 728 native application tests and 19 helper tests (two opt-in native
tests ignored), strict all-target Clippy, formatting, workspace lint/typechecks and all 2,457
workspace tests, including the backend's 415 tests. All 28 desktop overlay UI tests passed.
The actual Java policy/transport/transaction checks passed 42 assertions; the Swift source,
protocol, cancellation and Unix socket checks passed 36. The JetBrains ZIP built against the
installed SDK. Xcode command typechecking and actual unsigned appex executable linking passed.
The Mac debug app built and passed deep/strict local signature verification. Existing native
bridge, browser and Safari signed peer fixtures and the new IDE signed sender fixture passed.
The shipped-output secret scan and Git whitespace check passed. Final-head CI is reported
separately in the PR. These checks do not prove extension activation or real source-editor acceptance. No actual IDE source
file, browser page, provider call or simulated cross-app typing is used for these fixtures.

## Automatic JetBrains continuation

Automatic mode is now implemented, default off, with an application service/startup hook,
explicit trust/enable controls, source-event leases and exact prepared IDs. It uses the same
guarded source transaction; Xcode's public command remains user invoked. See
[architecture/review](MAC_AUTOMATIC_CONTROL.md) and [enable instructions](../ide-companion/jetbrains/README.md).
The initial test counts above describe the earlier explicit-only tree; the current closeout/PR
records the final automatic and Finder verification separately.

## Manual checklist for the owner

Signing and these installed-app checks remain with you:

- Install the JetBrains ZIP, then verify Tools/Find Action can find Apply and Reset Trust.
  Select your trusted Neb.app. Confirm a rebuilt app refuses the old pin until explicit reset.
- Provision/sign both Xcode and Neb with the same allowed App Group. Enable the source extension,
  restart Xcode if needed, and verify its Editor command appears. Unconfigured packaging should
  remain unavailable; it must not silently fall back to unrestricted typing.
- For each intended IDE product/version, prepare an insertion with Neb, focus one writable local
  source editor, invoke Apply, and inspect the exact result. Repeat with a selected replacement,
  emoji/non-ASCII source, CRLF lines and an empty selection. Undo must restore the original.
- Between invocation and application, change selection, edit the document, switch tab/window or
  focus, open a modal dialog, close the project, or make the document read-only. Expect refusal.
- Refuse terminal, console, debugger, chat, preview, remote file, multi-caret and unknown contexts.
  Preparing does not run/save/build the source or trigger an arbitrary IDE action.
- While waiting, press Escape, pause Screen Coach, disable click/type consent, sign out, switch
  account or prepare a replacement. The earlier edit must not apply. Wait over two minutes and
  verify the pending edit expires. A second command must not repeat a consumed edit.
- Stop Neb/its helper during the transaction. An uncertain result must request inspection and
  must never retry automatically. If an edit already happened, ordinary IDE Undo remains available.
- Verify settings help and prepared/applied/refused notices agree with actual behavior. Confirm
  ordinary browser/document Hand/Write, the island, sign-in and the Mac summon shortcut still work.

The separate [Mac parity ledger](MAC_PARITY.md) retains public macOS API limits, including generic
foreign Now Playing enumeration and unavailable native skip flags. These companions do not make
those limitations disappear or establish universal support for arbitrary browser/IDE forks.
