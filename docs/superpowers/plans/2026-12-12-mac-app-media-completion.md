# Mac app-control and media completion

Owner request: finish remaining feasible app-control and media gaps in one continuous pass,
preserve privacy, run tests and separate code/security reviews, update docs, commit and push.
Manual installed-app testing and Apple publisher signing remain owner work. Existing design
decisions and execution authorization remain binding; no new product choice is required.

Baseline: feature/macbook at f750af6; origin/main freshly fetched at `52c6e66` and already included.

## Invariants

Same Tauri application and existing user consent/settings. No blanket unknown-app control,
arbitrary commands/keys, new host/service, private MediaRemote APIs, control-center scraping,
unrestricted screen pixels, app launch/activation, mutation retries, or background private data.
Exact native PID/launch/window, signed approvals, source/profile/account identity, normal-window
proof, focus/ancestor/hit checks, redaction, bounded time and cancellation remain mandatory.
Public release artifacts may be inspected as data, never installed/launched for acceptance.

## Execution

1. **App control:** compare Windows action contracts to current Mac; sweep native document and
   source-editor producers with primary evidence. Resolve released identity from producer
   artifacts/source, not a guessed dev default. Add all verified adapters fitting existing
   authority. An embedded editor needs its own positive main-source contract, not generic web
   approval. Preserve exact identity refusal and command/private/preview exclusions.
2. **Media:** inspect primary public player dictionaries/contracts, implement verified broader
   running-player adapters end to end and consume explicit dynamic capabilities when exposed.
   Keep metadata local, paths hashed, no player launch and no uncertain dispatch retry. Use
   one bounded provider arbitration budget and honest fallback for absent capability fields.
3. **Completion review:** separate reviewers inspect both task diffs and integration. Fix all
   actionable findings. Reconcile every candidate and remaining difference to evidence; do not
   describe an unproved integration as OS-impossible or as implemented.
4. **Verify and deliver:** focused native/JS tests, full native suite and strict lint, workspace
   tests/types/lint, browser overlays, synthetic bridges, Mac bundle/ad-hoc signature. Update
   current architecture, setup, support matrix and manual acceptance docs. Commit/push existing
   branch and update PR40; verify remote SHA and actual CI status separately.

An unlimited universe of third-party apps is not a finite parity requirement. The published
matrix must identify the supported contracts and distinguish actual Windows behavior gaps,
unchanged privacy restrictions and owner acceptance. No known verified feasible task from the
completed sweep may be left as a stub or a proposal.

## Final implementation and validation

Completed the finite producer sweep and all verified adapters in it: exact Ulysses signed opt-in,
strict native list navigation, Swinsian and VOX reads/controls, running-provider budget prefilter,
and honest optional skip-capability evidence through the shared DTO and island UI. Unsupported
producer contracts are individually reconciled in [the completion record](../../MAC_APP_MEDIA_COMPLETION.md).
The privacy policy and production dependencies/permissions are unchanged.

Separate correctness and security reviews found no actionable remaining regression. Documentation
review confirmed current counts, exclusion reasons and local links. Full local gates passed:
799 app + 21 helper native tests (two opt-in ignored), strict Clippy/fmt, 2,478 workspace tests,
lint/types/mypy, 33 overlay cases, synthetic native/auth/IDE fixtures, final Mac debug bundle and
deep/strict ad-hoc signature verification. Isolated test servers stopped. Current main was
refetched before delivery and remains included; actual pushed-SHA CI is reported separately.

Owner work remains installed-app/manual acceptance, extension activation, Apple publisher signing
and notarization. No universal third-party or exact OS-behavior parity is claimed.
