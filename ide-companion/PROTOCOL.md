# Neb IDE edit protocol v1

The source companions share the authenticated local broker, but have distinct entry points.
JetBrains/Xcode apply a prepared replacement to the source command's captured range; JetBrains
also supports separately enabled automatic Apply. Nova/MacVim accept new insertion at an empty
caret or local literal replacement at a nonempty range. MacVim has a default-off, process-scoped
automatic Apply mode; Nova remains explicit. MarkEdit uses its fixed direct bridge rather than
this socket protocol. [The core handoff](../docs/MAC_CORE_COMPLETION.md) describes current scope.

A prepared edit occupies one wiping RAM slot for at most 120 seconds. Preparation is not an
application result. Prepared Apply sends only opaque IDs, a source digest and bounded selection
metadata from the plugin to Neb. It does not upload source or paths. A separate explicit
Nova/MacVim rewrite protocol below requests a bounded selected excerpt and requires **Neb-owned
native human consent** before provider disclosure. No plugin adds its own provider or API key,
arbitrary IDE action, shell, save/run authority or generic keyboard/console control.

## Framing and exact messages

UTF-8 JSON objects, each prefixed by its unsigned **little-endian 32-bit byte count**. Limit
131072 bytes per frame. Deny unknown fields, wrong types, oversized/partial frames and
unexpected message order. One transaction per connection; never retry an uncertain mutation.
All IDs (`session`, `document`, `request`) use lowercase UUID-shaped strings. Session/request
IDs are random. Nova document IDs are domain-separated SHA-256 canonical local-path digests
truncated to 128 bits and formatted identically; they are opaque local metadata, not random IDs. A revision is
64 lowercase SHA-256 hex characters over the source buffer's UTF-8 bytes. All source offsets
and lengths are UTF-16 units, up to 4000000; validate 0 <= start <= end <= length and reject
surrogate-splitting ranges locally. Replacement text is 1..12000 Unicode scalar values,
without NUL/C0 controls except tab, CR and LF for the legacy prepared-edit wire contract. The new
source-only/literal/selected-source paths additionally bound output to 12,000 UTF-16 units and
refuse Cc/Cf controls and lone surrogates, allowing tab/newline. Never print wire payloads.

1. Plugin -> Neb:
   `{"type":"hello","version":1,"ide":"jetbrains|xcode|nova|macvim","session":"UUID","idePid":123,"document":"UUID","revision":"HEX64","start":0,"end":0,"length":0}`
2. Neb -> plugin:
   `{"type":"offer","version":1,"request":"UUID","session":"UUID","document":"UUID","revision":"HEX64","start":0,"end":0,"length":0,"text":"replacement","expiresAtUnixMs":123}`
3. Plugin validates captured source context, deadline and exact echo fields, then -> Neb:
   `{"type":"ready","version":1,"request":"UUID","session":"UUID","document":"UUID","revision":"HEX64","start":0,"end":0,"length":0}`
4. Neb rechecks account, generation/consent, exact native IDE process/window and pending expiry,
   then -> plugin:
   `{"type":"commit","version":1,"request":"UUID","session":"UUID","document":"UUID","revision":"HEX64","start":0,"end":0,"length":0,"expiresAtUnixMs":123}`
5. Plugin revalidates immediately on its mutation thread (including absolute expiry), performs
   one replacement and -> Neb:
   `{"type":"result","version":1,"request":"UUID","session":"UUID","document":"UUID","status":"applied|refused|unknown"}`

At any precommit failure Neb may send
`{"type":"reject","version":1,"code":"noPending|denied|expired|changed|unavailable"}`.
The native transaction deadline is 5 seconds from its initial Hello; the client uses a bounded transport deadline
and checks absolute expiry immediately before changing a buffer. A missing/uncertain result
consumes the pending edit and is never automatically retried. Escape, account switch, pause,
privacy changes and a replacement preparation invalidate pending work. Already dispatched
operations cannot be rolled back; report that limit honestly.

## Automatic prepared Apply extension to v1

Existing explicit Hello remains valid without new fields. An automatic Hello additionally has
`"automatic":true`, `"prepared":"UUID"` and `"capturedAtUnixMs":123`. The broker requires that exact
pending ID and a source snapshot strictly older than preparation, bounded to three minutes.
Manual Hello may not carry automatic-only context. Only JetBrains and MacVim can request automatic mode.
Offer/Ready/Commit/result stay unchanged. The broker repeats the original captured input stamp
and post-preparation mouse-motion check before disclosure/dispatch for automatic requests.

A separate one-shot `--editor-watch` helper (JetBrains), or `--macvim-watch` (MacVim), forwards
metadata-only messages:

- Plugin: `{"type":"watch","version":1,"idePid":123,"after":""}`. `after` is empty initially or
  the last seen prepared UUID; it prevents rediscovering and retrying the same pending edit.
- Broker: `{"type":"availability","version":1,"available":1,"edit":"UUID"}`, or
  `{"type":"availability","version":1,"available":0,"edit":""}` after a bounded idle wait.

The exact signed helper and its native-derived producer process are authenticated before
availability. JetBrains uses its actual parent; MacVim uses its signed Vim-to-GUI producer chain.
The wait cannot take the pending slot, disclose source text or authorize an edit. Four idle
watchers are bounded separately from four editing workers; twelve total handshakes/connections
are allowed. Idle waits do not own Escape. Each wait lasts at most twenty seconds; helpers
exit within twenty-five seconds. The existing edit helper keeps its six-second hard lifetime.

The JetBrains plugin snapshots the source on EDT before waiting and retains document/selection/frame
identity. Document, caret, selection and editor-tab event listeners invalidate the lease even
if the source later looks the same. A stale/uncertain prepared ID is retired rather than tried
with a fresh context. Enable/disable/reset/unload invalidate automatic epochs and dispose leases.
No background trust prompt or generic command interface is added.

MacVim trust and automatic opt-in are process-scoped and disabled by default. It holds the original
source identity/changedtick/caret or Visual range before preparation, uses metadata-only watcher
messages, asynchronously checks code pins and captures the full source only when an edit is
available. Input, mode, source/window/tab/focus or account/consent changes retire the edit. Automatic
Apply can never initiate a selected-source rewrite or approve an excerpt disclosure.

## Explicit selected-source rewrite extension to v1

This is a distinct `--nova-rewrite` or `--macvim-rewrite` connection. Each helper first emits the
native-derived `host` frame below. Only Nova and MacVim accept this exchange. Context fields
(`session`, `document`, `revision`, `start`, `end`, `length`) have the same exact validation as
Hello, with one nonempty range of **at most 2,000 UTF-16 units**. The opening frame carries no text:

`{"type":"rewrite","version":1,"ide":"nova|macvim","idePid":123,"session":"UUID","document":"UUID","revision":"HEX64","start":0,"end":12,"length":100}`

The exact ordered exchange is:

| Sender        | Frame                                                                           | Required proof                                                                     |
| ------------- | ------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| Neb           | `{"type":"selectionRequest","version":1,"request":"UUID"}`                      | Authenticated producer, native source/read grant, account and runtime              |
| Producer      | `{"type":"selection","version":1,"request":"UUID","selection":"exact excerpt"}` | Same immutable captured source and range; exact UTF-16 length                      |
| Neb           | `{"type":"arm","version":1,"request":"UUID","selection":"exact excerpt"}`       | Native protected-content check and original source before modal                    |
| Producer      | `{"type":"armed","version":1,"request":"UUID"}`                                 | Exact excerpt/request; arms one owned modal focus round trip                       |
| Neb native UI | Exact-text preview with Cancel first/default                                    | Actual positive human choice is retained in Neb, not supplied by the producer      |
| Neb           | `{"type":"resume","version":1,"request":"UUID","challenge":"fresh UUID"}`       | Same native source control restored after the owned modal                          |
| Producer      | `{"type":"current","version":1,"request":"challenge UUID"}`                     | Same original source, revision and selection; no extra focus transfer              |
| Neb           | `{"type":"verify","version":1,"request":"UUID","challenge":"fresh UUID"}`       | Immediately before HTTP dispatch                                                   |
| Producer      | `{"type":"current","version":1,"request":"challenge UUID"}`                     | Fresh exact original-source proof                                                  |
| Neb           | A second `verify` with a distinct fresh challenge                               | Before the first body read hands approved bytes to the HTTP SDK                    |
| Producer      | `current` echoing that second challenge                                         | A second fresh original-source proof                                               |
| Both          | Ordinary Offer → Ready → Commit → Result above                                  | Complete validated response, unchanged original source and one guarded replacement |

Each nonce, message type, version and shape must match. Early offers, duplicate/extra challenges,
unsolicited data, EOF, expiry or mismatches refuse. Metadata/ACK exchanges have five-second
budgets; the native modal phase is bounded, generation has a 90-second budget and final application
has its own five-second absolute deadline. A producer ACK alone cannot authorize an upload.

Only the approved immutable excerpt and fixed clarity-rewrite instruction travel to the existing
authenticated Write service; raw paths and the whole buffer remain local. Native checks and the
actual shared provider redactor must accept the rendered request unchanged. Protected content
refuses instead of being replaced with placeholders. The complete selected response must pass
visible-text and 12,000 UTF-16-unit validation before any Offer. No partial response is applied.

The privacy commit point is acceptance of approved bytes by the HTTP SDK. The two source guards
can refuse before that first acceptance, but do not make a document check atomic with socket/TLS
transmission. Accepted bytes can already be buffered or in transit and cannot be recalled. Later
source changes stop subsequent work and prevent application; they do not collect or disclose new
source text. Native consent states this limit. This exchange never upgrades generic source focus
leases to permit unrelated apps or controls.

## Transport and peers

- JetBrains invokes the embedded `Neb.app/Contents/MacOS/neb-browser-host --editor` helper via
  stdin/stdout framing. The helper connects only to
  `~/Library/Application Support/app.mew.desktop/ide.sock`, authenticates the exact signed
  sibling Neb server, and forwards bounded protocol frames. Neb verifies its own helper and
  the helper's actual JetBrains parent PID/code identity. `idePid` must equal that parent.
  The plugin verifies/pins the user-selected Neb app/helper before executing it; no shell or
  PATH search, no embedded configurable command. Dev trust must be explicit and release
  publisher identity must be pinned. Plugin build/install never activates it automatically.
- Xcode's extension connects directly through the configured App Group container at
  `NebIDECompanion/ide.sock`. Info.plist keys: `NebIDEAppGroup`; extension bundle ID
  `app.mew.desktop.xcode`; bundle name `NebXcodeExtension.appex`; executable `NebXcodeExtension`.
  Both peers authenticate exact embedded/sibling executable path, publisher and process
  lifetime (reuse Safari's public-Security peer pattern). Client reports the active Xcode PID
  at invocation; Neb independently verifies Apple platform Xcode and exact pending target.
  An unconfigured group leaves only Xcode unavailable, never other desktop tools.

Nova/MacVim use the exact signed sibling helper with fixed flags `--nova-editor` and
`--macvim-editor`. Before Hello it sends a strict native-derived frame:
`{"type":"host","version":1,"idePid":123}`. Peers cannot select a different native host PID.
MacVim uses the signed GUI/Vim parent chain. Nova verifies signed runtime/main identities, bundle
location, unique main process and birth ordering, then independently requires native document
binding; this is not OS-attested XPC parentage. Availability watchers support JetBrains and MacVim.

## Source proofs

JetBrains: user-invoked action, MAIN_EDITOR only, selectedTextEditor exact same Editor,
local file-backed writable document, no viewer/disposal/modal state, current focus in the
editor content component. Hold editor/document identity, modification stamp, revision,
selection and owning IDE frame identity across asynchronous I/O. Apply inside one
WriteCommandAction with all guards repeated on EDT; one normal Undo reverses the edit.
Do not call generic IDE actions, save/run, terminal, process or browser APIs.

Xcode: user-invoked XCSourceEditorCommand only; capture its supplied buffer/selection,
revision and active Xcode PID; honor cancellationHandler and all deadlines. Recheck the
same buffer digest/selection immediately before mutation, reject invalid/multiple ranges,
and complete exactly once. Successful uncancelled completion stages one replacement;
never invoke AppleScript, AX typing or unsupported background document APIs.

Nova: explicit active-TextEditor command, workspace Cancel-first Apply confirmation, then source
snapshot; one writable saved local document, no remote/untitled/debug/multicaret context. Hold actual
editor/document identity, source revision, selection, path/syntax/lifetime and deadlines. Native
code independently canonicalizes the exact focused AXWindow's AXDocument regular-file URL and
compares its digest before Offer and Commit; missing/directory/mismatching evidence refuses. The
public edit callback queues one plain-text operation on a secondary thread and exposes no native
revision CAS. Observed changes/failed promise/final mismatch are uncertain and never retry.

MacVim: explicit GUI source command with UTF-8/local/writable buffer, stable changedtick, source,
selection, buffer/window/tab/mode/options and lifetime. Refuse command/terminal/remote/macro/menu
contexts. Recheck synchronously before fixed buffer primitives forming one Undo block; partial
resource errors or lost ACKs are uncertain, with no retry or automatic rollback. Prepared new text
requires an empty caret; a prepared literal replacement requires one nonempty Visual range. Explicit
Rewrite retains the original nonempty range through native consent, both pre-send challenges and
application. Internal source lines use LF even when the file's guarded format is CRLF; byte-to-UTF16
positions must match that buffer representation.

## Native integration API (root integration owner)

`crate::ide_companion::{setup(app), supports(bundle), prepare(app, target, generation,
account_stamp, text), cancel(app)}`. Target is `screen::mac::pipeline::Target`; text is
owned String, immediately converted to a wiping SecretBytes container. `prepare` stores
one bounded pending edit and returns after validation; it does not execute input.
The broker repeats runtime/account/consent/native-target guards at preparation and Offer/Commit.
Legacy JetBrains/Xcode retain capture proofs. New Nova/MacVim source-only flow requires signed
native read grants and dedicated source/window proofs, without granting or acquiring pixels.
`rewrite.rs` owns the separate selected-source exchange; `source_consent.rs` and `SourceConsent.m`
own the actual human approval, original native source and modal lifecycle. The provider boundary
is `screen/mac/service_call.rs`; original-source challenges occur at dispatch and body acceptance.
Runtime cancellation and Hand stop clear the pending edit; successful preparation survives
normal Hand completion so the user can invoke the IDE command afterward.
