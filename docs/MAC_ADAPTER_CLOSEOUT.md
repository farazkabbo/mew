# Mac adapter closeout and remaining boundaries

Current app/media coverage and producer decisions: [completion sweep](MAC_APP_MEDIA_COMPLETION.md). The dated verification rounds below are historical; current coverage is nine optional control producers and eight native players.

Final completion record: [feasible gaps, privacy boundaries and acceptance](MAC_FINAL_FEASIBILITY.md). This supersedes older milestone counts and source-attribution limitations.

Current source update: [verified crop attribution](MAC_SOURCE_ATTRIBUTION.md). Display crops use exact ownership and pinned browser identities; mixed sources stay generic.

Windows baseline: `origin/main` through `52c6e66`, included in `feature/macbook` after a fresh
fetch. This records code paths and automated verification, not owner installed-app acceptance.

## Source attribution continuation

iA Writer now joins the seven optional native control producers. Labels for all seven remain
metadata only: they do not change native app classification or bypass signed local approval.
[Final crop attribution](MAC_SOURCE_ATTRIBUTION.md) uses exact compositor geometry and immutable
captured browser identities. Display previews remain generic; their source-link checkbox asks
the native save path to include a link only when the final crop proves one verified owner.
Circle selection and overlay coordinates now use full captured display bounds.

Separate delegated correctness and privacy/security reviews found and resolved missing primary
browser provenance, single-source monitor ownership bypass, Circle coordinate mismatches and a
disabled preview-link checkbox. No remaining blockers were found in the reviewed scope. Native
source metadata never reads an arbitrary background Accessibility title. Multi-source metadata
refresh has a shared bounded batch deadline; slow/ambiguous replies refuse. Real installed-app
acceptance and multi-source latency remain owner verification.

The continuation passed 782 app + 21 helper native tests (two opt-in tests ignored), strict
Clippy/formatting, 2,470 workspace tests
(including 415 Python tests), lint/type checks, 29 real-browser overlay cases and synthetic native
capture/OCR/authentication checks. The new browser case verifies generic display presentation
and the verified-link save request. Initial sandboxed OCR/Python socket checks were rerun with
their required runtime access; test assertions and production policy were not weakened. Earlier
full-UI results below remain historical; this continuation does not claim a new full UI run.

## Completed adapter work

- Additional native control: explicitly approved Scrivener 3 joins CotEditor, TextMate, BBEdit,
  LibreOffice, Bean and iA Writer. Exact signed executable/hash/publisher pins and complete standard native
  window proofs remain mandatory. Named focused tables/outlines support vertical navigation;
  typing, Enter, Backspace, Tab and execution shortcuts do not inherit that permission.
- Browser support: LibreWolf, Zen and Waterfox have fixed registration choices, exact signed identities,
  Firefox-family manifests, brand/family blocklists, private-state evidence and source labels.
  Existing multiple-profile and immutable captured-document safeguards are reused.
- Media: Cog is integrated through native provider selection and the island UI, using its public
  dictionary, bounded hash identity, explicit states and fixed commands. Optional artist and
  loaded tracker/live entries work; changed/unknown/denied sources refuse, with no mutation retry.
- The Automation purpose text now describes actual requested native operations instead of
  naming only two players while the implementation supports more.

## Feature-family reconciliation

The [Windows/Mac ledger](MAC_PARITY.md#implementation-map) covers installed notebook/account,
shortcuts/reminders, capture/redaction, private/call policy, ask/ink, island/drawing, Circle/Clip,
notes checks, walkthrough/quiz/watch, Hand/Write, cursor modes/chores, replay/diagnostics, media,
Handoff and updates. Each has a reachable Mac implementation in the same application. The latest
adapter work extends coverage within those paths; no product feature family is left as a stub
by this closeout. A matching family is not a guarantee of identical OS behavior or every app.

## Specific differences that remain

| Difference                                          | Classification                                                                                                                                                  |
| --------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Generic foreign native media-session enumeration    | No verified public system-wide equivalent is implemented; the eight native adapters and approved browser adapters are the actual coverage.                      |
| Dynamic native next/previous availability           | Some public dictionaries supply commands without Windows-equivalent enabled flags. Supported commands are retained without fabricated state.                    |
| Universal hiding from third-party recording         | No general public guarantee established; visible-overlay consent remains explicit.                                                                              |
| Unattended Xcode buffers                            | The supported XcodeKit path remains the explicit source command. No verified safe background-buffer ownership adapter is claimed.                               |
| Unrestricted monitor pixels and unknown app control | Deliberately outside the current privacy/input policy. macOS display APIs exist; this is not described as an OS inability.                                      |
| Missing exact browser source for legacy captures    | Without captured companion identity, saves use generic attribution rather than attaching an unproved later URL/title.                                           |
| Per-region source links within display composites   | Implemented for wholly owned crops with pinned browser provenance; mixed or unproved sources remain generic. See [crop attribution](MAC_SOURCE_ATTRIBUTION.md). |

Additional third-party apps, forks, sites or players are optional integrations requiring their
own verified contracts; an unlimited list of hypothetical integrations is not an unfinished
Mac feature checklist. Unsigned/private/ambiguous/unknown contexts are refusals by design.

Manual installed-app testing, extension activation and Apple signing/notarization remain owner
steps. The current automated results and review record are below; remote CI is checked against
the actual pushed commit, separately from prior runs.

## Code and security reviews

The integration review traced every new browser choice through enum/manifest/directory, signed
parent recognition, native app classification, profile pairing, blocked aliases and saved source
labels. Fixed host directories preserve owner/symlink/foreign-file refusal; Zen's shared Firefox
host behavior is tested and disclosed. No new protocol or permissions were introduced.

The native-input review followed exact signed grants to whole-window proof, focus/path/hit
rechecks and final input. Collection navigation is restricted to a named focused table/outline;
non-navigation keys, risky ancestors and unsupported roles refuse. The positive app catalogue
never grants control to arbitrary signed applications.

The media review traced identity, metadata, provider isolation, native command dispatch, renderer
presentation and cancellation. It found and fixed missing-artist handling and path/URL-shaped
metadata refusal; tracker/live entries keep source paths local. Fixed methods and one-dispatch
failures preserve no-launch/no-retry behavior. Shared title recognition now includes the new
browser labels; it is metadata formatting, not a native permission grant.

Delegated workers supplied initial research and fixtures but hit a service usage limit. Final
code/security review passes were performed by the integration agent; an independent completed
review is not claimed. The synthetic/build/runtime boundaries above still apply.

A final named-family reconciliation also covered Waterfox. An automated contract test reads the
actual Windows private-browser inventory and checks that every family has an exact Mac browser
classification, signed-parent allowlist identity, matching provenance label and family block.
This is inventory/source verification, not a live browser compatibility assertion.

The earlier remote CI failure was the notebook's 1,500-stroke rendering benchmark. Its unchanged
thresholds passed in an isolated local run (16.7 ms p95, 0% dropped frames). The benchmark now has
its own fresh Playwright worker/browser without action/DOM tracing overhead; all functional tests
retain their failure traces. The test inventory remains 130 tests with no performance budget
reduction. Final full-suite and remote results are recorded separately below.

## Verification and review outcome

- Final native suite: 774 app + 21 helper tests passed; two opt-in tests ignored. Strict all-target
  Clippy and Rust formatting passed.
- Workspace: all 2,470 package tests, lint and type checks passed. Frontend lint/type checks and
  its 848 unit tests were repeated after the dialog fix. Repository formatting and shipped-output
  secret scanning passed.
- The full UI inventory is 130 cases. Initial full run: 118 passed, ten failed, two Windows-only
  pixel snapshots skipped on Mac. The shortcuts dialog's stale native close event was reproduced
  deterministically, then fixed by retaining controlled state ownership. All ten failed cases
  passed a fresh targeted rerun. Thus 128 distinct applicable cases passed across the full run
  and rerun; this is not described as a single clean 130-case run. Nine initial timing/request
  failures recovered without changing those product paths or reducing test budgets.
- The drawing benchmark passed under unchanged thresholds in its isolated fresh worker. Trace
  recording is disabled only for that measured project; functional failure traces remain enabled.
- Generated Playwright reports/results are now excluded from ESLint, matching their generated
  artifact status; product and test source remains checked.
- Synthetic Mac capture/OCR/FFI, browser/Safari/IDE peer fixtures passed. JetBrains compiled and
  passed 64 assertions; Xcode's 36 synthetic checks passed.
- Mac debug bundle built and passed deep/strict local ad-hoc signature verification. Publisher
  signing/notarization and installed app acceptance were not performed. Test servers stopped.

The direct review also traced the shortcuts fix: Cancel and the Close button update parent state;
the effect drives native close. A queued close event from a previous opening cannot close a new
sheet. The deterministic stale-event test failed with the original handler and passed with the
fix. The keytip assertion checks the actual visible pen binding on both platforms rather than
requiring an Alt-labelled control that Mac intentionally omits.

No additional actionable finding remained in the reviewed adapter/UI diff. This is a direct
integration review, not a completed independent agent review. Remote CI belongs to the final
pushed commit and is reported separately; earlier green runs are not proof of that commit.
