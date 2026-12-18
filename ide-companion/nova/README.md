# Nova source companion

This optional Nova extension applies prepared new text at a caret or literal text to a selection.
Its explicit rewrite command can share one approved excerpt to rewrite it for clarity. See the canonical
[setup and contract](https://github.com/farazkabbo/mew/blob/feature/macbook/docs/MAC_DEDICATED_INTEGRATIONS.md#nova-explicit-apply-and-workspace-confirmation)
and [verification record](https://github.com/farazkabbo/mew/blob/feature/macbook/docs/MAC_CORE_COMPLETION.md#automated-verification).

## Owner setup

No repository checkout is required. In Finder, right-click Neb.app → Show Package Contents →
`Contents/Resources/source-companions`. Copy the relevant ZIP to a writable folder outside the
app and extract it. The online reference links above describe architecture and acceptance; the
steps here are sufficient for installation.

1. Extract `neb-nova-source.zip`, then install its `Neb.novaextension` through Nova's extension development/install workflow. The package
   requires Nova 10+; the inspected official producer archive was Nova 14.1. Installed acceptance
   remains an owner check.
2. Connect Neb's account, enable Screen Coach, visible overlays and **Let Neb click and type**,
   and explicitly approve the signed running Nova app for **reading** in Privacy → Other native
   apps. Keep exactly one document window open, including hidden/minimized windows. This approval
   and plugin grant no capture or generic AX input permission. This Write flow captures no image.
3. Choose **Extensions → Trust Neb Companion Build…**, select your verified Neb.app and inspect
   both code-signing hashes before trusting. Development builds have no publisher pin. A rebuilt
   app requires **Reset Neb Companion Trust** and explicit trust again.
4. Ask Neb for self-contained new content, for example “Write a new paragraph about photosynthesis.”
   Neb prepares a complete response. Focus the intended writable saved local source with an empty
   caret and invoke **Editor → Apply Neb's Prepared Edit**. Explicitly choose **Apply** in the
   workspace action panel; Cancel is listed first. The snapshot is taken after confirmation.
5. To replace a selected range with your own words, say “Replace selection with …” to Neb.
   Select the destination before invoking **Editor → Apply Neb's Prepared Edit** and choose **Apply**.
6. For a contextual rewrite, select one excerpt and invoke **Editor → Rewrite Selected Text with
   Neb…**. Neb's native dialog shows the exact excerpt after local redaction checks. Choose **Share and
   Rewrite** to send the excerpt and replace the same unchanged selection. Cancel is the first choice.
7. Inspect the result. Normal Nova Undo reverses the edit. **Cancel Neb Source Edit**, Escape
   and Neb cancellation stop pending work but cannot reverse an already queued operation.

Remote/untitled files, multiple carets, active debug sessions, ambiguous source,
read-only or missing native metadata refuse. New-text Write accepts an empty caret. Literal
replacement accepts one selected range and sends no source. Only the contextual rewrite command
can request and share a selection, up to 2,000 UTF-16 units. Detected protected details or a changed
selection stop it.

## Document-bound producer authority

The extension uses actual `TextEditor`/`TextDocument` objects and `workspace.activeTextEditor`.
Source, selection, path, syntax and destroy events invalidate its snapshot. The fixed helper first
returns a native-derived host PID; the extension then uses bounded version-1 Offer/Ready/Commit/
Result frames with a five-second transaction deadline. The native pending slot expires in two
minutes and is consumed once. The rewrite flow has a separate bounded selection/consent exchange.
Its original source stays bound through the provider request and the same five-second application
protocol. Two fresh challenges verify the original snapshot immediately before HTTP dispatch and
before its first body read. A producer acknowledgment alone cannot authorize sharing. Bytes
accepted by the HTTP SDK can already be buffered or in transit and cannot be recalled; a changed
source prevents replacement.

Native checks authenticate signed Nova/runtime/helper identity, bundle location, process lifetime
and runtime birth relative to the main app. Same-path uniqueness is **not OS-attested XPC
parentage**. The additional positive workspace confirmation and source object are bound to the
exact single focused native AXWindow's `AXDocument` local URL. Producer and native independently
canonicalize/hash that document under `/Users` or `/Volumes`; native checks repeat before Offer
and Commit. Missing, directory, remote, changed or mismatching document evidence refuses.
This is a document-bound trusted-producer contract. Actual Nova AXDocument behavior needs installed
acceptance; no title/filename fallback grants authority.

Full source and raw paths stay in extension RAM. The approved rewrite's bounded selection passes
through local IPC. Other transactions send opaque document/session IDs, revision
and selection offsets; replacement text is disclosed only after native account, consent, target
and source checks. No screenshot/source/path is uploaded by source-only Write. The extension
launches only `/usr/bin/codesign` for trust and the trusted fixed
`neb-browser-host --nova-editor` or `--nova-rewrite`, with no shell/PATH lookup, task, terminal, save/build/run,
clipboard, telemetry or provider API. Its permissions are process access and read-only filesystem
metadata. Installing it grants no capture, browser or generic native editing authority.

## Edit and verification limits

Nova retains explicit workspace confirmation and has no automatic source mode.

Nova invokes the edit callback immediately to queue one plain-text operation. Its public API
queues atomic edits to a secondary thread and exposes no revision compare-and-set parameter.
The callback rechecks source/selection/lifetime/deadline, and the final buffer must match the
expected result before reporting applied. Observed changes or failures after queueing are
**uncertain**, with no automatic retry or rollback. Literal snippet-looking text stays literal.

Contributor-only checks with a repository checkout: run
`node --test ide-companion/nova/tests/*.test.cjs` from its root. Tests are not shipped in the ZIP. Fixtures exercise
actual policy, source, confirmation, trust and transport with synthetic peers. They prove neither
installed compatibility nor Apple chain acceptance. Verify activation, metadata/permission prompts,
actual AXDocument binding, multiple workspaces, Unicode/CRLF, Undo, stale/read-only/focus refusal,
cancellation and transport loss in the installed app.

Public contracts: [TextEditor](https://docs.nova.app/api-reference/text-editor/),
[TextEditorEdit](https://docs.nova.app/api-reference/text-editor-edit/),
[TextDocument](https://docs.nova.app/api-reference/text-document/),
[Workspace and action panels](https://docs.nova.app/api-reference/workspace/),
[Path normalization](https://docs.nova.app/api-reference/path/),
[Process streams](https://docs.nova.app/api-reference/process/) and
[extension setup](https://docs.nova.app/extensions/getting-started/).
