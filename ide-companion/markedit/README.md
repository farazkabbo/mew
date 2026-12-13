# MarkEdit source-only Write

Neb inserts newly generated content at one verified empty caret using MarkEdit's released
`evaluate` command and published `MarkEdit.editorView` API. No plugin, helper service, socket,
script installation, capture permission or generic Accessibility typing is added. See the
[canonical setup](../../docs/MAC_DEDICATED_INTEGRATIONS.md#markedit-direct-application) and
[verification record](../../docs/MAC_DEDICATED_VERIFICATION.md).

Connect Neb's account, enable Screen Coach, visible overlays and Let Neb click, then explicitly
approve the signed running MarkEdit app for **reading** in Privacy → Other native apps. Leave one
saved local document/window open, focus an empty main-source caret and invoke Write with a
self-contained request such as “Write a new paragraph about photosynthesis.” macOS may require
Automation permission. Updated/rebuilt MarkEdit needs native approval again.

The authenticated request sends the user's instruction alone, without screenshot, source contents,
path or gathered material. It cannot rewrite, fix, translate or continue unseen source. Nonempty
selections refuse before generation; the server refuses source-dependent requests and non-insert
results. The complete valid new text is generated before direct application. Use ordinary MarkEdit
Undo to reverse it. The native read grant/bridge confers no screen-capture authority.

## Source contract

Saved local documents under `/Users` or `/Volumes`, one actual source editor, at most four million
UTF-16 units and one caret qualify. Read-only/composing buffers, previews, nested editors, dialogs,
tooltips, multiple documents/windows, unknown API shapes and changed focus refuse. The native
caller snapshots before generation and rechecks current source and authority before applying.

`source.js` and `bridge.js` are fixed embedded audited programs. Model/config/user text supplies
replacement data only, never JavaScript or a native command. Source is read only in its owning
webview to compute a revision. The producer retains actual editor, immutable CodeMirror state,
selection, hashed file identity and a single-use nonce for up to two minutes. Native snapshots
are non-cloneable and contain tokens/hashes/offsets, not source text or paths.

Final source comparison, nonce consumption and one literal CodeMirror transaction dispatch are
synchronous, without an await/event-loop turn. History isolation makes normal Undo reverse the
insertion. The bridge repeats exact PID/launch, one-document/window and local-file proofs.
No save, run, build, snippet, clipboard, arbitrary evaluation or filesystem mutation API is exposed.
Runtime strings are ordinary local memory, not a guaranteed secure heap.

Private bounded stdin/replies carry data under a five-second subprocess budget and cancellation
checks. Replacement text never enters process arguments or error logs. A failed/filtered dispatch
or missing ACK is uncertain and never retries. Cancellation cannot retract an already dispatched
AppleEvent or automatically roll back an editor change.

## Verification

Run `node --test ide-companion/markedit/test.mjs` from the repository root. Production programs
are exercised against synthetic CodeMirror, DOM and AppleEvent peers for stale source/focus,
read-only, process/document ambiguity, expiry/replay, Unicode/literal data and uncertainty. Those
fixtures do not prove installed MarkEdit compatibility, Automation acceptance or native compilation.

Producer evidence: [MarkEdit 1.38.0 source](https://github.com/MarkEdit-app/MarkEdit/tree/v1.38.0),
[public API](https://github.com/MarkEdit-app/MarkEdit-api) and
[scripting guide](https://github.com/MarkEdit-app/MarkEdit/wiki/Text-Processing). The inspected
source binds evaluate to the document's EditorViewController webview and exports actual main
EditorView, synchronous dispatch and CodeMirror history isolation.
