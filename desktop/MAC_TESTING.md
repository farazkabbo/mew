# Mac manual testing guide

Current Mac handoff: [core implementation, checks and acceptance](../docs/MAC_CORE_COMPLETION.md).
The basic media release scope is **Spotify, Apple Music and supported browser media**. Existing
optional adapters remain available. Source editing includes new writing, local literal replacement
and an explicitly approved bounded rewrite; MacVim also has default-off automatic Apply.
Use [setup and exact contracts](../docs/MAC_DEDICATED_INTEGRATIONS.md) for installation.
Automated checks, installed-app acceptance and Apple publisher signing are separate.
Read the [automated evidence ledger](../docs/MAC_AUTOMATED_VERIFICATION.md) before recording
these manual results; the [native automation guide](e2e/README.md) covers its isolated profile.
The [installed-app sessions](../docs/MAC_INSTALLED_TEST_SESSION.md) record the agent's real
sign-in, notebook, PDF/course/lesson/quiz, Settings, uncached PDF recovery and VLC controls.
The 2026-12-28 UTC continuation also verified device listing and ordinary native account
reconnection, retaining all 15 local test pages. External selection/capture/redaction, actual
Neb typing and spoken microphone input remain pending. The current ad-hoc release app/helper
cannot complete companion authentication until publisher signing. Scoped passes do not mark
every case in this checklist complete.

This guide is for the Mac build on `feature/macbook`, synced with `origin/main` through `52c6e66`. It separates implemented code from behavior that needs your Mac, account, permissions and real applications. Platform fixtures use synthetic images, fake external input and mocked providers. The isolated native UI suite drives actual Settings windows and Rust IPC, but it does not operate third-party applications. These checks do not prove that macOS delivered an external click or that an installed browser exposes the expected accessibility controls.

## Start here: one checkpoint at a time

### Current checkpoint — 2026-12-28

Use this section as the short remaining-work list. The detailed cases later in this guide are
the acceptance inventory, not a record that every case passed. Actual observations are in the
[installed-app sessions](../docs/MAC_INSTALLED_TEST_SESSION.md); test counts, commands and
limits are in the [automated ledger](../docs/MAC_AUTOMATED_VERIFICATION.md).

The approved Settings layout and shortcut-copy corrections have regression coverage. The
isolated native suite checks five pages at both supported widths with checked/unchecked
controls and unchanged saved preferences. In the Mac tour, **Control + Shift + I** opens the
island; **Settings → Helpers → Show or hide Neb tools** is the fallback. To finish a keyboard
selection, choose **Select with keyboard** again from Neb's menu-bar menu, then type the
question. Closing the island is not that completion action. These checks do not complete the
physical cases below or change privacy permissions.

Account-tab switching has a separate native regression for rapid About → Devices → About
navigation, all eight account sections, late completion after a local tab and resize without
reloading. In the rebuilt installed app, check that fast tab changes finish on the selected
pane and that the loading message replaces old content while a new pane opens. This automated
synthetic-page pass does not replace your real-account acceptance.

Confirmed in the normal signed-in Mac app:

- [x] Browser sign-in, desk and notebook/chapter/page navigation.
- [x] Basic mouse ink, Undo/Redo, replay, search and local restart persistence.
- [x] Synthetic PDF import/rendering, cold Storage reads and same-session recovery from an
      injected authentication refusal.
- [x] PDF course ingestion, lesson/practice, hints, quiz generation and saved review progress.
- [x] Account Settings, appearance save/restore and Mac shortcut guidance.
- [x] Signed-in device listing and ordinary browser-to-native reconnection; native Start
      reports connected, with all 15 local test pages retained.
- [x] Chrome local host registration/removal, independently verified on disk; no profile paired.
- [x] VLC discovery, Pause/Play, Previous/Next, independently confirmed in VLC with test tones.
- [x] Local automated code gate, focused Chromium/WebKit tests, isolated native UI/IPC and
      companion source/build checks. Current remote CI has its own status on [PR #40](https://github.com/farazkabbo/mew/pull/40/checks).

Still pending in the real installed app:

| Area                            | What remains                                                                                                                                                                                                                                 | Where                                                                                                                                                               |
| ------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Physical shortcuts              | Actual keyboard delivery for show/tools/hold-to-talk, release and cancellation while another app is in front. Simulated key presses were inconclusive.                                                                                       | [Shortcuts](#2-shortcuts-and-native-tools)                                                                                                                          |
| External capture and privacy    | Capture only the disposable TextEdit window, confirm the image/redaction and source identity, then check blocked/protected/private and call/mic refusals. Merely opening Select did not complete this.                                       | [Screen questions](#3-screen-questions-and-privacy)                                                                                                                 |
| Real speech                     | A real token request and the webview microphone prompt were observed; permission completion/recording remain unverified. Finish a spoken question, committed transcript, answer/TTS and stop/restart. Synthetic audio-engine checks passed.  | [Screen questions](#3-screen-questions-and-privacy)                                                                                                                 |
| Circle and screen study         | A real selection → answer → save/readback; live Notes Check, guided steps, screen quiz, replay and Watch/pause. Notebook course/quiz passes above do not establish these external-screen flows.                                              | [Circle](#4-circle--ask-saving-and-notebook-readback), [screen study](#5-notes-guided-learning-quizzes-and-watch)                                                   |
| App control and editing         | Actual Neb clicks/typing, SHOW ME, DO IT, CATCH ME, native confirmation, Escape/mouse stop and source-change refusal in disposable documents/files. Include dedicated IDE Apply/Undo after activation.                                       | [Hand and cursor modes](#6-hand-show-me-do-it-and-catch-me), [source editing](#dedicated-source-editing)                                                            |
| Browser and IDE companions      | Local host installation/removal passed. The actual ad-hoc release app/helper lack the anchored matching publisher required for relay authentication. After signing, finish pairing, refusal/navigation/attribution and IDE Apply/Undo cases. | [Companion checks](#companion-browser-and-additional-media-checks), [JetBrains](#automatic-jetbrains-and-finder-acceptance), [Safari](#safari-installed-acceptance) |
| Remaining basic media           | Spotify, Apple Music and supported browser media; pins/artwork, source ambiguity, revoked access and attribution. VLC's live pass covers its tested controls only.                                                                           | [Media scope](#media-acceptance-scope), [Music](#7-music-pins-and-artwork)                                                                                          |
| Live Handoff                    | Timeline/redaction/preview, approved sharing and pickup in a controlled test account. Use an explicitly approved test recipient.                                                                                                             | [Handoff](#8-handoff)                                                                                                                                               |
| Hardware and release acceptance | Real pen/pressure, mixed-scale/multiple displays, observation in recording/sharing software, an Intel installed run, customer download/install/update and Apple provisioning/signing.                                                        | [Finish](#9-finish-your-acceptance-pass), [multiple windows](#multi-window-and-background-music-acceptance)                                                         |

**What needs your hands:** the control tool could not reliably drag Neb's full-screen overlay,
so draw one loop around “Two plus two equals four.” in the disposable TextEdit file. Say a short
test question into the real microphone, physically press the shortcuts, and move the mouse/press
Escape during a guarded test. Enter OS/account passwords or verification codes yourself. Real
pen/multiple-display/recording observations need the relevant hardware or viewing setup.

**What the agent can continue:** prepare disposable fixtures, drive reachable UI controls,
inspect the resulting cards/transcripts/images and saved state, test supported app/media
controls, run refusals and automated checks, diagnose failures and record evidence. Browser/IDE
cases can be assisted once the test extensions and permissions are available. A whole feature
does not have to be tested unaided just because one physical input is needed.

At this checkpoint Screen Coach, visible overlays and click/type were saved back to off;
Freehand and the original privacy choices were restored, and the temporary Chrome host was
removed. Native sign-in remains connected. The ordinary sign-out/sign-in flow is sufficient if
that account later disconnects; it preserves this user's local notebook database. Enable only
the settings needed for the next agreed disposable test, then restore them afterward. Apple
signing/extension provisioning are separate owner release work.

Begin at [1. Open the correct app](#1-open-the-correct-app), not with the optional adapter cases
that appear next in this document. First confirm sign-in and a stable notebook/desk; then restart
persistence; then physical shortcuts; then enable Screen Coach and test each permission/feature.
Only move on after recording the actual result. “Expected” text is not a recorded pass.
Notebook/chapter names sync, but page records and ink are local to each browser/webview profile.
Test restart persistence in the same app; do not expect a separate browser to restore its ink.
Local privacy checkboxes require **Save preferences** before closing Settings.

For a local session, use the same web origin everywhere: `http://localhost:3000`. If starting
Next directly, use `next dev --hostname localhost --port 3000 --turbopack`, with
`APP_ORIGIN=http://localhost:3000`. The API can listen separately on `127.0.0.1:8000`.
Mixing a web-server hostname of `127.0.0.1` with Clerk's `localhost` origin caused sign-in
requests to loop through a self-proxy even while `/api/health` passed. Check `/sign-in` too.
Keep the app and both servers running during this owner-led test session.

This checklist covers the existing Mac implementation. The [full direction review](../docs/PRODUCT_DIRECTION_REVIEW.md)
lists future team/offline/billing features that cannot be accepted by manually testing this build.

## Core app-control and source acceptance

These are **owner-run installed checks**, not results inferred from compilation or fixtures.
Use disposable local files and record macOS, Neb and editor/browser versions. The automated
completion table is in [the core handoff](../docs/MAC_CORE_COMPLETION.md#automated-verification).
Apple publisher signing, provisioning and extension activation remain separate owner tasks.

### Fixed native commands

1. With a supported writable source focused, explicitly ask **Do** to Find, Save, create a document
   or new source tab. Check the native dialog names the exact operation and starts on Cancel.
   Cancel must make no change. Confirm one action and check it occurs once. Try the same request
   in **Show** mode and an unrelated goal: neither may gain command authority from model output.
2. Test only the documented catalogue: VS Code/VSCodium stable/Insiders Find, Save and New Text
   File; TextEdit Find/Save/New; CotEditor and TextMate Find/Save/New/New Tab; BBEdit Save.
   Unsupported, localized, renamed, missing, disabled or duplicate menu items must refuse.
   Cursor may use its positive-source context menu path, but inherits no Code menu commands.
3. Save an existing disposable local file. An unsaved buffer, remote/directory/missing document,
   changed source, switched document/control/window, changed code grant, account or permissions
   during confirmation must refuse. Verify configured on-save tasks are explained in the dialog.
   Do not use projects whose configured tasks could affect real work.
4. In supported Code Find, verify typing reaches only the original source editor's focused Find
   query. Replace mode, command palette, terminal, chat, unrelated dialogs and webviews must refuse.
   Opening a context menu must finish the operation; Neb must not then execute its menu items.
5. During an operation test Escape, mouse movement, pause, account/permission removal and expiry.
   No late repeat should occur. An uncertain native result must be reported without automatic retry.

### Dedicated source editing

Use [the complete setup guide](../docs/MAC_DEDICATED_INTEGRATIONS.md) and each standalone companion
README. Distinguish expected refusals, uncertain outcomes and defects.

1. **Packaged setup:** In Finder open Neb.app → Show Package Contents →
   `Contents/Resources/source-companions`. Copy/extract the desired ZIP outside the app. Verify
   its standalone instructions, manifest and trust/reset workflow without a checkout.
2. **Common source privacy:** Approve each signed running editor for reading in Privacy → Other
   native apps; enable account, Screen Coach, visible overlays and click/type consent. Keep exactly
   one window, including hidden/minimized windows. New-writing generation at an empty caret must
   take no capture and upload no source/path/image/material. Requests to fix or continue unseen
   source and selected ranges in this new-writing operation must refuse.
3. **MarkEdit:** In one saved local document under `/Users` or `/Volumes`, verify direct new-text
   insertion after complete generation and one normal Undo. Select a range, say “Replace selection
   with …” and verify exact tabs, newlines, emoji and leading/trailing spaces. A payload longer than
   500 characters must not be truncated; an over-limit/unsupported payload must refuse in full.
4. **Nova:** Install the extension, explicitly trust the exact Neb app/helper and prepare new text
   or a literal replacement. Invoke Apply at the intended caret/range and confirm its Cancel-first
   workspace panel. Check independent canonical AXDocument binding with different local files,
   renamed/symlinked files, extra workspaces/windows and missing/directory/stale metadata. No native
   document match means refusal, not title fallback. Nova remains explicit; queued uncertainty
   must not retry. Use ordinary Undo after a confirmed edit.
5. **MacVim:** Install the Vim package and run `:NebTrust`. Test `:NebApply` at a normal-mode caret
   and `<Plug>(NebApply)` on characterwise/linewise Visual ranges for literal replacement. Check
   Unicode/CRLF, exclusive Visual selections, one Undo and a large disposable local buffer. Terminal,
   prompt, quickfix, command/insert mode, macros, completion, block selection, remote/read-only/binary
   buffers and disabled Undo must refuse. Restart/reset/rebuild must require trust again.
6. **Selected-source rewrite:** Select synthetic ordinary text and explicitly invoke MarkEdit's
   “Rewrite selected text,” Nova's rewrite command or MacVim's Visual rewrite mapping. Verify **Neb's
   own native dialog** displays the exact excerpt with Cancel first/default. Cancel or closing must
   send no provider request and leave the document unchanged. Confirm Share and Rewrite; only the
   approved selection and instruction may be sent, with no source path, screenshot or whole buffer.
   Test exactly 2,000 UTF-16 units and an over-limit selection, emoji, hidden format controls and
   synthetic protected patterns. Invalid/protected excerpts refuse rather than sharing placeholders.
7. **Original-source retention:** Before/during the consent modal and while generation waits, change
   text programmatically, selection, active source control, document/window or app; switch away and
   back, use a third app, remove the grant or change account. The old request must not apply to a
   new or restored-looking source. Only the single owned Neb-modal focus round trip is allowed.
   Native approval cannot be supplied by a companion ACK. Test producer disconnect and expiry.
8. **Provider acceptance boundary:** The dialog must explain that text already sent cannot be
   recalled. Source invalidation before dispatch or first body acceptance must refuse disclosure;
   after the SDK accepts approved bytes, later invalidation must stop subsequent work and prevent
   replacement. An installed manual check alone cannot prove packet-level ordering; retain the
   synthetic transport/relay regression evidence and do not claim atomic socket transmission.
9. **MacVim automatic Apply:** It must start off. Run `:NebAutomaticOn`, confirm, and keep the original
   eligible source focused before preparation. A prepared insertion/literal may apply once. Change
   changedtick/caret/range/mode/tab/window/focus before preparation or delivery: the old ID must be
   retired, not retargeted. `:NebAutomaticOff`, `:NebCancel`, reset/restart and native cancellation
   must stop waiting work. Automatic Apply must never approve selected-source sharing.
10. **All source cancellation:** Test Escape, pause, sign-out/account replacement, permission removal,
    transport loss, expiry and source changes. Check complete output before application, hidden or
    oversized model-result refusal, literal snippet-looking text and normal Undo. An operation
    already queued/dispatched can be uncertain; cancellation cannot reverse it. Inspect before a
    fresh request and verify no automatic retry or rollback.

## Media acceptance scope

For the basic release, test **Spotify, Apple Music and one supported paired browser/site** with
disposable media. Verify playing/paused display, supported controls, ambiguity/refusal, source
changes and permission revocation. The additional adapters below remain optional and do not add
an installation requirement to the basic release. Media setup for optional configured providers
requires separately installed Node.js 22+ but downloads no packages.

### Optional configured providers

1. **mpv/IINA:** Provision the exact signed executable with `setup.mjs`, set the printed private
   input-ipc-server path yourself, keep the socket `0600` and directory `0700`, then open Music.
   Test signed CLI mpv without an app bundle, each fixed control, relative/local/HTTPS sources,
   source/state changes, one IINA instance/window, changed/replaced sockets and unsigned/hash-
   changed/broad-permission pins. No player launch or arbitrary JSON/run/eval command is allowed.
2. **Clementine:** Enable its own authenticated remote, provision actual port/code using a private
   settings file and verify title/state/control. Replace the endpoint with an unrelated same-user
   listener: no authentication code may be sent. Test source/state/process changes and failed
   writes. Dispatch has no command ACK and must not claim confirmed execution or retry.
3. **Roon:** Provision its actual local API owner process/port, run the built Neb executable with
   `--configure-local-media roon`, enable the extension in Roon and choose one displayed zone.
   Verify that normal Music controls address only that configured zone, labeled Roon zone.
   Change zone/core/queue/metadata/capabilities, revoke the extension/token, substitute a listener
   or stop/relaunch the server; stale identities must refuse, never retarget or retry. No current-
   queue-item or foreground-source attribution is claimed. Reconfigure the chosen zone explicitly.
4. **All media:** Test one playing source, two playing sources, multiple paused sources, slow
   reads, account changes, pause/reset and closing/hiding Music. Verify per-panel suspension,
   unreported skip notices for mpv/IINA/Clementine, explicit Roon flags, no raw paths/tokens/codes
   in UI/logs, no artwork fetch from configured providers and no new capture authorization.

[Current automated verification](../docs/MAC_CORE_COMPLETION.md#automated-verification) is separate from these checks.

## Additional native-app and optional media acceptance

1. Approve the released Ulysses Mac app (`com.ulyssesapp.mac`) for reading, then explicitly
   enable editing. Use a disposable sheet. Test insertion, navigation, scrolling and named
   clicks. Secure/web/preview/unknown controls, unsafe labels and stale windows must refuse.
   Remove approval or change app/account/focus while work is pending; old work must stop.
2. In an approved app's named focused native list, test Up/Down/Home/End/Page Up/Page Down.
   Enter, Backspace, Tab, Left/Right, typing, command shortcuts and direct list-container clicks
   must refuse. Unsupported subroles and unsafe/incomplete ancestors must also refuse.
3. In Swinsian and VOX, load disposable audio and open Music. Test playing/paused state and
   play/pause/next/previous. Change the source/track or quit/relaunch before dispatch; old
   commands must refuse. Deny/revoke Automation and test an uncertain command: no retry or
   redirect to another player. Source paths and track IDs must not appear in the UI.
4. Verify “This player doesn't report skip availability.” for native command-only players.
   A permission/error notice must take precedence. Browser players with observed capability
   flags must disable unsupported buttons; QuickTime must keep next/previous unavailable.
5. Leave only one native player running, then test two playing or multiple paused players.
   Ambiguity must refuse; unrelated missing players must not be launched or prompt. A denied
   provider is suspended until explicit panel reopen; healthy browser/provider behavior retains
   the existing rules. Measure real player latency during owner acceptance.

The unsupported producer decisions are in [the completion sweep](../docs/MAC_APP_MEDIA_COMPLETION.md).
No test above asks you to weaken privacy or approve an unknown app for control.

## Final adapter acceptance cases

1. Approve Scrivener 3 for editing from Privacy → Other native apps. Use a disposable project.
   Verify ordinary text and named table/outline Up/Down/Home/End/PageUp/PageDown navigation.
   Enter, Backspace, typing into a collection, unsupported subroles and risky ancestors must refuse.
2. Install/pair the Firefox companion in signed LibreWolf, Zen and Waterfox. Choose the matching host
   option in Neb. Verify ordinary/private refusal, exact profile/window binding, media grants,
   revocation and brand/Firefox family blocklists. Unsigned builds should refuse.
3. Zen and Firefox share Mozilla's host registration; remove/reinstall and confirm this is
   reflected without silently granting/revoking profile approvals. LibreWolf's real directory
   remains separate; pre-existing symlinks are refused rather than replaced.
4. Test Cog with disposable normal audio, missing artist metadata and a tracker/live source.
   Verify display, play/pause/next/previous, no file paths shown, source changes, two-player
   ambiguity, denied Automation, quit/relaunch and failed commands. No failed mutation may retry.

See [the media guide](../docs/MAC_MEDIA_PLAYERS.md) and
[closeout boundaries](../docs/MAC_ADAPTER_CLOSEOUT.md). These are owner-run installed-app checks.

## Additional native app acceptance

1. Open Settings → Privacy → Other native apps. Confirm the list is queried only when requested;
   opening Settings does not grant anything. Cancel the native approval once and verify no grant.
2. With disposable content, approve a signed native app for screen questions. Verify foreground
   Ask, Circle/Clip and optional multi-window behavior; embedded web/secure/unknown windows refuse.
3. In CotEditor, TextMate, BBEdit, LibreOffice, Bean, Scrivener 3, iA Writer, FSNotes and Ulysses, opt in to editing and test a small insertion,
   navigation, scrolling and named click. Undo afterward. Unsupported controls must refuse.
4. Remove the approval while an answer/input is pending. Verify old work stops. Repeat with pause,
   sign-out, focus/source changes and app restart/update; changed code requires reapproval.
5. Confirm unknown apps cannot enable editing. Test terminal/console/private-browser refusal with
   disposable windows. Do not infer universal terminal identification from known-app exclusions.

See [support architecture and limits](../docs/MAC_NATIVE_APPS.md). These cases are owner-run;
automated fixtures do not prove real application compatibility.

## Editor variants and browser profiles

1. In VS Code Insiders and VSCodium stable/Insiders, use a disposable writable main editor.
   Verify normal insertion/navigation; switch to terminal, REPL, chat, preview and readonly buffers
   and confirm those refuse. Verify family and exact-channel blocklist entries stop capture/input.
2. In an approved native document app, select a named row/cell and expand a named disclosure
   triangle. Focus a writable text control and double-click a word; readonly text, links, buttons,
   table rows, secondary clicks and triple clicks must not inherit that double-click permission.
3. Pair two ordinary profiles in the same supported browser. With one window focused, verify
   questions and Hand use that exact profile. Repeat foreground selection after switching profiles.
4. While a response is pending, change the selected tab/document, revoke or reconnect a profile,
   or introduce ambiguous same-position windows. Old evidence must refuse. Retained/background
   checks must not adopt a sibling profile. Test a disconnected or unresponsive sibling too.

## Captured browser source identity

1. Use two disposable nonmedia pages A and B. Capture Circle/Clip on A, then navigate to B in
   the same native window (including a timed navigation without mouse/keyboard input).
   An old frame must not be saved with B's title or URL.
2. Repeat with profile switching, account sign-out, companion disconnect/reconnect and pairing
   revocation. Old frame identity must not be replaced by a newer discovery binding.
3. With a companion-backed frame that remains on A, verify the correct permitted A source still
   saves. In a legacy Chrome/Brave capture without a captured companion document identity, expect
   generic source attribution rather than a guessed title/link. Whole-frame display previews stay generic; final crops follow the attribution cases below.
4. Enable Handoff timeline with disposable local repositories in VSCodium stable/Insiders. Verify
   source context follows the existing VS Code metadata policy and respects family blocklists.

## Automatic JetBrains and Finder acceptance

See [companion setup](../ide-companion/jetbrains/README.md) before starting these cases. These
are owner-run installed-app checks, not claims established by synthetic fixtures.

1. Install the rebuilt JetBrains ZIP. Enable **Tools → Automatically Apply Neb Edits** and
   verify your trusted Neb.app. Keep a writable local source editor focused before asking Neb.
2. Ask Hand/Write for a short insertion. Without invoking Apply, verify exactly one insertion,
   truthful applied status and normal IDE Undo. Repeat for an explicitly selected range.
3. During generation/waiting, edit the document, switch away and back, move the caret/selection,
   move the mouse, pause, sign out, disable automatic mode, or reset trust. The old automatic
   edit must refuse. Preparing another edit must not let an older callback consume it.
4. Test an edit prepared before automatic mode/source watching became ready. It must not silently
   retarget into a fresh buffer. Explicit Apply remains the fallback within the pending expiry.
5. Close/reopen a project/IDE with the toggle enabled. Confirm automatic mode resumes only with
   trusted matching app/helper pins and a valid focused source. A Neb rebuild requires trust reset.
6. Drop the helper connection around application. Inspect the document; no uncertain edit may
   repeat automatically. Keep terminals, consoles, previews, remote files and multi-caret contexts refused.
7. In Finder's supported list/column structures, ask Hand to open an ordinary folder under your
   home by double-click, then go Back. Verify regular files, apps/packages, symlinks, folders outside
   home and unknown URL metadata refuse. Renaming remains its separate confirmation workflow.

## 1. Open the correct app

1. Quit an older Neb instance. For a packaged release build, open
   `desktop/src-tauri/target/release/bundle/macos/Neb.app`. If intentionally using a freshly
   built normal debug bundle, use `target/debug/bundle/macos/Neb.app` instead. Keep one instance
   running; do not use the isolated `neb-native-e2e` app or its synthetic profile for acceptance.
2. Keep the notebook/API preview running if this is a local development build. Its configured web origin and your existing environment files determine which server/account it uses.
3. Sign in through the browser, return to Neb and confirm that the notebook loads. Quit/reopen once to check the remembered account.
4. Use the menu-bar icon → **Settings… → Start**. Read the privacy notice, enable **Allow visible Mac overlays** and **Enable Screen Coach**, then save.
5. In macOS **System Settings → Privacy & Security**, grant Neb **Screen & System Audio Recording** and **Accessibility**. Voice needs **Microphone** permission. Chrome/Brave and music-player scripting need **Automation** permission. If macOS requires a restart after changing permission, quit and reopen Neb.
6. Use ordinary, disposable test documents. Keep payments, real messages, passwords and important files out of the first test session.

These are macOS permission dialogs; enter any OS password yourself. Never paste it into Neb, a notebook, an API key field or this chat.

## 2. Shortcuts and native tools

| Action                     | Mac shortcut or control                                         | Expected result                                        |
| -------------------------- | --------------------------------------------------------------- | ------------------------------------------------------ |
| Open/summon the notebook   | **Control + Shift + N**                                         | Neb comes forward once per press.                      |
| Show/hide the island       | **Control + Shift + I**, or menu-bar **Show or hide Neb tools** | The floating tools toggle without repeated flickering. |
| Ask about the screen       | Hold **Control + Shift + Space**, speak, then release           | Listening finishes and the question is submitted once. |
| Voice without the shortcut | Click the island microphone, speak, click again                 | Same native question flow.                             |
| Cancel                     | **Escape**, or menu-bar **Stop all screen tasks**               | Pending output/input stops and overlays close.         |
| Circle card save           | **Command + S**                                                 | Opens the clip save flow.                              |
| Circle destination         | **Command + D**                                                 | Opens the notebook destination picker.                 |
| Circle steps               | Arrows, Space, Enter, or visible buttons                        | Next/repeat, pause/resume and ask work as shown.       |

Settings report if a fixed shortcut could not be registered. Use its button/menu alternative in that case. Test the physical keys from another app; simulated keyboard tests cannot establish global-shortcut delivery.

Open the island, change its shape while Select is already active, and verify the next selection uses the new shape. Test Pen, Eraser and Clear. Switch windows/apps/displays while drawing: old annotations must not follow onto an unrelated document. Close/hide must release the mouse so your normal apps remain usable.

## 3. Screen questions and privacy

Start in TextEdit, Preview, Pages/Numbers/Keynote, Word/Excel/PowerPoint, or a verified normal Chrome/Brave window. The positive native producer/role checks intentionally refuse unknown layouts and unknown/private browser state.

1. Ask “What does this paragraph mean?” The capture indicator must appear before pixels are acquired. Expect speech/captions and, where appropriate, tutor ink.
2. Ask “Show that again.” The same explanation should be placed against a fresh capture; it must not invent a new explanation or reuse old pixels after the content moved.
3. Scroll/edit/switch the source while a reply is pending. Stale ink must not be drawn over the changed content. Move/resize the window and test on a Retina display and a display to the left of the main screen.
4. Put synthetic test strings in a document: a test card number, an obvious fake API key and an OTP-looking code with its context. Save only if the preview shows the expected redaction. Enable email/phone redaction separately and repeat with invented details.
5. Try a blocked app, a password field, a private Chrome/Brave window and an unsupported browser. Expect refusal, not a guessed safe state.
6. Start a known call/recording app or use another microphone source with **Pause during detected microphone use or known calls** on. Expect capture refusal. The detector is deliberately limited; it does not prove that every possible screen share is absent.
7. Change account, pause, disable Screen Coach or press Escape while a reply is pending. No old answer, caption or native input should appear afterward.
8. Test display scope with another window on top of the target. With the additional-window option off, other contexts stay black. With it on, only independently verified sources can contribute; follow the multi-window section below.

## 4. Circle & Ask, saving and notebook readback

1. Select a region with freehand, rectangle and ellipse shapes. Add up to three numbered marks; try a dashed underline and an OCR text highlight. The card should show on its **first** opening.
2. From the menu bar choose **Select with keyboard**. Use Tab to cycle OCR blocks, Space to select a block, or Shift+arrow keys and Enter to create a box. Exit keyboard selection with no marks once: it must release focus rather than leave an empty blocking overlay.
3. Type a question; then test the microphone and **read the question**. If multiple questions are found, choose one. Check that only the intended selected region is discussed.
4. Follow an explanation through Next, Repeat, Pause, Resume and Stop. Check captions and spoken-step timing. Ask a follow-up without selecting the screen again.
5. Change the save preference through **Ask**, **Never** and **Auto**. Auto should show its five-second Undo period; Undo must prevent saving that pending explanation.
6. Use Save/Command+S. Inspect the memory-only preview, adjust its crop, include/exclude notes and source link, then save. The notebook should receive the saved clip/entry and render its image, ink and explanation.
7. Ask “Save this” after a normal tutor answer, including after waiting for its renderer and after the old capture has become stale. Neb should re-place the old ink on a fresh authorized capture when needed.
8. Ask “Save this to [an existing notebook/chapter].” Check the resolved destination. For an ambiguous name, choose explicitly; for a missing chapter, creation needs confirmation.
9. Check a normal Chrome/Brave source link. For a supported YouTube watch page, verify its saved playback moment. Native position takes precedence over the redacted OCR time display, then the tutor's bounded reading. Change to another video in the same window before saving: the old moment must never attach to that new video. Unknown/unavailable provenance is omitted.
10. Complete a multi-step answer and save it. The saved tutor strokes must belong to their respective explanation steps, and student marks must align with the crop. Ask a follow-up: it must append to the same entry. Retry a failed save after restoring the connection.
11. Start an action, cancel it and immediately start a new selection. Old buttons, workers, speech, marks and Save completions must not capture, alter, focus or save the replacement session.
12. Leave a preview open past its expiry, then try Save. It must refuse. Cancel a preview, change account and start a new selection: old images and text must not reappear.

For a long-session regression, play a Circle explanation for more than 60 seconds, then ask a follow-up and save it. The redacted snapshot belongs to that active Circle session; closing it or changing account/privacy/source must revoke access. Ordinary unused captures and local previews still expire. With Select off, an untouched marking card hides after 20 seconds and its marks/session are discarded after 80 seconds.

After saving an entry, change its destination twice quickly and confirm that the same entry moves to the latest chosen place. Also change destination while the first save is in flight. It must reconcile after receiving the real clip ID, without creating another entry.

## 5. Notes, guided learning, quizzes and Watch

| Workflow                 | Try                                                     | Expected result                                                                           |
| ------------------------ | ------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| Notes Check              | “Check my notes”; “Check all my notes”                  | Redacted text is compared with your own notes; findings and notebook links work.          |
| Walkthrough              | “Teach me how to …”                                     | Coach pill, steps and relevant arrows appear.                                             |
| Steering                 | “Done”, “I’m stuck”, “yes”, “no”, pause/resume/stop     | The current step changes correctly; stale replies do not resurrect a stopped session.     |
| Resume/recheck           | “Continue where we left off”; “Let me try … on my own”  | Existing server walkthrough/skill state is reused.                                        |
| Completion               | Finish a walkthrough                                    | Finished pill remains visible until you close it.                                         |
| Quiz                     | “Quiz me on this”                                       | Choice and typed/spoken answers, grading, skip, stop and saved review cards work.         |
| Quiz command-like answer | Answer a question with “save this” or “show that again” | It is graded as an answer, not executed as a command.                                     |
| Watch                    | Island or menu-bar Watch control                        | Changed content is checked about every six seconds; identical content is not re-uploaded. |
| Help modes               | Quiet, Hint, Coach, Answer                              | Responses follow the selected level.                                                      |

Repeat Notes Check, Quiz and a walkthrough on a second display. Their panels should stay on the captured display; pause/completion must clear active arrows.

Watch should suppress itself during other screen tasks and stop after 45 minutes or repeated failures. Pause/account changes must stop it immediately. Test missing network/provider keys as a refusal/error case, then repeat with your real configuration.

## 6. Hand, SHOW ME, DO IT and CATCH ME

Enable **Let Neb click and type** only when ready to test native input. Start in a disposable supported document.

- Ask for a short insertion/rewrite, a normal click, a double-click, scrolling and a safe navigation shortcut. Check Unicode and multiline text. Move focus or press Escape partway through: further input must stop. Check that no modifier or mouse button remains held.
- Ask to activate a sensitive control such as Share/Delete/Sign In. Neb should leave that final action to you. Terminals/system windows and protected fields are not Hand typing destinations.
- In a normal verified Chrome/Brave window, test a harmless document/web control and a normal text field. Private/unknown state must refuse. Executable/local browser URI schemes must not be typed/submitted by the agent.
- Ask **SHOW ME** how to find a control. Follow its path, intentionally head toward a wrong control, then retry. Test a changed layout, missing target, voice corrections and different guidance levels.
- Test each **DO IT** chore: find a disposable file; save a recipe from a supported page; preview/confirm renaming two disposable photos by date; open an allowlisted system settings page. Test **Undo rename**, cancellation and a destination filename collision. No existing file may be overwritten.
- After a chore, inspect the replay and try “show me how.” Confirm the result in Finder/notebook/System Settings rather than relying on the spoken success message.
- Read and enable the separate **CATCH ME** notice. Test reply-all, attachment mention without attachment, unsaved work, deleting selected files/folders and a risky terminal line in **unblocked supported test apps**. Default blocked apps stay blocked until you deliberately change that list. CATCH ME warns; it never presses the final control for you.
- Test Dismiss, Not a mistake and Snooze. Facts/draft text must remain local. Developer debug/traces are optional; traces contain geometry/timing only, are account-scoped and bounded. Test **Forget learned paths** and check the local counts.

Real AX role/name availability and physical input delivery are OS/application acceptance items. Missing or ambiguous evidence must produce a refusal, never a fabricated success.

## 7. Music, pins and artwork

Open Music explicitly with Spotify or Apple Music already running. Check player discovery, title/artist, play/pause/previous/next, supported artwork, and app/track changes during a command. Deny Automation once: the notice must be truthful and avoid repeated prompts until you explicitly retry.

For the legacy Chrome/Brave adapter, use a normal foreground YouTube watch page with accessible player controls. Test Play/Pause and available Next/Previous. The paired companion adds discovery in visible background browser windows; follow the dedicated section below. Unsupported websites, localized/ambiguous controls and private state may refuse. Thumbnail URLs are fixed/validated; artwork failures must not cause repeated downloads every refresh.

Copy a Spotify playlist/album link, choose **Pin copied Spotify link**, reopen the app and check the pin, Open and Unpin. Test an invalid link too. Pins do not require Spotify developer credentials.

In local settings, test pointer visibility/size/corner, source-link opt-out, each Catch rule, snooze reset, temporary Catch pause, timed one-hour pause and the microphone settings link. Account status may initially be unknown; opening settings must not itself read Keychain history. Use **Refresh local history** explicitly to inspect counts/timeline. Verify the companion pointer hides in blocked/call/full-screen contexts and handwritten notes follow a supported document's scrolling.

## 8. Handoff

Handoff retains the existing server feature/beta flags. A disabled server must refuse clearly; do not enable a production feature merely to run this test.

1. Enable its local encrypted timeline and save a few test moments. Prepare a draft from settings or say “hand this off to …”.
2. Check selected moments, text redaction, preview images, brief edits, image covering, expiry, recipients and sender name. Nothing should upload before **Send**.
3. Cancel, change account, pause or turn the timeline off. Old drafts must disappear; disabling deletes local records for that timeline.
4. With a permitted test account, Send and open the resulting link. Test browser viewing and `neb://handoff/<id>` back into Neb.
5. Pick up the package. Confirm each proposed file/page/repository action. Commands are copied for your review, not executed. Git changes must preserve local work; decline a confirmation once and verify nothing changes.
6. Test invalid IDs, wrong recipient/account, expired/revoked packages and tampered ciphertext as refusal cases.
7. In a supported editor or Terminal, open a disposable repository under your home directory. Verify that Handoff can include repository/branch/change metadata when a public document/path identity is available. It must not read terminal output or execute commands while collecting the timeline. Test pausing and disabling the timeline mid-collection.

## 9. Finish your acceptance pass

Check account persistence, offline errors, tray/Dock reopen, quit/restart, reminders and updater status. Development builds normally have updating off. A development `.app` is separate from a Developer ID signed/notarized public DMG and a signed-update acceptance run.

Record **Pass / Fail / Refused as designed**, macOS version, app version, source app/browser, permission state, exact steps and expected/actual result. Do not include API keys, tokens or unredacted personal screenshots in reports.

Rebuild from repository root:

```sh
MACOSX_DEPLOYMENT_TARGET=14.0 pnpm --filter @mew/desktop exec tauri build --debug --bundles app --config src-tauri/tauri.macos.conf.json
```

See [the source parity ledger](../docs/MAC_PARITY.md) for code ownership and verification boundaries, and [release/update preparation](MAC_UPDATES.md) for distribution gates.

## Companion browser and additional media checks

Follow [the companion installation guide](../docs/MAC_BROWSER_COMPANION.md) to install the local
host, load the development extension, pair each profile and grant the intended website access.
Test Firefox and a Chromium browser separately. Pairing, revoked permissions, private windows,
multiple profiles, navigation, source replacement, Retina/external displays and retained Circle
focus are separate checks. Safari has a separate native handler and packaging workflow; follow
`browser-extension/safari/README.md` and the Safari acceptance section below.

Test TV, VLC and QuickTime with synthetic media. QuickTime needs a playing, unmodified local
movie before it can be selected; unseen paused or recording documents must remain unavailable.
Generic website play/pause, bounded artwork and registered MediaSession next/previous
handlers are implemented. After granting an origin, reload its page for handler tracking.
No registered handler means no skip capability; ordinary play/pause should remain available.
For an embedded player, grant its origin separately in the popup. Test a removed/navigated
frame and two competing players: controls must refuse stale/ambiguous evidence.
Test two tracks reusing one stream URL: title/artwork must refresh, and controls bound to the
old media ID must refuse. Revoke permissions during playback and during artwork loading. Record refused states distinctly from defects and unsupported features.

## Latest Windows sync: focused regressions

Use this section in addition to the feature-by-feature pass above.

1. **One Settings window:** open it from tray, notebook and tool buttons. All entry points
   should reuse it. Click Start, Talking & keys, Helpers, Privacy and More; then each account
   page (Tutor, Voice, Appearance, Handwriting, Shortcuts, Improve, Devices, About). Resize it,
   rapidly change tabs, close/reopen it, and check the selected page. Account pages must not
   ask for native microphone/capture permissions or expose local privileged commands.
2. **Held shortcut:** hold Control+Shift+Space, release and check one submission. Repeat with
   a manually started microphone/Watch session already running: release must not stop a session
   it did not start. Cancel and start another session before an old release; the new one stays
   owned by its own controls. Capture privacy/call checks remain active during voice.
3. **Rule renaming:** in a disposable folder under your home directory, test selected files,
   selected folders, a spoken unique name, replacing text, numbered names and case-only changes.
   Decline the native confirmation once. Test an existing destination, duplicate stems,
   symlink, replacement source and Escape halfway through. No overwrite or guessed ambiguous
   item is allowed. Undo must preserve unrelated files and undo only completed moves.
4. **Theme:** ask for light/dark mode, verify the actual macOS appearance and repeat when
   already in that mode. Deny Automation once and check a truthful error, then retry explicitly.
5. **Media recovery:** navigate or change tracks during polling/control. Read-only discovery
   may recover the new source; a failed next/previous/play/pause must never be repeated silently.
6. **Release diagnostics:** release builds write only fixed phase names/timings to private,
   bounded `neb.log`/`neb.old.log` under Tauri's app log directory. Debug builds do not enable
   this logger. Do not expect transcript, screenshot or filename logging.

Use a copyable report row per result:

| Feature             | Pass / Fail / Refused | App/browser + macOS | Permissions | Steps and actual result |
| ------------------- | --------------------- | ------------------- | ----------- | ----------------------- |
| Example: held voice |                       |                     |             |                         |

## Multi-window and background music acceptance

This section covers the continuation completed on 2026-12-03. Use disposable supported apps
and synthetic media. These are manual OS checks; unit tests use fake windows and pixels.

1. Open Privacy in Neb Settings. **Include other verified windows in display capture** must
   start unchecked for an existing configuration. Choose **Display (verified windows only)**,
   Save, then ask about the screen: only the authorized foreground window should be included.
2. Arrange TextEdit, Preview and a normal Chrome/Brave document side by side. Focus the intended
   window in each app once; each background app must expose its own exact AX-focused window.
   Enable the separate additional-window checkbox and Save. Ask about the screen: the verified
   visible sources should appear in their correct positions, with up to 128 separately verified standard windows, subject to privacy/time budgets.
3. Place a private browser window, blocked app, unknown app or protected dialog above part of
   an included source. Its rectangle must be black. Repeat with translucent windows, fractional
   display scaling, a Retina/external display and negative desktop coordinates.
4. Try two ordinary document windows from the same process. Each must be independently
   verified; both may contribute. Put protected input or an unreadable/modal state in one:
   it stays black or capture refuses, without borrowing the other window's proof. Paired
   Firefox/Edge media support does not automatically grant display-capture permission.
5. During a delayed reply, move/close/replace an included source, switch its process/window,
   revoke permission, disable the additional-window option, pause, or press Escape. No old
   composite should appear afterward. Repeat while a retained Circle card owns keyboard focus.
6. Save a multi-window selection. The clip should contain only the previewed/redacted pixels.
   A crop wholly inside one verified browser source may have its exact pinned title/link;
   crossing sources or black borders stays generic. Navigate after capture: no new tab link
   may be substituted. Verify a secondary crop never inherits the primary player's time.
   Follow [all source-attribution cases](../docs/MAC_SOURCE_ATTRIBUTION.md#owner-acceptance).
7. In each paired browser profile, grant media permission to a synthetic test site. Play it in
   the active tab, switch to TextEdit, then open Neb Music. Its visible background browser window
   should be discoverable without activating it. Confirm title/artwork and exact play/pause/skip
   behavior, then change track, tab, document, profile or permissions during a request.
8. Leave another normal browser window on a new-tab/internal page and another minimized. Neither
   should prevent discovery of the separate permitted visible player. Initially minimized or other-Spaces playback is not a supported initial discovery source;
   loaded permitted inactive tabs are supported within the documented scan bounds.
9. Play two different sources at once: expect ambiguity/refusal. Pause one: the unique playing
   source should win. Open the same video in two windows: their identities must remain separate.
10. Test Chrome and Brave where both the companion and legacy YouTube adapter can see the same
    window. It should appear once, without the old launch-time mismatch. A replaced process or
    source must not inherit old controls.
11. Deny Automation for a running native music app. Browser discovery must continue with a
    native-provider warning, including a browser player opened later. Reopening the panel
    explicitly retries the native provider. Failed mutations must never retry automatically.

Record refused/unsupported cases separately from defects. Safari, universal native media
sessions, production signing/notarization and signed-update delivery remain separate gates.

## Closeout regression checks (2026-12-04)

Reload the unpacked companion extension and any permitted test page after updating. These
cases require the rebuilt app; automated fixtures do not establish actual OS/browser behavior.

1. **Independent players:** deny Neb Automation access to an open native music player, then play synthetic media on a permitted browser site. Music should show that browser and a native-player warning. Open the browser player after opening Music too: it should appear without repeated native permission prompts. Closing/reopening Music explicitly retries native access. A failed Next/Previous/Pause must never be replayed automatically.
2. **Inactive media tab:** keep a permitted test player playing in an inactive tab while the active tab has no media or is paused. Music should control the exact inactive player without switching tabs. Repeat with identical video URLs in both tabs: the selected scoped player must remain correct. If both permitted players play, expect refusal rather than a guess.
3. **Invalidated tab:** navigate, discard, close or move the selected inactive tab, or revoke its site access. Old controls must refuse; another tab must not inherit them. Private/discarded tabs remain unavailable. More than 32 tabs/window or 64 total makes discovery refuse its bounded scan.
4. **Paired background display source:** enable Display and the separate additional-window option. In a paired Firefox/Edge window, perform an explicit foreground Ask/media operation to seed its exact native mapping. Switch to a supported document app and ask about the display. The verified browser window can contribute; a private, changed or revoked source must cancel/refuse or remain black. Merely focusing a window is insufficient. Re-establish the mapping after moving/resizing or changing its active tab/document if needed. Additional windows now require renewed consent and separate whole-window proofs; up to 128 standard windows are supported under bounded inventories and deadlines.
5. **Installed app lookup:** use a disposable valid app bundle in `~/Applications` or an organizational Applications subfolder. Ask Hand to open it using its exact bundle/display name with different letter casing. Do not use a shell or fake bundle for manual launch. Duplicate aliases should refuse; system tools, symlinks and changed bundles must not be opened by guessed paths.
6. **Shortcut guidance:** Settings → Shortcuts should show Control + Shift + I (island), Control + Shift + Space (held voice), Escape, and Command + S / Command + D on the card. Verify actual physical shortcuts from another app. If registration conflicts, use the menu-bar/island alternatives.

Safari now has native source, transport and packaging. Do not mark compilation or ad-hoc
signature verification as successful installed pairing. See `docs/MAC_SAFARI_FEASIBILITY.md`.
The native producer list, bounded display budgets, nonstandard-window refusals, external-recorder visibility and generic
system-media discovery remain explicit support limits.

## Main safety acceptance (2026-12-05)

Use a disposable local document and synthetic text. Never test sending a real message or
payment. Native event delivery and timing are not established by automated policy tests.

1. Start Hand, then physically move the mouse during model wait, typing and cursor motion.
   Hand must stop; Escape must also stop it. Neb's own pointer movement must not stop itself.
2. Enable **Step by step** in local settings. Each mutating action must ask for Next; Cancel
   must leave the target untouched. Disable it and confirm ordinary approved steps resume.
3. After typing, request Enter. The separate confirmation must default to Cancel; declining,
   timing out or changing accounts/sources must prevent Enter. Approve only in a disposable
   offline document, then verify original focus and exact input target.
4. Change source, account, pause, consent or permissions while a dialog/request is pending.
   No old result may authorize a replacement run or input in another window.
5. Check diagnostic logs: no goal, typed text, document names or target content. The shared
   bounded action history is memory-only; no new replay UI is claimed.

## Safari installed acceptance

Build a copy of Neb.app, embed/sign its Safari extension as described in the Safari README,
then test the final signed artifact. Do not distribute an ad-hoc development build.

1. Confirm the default unconfigured build explains Safari availability while other browsers
   remain usable. Verify real App Group access and the extension's explicit site permissions.
2. Test Safari and Technology Preview separately, multiple OS/browser profiles, explicit
   pairing, reconnect, revoke, native-process restart and app restart. A new profile must not
   inherit another profile's approval or controls.
3. Repeat normal/private window and stale tab/document/source tests above. Permission changes
   must refuse capture/input independently of extension pairing.
4. Let the extension background suspend, then request media metadata. Check reconnect and
   timeout behavior. When Safari is not the verified default browser, the optional wake hint
   can be skipped; a suspended background may need reopening. Neb must not launch a browser
   solely to wake it or send controls to a different Safari version.
5. Delay a request past its deadline; no late media mutation may dispatch. Interrupt an
   already dispatched control and confirm it is not retried. Cancellation cannot undo a
   website handler already invoked.
6. Package the extension into the app **before** generating the final DMG, updater archive
   and updater signature. An archive made before embedding does not contain the extension.
   Owner signing, notarization and distribution remain separate release steps.

## Approved expanded-window consent and source checks

This section is reference for the owner's later tests, excluded from automated OS acceptance.
Legacy settings with `macMultiWindow: true` and no current consent version must show the
expanded checkbox unchecked and capture only the foreground source. Explicitly enabling and
saving the new option records the current consent version. Withdrawing it must invalidate a
pending composite and retained use.

For several windows from one supported app, verify independent ordinary/protected/private
behavior and native geometry changes. Chrome/Brave second windows must use their own privacy
mode and source metadata. Moving/replacing/closing a window, changing profile/tab/document,
entering a modal/private/protected state or exceeding metadata deadlines must refuse stale
use. Menus, dialogs and nonstandard panels remain outside the supported document-window
contract. The automated 128-source fixture does not prove physical OS latency.

## App-control and browser expansion acceptance

These are owner manual cases; automated fixtures do not establish OS acceptance.

1. In VS Code and Cursor, focus a disposable writable source file. Ask for a short edit,
   caret movement, primary single/double selection and scrolling. Check both the default
   EditContext configuration and textarea compatibility mode when available. Stop with
   Escape or mouse movement. Changes of focus, window, account or privacy must stop input.
2. Repeat with the terminal, debug console, REPL, chat, readonly editor and an embedded
   webview focused. No text/click command should run there. Save, Run, Find, secondary
   menus and window/browser shortcuts must not be granted by source-editor authority.
3. In a synthetic Finder folder, test ordinary list/column selection, arrows and scrolling.
   Try filename editing, search, dialogs, double-click/open, Enter and context menus. The
   restricted Hand path must refuse those; confirmed rename chores remain separate.
4. Check every installed supported browser/channel in Settings → More. Pair profiles
   separately and test normal/private/changed-window refusal. A family app block must
   apply to all its channels. Opera/Chrome share their disclosed local connection.
5. Display capture of ordinary pages with links, headings and landmarks should pass when
   all source proofs succeed. A password/unknown subtree must refuse or remain black.
6. Deny Automation to one native music adapter while another is playing. Healthy native
   playback and browser discovery should remain available with the partial warning.
   Changed tracks and uncertain controls must never dispatch to another player.

## Final attribution and replacement acceptance

1. Explicitly approve signed FSNotes for reading, then opt in to controls. Test its ordinary native editor; web previews, secure/locked content and unknown controls must refuse. Remove approval or update the executable and verify pending actions stop.
2. Pause two permitted browser videos at different whole seconds. Save primary and secondary crops separately, including a single-approved-window display capture. Each link must belong to its own document and stable player time. Mixed crops stay generic. Turn links off: no persisted URL/time, while Circle can still recognize verified video content.
3. Navigate, change player/profile/account, revoke site/native permissions, or enter a call after opening a preview but before Save/Ask/read-question. Stale authority must refuse upload; missing optional playback alone may omit the timestamp. No replacement document or title may be attached.
4. Change a browser title without navigation, or replace a native document in the same window. The saved source must use original captured evidence or omit ambiguous metadata. A delayed save keeps the original acquisition date. Background native crops remain app-only.
5. Open preview A, start Save, then replace it with B. Old completion/error/timeout must not hide, reset, submit or cancel B. Repeat with Cancel, delayed ready replies and an account change. Confirm Save/Cancel applies only to the displayed nonce. The preview remains visible with Saving until native completion.
6. Open a Clip while Circle/drawing exists. Clip may authorize only its existing-frame metadata/save checks; it must not extend Circle drawing/presentation or grant another capture.
7. Move a saved secondary-window Circle entry to a notebook. Its remembered app destination must match that saved crop. Recipe saves retain app/date-only metadata. Notes/Quiz must not name one app for mixed whole-frame content.
