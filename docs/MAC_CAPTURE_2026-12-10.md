# Mac display capture review — December 10, 2026

This is a dated implementation/review record. For current behavior and remaining limits, use
[the parity ledger](MAC_PARITY.md) and [automatic-edit/app-control closeout](MAC_AUTOMATIC_CONTROL.md).

This review records the approved expansion of Mac display capture. The owner approved
continuing on December 6 and December 10. It replaces the former four-source and
one-window-per-process limits. It does not establish that every Windows integration
has an equivalent public macOS API; see [the parity inventory](MAC_PARITY.md).

## What changed

Display capture still starts with the foreground window. Users can separately enable
additional windows, with a ceiling of 128 independently verified standard windows.
Several eligible windows can belong to the same application. Private, unknown,
blocked, modal and unverifiable sources remain black or cause the request to stop.
The ceiling is a resource limit, not a promise that every app can be read.

The old setting promised a smaller scope. Consequently, an existing enabled boolean
does not automatically enable expanded capture. The settings page requires renewed
explicit consent and saves consent version 1. Missing, unknown or withdrawn consent
refuses additional windows. Changing privacy settings invalidates in-flight work.

## How the pieces fit

1. `display_policy.rs` takes a bounded inventory of visible windows. It identifies each
   source using its window ID, process and geometry rather than treating a process as
   a single window.
2. `window_privacy.rs` checks each extra native window through Accessibility metadata.
   It reads roles and structure, not document text or field values. A supported,
   standard, nonmodal window must have a complete bounded tree without secure fields.
   Missing, malformed, ambiguous or expired metadata refuses the source. Only an
   explicit minimized state permits skipping an invisible sibling.
3. Fresh visible-window inventories fence that scan. Replaced windows, changed bounds
   and ambiguous matches cannot inherit an earlier window's permission. The primary
   window retains its existing focused-field checks; additional windows use the
   whole-window proof described above.
4. `browser_mode_native.rs` resolves a uniquely matched Chrome or Brave window to its
   stable browser ID. Mode, geometry and active-tab metadata are checked around the
   read. Window reordering cannot redirect the read to the first browser window.
   Other supported browsers retain their exact paired companion proof requirements.
5. `capture_session.rs` and `pipeline.rs` validate the immutable requested source at
   each capture callback. Per-source checks inspect the current source; full-batch
   checks remain before capture, after acquisition and before later processing and
   delivery. This avoids rescanning every source for every source while preserving
   cancellation, account, permission, privacy and generation checks.
6. `display_composite.rs` places independently acquired source pixels on a black
   canvas. Unknown occluders and transparent regions remain black. Existing byte,
   time, inventory and tree budgets still apply.

## Review and automated evidence

Independent correctness and security reviews checked source identity, Accessibility failure handling,
browser transactions, scoped sampling and renewed consent. Review findings concerning
role/subrole compatibility and minimized-window handling were fixed with regressions.

Local native verification passed 686 application tests and 14 helper tests; two
explicit opt-in tests were ignored. Strict all-target Clippy passed. The macOS debug
application built successfully and passed deep, strict local signature verification.
Workspace lint, type checks and tests passed (2,450 workspace tests including the final
848-test frontend run). The recorder helper also passed its four focused regression
tests and lint checks. Repository formatting and the shipped-output secret scan passed.
Synthetic native capture/OCR and browser/Safari peer authentication checks passed;
these fixtures did not capture a real screen or query personal browsers.
The 35 targeted desktop-overlay and notebook E2E tests passed, including the
1,500-stroke performance test (16.7 ms p95, 0% dropped frames on this run).

Fixtures cover same-process siblings, secure siblings, 128-source bounds, changed or
ambiguous inventories, browser identity/reordering, consent migration and withdrawal,
source substitution and cancellation before OCR. These are synthetic proofs of code
behavior, not measurements of installed-app capture latency.

A separate E2E instrumentation defect was found during validation: the old frame
recorder left a queued animation callback which could join a later recording. The
helper now owns and cancels its callback and isolates each run, including failures.
Its regression failed before the fix and passed afterward. Performance thresholds,
retries, timeouts and the production renderer were not changed. This defect alone
does not establish the cause of the earlier CI performance failure.

## Remaining acceptance boundaries

Real Mac permissions, focus, capture, cross-app input, browser installation and media
behavior still need the owner's manual testing in [MAC_TESTING.md](../desktop/MAC_TESTING.md).
Apple signing/notarization and installed Safari acceptance remain separate release
work. Neither was claimed or performed by this review.

Native producer allowlists, unavailable public global native-media enumeration,
nonstandard/opaque Accessibility trees, deadlines and incomplete visibility into
external recorders remain explicit macOS support limits. Unsupported states fail
closed. The implementation does not relax those limits to imitate Windows APIs.
