# Neb source editor companions

These optional companions let **JetBrains, Xcode, Nova and MacVim** apply prepared source edits.
MarkEdit has a fixed built-in source bridge and needs no plugin. All reuse the same Neb account,
consent and authenticated generation flow; capture and source authority remain separate.
They do not run a second backend or need API keys of their own.

## New source-only writing (MarkEdit, Nova and MacVim)

This separate explicit Write flow generates self-contained new content at an **empty caret**.
It sends the user instruction only, with no screenshot, source contents, path or gathered material.
Selected ranges, source-dependent rewrite/fix/continuation requests and non-insert results refuse.
MarkEdit applies directly through its fixed source-CAS bridge; Nova/MacVim prepare first and require
explicit Apply. Neither new companion has automatic mode.

Approve the signed running editor for reading in Neb Privacy → Other native apps, enable the
existing account/Screen Coach/visible-overlay/click-type controls and keep one local source window
open. This read approval and installing a plugin grant no capture or generic AX input authority.
Nova additionally requires Cancel-first workspace confirmation and an independently matching
native AXDocument digest before Offer/Commit, not an assertion of XPC parentage.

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
this local IPC channel adds no provider, key or plugin telemetry. The plugin sends only opaque
IDs, a source digest and selection offsets, not source contents or file paths, to Neb.

## Setup and builds

- [JetBrains installation, build and trust](jetbrains/README.md)
- [Xcode packaging, owner signing and activation](xcode/README.md)
- [Nova explicit source extension](nova/README.md)
- [MacVim explicit source plugin](macvim/README.md)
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
