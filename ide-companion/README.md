# Neb source editor companions

These optional companions let **JetBrains, Xcode, Nova and MacVim** apply prepared source edits.
MarkEdit has a fixed built-in source bridge and needs no plugin. All reuse the same Neb account,
consent and authenticated generation flow; capture and source authority remain separate.
They do not run a second backend or need API keys of their own.

## New writing and selected source (MarkEdit, Nova and MacVim)

New-writing generation creates self-contained content at an **empty caret**. It sends the user's
instruction alone, without a screenshot, source contents, path or gathered material. An instruction
to fix or continue unseen source refuses. MarkEdit applies through its fixed source-CAS bridge;
Nova and MacVim use the authenticated source broker.

“Replace selection with …” is a separate **local literal** operation. It preserves the exact
supported replacement text, including tabs, newlines and surrounding spaces, without asking the
writing model or uploading the destination source. In MarkEdit select the range before asking;
in Nova/MacVim select it before Apply. A literal replacement cannot target an empty caret.

For contextual rewriting, explicitly choose the editor's rewrite command (or “Rewrite selected
text” in MarkEdit). Neb checks a selection of at most **2,000 UTF-16 units** and displays the exact
excerpt in its own native Cancel-first dialog. Only **Share and Rewrite** authorizes one provider
request. The original source must remain current through the modal, request and application.
Protected excerpts refuse, rather than being changed to redaction placeholders. A producer ACK
cannot substitute for this human decision. Bytes accepted by the HTTP SDK cannot be recalled;
later source changes stop subsequent work and prevent applying the result. See
[the core handoff](../docs/MAC_CORE_COMPLETION.md#source-editing).

Approve the signed running editor for reading in Neb Privacy → Other native apps, enable the
existing account/Screen Coach/visible-overlay/click-type controls and keep one local source window
open. Installing a plugin and granting reading do not grant capture or generic AX input authority.
Nova additionally requires Cancel-first workspace Apply confirmation and independently matching
native AXDocument evidence before Offer/Commit; this is not XPC parent attestation.

Nova retains explicit Apply. MacVim has a **default-off, process-scoped automatic Apply** mode:
`:NebAutomaticOn` enables it after confirmation; `:NebAutomaticOff` disables it. It can apply a
prepared edit only to the source captured before preparation and never approves excerpt sharing.
Changing source, focus, selection, account, consent or process invalidates pending work.

The app ships optional packages in `Neb.app/Contents/Resources/source-companions`. Copy the ZIP
outside the app and extract it; no repository checkout is needed. Follow the included guide or
[Nova](nova/README.md), [MacVim](macvim/README.md), [MarkEdit](markedit/README.md) and
[canonical setup/contracts](../docs/MAC_DEDICATED_INTEGRATIONS.md).
[Final verification](../docs/MAC_DEDICATED_VERIFICATION.md) separates fixtures from installed acceptance.

## Automatic JetBrains mode

Install the rebuilt JetBrains plugin, then enable **Tools → Automatically Apply Neb Edits** and
verify your trusted Neb.app. Keep the writable local source editor focused before asking Neb.
The plugin snapshots that source before waiting; a valid new preparation can apply automatically
without a second command. Disable the toggle or reset trust to stop automatic work.

Document/caret/selection/tab changes, intervening input, cancellation and stale source ownership
refuse the automatic edit. Each prepared ID is attempted once; it cannot be retried in another
file. A preparation made before the watcher had a valid source snapshot uses explicit Apply
instead. Rebuilding Neb invalidates its saved build pins. See [details](../docs/MAC_AUTOMATIC_CONTROL.md).

## Explicit Apply (JetBrains and Xcode)

1. Enable Screen Coach and its explicit click/type permission. Keep the supported IDE's source
   window in front. Ask Hand to type or Write to prepare the replacement you want.
2. Neb generates the complete replacement first. An interrupted/invalid generation is discarded.
   The desktop says **prepared, not applied**. It keeps one replacement in memory for two minutes.
3. Select the range you want replaced in the IDE. An empty selection inserts at the caret.
   Invoke **Apply Neb's Prepared Edit** in that IDE. The selection at this command is the
   destination; the plugin does not infer an earlier caret position from the screenshot.
4. Both sides verify the transaction. The plugin checks the same source buffer, selection and
   revision again immediately before one replacement. A changed target, expired transaction,
   changed account/consent or cancellation refuses the edit. Normal IDE **Undo** reverses it.

Press Escape while waiting to cancel. Preparing another edit replaces the old pending one.
A successful preparation stops Hand's planner; it does not continue clicking an unchanged IDE.
The explicit Apply command remains user invoked; JetBrains automatic mode is a separate opt-in. Xcode's public extension API supplies its
buffer only during this command, so automatic background typing is not the Xcode workflow.

A lost acknowledgment can mean the edit happened. Check the source before trying again;
Neb never automatically repeats an uncertain edit. Cancellation cannot undo an operation
already dispatched to the editor. Source generation still uses Neb's existing provider flow;
this local IPC channel adds no provider, key or plugin telemetry. For prepared Apply, the plugin
sends opaque IDs, a source digest and selection offsets, not source contents or paths. The separate
explicit Nova/MacVim rewrite sends only its bounded selected excerpt through authenticated local IPC
and Neb's native consent path; whole-source text and raw file paths remain in the editor.

## Setup and builds

- [JetBrains installation, build and trust](jetbrains/README.md)
- [Xcode packaging, owner signing and activation](xcode/README.md)
- [Nova explicit source extension](nova/README.md)
- [MacVim source plugin and optional automatic Apply](macvim/README.md)
- [MarkEdit direct fixed bridge](markedit/README.md)
- [Wire protocol and native authority checks](PROTOCOL.md)
- [Manual acceptance checklist](../docs/MAC_IDE_COMPANIONS.md)

The JetBrains plugin requires a compatible 2023.2+ platform and Java17. Native identity support
uses exact signed JetBrains product IDs; a custom fork does not inherit a grant. Xcode needs
macOS14+, installed Xcode SDK, an owner-configured App Group and signed embedded extension.
An unconfigured Xcode endpoint does not disable the JetBrains connection or other Neb tools.

Automated checks use synthetic buffers and processes. Building a ZIP/appex does not install,
activate or prove compatibility with every installed IDE version. Manual acceptance and Apple
publisher signing remain release-owner steps.
