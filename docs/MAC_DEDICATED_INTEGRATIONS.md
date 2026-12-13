# Dedicated Mac source and media integrations

Updated 2026-12-12 for `feature/macbook`, after `8b4e352`. This is the current setup and contract
guide. It supersedes older conclusions that excluded configured sockets, producer plugins or
paired local APIs from scope: the owner explicitly authorized those integrations. Capture,
account, source and input privacy requirements remain unchanged.

This guide describes implemented code. [Final verification and review](MAC_DEDICATED_VERIFICATION.md)
records completed gates; remote CI is checked against the actual delivered commit. Synthetic verification, installed-app acceptance and Apple publisher signing
are separate; no installed editor/player acceptance is asserted here.

## Coverage

| Contract                                    | Producers                                                          | Entry point                                                                   |
| ------------------------------------------- | ------------------------------------------------------------------ | ----------------------------------------------------------------------------- |
| Eight built-in native media adapters        | Spotify, Apple Music, Apple TV, VLC, QuickTime, Cog, Swinsian, VOX | Open Music with a supported player already running                            |
| Four owner-configured local media providers | mpv, IINA, Clementine, Roon zone session                           | Provision the exact executable/endpoint below, then open Music                |
| Source-only new writing                     | MarkEdit, Nova, MacVim                                             | Explicit Write request, writable saved local source, empty caret              |
| Existing IDE source editing                 | JetBrains, Xcode                                                   | Existing explicit Apply; only JetBrains has separately enabled automatic mode |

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

### MarkEdit: direct application

No plugin, service, socket or script installation is needed. Neb embeds fixed audited programs
and addresses the published `MarkEdit.editorView` through MarkEdit's released `evaluate` scripting
command. macOS may request Automation permission for Neb to address MarkEdit.

With one saved local document under `/Users` or `/Volumes`, focus an empty caret and invoke Write.
The native caller snapshots the target before generation, rechecks it afterward and applies one
insertion. The producer retains actual editor/immutable CodeMirror state, selection, file identity
and a single-use expiring nonce. Final comparison and one literal transaction dispatch are
synchronous; ordinary MarkEdit Undo reverses the insertion. Source stays in its owning webview;
native snapshots contain opaque tokens, hashes and bounded offsets, not source or paths.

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
3. Prepare new text with Neb, focus the intended empty caret, then invoke **Editor → Apply Neb's
   Prepared Edit**. The workspace action panel lists Cancel first; explicitly choose **Apply**.
   The source snapshot is created after confirmation.
4. Inspect the result; use Nova Undo if needed. **Cancel Neb Source Edit** and native cancellation
   stop pending work but cannot undo an already queued editor operation.

Nova is a **document-bound trusted producer**, not a claim of OS-attested XPC parentage. The
signed runtime/helper, bundle location, process lifetimes and runtime birth relative to the main
app are checked. Positive workspace confirmation and the actual active TextEditor are combined
with the exact single focused native AXWindow's `AXDocument` URL. Native and producer independently
canonicalize/hash the local document identity before Offer and Commit. Missing, directory, remote
or mismatching evidence refuses; files must be under `/Users` or `/Volumes`. Only opaque document
and source digests/offsets reach the broker, with native read approval still independently required.

Nova's public edit API queues atomic operations on another thread and has no revision
compare-and-set parameter. The callback rechecks context before one plain-text edit is queued.
Observed changes, failed promises or ambiguous final state yield uncertainty, not retry or
automatic rollback. No automatic mode is provided. Actual AXDocument behavior, activation and
Undo require installed acceptance. See [Nova details](../ide-companion/nova/README.md).

### MacVim: explicit Apply

1. Install `ide-companion/macvim/autoload/` and `plugin/` in a Vim package directory, for example
   `~/.vim/pack/neb/start/neb-source/`.
2. Run `:NebTrust`, select your verified Neb.app and inspect the app/helper hashes. Cancel is the
   default. Trust stays in RAM for this MacVim process; restart or rebuilding Neb requires trust
   again. `:NebResetTrust` clears it.
3. Prepare new text with Neb, return to an ordinary writable local buffer in normal mode with an
   empty caret, and run `:NebApply`. `<Plug>(NebApply)` is also supplied. Selected ranges refuse
   this source-only flow even though its local source primitive can represent range edits.

The helper derives the UI PID through the real signed MacVim/Vim producer chain. UTF-8, actual
buffer/window/tab identity, changedtick, source digest, selection, mode, file options, permissions
and lifetime are guarded. Insert/command mode, macro execution/recording, completion menus,
terminal/prompt/quickfix/scratch buffers, remote paths and disabled Undo refuse. Fixed synchronous
buffer operations form one normal Undo block. Partial failure or a lost ACK is uncertain, with no
retry or automatic Undo. `:NebCancel` cancels pending work. No automatic mode is provided. See
[MacVim details](../ide-companion/macvim/README.md).

### Source transaction limits

Nova/MacVim preparation holds one wiping native RAM slot for at most two minutes. Apply uses the
existing bounded binary Offer/Ready/Commit/Result protocol and one five-second transaction deadline.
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
