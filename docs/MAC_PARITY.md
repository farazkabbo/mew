# Windows and Mac desktop feature ledger

Current Mac handoff: [core implementation, checks and acceptance](MAC_CORE_COMPLETION.md).
The basic media release scope is **Spotify, Apple Music and supported browser media**. Existing
optional adapters remain available. Source editing includes new writing, local literal replacement
and an explicitly approved bounded rewrite; MacVim also has default-off automatic Apply.
Use [setup and exact contracts](MAC_DEDICATED_INTEGRATIONS.md) for installation.
Automated checks, installed-app acceptance and Apple publisher signing are separate.
The [automated verification report](MAC_AUTOMATED_VERIFICATION.md) records current results,
repeatable commands and the isolated native-window test boundary.

Background feasibility record: [OS and privacy boundaries](MAC_FINAL_FEASIBILITY.md). The core handoff above records the latest app-control and source-editing changes.

Current source update: [verified crop attribution](MAC_SOURCE_ATTRIBUTION.md). Display crops use exact ownership and pinned browser identities; mixed sources stay generic.

Current closeout: [completed adapter work and exact remaining differences](MAC_ADAPTER_CLOSEOUT.md). Cog and LibreWolf/Zen/Waterfox now extend the existing media/browser paths.

The 2026-12-11 continuation adds [additional native app support](MAC_NATIVE_APPS.md): explicit signed read grants and a positive control catalogue for CotEditor, TextMate, BBEdit, LibreOffice, Bean, Scrivener 3, iA Writer, FSNotes and Ulysses. Complete window proofs remain mandatory; unsupported contexts still refuse.

Updated 2026-12-11. The Windows baseline is `origin/main` through `52c6e66`, included in `feature/macbook`. Both platforms remain in the same Tauri application and repository. Shared notebook/server features, wire contracts, model validation and pure state machines are reused; native operating-system adapters differ.

This ledger records reachable implementation, not a claim that synthetic tests establish real macOS acceptance. Follow [the manual testing guide](../desktop/MAC_TESTING.md) on the packaged build. Historical foundation-only audits are available in Git history; their “unavailable” statuses do not describe the new implementation.

## Implementation map

Paths below are relative to `desktop/src-tauri/src/screen/` unless noted otherwise.

| Windows behavior                                                        | Mac implementation and normal entry point                                                                                                                                                                                                                                                       |
| ----------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Installed notebook, Dock/tray lifecycle, reminders, account persistence | Shared `desktop/src-tauri/src/lib.rs`, `sign_in.rs`; `mac/auth.rs`, origin-scoped Keychain and browser sign-in.                                                                                                                                                                                 |
| Consent, privacy settings, pause and onboarding                         | `mac/settings.rs`, `settings_account.rs`, `mac/runtime.rs`, bundled `mac-screen-settings.*`; one Settings window with five local and eight hosted account pages. Only the exact local webview has native capabilities. Hosted page onboarding can open settings but cannot alter local privacy. |
| Global voice/tool/summon gestures                                       | `desktop/src-tauri/src/mac_shortcut.rs`; Control+Shift+N, Control+Shift+Space, Control+Shift+I; Escape cancellation and registration status.                                                                                                                                                    |
| Window capture, indicator, OCR, local redaction, cancellation           | `mac/capture_session.rs`, `capture_session_binding.rs`, `pipeline.rs`, `capture.rs`, `indicator.rs`; native Swift bridges. Native intent/target/permissions/privacy are checked before pixels and before use.                                                                                   |
| Display scope and protected areas                                       | `mac/display_policy.rs`, `display_composite.rs`, `pipeline.rs`: default foreground-only; separate opt-in permits up to 128 independently verified standard windows on a black display canvas. Unknown/private/blocked windows remain black.                                                     |
| Private windows, password fields, app blocklist and call pause          | `mac/privacy.rs`, `app_policy.rs`, `browser_mode_native.rs`, `call_signals.*`; exact process launch/window binding, known public AX contracts and bounded evidence. Unknown is refusal.                                                                                                         |
| Authenticated ask, model intent, streamed answers and errors            | `mac/ask.rs`, `service_call.rs`, existing device credentials; shared `intent.rs`, `protocol.rs`, main-page voice bridge and server routes. Requests and delivery bind the originating account/generation.                                                                                       |
| Tutor ink, Save pill, source changes and re-placement                   | `mac/annotate.rs`, `annotate_watch.rs`; shared `ink.rs`, OCR anchors and reanchor protocol. Fresh source/ACK checks; no OCR words enter the renderer.                                                                                                                                           |
| Island, drawing, erasing, selection shapes and focus-safe panels        | `mac/island.rs`, `drawing.rs`, `overlay.rs`, `panel.rs`; shared bundled island/draw pages. First-load queues prevent lost initial events.                                                                                                                                                       |
| Circle & Ask, read/type/speak, steps, follow-ups and playback           | `mac/circle.rs`; shared `circle_protocol.rs`, `circle_steps.rs`, local Card and voice bridge. Queued output binds its originating session.                                                                                                                                                      |
| Clip preview/crop, Auto/Ask/Never, notebook destinations and readback   | `mac/clip.rs`, `source_meta.rs`; memory-only nonce image protocol, explicit crop/expiry checks, shared destination/clip protocols and notebook events.                                                                                                                                          |
| Notes Check                                                             | `mac/study.rs`; redacted text-only notes request, scoped findings and notebook links.                                                                                                                                                                                                           |
| Walkthroughs, skill rechecks and resume                                 | `mac/study.rs`; shared `walkthrough.rs` and existing server state. Finished view persists until Close.                                                                                                                                                                                          |
| Screen quizzes, grades, skip/stop and review cards                      | `mac/study.rs`; shared `quiz.rs`; quiz answers take precedence over command-like wording.                                                                                                                                                                                                       |
| Watch and help levels                                                   | `mac/study.rs`; shared `watch.rs`/`glance.rs`; changed-frame filtering, task suppression, bounded failures and 45-minute limit.                                                                                                                                                                 |
| Native Hand, typing, clicks/double-clicks, keys, scrolling and pointing | `mac/hand.rs`, `actions.rs`, `hand_policy.rs`, `hand_policy_ax.rs`; shared `hand_protocol.rs`, `hand_input.rs`, `write_protocol.rs`. Each input event is independently authorized.                                                                                                              |
| SHOW ME, prediction, corrections, guidance and learned paths            | `mac/cursor_runtime.rs`, `cursor_ax.rs`, `cursor_render.rs`; shared cursor engine/lesson/path/scene modules and account-scoped cache.                                                                                                                                                           |
| DO IT: file finding, recipes, rule/photo rename, undo, theme, settings  | `mac/chores.rs`, `chores_rename.rs` and fixed `chores.js`; shared intent/rule parsers, Finder selection, native confirmation, verified theme changes and atomic no-replace renames. Native confirmation precedes mutations.                                                                     |
| CATCH ME and five rules                                                 | `mac/cursor_runtime.rs`/`cursor_ax.rs`; shared Catcher. Separate explicit consent permits bounded local facts in supported unblocked producers; this exception does not authorize remote planning.                                                                                              |
| Replay, local counts, developer debug/traces, forget paths              | `mac/cursor_runtime.rs`, `counts.rs`; shared replay/debug/trace/telemetry contracts. Traces are bounded geometry only, not screenshots/text.                                                                                                                                                    |
| Music, controls, artwork and Spotify pins                               | `mac/media.rs`, `media.js`, `browser_media.rs`, `apple_art.rs`, `media_pins.rs`; positive identity/state checks, bounded public metadata/artwork and existing player UI.                                                                                                                        |
| Handoff timeline, encrypted draft/package, preview/edit/cover/Send      | `mac/handoff_runtime.rs`, `handoff_crypto.rs`, system CryptoKit bridge; shared timeline/select/redaction/package contracts and existing server feature flags.                                                                                                                                   |
| Handoff receiving, links and Pick up                                    | `mac/handoff_runtime.rs`, shared `handoff/pickup.rs`; authenticated decrypt, strict links and confirmation before local actions; commands copied only.                                                                                                                                          |
| Updates/direct-download packaging                                       | Shared `updates.rs`, Mac bundle config/entitlements, manifest scripts; public signing/notarization/distribution remain separate release gates.                                                                                                                                                  |

The Windows modules remain Windows-gated because they contain Win32/WinRT implementations. A module count or matching command count is not a parity percentage. Several Windows settings commands map to one locally authorized Mac settings patch; Windows-only pass-through pointer mechanisms map to actual Mac panel buttons rather than arbitrary input IPC.

## Dedicated source and media continuation (2026-12-12)

Source-only Write now has a reachable no-image path for MarkEdit, Nova and MacVim. It generates
self-contained new content at an empty caret, without source/image/material upload. MarkEdit
uses fixed synchronous source-state CAS; Nova uses explicit Apply; MacVim adds default-off,
process-scoped automatic Apply. A separate literal flow replaces a selected range locally without
uploading the source. Contextual rewrite shares only the exact selection (at most 2,000 UTF-16 units)
after Neb's native Cancel-first preview, retaining the original source through generation and apply.
Nova combines workspace confirmation with canonical native AXDocument binding, not XPC parent
attestation. Existing native read approvals and per-operation account/consent/window checks remain.

Fixed standard app commands now have a separate positive catalogue and native confirmation. They
require the student's explicit Do request, retained original writable source/window and a unique
enabled producer menu path. Save requires an existing canonical local document. Supported Code
Find continuation proves the exact query-only Find widget; Replace, palettes and terminal/chat
surfaces refuse. See [the current core contract](MAC_CORE_COMPLETION.md#app-control).

Four explicit owner-configured providers supplement the eight built-in players: mpv/IINA private
JSON IPC, Clementine authenticated local protobuf and a paired Roon zone session. Exact native
peer/code/endpoint proofs precede secrets and one control; no global session enumeration is added.
Follow [setup/contracts](MAC_DEDICATED_INTEGRATIONS.md) and
[the final verification boundary](MAC_DEDICATED_VERIFICATION.md). Older dated subsections below
are historical snapshots, including their former no-new-service/dependency scope.

## Mac compatibility and acceptance boundaries

- Native coordinate spaces use Quartz points, display backing pixels and image-local OCR pixels explicitly. No global Windows physical-pixel coordinate assumption is reused for panel placement.
- Positive native producer/AX-role contracts cover the implemented known document applications. Chrome/Brave mode comes from their inspected public scripting dictionaries, bound to the native window; other browsers/private/unknown states remain refusals. This is a real support boundary, not evidence that every app/browser works.
- Known-call/microphone checks are limited evidence. They do not establish universal absence of recording/sharing. Overlay visibility in external recordings is explicitly disclosed and opt-in.
- Display capture defaults to the foreground window. A separate default-off option, with renewed versioned consent, includes up to 128 independently checked standard windows, including several from one process; supported native document apps and inspected Chrome/Brave backgrounds can contribute; previously foreground-mapped paired browsers also qualify after fresh account/profile/native-window checks. Other contexts stay black. This remains narrower than unrestricted Windows monitor capture.
- Input sampling, AX names, content notifications, focus/Spaces/mixed-display behavior, microphone lifecycle and actual input delivery require installed-app testing. Unsupported notifications have a conservative visible-ink timeout.
- Player controls depend on public scripting/AX evidence. Eight built-in players (Spotify, Music, TV, VLC, QuickTime, Cog, Swinsian, VOX), four configured providers (mpv, IINA, Clementine, Roon zone) and permitted website media through approved Chromium/Firefox companion profiles are implemented, alongside the legacy verified YouTube adapter. Private, ambiguous, unsupported or changed sources can refuse. Artwork can be absent.
- Metadata that cannot be safely resolved is omitted. Public release signing/notarization, real signed updates, Windows native build/runtime and paid-provider integration are not established by the local synthetic suite.

## Organization and review

OS-independent protocols/validation stay in shared modules. Capture/privacy, authenticated transport, ink, Circle/Clip, studies, native actions, cursor observation/rendering, chores and Handoff have separate owners/modules. Privileged commands authorize the exact calling surface; local pages do not receive credentials or arbitrary capture/input access. Account changes, pause and Escape invalidate pending work before clearing UI.

Independent reviews identified and drove fixes for risky label-less key input, Catch metadata leaking into remote planning, stale queued account/session output, noncancellable rename loops, destructive Save polling, completed walkthrough visibility and quiz routing. Verification records and remaining OS acceptance steps are in [the workflow record](MAC_IMPLEMENTATION_WORKFLOW.md) and [manual guide](../desktop/MAC_TESTING.md).

## Follow-up behavior audit

The initial feature-family map was insufficient to claim exact parity. A second comparison traced individual Windows handlers and found omissions; the following paths were added or corrected before the next manual pass:

| Behavior                                                                     | Implementation                                                                                                                                                                |
| ---------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Numbered semantic marks, underline/highlight OCR and keyboard selection      | `mac/circle.rs`, `mac/drawing.rs`; shared marks/blocks contracts                                                                                                              |
| Explanation-step ink, student strokes, follow-up append and retry            | Circle session accumulates validated per-step ACKs; `mac/clip.rs` uses the first saved crop/scale and existing entries/append API                                             |
| Old Card buttons and deferred workers                                        | Displayed action-session token plus immutable account/generation/serial tickets before capture, mutation, upload and queued UI effects                                        |
| Saved video moments                                                          | `source.rs`, `mac/source_meta.rs`, captured named playback snapshot, OCR and tutor fallback; before/after video identity and save-time matching prevent cross-tab attribution |
| Notes source links and quiz titles                                           | `mac/study.rs` uses bounded provenance and shared serializers                                                                                                                 |
| Study panels on multiple displays and stopped coach ink                      | Panels retain captured display geometry; paused/completed/inactive replies clear arrows                                                                                       |
| Timed pause, Catch pause, undo, keyboard entry and account/settings controls | Native tray/runtime plus the exact bundled local settings page; detailed history is an explicit action                                                                        |
| Companion and handwritten-note scrolling                                     | New `mac/pointer.rs`, `note_scroll.rs`, bounded native geometry/policy adapters                                                                                               |
| Handoff editor/terminal/browser and Git metadata                             | Metadata-only known producer contract, sanitized URL, home-contained canonical repo and four bounded read-only Git queries                                                    |
| Incremental writing and native cursor glide                                  | `mac/hand.rs`; bounded validated network queue, per-scalar native authorization, Windows typing cadence and overall deadline; failed safe opens become planner feedback       |
| Background browser music and capture metadata                                | Previously verified player retained only while exact process/window/normal source remains valid; one-second polling and named position/source snapshot                        |

Known platform support gaps remain **implementation boundaries**, not merely unchecked manual tests: the Mac has no generic public system-wide media-session adapter equivalent to Windows GSMTC; browser privacy/source adapters include the inspected Chrome/Brave contract and an explicitly installed, approved Chromium/Firefox companion profile, with fresh native window binding; Safari native messaging is implemented through a separate authenticated app-group transport, with signed installed-runtime acceptance pending; unsupported websites/player layouts are not implemented as arbitrary browser automation. Public Spotify/Music dictionaries expose commands but not Windows-style dynamic skip-capability flags. Full browser/player equivalence must not be reported as completed. No private Apple APIs or privacy bypasses were introduced to conceal these limits.

Active Circle snapshots now use an explicit native-owned retention lease, separate from the unchanged 60-second unused-capture lifetime. Only weak exact-frame grants reach annotation and Clip consumers; dropping the session revokes them. Fresh source/account/permission/privacy checks still precede use. Marking inactivity follows the Windows 20-second card / 80-second session policy; active explanations and follow-ups are not cut off at the pending-capture deadline. Local previews retain their own bounded lifetime.

Saved entries now use the existing `entries/destination` contract when the user changes place, including choices made during the first upload. Moves are serialized and coalesced to the latest choice, and HTTP 204 is treated as the endpoint's successful empty response.

## Browser companion and additional native players

The companion source, bounded native messaging relay, mutual process/signature checks, private
pairing registry, local registration controls and native window matching are now implemented.
The shared workspace test command includes extension tests. Screen Coach, retained Circle
source checks, Hand and website media use the same native privacy boundaries. Extension
pairing does not grant capture, input or site access. See [the installation and architecture
guide](MAC_BROWSER_COMPANION.md) for the exact supported flow and remaining Safari boundary.

TV, VLC and QuickTime now have inspected native adapters. QuickTime only discovers an actively
playing, unmodified local movie, then retains exact native movie identity for pause/resume;
recording controls are never called. Website media selects a unique player across explicitly
permitted frames, supports bounded artwork, and exposes next/previous only when the website
registered the corresponding public MediaSession handler. Embedded origins require their own
permission. Granting access can require reloading the page for document-start handler tracking.
Safari's native containing extension, broker and packaging are implemented; final signed Safari
loading and runtime acceptance remain pending. A generic system-wide Mac media-session adapter
remains unimplemented. Mocked checks establish neither live website compatibility nor OS acceptance.

## Latest main sync and review fixes (2026-12-02)

- Unified Settings embeds fixed hosted account pages in an unprivileged child. Local privacy,
  pairing and updater commands authorize the exact bundled parent webview; sharing its window
  does not grant the hosted child those commands.
- DO IT consumes the existing validated intent action and implements theme changes plus Finder
  rule-based renaming, including folders, case-only changes and undo. Names remain local;
  source identity, home scope, cancellation and no-overwrite checks precede each rename.
- Holding the voice shortcut owns only the microphone/temporary Watch session it started.
  Releasing it cannot stop an independently started or replacement session.
- The companion's connection counter is separate from capture/media cancellation counters.
  Nonblocking socket polling keeps one absolute deadline and accepts a complete buffered reply
  even if its peer has closed. No request mutation is retried after an uncertain dispatch.
- Generic playback/source attribution binds connection, window, tab, document and media identity.
  Metadata changes rotate player identity even when a streaming site reuses the same source URL.
- Release diagnostics accept only fixed phase names and numeric timings, in private rotating
  files. They do not accept transcripts, paths, screenshots or provider payloads.
- CI now defines native test/Clippy jobs for Windows, Apple Silicon Mac and Intel Mac. A job
  definition is not evidence that those remote runners passed; check the PR's actual results.

See [the closeout review](MAC_REVIEW_2026-12-02.md) for scope and verification, and
[the manual guide](../desktop/MAC_TESTING.md) for the remaining acceptance steps.

## Multi-window and background media continuation (2026-12-03)

- **Explicit additional capture consent:** `privacy.macMultiWindow` defaults false and is
  omitted from serialized settings while false. Choosing Display alone does not expand old
  consent. Enable the separate local Privacy checkbox and Save to include other verified windows.
- **Per-source capture (initially four; expanded on 2026-12-10):** approved sources are captured independently through the existing
  ScreenCaptureKit window bridge, then composed in native z-order. Transparent pixels use black
  backing. Unknown occluders, fractional edges and outside areas stay black before OCR/redaction.
- **Fresh ownership:** the ordered native inventory and full approved PID/launch/window/bounds
  set are checked through delivery and retained Circle use. Changed sources or opt-out cancel
  the composite. No raw display capture is used to infer permission for other contexts.
- **Truthful provenance:** display previews and whole-frame study requests stay generic.
  Final clip/Circle crops can carry a proven single owner's app and pinned browser title/link.
  Mixed/black/unproved crops stay generic; lost capture authority refuses transport. Stable playback belongs to the exact crop owner; no other window clock is borrowed.
  See [crop source attribution](MAC_SOURCE_ATTRIBUTION.md).
- **Background browser discovery:** a media-only operation can find permitted active-tab players
  in visible normal windows behind another app, across approved profiles. It does not create
  capture grants or relax the foreground browser capture path. Normal internal tabs and
  minimized windows do not block a separate permitted visible player.
- **Media identity:** Chrome/Brave legacy and companion adapters compare their original native
  launch identity rather than mismatched timestamp formats. Deduplication requires the same
  native window and video; otherwise only a unique playing candidate (or sole paused candidate)
  is selected. Ambiguous playback refuses, and failed controls are never automatically retried.

Remaining browser/media limits are explicit: media-only discovery can use on-screen and off-screen native window metadata, including minimized windows when uniquely bound geometry is available; loaded inactive tabs are supported through explicit companion site permissions; generic system-wide native media enumeration
remains absent. Safari native integration now has source/build and synthetic protocol coverage;
installed signed-runtime acceptance is pending. A native player's read-only Automation denial/timeout no longer blocks browser discovery; it suspends that native provider for the panel session and displays a warning. Failed controls are never retried or converted into discovery success. Unsupported additional windows remain black.

See [the continuation review](MAC_REVIEW_2026-12-03.md) and
[manual cases](../desktop/MAC_TESTING.md#multi-window-and-background-music-acceptance).

## Closeout implementation (2026-12-04)

- **Independent media reads:** native read-only permission denial/timeouts suspend that provider until an explicit panel reopen. Browser discovery continues, including players opened later. The native warning stays visible. Cancelled, changed or ambiguous evidence still refuses; failed/uncertain mutations never enter fallback.
- **Inactive media tabs:** within eight normal windows/profile, discovery inspects at most 32 tabs/window and 64 total. Only loaded, normal, explicitly permitted tabs qualify. A window contributes one unique playing source or its sole paused source. Exact retained window/tab/document/player identity is rechecked without activating the tab. Capture probes still require active tabs; media never grants capture authority.
- **Same-video identities:** a fully scoped companion player is not replaced by an AX player merely because both tabs show the same video URL. Metadata snapshots are bounded before serialization.
- **Paired background capture:** a distinct display-only proof can admit an exact previously foreground-mapped paired Firefox/Edge or other accepted browser window. It requires the same account, sole approved connection/profile, process launch, native window, active tab, document, ordinary AX focus, live display consent and original foreground source. Focus alone does not seed the mapping: first perform an explicit foreground Ask/media operation. Geometry/tab/document changes can require repeating it. Stored-frame metadata uses a separate path and grants no new capture authority.
- **Installed apps:** Hand now searches system and user Applications folders plus bounded organizational subfolders. Exact bundle/display aliases are matched case-insensitively; duplicate names, unsafe tools, invalid bundles, symlinks, root escapes and cancellation refuse. Metadata enumeration uses cheap local cancellation; full native source/account authorization and metadata are rechecked before opening.
- **Shortcut guidance:** the shared Shortcuts page now documents the Mac island, held voice, cancellation and card keys alongside native registration-failure alternatives. Windows help remains present.

The native producer allowlist and external-recorder visibility limitation remain. The former four-source/one-focused-window-per-process restriction was removed by the approved 2026-12-10 implementation. Bounded inventories, deadlines and nonstandard/modal-window refusals remain explicit support boundaries. The installed Spotify/Music/TV public dictionaries expose skip commands without Windows-style dynamic enabled flags; the adapters preserve the real commands without inventing state. Generic cross-app native media enumeration remains unsupported. Safari now has a separate authenticated native transport and real containing-extension packaging: see [the implementation and acceptance evidence](MAC_SAFARI_FEASIBILITY.md). Compilation and synthetic tests do not establish installed Safari acceptance.

## Main safety sync (2026-12-05)

The Windows runtime additions through `52c6e66` are merged. Mac Hand now uses the shared
mouse-stop, Enter-after-typing confirmation, step-by-step gate and redacted memory-only action
log policies. The Mac settings expose the default-off step-by-step option. The new shared/web
workstreams, flags and migration are present in the same repository; their upstream unfinished
UIs are still unfinished on both platforms. See [the commit map](MAC_MAIN_SYNC_2026-12-05.md).

These additions do not eliminate the supported-producer, display-source or public media API
boundaries listed above. Physical mouse cancellation, native dialogs and final signed Safari
installation remain manual acceptance cases in [the test guide](../desktop/MAC_TESTING.md).

## Remaining-feature follow-up (2026-12-05)

- Browser media discovery and retained controls now use a separate bounded all-window metadata
  inventory. Minimized/off-screen normal profiles can contribute an exact permitted player when
  the OS supplies unique usable geometry. Missing/ambiguous geometry still refuses. Capture and
  input keep their on-screen inventories; media does not create capture grants.
- Ordinary native control roles now include normal text fields, buttons, tables and outlines
  in the positively identified native producers. Secure roles/subroles, unknown custom
  containers, unreadable subroles and stale process identity still refuse.
- VS Code, Cursor, IntelliJ IDEA CE and Xcode were introduced as explicit capture producers.
  The later source-editor policy below permits bounded VS Code/Cursor editing while retaining
  terminal/console refusal. Xcode and JetBrains now use the separately documented source-only companion contract.
  Existing blocked-app settings honor platform aliases.
- The owner approved the display expansion on 2026-12-06. The 2026-12-10 implementation
  replaces the four/one-per-process limit with up to 128 separately proved standard windows.
  Legacy boolean-only consent does not enable it: the local settings require renewed consent.
- No public Windows-style foreign native-media-session adapter was established by Apple's
  documented Now Playing API. Native players keep explicit public adapters; private MediaRemote
  APIs and invented dynamic skip flags are not used.

See [the implementation/review record](MAC_REMAINING_2026-12-05.md) for the exact validation and
approval boundary. Manual testing and Apple team setup are excluded from this workstream.

## Approved display expansion (2026-12-10)

Additional sources receive their own metadata-only AX window-tree proof, independently bound
to the exact live process launch, unique AX/CG geometry and CG window ID. Modal, minimized,
protected, malformed, empty/opaque, ambiguous or timed-out sources refuse. Ordinary sibling
windows can contribute even when another window in the same process cannot. The original
foreground source retains its existing focused-field proof; this does not claim identical
whole-tree checks for that unchanged primary path.

Capture callbacks check the exact source being acquired instead of rescanning every AX tree
for every source. Full-batch checks still run before composition and after acquisition, OCR,
redaction and delivery. Both the full ordered visible-window inventory and native permissions,
consent, calls, account/session and indicator checks remain in force. Unknown regions are
composed black; raw unrestricted monitor pixels are never acquired.

Chrome/Brave normal/private evidence now selects the exact unique browser window and then
uses its stable browser ID, including non-first windows. Source title/URL attribution repeats
the same window and active-tab identity before/after, with no index-one fallback. Paired
browser evidence still requires the exact approved account/profile/window/tab/document.

The 128-source ceiling is a resource bound, not a promise that every application can be
inspected within the fixed time budgets. Unsupported producers, dialogs/panels, lazy or
incomplete AX trees and ambiguous/private contexts remain refused or black. See
[implementation and review evidence](MAC_CAPTURE_2026-12-10.md).

## App and browser coverage continuation (2026-12-10)

- VS Code/Cursor now have per-event source-pane editing proofs covering textarea and
  EditContext inputs. Writable main-editor ancestry, exact process/window and final focus
  are required; terminals, consoles, unknown webviews and execution/save commands refuse.
- Finder now supports explicit capture plus bounded list selection, scrolling and navigation.
  Arbitrary files, executable packages, typing, Enter and generic menus remain excluded. Verified ordinary folders support double-click opening; Back maps to Command-[.
  Its input policy repeats exact ancestor identity and samples focus after the second scan.
- Sixteen explicit browser/channel connection choices are exposed in settings, including
  Opera, Vivaldi, Arc and supported Chrome/Brave/Edge channels. Registration, signed peer
  families, blocklist aliases and provenance agree. Broader support still requires pairing.
- Ordinary browser links/headings/semantic groups and Finder list structures now pass their
  positive metadata contracts. Secure descendants, incompatible pairs and unknowns refuse.
- Native player failures are isolated per adapter under one absolute read deadline; healthy
  native players and browser discovery remain reachable, with partial-failure warnings.

Xcode/JetBrains have optional source-edit companions. JetBrains now supports opt-in automatic
application to its unchanged focused source editor; explicit Apply remains available in both IDE families. See [implementation and owner
acceptance](MAC_IDE_COMPANIONS.md). Xcode uses its public user-invoked command model; this is
not automatic background editing. Signing/activation and installed-version acceptance remain with the owner.
See [the implementation and review record](MAC_APP_CONTROL_2026-12-10.md) and
[the browser matrix](MAC_BROWSER_COMPANION.md). Generic foreign native-media enumeration
and unavailable dynamic native skip flags retain their documented public-API limits.

## Automatic JetBrains and Finder closeout (2026-12-10)

JetBrains now has an opt-in application service, startup hookup, explicit enable/disable and
trust-reset cancellation. It snapshots the source before waiting, binds automatic application
to a unique preparation ID and checks preparation ordering, source events, original capture
input, mouse motion, account, consent and native target. Seen/uncertain requests are never
replayed into a new document. Manual Apply and Xcode's source command remain compatible.

Finder double-click opens only an owned, canonical ordinary folder under the home directory,
with repeat AX/file URL/filesystem identity/package checks. Back uses Command-[. No generic
file execution or arbitrary process/terminal authority is introduced.

See [the final control architecture and classified boundaries](MAC_AUTOMATIC_CONTROL.md),
[IDE setup](../ide-companion/README.md) and [manual acceptance](../desktop/MAC_TESTING.md).

## Document and multi-profile browser continuation (2026-12-11)

VS Code Insiders and VSCodium stable/Insiders now use the main-source proof already applied to
VS Code/Cursor. Explicitly approved Bean joins the strict native document control catalogue.
Named document rows/cells and disclosure triangles support single clicks; ordinary writable
text supports focused word selection by double-click. Unknown apps remain read-only.

Fresh companion capture/Hand can select one native-bound profile among up to eight trusted
connections in the same process. Retained/display paths keep their exact bound profile without
rejecting unrelated siblings. Stable inventory, account/generation, unique geometry, normal mode
and exact selected document refresh remain required. This is a concrete multi-profile support
fix, not a claim of arbitrary browser/site automation. See [the current native-app guide](MAC_NATIVE_APPS.md)
and [browser companion guide](MAC_BROWSER_COMPANION.md).
