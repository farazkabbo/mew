# Final Mac feasibility and acceptance ledger

Windows baseline: `origin/main` at `52c6e66`, freshly fetched and already included in
`feature/macbook`. This ledger is the current handoff; earlier dated milestone reports remain
historical. It describes code coverage and automated evidence, not installed-app acceptance.

## Current app-control and media completion

[The completion sweep](MAC_APP_MEDIA_COMPLETION.md) records all candidate decisions and exact
remaining limits. Ulysses joins the nine optional control producers; named focused lists share
the existing six vertical selection keys. Swinsian and VOX bring native media coverage to eight
players. The island discloses unavailable dynamic skip-state reporting without disabling valid
commands. Same consent, signed grants, whole-window proofs and one-dispatch controls apply.

## Source-attribution completion (previous pass)

| Audited gap                             | Final behavior                                                                                                                                                                                                                                                                                                                                                                      |
| --------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Additional native document apps         | FSNotes was added in the previous pass; Ulysses now brings the optional control catalogue to nine. Exact signed executable/publisher/hash approval and whole-window/per-event proofs remain required. Built-in Office/iWork, Finder, browsers and IDEs retain their dedicated adapters.                                                                                             |
| Native source retargeting               | The original foreground native title is sampled around actual acquisition, retained only when unchanged, held in wiped native memory and redacted again at use. Another document's later title cannot replace it. Background native windows remain app-only.                                                                                                                        |
| Browser title retargeting               | A refreshed same-document title must equal the original captured title; otherwise it is omitted. A new notification/heading at the same URL cannot supply the captured image's title.                                                                                                                                                                                               |
| Per-owner browser clocks                | Read-only Probe/Media/Probe uses the immutable captured account/profile/process/window/tab/document/player identity. Samples bracket that owner's actual acquisition; changed players or unstable whole seconds omit the clock. Save-time refresh must still identify the captured player.                                                                                          |
| Crop and whole-frame attribution        | Exact integer ownership controls app/title/link/video classification. Mixed/black/unknown pixels stay generic. Notes and Quiz only name a whole-frame owner when every pixel proves it. Preview remains generic until final crop.                                                                                                                                                   |
| Capture dates and filing                | Each acquired source keeps its original acquisition date. Retained saves do not replace it with save time. Circle destination moves retain the saved crop's app. Recipe metadata remains app/date only.                                                                                                                                                                             |
| Stale captured data at transport        | Clip saves and Circle/read-question requests revalidate the exact frame, account, permissions, privacy and browser identity at transport/cancellation boundaries. Failure refuses the request; generic metadata is not authorization to upload stale pixels.                                                                                                                        |
| Clip focus and asynchronous replacement | Full stored-frame checks support the exact local Clip preview while it saves, without extending Circle presentation/drawing focus or normal frame lifetime. Native revisions fence publication, cancellation, expiry and delayed hide. Renderer generations fence late ready/save replies. Save/Cancel compare the displayed preview nonce under the native lock on both platforms. |
| Bounded work                            | Optional acquisition metadata shares a three-second aggregate budget and at most 750 ms per sample under the original request expiry. Required capture guards remain unchanged. Source-specific callbacks refresh the acquired identity; full-batch checkpoints still revalidate all sources. No new service, dependency or environment variable.                                   |

Clocks approximate a whole second around acquisition; they are not frame-exact synchronization.
Persisted video timestamps use the existing recognized YouTube link contract. Other permitted
sites retain their sanitized URL and internal media classification without fabricated deep links.
Link opt-out removes the persisted URL/time without erasing verified internal video classification.

## Broader app sweep

The optional control catalogue is CotEditor, TextMate, BBEdit, LibreOffice, Bean, Scrivener 3,
iA Writer, FSNotes and Ulysses. Eligible other signed native apps already have the read-only approval path;
this sweep does not replace it with a small exclusive capture list.

FSNotes has first-party evidence for both its [released preferences identity](https://github.com/glushchenko/fsnotes/wiki/Advanced-settings)
and [native NSTextView editor](https://github.com/glushchenko/fsnotes/blob/master/FSNotes/View/EditTextView.swift).
Preview/web/secure/unknown surfaces still refuse, even in an approved app.

| Other candidate inspected            | Reason it does not receive generic editing permission                                                                                                                                                                                                      |
| ------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| MarkEdit / SubEthaEdit               | Released identities are now verified. No positive main-source control binding was established: MarkEdit uses shared CodeMirror/webview/extension surfaces; SubEthaEdit exposes script surfaces and configurable shortcuts. Identity alone is insufficient. |
| Nisus Writer / Smultron              | Producer contracts include macro/command execution in ordinary-looking documents. No separate verified source-only control adapter was established.                                                                                                        |
| Nova / CodeEdit / MacVim / terminals | Embedded terminals or command modes need a distinct positive source-buffer contract. Generic native text roles cannot establish it.                                                                                                                        |
| Unsupported Electron/web editors     | Publisher approval does not authorize embedded browser content. Supported dedicated browser/IDE contracts remain available.                                                                                                                                |

These are evidence/control-contract exclusions, not claims that macOS makes future adapters
impossible. They are not silently listed as implemented. Installing an unverified producer does
not expand the control catalogue. Its ordinary windows may qualify for explicit read-only approval.

## Remaining boundaries

| Boundary                                                          | Classification and actual alternative                                                                                                                                                                              |
| ----------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Arbitrary system-wide native media sessions                       | No verified public system-wide adapter is implemented. Eight named native players and approved browser/site adapters are the supported coverage. More integrations require their own documented producer contract. |
| Exact dynamic native skip enabled flags                           | Some player dictionaries provide commands without an equivalent enabled-state field. Neb retains supported commands, explicitly labels unreported availability in the panel and does not invent state.             |
| Universal invisibility to other recorders                         | No universal guarantee is established. Visible-overlay consent remains explicit; real recorder/share visibility is owner acceptance.                                                                               |
| Limited call/share detection                                      | The existing Windows-equivalent known-app/device signal policy is preserved. It is not a proof of absence for every possible recorder/share app; unknown/private browser evidence refuses.                         |
| Unattended Xcode source editing                                   | The implemented XcodeKit contract is an explicit source command. JetBrains automatic editing is implemented separately. No private API or guessed background-buffer ownership is introduced.                       |
| Unrestricted display capture and unknown-app control              | Excluded by the unchanged privacy/input policy. This is not an assertion that macOS lacks display capture or input APIs.                                                                                           |
| Mixed/source-less/unproved provenance and secondary native titles | Remain generic/app-only. No arbitrary background AX titles, file-path inference, another owner's OCR/tutor time, or newly discovered document can manufacture attribution.                                         |
| Installed runtime and distribution                                | Owner tests permissions, real app versions, extensions/plugins, mixed displays and workflows, and performs Apple Team provisioning, publisher signing/notarization and release acceptance.                         |

All feature families in [the parity ledger](MAC_PARITY.md) have reachable Mac code paths. This
does not claim universal third-party compatibility or identical behavior across operating systems.
No known feasible item identified by this scoped audit is deliberately left half-implemented.

## Previous source-attribution review and automated evidence

Separate correctness and security reviewers traced the full change and its callers. Findings
were fixed and re-reviewed: stale-frame transport, unpinned playback, mutable titles, crop app
and video kind, saved destination app/date, replacement preview actions and focus authority.
Synthetic capture/IPC tests cannot establish installed macOS behavior. Exact final test/build
results and current remote CI status are recorded in the PR and delivery message.

Follow [the manual guide](../desktop/MAC_TESTING.md) and
[the attribution acceptance cases](MAC_SOURCE_ATTRIBUTION.md#owner-acceptance).

Previous source-attribution pass evidence (see the completion sweep for current totals): 2,470 workspace tests (including 415 Python tests),
32 real-browser overlay cases, workspace lint/types and synthetic native capture/OCR and signed
browser/Safari/IDE fixtures passed. The native suite has 794 app + 21 helper passing tests,
with two opt-in cases ignored. Final-tree native tests, strict Clippy, the Mac debug bundle
build and deep/strict local ad-hoc signature verification passed. Final branch CI is checked
separately after push; the prior pushed revision's CI success is not substituted for it.
