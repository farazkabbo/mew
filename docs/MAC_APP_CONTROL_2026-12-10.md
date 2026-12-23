# Mac app control and browser coverage — December 10, 2026

This pass extends the existing Mac implementation beyond the display-capture work in
[the capture review](MAC_CAPTURE_2026-12-10.md). The Windows baseline remains main
`52c6e66`, checked again before starting. Manual acceptance and Apple signing are excluded.

## Source editing in VS Code and Cursor

The existing Hand runner now reaches a separate source-editor input policy. Merely being
an editor application still does not grant typing permission. On each input event, Neb
checks the exact process launch, window, consent, account/session and current privacy
state, then verifies a writable source input inside the same Monaco editor and main
workbench editor part. Both the textarea implementation and current EditContext input
have explicit metadata contracts. Readonly IME helpers do not qualify.

Primary single/double clicks and scrolling must stay in that same proven editor. Text
and ordinary editing/navigation keys work there. Save, Find, browser/window commands,
secondary clicks and execution-related surfaces are excluded. Terminals, REPLs, chat,
debug consoles, embedded webviews and unknown metadata fail closed. The policy reads
roles, DOM class tokens and identifiers, not source text or paths.

Implementation: `editor_input.rs`, `hand_policy.rs`, `hand_policy_ax.rs` under
`desktop/src-tauri/src/screen/mac`. Contracts were checked against Microsoft's current
[textarea](https://github.com/microsoft/vscode/blob/main/src/vs/editor/browser/controller/editContext/textArea/textAreaEditContext.ts),
[EditContext](https://github.com/microsoft/vscode/blob/main/src/vs/editor/browser/controller/editContext/native/nativeEditContext.ts)
and workbench implementations, plus Chromium's public Accessibility metadata exports.
Synthetic fixtures do not prove that a particular installed version exposes every marker.

## Finder selection and navigation

Finder is now an explicit capture producer with a separate, narrower input policy.
Hand can select a list item with one primary click, scroll a list, or navigate a focused
list using arrows, Home/End and Page Up/Down. It cannot type, press Enter, double-click,
open a context menu, issue shortcuts or launch the selected file. Existing confirmed
rename chores remain their own operation.

`finder_input.rs` requires a bounded, same-process ancestry to the exact standard,
nonmodal window. It accepts ordinary list/row/cell structures and refuses fields,
buttons, menus and unknown roles. A second scan must retain every ancestor identity,
not merely the same role names. Final focus/window samples follow that second scan.
Identity rejection happens before querying metadata on an invalid AX object.

## Browser reachability

There are now 16 explicit registration choices: Chrome stable/Beta/Dev/Canary, Brave
stable/Beta/Nightly, Edge stable/Beta/Dev/Canary, Chromium, the Firefox family, Opera,
Vivaldi and Arc. Firefox stable/developer/nightly share Mozilla registration. Opera
uses Chrome's documented shared registration, disclosed in settings. Removing that
connection affects both browsers. See [the exact browser matrix and source evidence](MAC_BROWSER_COMPANION.md).

Registration, authenticated bundle families, settings options, provenance and blocked-app
aliases were updated together. Blocking `chrome.exe`, for example, also blocks the
supported Chrome channels; changing the channel cannot bypass that preference. Pairing
still requires explicit profile/publisher approval. Site permission, native window binding,
normal/private state, capture consent and input checks remain separate requirements.

Standard links, headings, lists, scrollbars and known semantic group subroles now reach
the capture checks. Previously these ordinary structures could make an otherwise valid
browser window refuse. Shared `accessibility_roles.rs` keeps exact group/subrole pairs
consistent between focus checks and complete-window scans. Composite nodes require real
child arrays; password descendants and incomplete/unknown metadata still refuse.

## Native music isolation

Each of the five native player adapters now has its own denial/timeout suspension.
A denied TV adapter no longer hides healthy Spotify or Music. All native reads share
one absolute three-second deadline, divided among remaining adapters. Suspension clears
when the panel generation changes. A partial-provider warning remains visible.

Controls re-read only the displayed adapter and validate its exact process launch,
track and playback state before one mutation. A failed or uncertain action is never
retried, redirected to another player, or converted into successful discovery.

## Reviews and validation

Independent correctness/security reviews traced browser registration and authentication,
family blocklists, media isolation, source editing and Finder authority. Finder review
identified missing stale-ancestry/focus coverage, early AX identity refusal and final
sample ordering; regressions were added and those findings fixed.

Observed failing regressions cover source-editor metadata, independent native providers,
absolute process deadlines, ordinary browser structures, changed Finder ancestors and
focus changes during the second scan. Local verification passed 716 native application tests and 15 helper tests (two opt-in
tests ignored), strict all-target Clippy, and all workspace package checks. The combined
workspace total is 2,455 tests; the backend's socket-dependent suite was rerun outside
the sandbox and passed 415/415. All 28 desktop-overlay UI tests passed. Synthetic
capture/OCR, browser and Safari peer-authentication checks passed. The Mac debug app
built and passed deep/strict local signature verification. Formatting and shipped-output
secret scans passed. Final-head CI is recorded separately in the PR report. Tests use synthetic documents, images and metadata; no personal
browser installation, real desktop capture or cross-app input was performed.

## Still outside this implementation

The owner subsequently approved IDE companions. Xcode and JetBrains now have implemented
source-command preparation/apply integrations. See [IDE architecture, review and acceptance](MAC_IDE_COMPANIONS.md)
and the [installation guides](../ide-companion/README.md). They use explicit source commands,
not general IDE menu/terminal control. Owner signing and installed-version acceptance remain separate.

Unknown applications, unsupported Accessibility trees and arbitrary browser forks do not
inherit grants. Public macOS Now Playing does not establish a foreign-session reader
matching Windows GSMTC, and the inspected native-player dictionaries do not expose the
same dynamic skip-availability flags. Those remain explicit platform/API boundaries.

## Subsequent automatic editing and navigation

The later [automatic-control closeout](MAC_AUTOMATIC_CONTROL.md) adds opt-in automatic JetBrains
editing and verified ordinary-folder double clicks/Back. The selection-only Finder restrictions
and explicit-only JetBrains workflow described earlier in this dated review are superseded by
that implementation. Xcode remains user invoked. Earlier test counts describe the earlier tree.
