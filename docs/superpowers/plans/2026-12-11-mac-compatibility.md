# Mac compatibility implementation plan

> **For agentic workers:** use superpowers:subagent-driven-development for independent tasks and
> whole-diff review. The owner already requested continuous implementation and delivery.

**Goal:** remove feasible document/browser adapter gaps without granting unknown app control.
**Architecture:** reuse strict native controls, Monaco source proofs and exact paired browser bindings.
**Tech stack:** Rust/Tauri, AppKit/Accessibility, bundled JavaScript, synthetic Rust/Node/Playwright tests.
**Spec:** `docs/superpowers/specs/2026-12-11-mac-compatibility-design.md`.

## Global constraints

- Same monorepo/feature branch; no private APIs, live user capture/input, new services or dependencies.
- Preserve identity, account/consent, cancellation, permission and absolute deadline checks.
- Manual acceptance and Apple signing are owner steps; source support is not runtime proof.

## Review focus

- Two profiles both matching a window must refuse; no arbitrary first connection wins.
- Disconnect, revoke, account or native-window change must invalidate retained evidence.
- Editor forks still refuse terminal, REPL, previews and unknown source structures.
- Double clicks cannot activate a readonly link, row, executable or unfocused target.
- Native selection keeps risky labels, ancestor metadata and final hit checks.

## Tasks

- [x] Browser worker: red/green tests for one matching profile among multiple and duplicate match
      refusal; implement bounded stable-set probe and exact retained connection checks in
      `browser_bridge.rs` and `browser_display.rs` under one deadline.
- [x] Document worker: red/green producer/source tests in `editor_input.rs`, `app_policy.rs`,
      `native_apps/mod.rs`; implement only exact upstream-verified producer variants and family blocks.
- [x] Integration owner: red/green native selection tests in `native_controls.rs`; extend safe
      row/cell/disclosure primary selection and focused writable text word selection.
- [x] Independent review of each task and final combined auth/privacy/input diff; fix findings.
- [x] Run full native/Clippy, workspace checks/tests, bridge/IDE fixtures, Mac build/signature
      verification and model-free UI suite. Update current docs/README/manual cases and local notes.
- Delivery: commit/push; update existing PR40 and independently verify remote SHA/CI status.

## Review ruling

The independent review found an existing P2 browser provenance defect: refreshing a retained
frame could update the mutable native-window binding from document A to B, then attribute A's
pixels to B. Add frame-owned companion source identity, exact scoped refresh before/after capture
and retained metadata checks, plus cache-replacement regressions. A source-less legacy browser
capture keeps its existing privacy path but omits unprovable title/URL provenance. This fixes the
reported bug without inventing a document token from a URL or disabling legacy image retention.

VSCodium also joins the exact metadata-only Handoff producer path; no arbitrary command surface.

## Verification results

Frozen final Rust tree: 769 app tests and 21 helper tests passed, two opt-in tests ignored;
strict all-target Clippy and Rust formatting passed. Workspace lint/type checks and all 2,464
package tests passed, including 415 backend tests. All 28 model-free desktop UI tests passed;
the local test servers stopped. Mac bridge/OCR/FFI and browser/Safari/IDE signed-peer fixtures
passed, alongside 64 JetBrains assertions and 36 Xcode assertions. The debug Mac app built and
passed deep/strict local ad-hoc signature verification. Shipped-output secret scan, formatting
and whitespace checks passed. Fresh main fetch remained `52c6e66`, already included.

The initial regression run failed at the intended missing editor/Bean/native selection behavior;
these tests now pass. The multi-profile regression independently reproduced the old blanket
sibling refusal. Immutable-source fixtures cover cache A-to-B replacement, same-URL reload,
SPA URL changes and connection/account/native identity invalidation. Independent final static
review confirmed the P2 provenance fix and found no additional actionable issue.

Remote CI belongs to the new pushed commit and is reported separately in the delivery; previous
green runs are not proof for this tree. No installed app/browser actions, provider requests,
Apple publisher signing, extension activation or owner manual acceptance were performed.

## Intel CI test correction

The prior `5d257c0` run completed with one Intel-only unit failure: a test unwrapped optional
signature metadata from its own executable. Default Intel link output can be unsigned; the
ARM test executable has an ad-hoc signature. A synthetic Intel executable reproduced absent
signature metadata locally. The test now handles both forms and always asserts rejection by
the Apple-anchor signature check and `native_peer`; no production authentication changed.
Independent review found no weakening or skipped security assertion. Native tests/Clippy were
rerun after this test-only correction; remote Intel acceptance belongs to the new CI run.
