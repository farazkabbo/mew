# Remaining Mac features: implementation and approval record

The owner excluded manual Mac testing and Apple Developer/team setup from this pass. Main
`52c6e66` is already included. This record does not claim every Windows app/OS service has an
identical Mac counterpart.

## Implemented

- Browser media discovery includes loaded permitted tabs in minimized normal windows. Scoped
  reads and controls preserve exact profile/window/tab/document/player identity; private,
  discarded, unpaired, stale and ambiguous states refuse. Capture probes against minimized
  windows still refuse.
- A separate bounded native all-window metadata inventory supports off-screen media identity.
  Only the media discovery/refresh path uses it. Capture and input use on-screen metadata;
  no media operation grants screen or input permission. The OS must supply a unique usable
  native-window geometry, otherwise playback discovery refuses.
- Known native producers recognize ordinary standard control focus beyond a text area,
  including normal text fields, buttons, tables and outlines. Secure roles/subroles take
  priority; unreadable/unknown/custom metadata still refuses.
- VS Code, Cursor, IntelliJ IDEA CE and Xcode are explicit capture-only producers. Their actual
  installed bundle identifiers were inspected from Info.plist metadata. Their embedded shells
  receive no new input authority: Hand still requires its existing native-input producer class.
  Matching Windows-style blocked-app aliases and provenance labels are included.

## Review and code checks

Primary-agent source review traced media discovery through the retained read/control path,
browser profile/site permissions, native launch/geometry checks and the separate capture
sampler. It also traced the new producer class through retained capture and native input
refusals. Independent follow-up agents reached their usage limit; their initial read-only audit
findings informed this implementation, but no independent final review is claimed.

Regression evidence:

- Ordinary-control regression first failed on TextEdit AXTextField. Focus and capture-only editor
  tests now pass while secure/unreadable/unknown cases remain refusals.
- Minimized media regression first failed with only the visible window discovered. The complete
  extension suite now passes 83 tests, including scoped minimized controls and capture refusal.
- Off-screen native mapping tests accept unique normal-window metadata and reject missing,
  duplicate-geometry or private-window mappings.
- Full native tests: 665 app + 14 helper passed, two opt-in tests ignored. Strict all-target
  Clippy passed. Workspace lint, type checks and tests passed, including 415 backend tests.
- The Mac debug bundle built and its development helper/parent signatures passed deep/strict
  verification. Repository formatting and the shipped-output secret scan passed. Final-head
  CI/publication status is recorded in the PR, separately from these local checks.

No real capture, native input, browser profile/settings change, paid model calls or Apple team
setup was performed in this pass.

## Display expansion awaiting approval

Automatic approval review rejected the proposed change from four/one-per-process display
sources to up to 128 independently verified windows, describing it as a high-risk broadening
of capture authorization across security-sensitive components. That production change was
not applied. The current display limits remain.

The proposed metadata-only per-window tree implementation is preserved in
[the source draft](superpowers/proposals/2026-12-05-window-privacy.rs.txt) and
[initial helper/regression patch](superpowers/proposals/2026-12-05-window-privacy-tests.patch).
Three synthetic tree-policy tests passed: ordinary descendants, secure/unknown descendants,
and wrong-window/cycle/depth/timeout/oversized-tree refusals. This is not installed-OS evidence.
The draft was isolated from production rather than leaving unused or failing code in the app.
An explicit owner approval question remains pending before applying the wider capture policy.

## Public API boundary

Apple documents [optionAll](https://developer.apple.com/documentation/coregraphics/cgwindowlistoption/optionall)
as including on-screen and off-screen windows; it does not establish capture permission or
promise usable geometry for every minimized provider.
[Now Playing](https://developer.apple.com/documentation/mediaplayer/mpnowplayinginfocenter)
documents publishing the application's own playback state. It does not establish a public
foreign-session enumeration/control interface equivalent to Windows GSMTC. Supported native
players retain their explicit public adapters. Unknown dynamic skip flags are not fabricated,
and private MediaRemote calls are not introduced.
