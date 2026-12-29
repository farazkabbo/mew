# Remaining Mac features: December 5 checkpoint

This is a dated implementation/review record. For current behavior and remaining limits, use
[the parity ledger](MAC_PARITY.md) and [automatic-edit/app-control closeout](MAC_AUTOMATIC_CONTROL.md).

The approved December 10 display implementation supersedes the pending-capture section below.
See [the current review](MAC_CAPTURE_2026-12-10.md).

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

## Display expansion follow-up

Automatic review initially rejected the 128-source expansion. The owner approved it on
2026-12-06; it is implemented and reviewed in [the December 10 record](MAC_CAPTURE_2026-12-10.md).
The prototype was replaced by the production per-window privacy module and source-specific
pipeline checks. Existing users renew local consent before the expanded scope is enabled.

## Public API boundary

Apple documents [optionAll](https://developer.apple.com/documentation/coregraphics/cgwindowlistoption/optionall)
as including on-screen and off-screen windows; it does not establish capture permission or
promise usable geometry for every minimized provider.
[Now Playing](https://developer.apple.com/documentation/mediaplayer/mpnowplayinginfocenter)
documents publishing the application's own playback state. It does not establish a public
foreign-session enumeration/control interface equivalent to Windows GSMTC. Supported native
players retain their explicit public adapters. Unknown dynamic skip flags are not fabricated,
and private MediaRemote calls are not introduced.
