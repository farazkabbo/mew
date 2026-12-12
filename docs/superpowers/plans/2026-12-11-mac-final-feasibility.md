# Final Mac feasibility completion pass

Owner specification: complete remaining feasible Windows/Mac parity gaps, especially broader
app support and source attribution, without changing the privacy policy. Run tests and separate
code/security reviews, update current docs, commit and push feature/macbook. Manual installed-app
testing and Apple publisher signing remain owner work. This plan is the execution specification.

## Global constraints

Keep the same Tauri monorepo and current privacy policy. Preserve exact signed app grants,
native window identity, immutable captured browser document/profile/account identity, redaction,
explicit capture/visible indicator, cancellation and bounded deadlines. No arbitrary background
AX titles, unrestricted monitor capture, unknown-app control, private APIs, new services or
environment variables. Synthetic tests only: no live apps, screen pixels, input, providers or DB
mutations. Push is authorized; merge and publisher signing are not part of this task.

## Task 1: reconcile and complete app support

Audit Windows control contracts against Mac. Research a broad finite candidate set using primary
producer sources. Add only verified document producers through existing optional signed grants,
with exact labels and refusal tests. Record excluded candidates with evidence rather than
silently claiming universal support. Keep current native surface/ancestor/focus/input checks.

## Task 2: complete safe attribution

Audit all source consumers. Correct crop-specific app metadata, use immutable source snapshots,
and support per-owner browser playback only when its exact captured identity can be validated
before/after pixels and at use time. Never borrow another owner's clock, OCR or tutor time.
Address foreground native title retargeting within existing authorized metadata access; do not
add arbitrary background title reads. Mixed/stale/source-less content remains generic.

## Task 3: review, verify and deliver

Separate correctness and security reviews must inspect final integration, refusal paths and all
changed consumers. Fix concrete findings and re-review. Run full native tests/strict Clippy,
workspace tests/lint/types, relevant real-browser overlays, synthetic bridge/authentication tests,
and final Mac debug bundle/signature verification. Stop test servers. Update README/current docs,
one reconciliation table for every remaining difference, manual acceptance cases and PR40.
Commit and push, verify remote SHA/worktree, and report current CI without claiming pending jobs
passed. No second request to continue is needed.

## Completion rule

Every identified item ends as implemented/tested/reviewed, an exact current public-API limitation,
an unchanged privacy restriction, or owner acceptance/signing. Unproved optional integrations are
not called OS-impossible or complete; record the missing producer evidence explicitly.
