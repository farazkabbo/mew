# Dedicated Mac source and media integrations

Updated 2026-12-17 for `feature/macbook`. This is the current setup and contract
guide. It supersedes older conclusions that excluded configured sockets, producer plugins or
paired local APIs from scope: the owner explicitly authorized those integrations. Capture,
account, source and input privacy requirements remain unchanged.

This guide describes implemented code. [Final verification and review](MAC_DEDICATED_VERIFICATION.md)
records completed gates; remote CI is checked against the actual delivered commit. Synthetic verification, installed-app acceptance and Apple publisher signing
are separate; no installed editor/player acceptance is asserted here.

## Coverage

The basic media release scope is **Spotify, Apple Music and supported browser media**. Other
listed adapters are retained optional integrations; installing/configuring them is not a
requirement for basic release acceptance. [The core handoff](MAC_CORE_COMPLETION.md) records the
latest app-control/source changes and final automated results.

| Contract                                    | Producers                                                          | Entry point                                                                  |
| ------------------------------------------- | ------------------------------------------------------------------ | ---------------------------------------------------------------------------- |
| Eight built-in native media adapters        | Spotify, Apple Music, Apple TV, VLC, QuickTime, Cog, Swinsian, VOX | Open Music with a supported player already running                           |
| Four owner-configured local media providers | mpv, IINA, Clementine, Roon zone session                           | Provision the exact executable/endpoint below, then open Music               |
| Source-only new writing                     | MarkEdit, Nova, MacVim                                             | Explicit Write request, writable saved local source, empty caret             |
| Literal selection replacement               | MarkEdit, Nova, MacVim                                             | “Replace selection with …”                                                   |
| Rewrite selected source                     | MarkEdit, Nova, MacVim                                             | Explicit rewrite command and Cancel-first consent to share the exact excerpt |
| Optional automatic application              | JetBrains, MacVim                                                  | Locally enabled source companion                                             |
| Existing IDE source editing                 | JetBrains, Xcode                                                   | Existing explicit Apply                                                      |

Browser media remains a separate supported path. These are named producer contracts, not
system-wide media enumeration or unrestricted control of an approved application.

## Obtain the optional packages

The Mac bundle ships reviewed ZIPs and a SHA-256 manifest in
`Neb.app/Contents/Resources/source-companions`. In Finder choose Show Package Contents, copy a
ZIP outside the app and extract it. `neb-nova-source.zip`, `neb-macvim-source.zip` and
`neb-media-setup.zip` include standalone owner guides. No checkout is required. Media setup needs
Node.js 22+ separately, with no Node packages. In the commands below, use either the repository
root or the directory containing the extracted `media-companion` folder. MarkEdit needs no package.

## Source-only Write

This flow generates **new content at an empty caret**. It cannot rewrite, fix, translate,
summarize or continue unseen source. Use a self-contained request such as “Write a new paragraph
about photosynthesis.” References to existing text conservatively refuse before model generation;
selections and replacement-kind model responses refuse as well.

The authenticated `/api/screen/write` request carries the user's instruction, app label,
`scope: "window"` and `context: "source_only"`. Its schema forbids image, gathered material and
monitor scope. No screenshot, source-buffer content, document path or local source digest is
uploaded by this flow. The instruction and generated response still use Neb's existing provider
workflow; generation is not offline. Existing screenshot-based Write clients retain their
contract. Only a complete valid response can reach a source mutation.

### Common setup and privacy

1. Use the current Neb build, connect its account, enable Screen Coach, visible overlays and
   **Let Neb click and type**, and grant macOS Accessibility when requested.
2. In Settings → Privacy → Other native apps, explicitly approve the running signed editor for
   **reading**. This pins its executable/code identity, publisher and code hash. An updated editor
   requires approval again. No generic native editing checkbox is added for these three apps.
3. Leave exactly one editor window open, including hidden/minimized windows. Focus one ordinary
   writable saved local source and one empty caret; close extra editors, dialogs and previews.
4. Invoke Write with a self-contained new-content request. Keep process/window, source, focus,
   account and consent current. Escape, pause, sign-out, reset, revocation and changed source or
   selection invalidate pending work.

The read grant authorizes dedicated source verification; it grants no pixels. Nova, MacVim and
MarkEdit do not join automatic capture classification. A plugin or bridge grants no screenshot,
embedded-web capture, generic AX typing, menu or command authority. A separate capture must pass
the existing capture checks and can refuse even when source-only Write is supported.

### Selected text

- **Literal replacement.** Say “Replace selection with” followed by the exact replacement. Neb
  uses the dictated text without asking the writing model or reading the selection's contents.
  Supported whitespace is preserved; an invalid or over-limit payload refuses rather than being
  trimmed or truncated.
  In MarkEdit, select the destination before asking. In Nova and MacVim, select the destination
  before invoking the editor's Apply command. An empty caret cannot receive a literal replacement.
- **Contextual rewrite.** In MarkEdit, select the text and say “Rewrite selected text,” optionally
  followed by an instruction such as “make it shorter.” In Nova, use **Editor → Rewrite Selected
  Text with Neb…**. In MacVim, use the documented Visual-mode rewrite mapping. The two plugins
  ask for a clarity rewrite. Review the exact excerpt in **Neb's own native dialog**, then explicitly
  select **Share and Rewrite**. Cancel is the default. Neb sends the approved excerpt and the instruction to the
  authenticated Write service. It replaces the original selection only with a complete, validated
  response while the same editor, selection, document revision and privacy authority remain current.

Neb's native consent dialog states: "Only this selection is shared. Text already sent cannot be
recalled. If the source changes, Neb will not apply the replacement."

The original producer lease is checked during request construction, immediately before dispatch,
and again at the first body read that hands approved bytes to the HTTP SDK. The relay carries two
fresh, bounded producer challenges for the latter checks. Bytes accepted by the SDK can already
be buffered or in transit; later cancellation cannot recall them. The checks do not make socket
writes atomic with editor changes. A changed source stops subsequent work and refuses application.

The selected-source path checks one excerpt of at most 2,000 UTF-16 units with native redaction
before showing it for approval. Detected protected details stop the rewrite. The request carries
the instruction, editor label and exact approved excerpt through the existing Write account,
rate-limit and provider path. Other buffer contents, screenshots, source hashes and file paths
stay local. The exact rendered request must also pass the shared provider redactor unchanged;
protected content is refused rather than replaced with placeholders. The generated replacement is
buffered in full and must contain only supported visible text, with tab/newline allowed, and at
most 12,000 UTF-16 units. No partial selected-source replacement is applied or offered.

### MarkEdit: direct application

No plugin, service, socket or script installation is needed. Neb embeds fixed audited programs
and addresses the published `MarkEdit.editorView` through MarkEdit's released `evaluate` scripting
command. macOS may request Automation permission for Neb to address MarkEdit.

With one saved local document under `/Users` or `/Volumes`, focus an empty caret and invoke Write.
The native caller snapshots the target before generation, rechecks it afterward and applies one
insertion. That same producer can replace one verified nonempty range on explicit request. It
retains actual editor/immutable CodeMirror state, selection, file identity
and a single-use expiring nonce. Final comparison and one literal transaction dispatch are
synchronous. Ordinary MarkEdit Undo reverses it. Insertion and literal replacement snapshots contain
only opaque tokens, hashes and bounded offsets. A rewrite stages the selected excerpt through
private local IPC. Only an owned native preview can temporarily borrow focus, and any changed
editor state or unexpected activation cancels the lease. Focus must return to the same source
before sharing and stay current through the edit.

Read-only/composing buffers, nested editors, previews, dialogs, unknown API shapes, multiple
documents/windows and stale state refuse. Generated text is data only; it cannot supply executable
JavaScript or a configurable bridge. A filtered/uncertain dispatch never retries. See
[MarkEdit details](../ide-companion/markedit/README.md).

### Nova: explicit Apply and workspace confirmation

1. Install `ide-companion/nova/Neb.novaextension` through Nova's extension development/install
   workflow. Its minimum runtime is Nova 10; the inspected producer archive was 14.1.
2. Choose **Extensions → Trust Neb Companion Build…**, select your verified Neb.app and inspect
   the app/helper signing hashes before trusting. Rebuilds/updates require **Reset Neb Companion
   Trust** followed by explicit trust again.
3. For prepared text, focus the intended caret or selected range, then invoke **Editor → Apply Neb's
   Prepared Edit**. Explicitly choose **Apply** in the Cancel-first workspace action panel.
   To rewrite a selection, use **Editor → Rewrite Selected Text with Neb…** and inspect the
   excerpt in Neb's native dialog. The same original source state is required across approval and apply.
4. Inspect the result; use Nova Undo if needed. **Cancel Neb Source Edit** and native cancellation
   stop pending work but cannot undo an already queued editor operation.

Nova is a **document-bound trusted producer**, not a claim of OS-attested XPC parentage. The
signed runtime/helper, bundle location, process lifetimes and runtime birth relative to the main
app are checked. Positive workspace confirmation and the actual active TextEditor are combined
with the exact single focused native AXWindow's `AXDocument` URL. Native and producer independently
canonicalize/hash the local document identity before Offer and Commit. Missing, directory, remote
or mismatching evidence refuses. Files must be under `/Users` or `/Volumes`. The broker receives
opaque document and source digests/offsets, and receives bounded excerpt text only during an
explicit selected-source rewrite.

Nova's public edit API queues atomic operations on another thread and has no revision
compare-and-set parameter. The callback rechecks context before one plain-text edit is queued.
Observed changes, failed promises or ambiguous final state yield uncertainty, not retry or
automatic rollback. No automatic mode is provided. Actual AXDocument behavior, activation and
Undo require installed acceptance. See [Nova details](../ide-companion/nova/README.md).

### MacVim: explicit Apply and optional automatic mode

1. Install `ide-companion/macvim/autoload/` and `plugin/` in a Vim package directory, for example
   `~/.vim/pack/neb/start/neb-source/`.
2. Run `:NebTrust`, select your verified Neb.app and inspect the app/helper hashes. Cancel is the
   default. Trust stays in RAM for this MacVim process; restart or rebuilding Neb requires trust
   again. `:NebResetTrust` clears it.
3. For new text at a normal-mode caret, run `:NebApply`. For literal replacement in a characterwise
   or linewise Visual selection, use `<Plug>(NebApply)` via your own mapping. For contextual rewriting,
   use `<Plug>(NebRewrite)` in Visual mode and review the excerpt before sharing.
4. To enable automatic application for this MacVim process, run `:NebAutomaticOn` and confirm.
   An eligible stable source caret or Visual selection must be present before Neb prepares the
   edit. A changed context retires that edit from automatic use. Run `:NebAutomaticOff` to disable.

The helper derives the UI PID through the real signed MacVim/Vim producer chain. UTF-8, actual
buffer/window/tab identity, changedtick, source digest, selection, mode, file options, permissions
and lifetime are guarded. Insert/command mode, macro execution/recording, completion menus,
terminal/prompt/quickfix/scratch buffers, remote paths and disabled Undo refuse. Fixed synchronous
buffer operations form one normal Undo block. Partial failure or a lost ACK is uncertain, with no
retry or automatic Undo. `:NebCancel` cancels pending work. Automatic mode is off by default
and never initiates selected-source sharing. See
[MacVim details](../ide-companion/macvim/README.md).

### Source transaction limits

Nova/MacVim preparation holds one wiping native RAM slot for at most two minutes. Apply uses the
existing bounded binary Offer/Ready/Commit/Result protocol and one five-second transaction deadline.
An explicit contextual rewrite adds a separate short consent stage and a bounded service call
before Offer. The selection preview nonce cannot authorize another request.
Source/revision/selection and account, consent, process/window checks repeat before disclosure and
dispatch. Consuming the slot is final: an absent ACK can mean an edit happened. Inspect the source
before preparing another request. No adapter saves, builds, runs, executes snippets or passes
generated text to a command interpreter. JavaScript/Vim runtime strings are ordinary local RAM,
not a guaranteed secure heap.

## Configured local media setup

Run setup yourself from the repository root or the extracted-package directory described above. It never launches/queries a player, edits player
settings, starts a listener or installs a daemon. Choose an already signed executable you trust.
The exact executable/CDHash is pinned; unsigned binaries refuse. Explicit ad-hoc-signed CLI
builds qualify, without implying Apple-verified publisher identity.

Setup creates `$HOME/.neb-media` at `0700` and one producer JSON pin at `0600`. Owner, permissions,
links and existing pins are checked. After a trusted update, remove only that player's old pin and
rerun setup. Do not sign or repin an unfamiliar binary to bypass a refusal.

### mpv and IINA

Choose only the relevant command and replace the executable path with your actual selection:

```sh
node media-companion/setup.mjs mpv /absolute/path/to/mpv
node media-companion/setup.mjs iina /Applications/IINA.app/Contents/MacOS/IINA
```

Set mpv's own `input-ipc-server` option to the absolute socket path printed by setup. For IINA,
enable advanced settings and add `input-ipc-server` under **Additional mpv options**, using its
printed socket path. Restart the player yourself if needed. Keep one instance/window on the
endpoint; IINA's shared socket does not establish a particular playback window.

The running socket must be `0600`; broader permissions, wrong owner, symlinks, replaced endpoints
and unexpected peers refuse. Never use a shared temporary/network socket. A signed CLI mpv works
without an app bundle. Native peer UID/PID, birth, canonical executable, code identifier and hash
are authenticated. Fixed property reads and two matching source/state snapshots precede fixed
pause assignment or weak next/previous. No run/eval/loadfile, playlist editing, arbitrary JSON
proxy or artwork request is exposed. Dynamic skip availability is not reported and is disclosed.

### Clementine

Enable Clementine's own network remote and authentication yourself. Obtain its actual local port
and authentication code from that configuration. Create an owner-only `0600` regular JSON settings
file containing numeric `port` and `authCode`, with no other fields. Do not put the code in a
command argument, issue, screenshot or log. Then run:

```sh
node media-companion/setup.mjs clementine /absolute/path/to/Clementine --settings /absolute/path/to/clementine-settings.json
```

The executable basename may be `Clementine` or `clementine`. Only its configured `127.0.0.1` port
is contacted. Before sending authentication, the established reverse kernel socket tuple must
belong to the exact pinned process; a listener, banner or reported PID is insufficient.

The fixed public protobuf subset requests authenticated Connect without playlist songs/download
mode, bounded current metadata/state and fixed Play/Pause/Next/Previous. No library, file browsing,
downloads, streaming or playlist mutation is requested; unsolicited fields are bounded/ignored and
artwork is not decoded/fetched. Two fresh matching reads and an immediate peer/config recheck
precede one control. No per-command ACK is available here: dispatch does not prove execution and
never retries. Dynamic skip flags are not reported. The resulting private pin retains the code;
remove an unneeded setup-input file yourself.

### Roon: choose one local core and zone

Pin the executable actually owning your local API connection: `Roon`, `RoonServer` or
`RoonAppliance`. Determine that chosen endpoint's actual local API port. Create an owner-only
`0600` regular JSON settings file containing numeric `port` only. No default port is guessed and
no LAN discovery, remote core or proxy is added.

```sh
node media-companion/setup.mjs roon /absolute/path/to/RoonAppliance --settings /absolute/path/to/roon-settings.json
"/absolute/path/to/Neb.app/Contents/MacOS/mew-desktop" --configure-local-media roon
```

The second command is explicit setup mode of the same built Neb executable, before normal app
initialization. It contacts only the pinned loopback endpoint and verifies the kernel peer/code
before handshake or token use. While it waits up to two minutes, enable **Neb local zone controls**
in **Roon Settings → Extensions**. It prints zone labels and asks for one number. Choose that
number; native code obtains/persists the opaque core and zone IDs. No manual ID extraction or
playback command is needed. Normal reads require this completed core/zone pin.

Roon uses official MOO/1 registry, pairing, ping and transport services over bounded WebSocket
frames. Its owner-enabled Registered token is stored privately in `roon-token.json`, tied to the
core. Every connection checks that core before token reuse. The panel labels this **Roon zone**:
controls address the selected zone session, not a proved current queue item or foreground window.
Two identical snapshots bind core, zone, returned ordered queue IDs, metadata/state and explicit
capability flags. Exact peer/config identity is rechecked before one fixed control. Changed or
uncertain evidence refuses without retry. There is no grouping, browsing, queue editing or general
service proxy.

Rerun the same explicit Neb setup command to select a different zone. To revoke, disable the
extension in Roon and remove its private pin; remove the token file when clearing stored approval.

## Media privacy and lifecycle

Open Music explicitly with visible, unpaused overlays. Configured providers are queried only
during that panel session; owner-run setup is separate. Closing/hiding the panel, pause, account
change or reset invalidates queued work. Removing/changing a pin, process, executable hash or
endpoint invalidates its identity. A failed mutation is never repeated as discovery.

The four providers share the existing native read budget. Permission/timeouts can suspend a
provider until explicit reopen. Existing arbitration requires one unique playing source or a
sole paused source; ambiguity refuses. Local title/artist/state may reach the panel. Raw source
paths/URLs become native hashes; configuration secrets, executable paths, core/zone IDs and tokens
never enter the renderer or logs. No source is opened/evaluated and no model is involved in playback.
Configured media grants neither capture nor source-attribution authority.

No new backend service, environment variable, Spotify login or provider key is required. The code
adds a pinned macOS WebSocket handshake dependency; older blanket no-new-dependency statements
describe earlier passes.

## Verification and remaining limits

Focused fixture entry points from the repository root:

```sh
node --test media-companion/setup.test.mjs
node --test ide-companion/markedit/test.mjs
node --test ide-companion/nova/tests/*.test.cjs
sh ide-companion/macvim/test.sh
```

These use synthetic/disposable sources and peers. Native fixtures also exercise protocol framing,
kernel-peer proof, changed pins/source, cancellation, uncertainty and one dispatch. Repository
gates cover shared/server compatibility. They do not establish real Automation/Accessibility,
GUI activation, editor Undo, installed interoperability, publisher signing or notarization. Use
[the manual checklist](../desktop/MAC_TESTING.md#dedicated-source-and-configured-media-acceptance).

SubEthaEdit, CodeEdit, Nisus/Smultron command surfaces, Strawberry/DBus and arbitrary other
producers remain outside these dedicated contracts. This is a coverage boundary, not proof that
future adapters are impossible. Generic foreign media enumeration, unrestricted monitor capture,
arbitrary app commands, unattended Xcode source editing and universal recorder invisibility remain
unimplemented or excluded by policy.

Implementation: native `source_access.rs`, `source_write.rs`, `markedit_source.rs`, `media_ipc.rs`,
`media_local.rs`, `media_clementine.rs`, `media_roon.rs`, shared IDE broker, `browser_companion/auth.rs`,
`native/macos/MediaPeer.c`, `media-companion/setup.mjs` and `ide-companion/`. Public producer
references are in [media adapters](MAC_MEDIA_PLAYERS.md) and the [source guides](../ide-companion/README.md).
