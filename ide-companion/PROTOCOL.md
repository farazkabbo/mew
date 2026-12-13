# Neb IDE edit protocol v1

The owner approved Xcode, JetBrains, Nova and MacVim companions. JetBrains/Xcode apply a **prepared replacement of the source editor's selected range** through explicit
`Apply Neb's Prepared Edit`, or JetBrains' separately enabled automatic mode. This is a distinct explicit source-edit transaction, not generic keyboard/console
control. Neb prepares text through its existing authenticated Hand/Write path, holds only
one pending edit in RAM for at most 120 seconds, and tells the user to invoke the IDE command.
Nova/MacVim use explicit Apply for source-only **new content at an empty caret**; their native
pending slot rejects nonempty ranges. They have no automatic mode. MarkEdit uses a separate
fixed direct bridge, not this socket protocol. See [current contracts](../docs/MAC_DEDICATED_INTEGRATIONS.md).
No edit is claimed applied at preparation time. No arbitrary IDE action, shell, save/run,
network provider, credentials, source text or file path travels from the plugin to Neb.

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
without NUL/C0 controls except tab, CR and LF. Never print wire payloads.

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

## JetBrains automatic extension to v1

Existing explicit Hello remains valid without new fields. An automatic Hello additionally has
`"automatic":true`, `"prepared":"UUID"` and `"capturedAtUnixMs":123`. The broker requires that exact
pending ID and a source snapshot strictly older than preparation, bounded to three minutes.
Manual Hello may not carry automatic-only context. Only JetBrains can request automatic mode.
Offer/Ready/Commit/result stay unchanged. The broker repeats the original captured input stamp
and post-preparation mouse-motion check before disclosure/dispatch for automatic requests.

A separate one-shot `--editor-watch` helper forwards metadata-only messages:

- Plugin: `{"type":"watch","version":1,"idePid":123,"after":""}`. `after` is empty initially or
  the last seen prepared UUID; it prevents rediscovering and retrying the same pending edit.
- Broker: `{"type":"availability","version":1,"available":1,"edit":"UUID"}`, or
  `{"type":"availability","version":1,"available":0,"edit":""}` after a bounded idle wait.

Both exact signed helper and actual JetBrains parent are authenticated before availability.
The wait cannot take the pending slot, disclose source text or authorize an edit. Four idle
watchers are bounded separately from four editing workers; twelve total handshakes/connections
are allowed. Idle waits do not own Escape. Each wait lasts at most twenty seconds; helpers
exit within twenty-five seconds. The existing edit helper keeps its six-second hard lifetime.

The plugin snapshots the source on EDT before waiting and retains document/selection/frame
identity. Document, caret, selection and editor-tab event listeners invalidate the lease even
if the source later looks the same. A stale/uncertain prepared ID is retired rather than tried
with a fresh context. Enable/disable/reset/unload invalidate automatic epochs and dispose leases.
No background trust prompt or generic command interface is added.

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
binding; this is not OS-attested XPC parentage. Availability watchers remain JetBrains-only.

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
resource errors or lost ACKs are uncertain, with no retry or automatic rollback. The source-only
pending slot permits insertion at an empty caret only.

## Native integration API (root integration owner)

`crate::ide_companion::{setup(app), supports(bundle), prepare(app, target, generation,
account_stamp, text), cancel(app)}`. Target is `screen::mac::pipeline::Target`; text is
owned String, immediately converted to a wiping SecretBytes container. `prepare` stores
one bounded pending edit and returns after validation; it does not execute input.
The broker repeats runtime/account/consent/native-target guards at preparation and Offer/Commit.
Legacy JetBrains/Xcode retain capture proofs. New Nova/MacVim source-only flow requires signed
native read grants and dedicated source/window proofs, without granting or acquiring pixels.
Runtime cancellation and Hand stop clear the pending edit; successful preparation survives
normal Hand completion so the user can invoke the IDE command afterward.
