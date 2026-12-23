# Mac adapter closeout implementation plan

> **For agentic workers:** use superpowers:subagent-driven-development where available. The owner
> authorized continuous execution, tests/reviews, docs and commit/push on feature/macbook.

**Goal:** complete concrete remaining app/browser/media adapter paths and their normal UI entry points.
**Architecture:** reuse positive native grants, exact paired browser transport and fixed public
player scripting contracts. Avoid generic unknown-app control or private APIs.
**Tech stack:** Tauri/Rust, AppKit/AX, JXA, bundled HTML/JS, Node/Rust/Playwright fixtures.
**Spec:** `docs/superpowers/specs/2026-12-11-mac-adapter-closeout-design.md`.

## Constraints and review focus

- Default permission/consent behavior and existing installations remain compatible.
- Exact identities and symlink-safe fixed host paths; no guessed engine/family inheritance.
- Named table/outline keys cannot inherit typing, Enter, Backspace or execution.
- Media source/process/state changes refuse, uncertain commands never retry, paths remain local.
- Scope/expiry/account/revocation/private-state checks stay at the native boundary.
- Use synthetic processes/metadata/images/providers only. Manual acceptance/signing are owner work.

## Tasks

- [x] Confirm main ancestry and inspect prior CI failures.
- [x] Browser tests fail for missing identities/registrations; implement LibreWolf/Zen/Waterfox end-to-end,
      including settings, exact identities, aliases and shared source labels; rerun focused fixtures.
- [x] Native tests fail for missing Scrivener/table navigation; implement exact catalogue and
      focused named vertical selection; rerun native regressions.
- [x] Validate Cog against primary SDEF/implementation, demonstrate missing-adapter regression,
      finish native/provider/UI path, test source/state/process/property errors and uncertain controls.
- [x] Review code and security separately through actual callers; resolve findings.
- [x] Run workspace checks/tests, native tests/Clippy, SDK/peer fixtures, model-free UI, Mac build
      and local signature verification. Investigate previous notebook performance CI failure without
      weakening the product performance budget.
- [x] Reconcile ledger and update current docs/readmes/manual checklist and ignored local notes.
- Delivery: commit/push and update PR40; verify remote SHA/clean tracked tree and fresh CI separately.

## Execution note

The three delegated workers supplied primary-source research and partial tests/code before a
service usage limit stopped them. Integration and the final code/security review passes are
performed directly; no unavailable independent review is claimed.

## Results and rulings

See [the closeout verification record](../../MAC_ADAPTER_CLOSEOUT.md). Native tests: 774+21 passed,
two ignored; packages: 2,470 passed. Full UI run plus targeted rerun covered 128 passing applicable
cases, with two Windows-only snapshots skipped. Initial timing/request failures and rerun results
are retained honestly. The stale shortcuts close-event bug gained a deterministic red/green
regression and direct review. Generated reports are excluded from lint, not source files.

Waterfox was added after reconciling the actual Windows browser inventory. Its primary upstream
host directory is Waterfox, with an upstream Mozilla fallback; explicit pairing revocation remains
the way to remove trust. A test-only inventory checks every named Windows browser family against
an exact Mac classification, companion identity, provenance label and blocklist alias.

The full feature-family reconciliation and actual remaining OS/privacy boundaries are recorded
in the closeout. Optional integrations are not silently treated as unfinished parity tasks.
No paid provider, real app/window input/capture, extension activation or Apple publisher signing
was used. Delivery is the authorized feature/macbook push and PR40 update; CI is checked per SHA.
