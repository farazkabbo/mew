# MarkEdit Source Write Implementation Plan

> **For agentic workers:** Use superpowers:executing-plans. Root owns the reachable no-screen Write caller and shared account/consent guards.

**Goal:** Insert completed user-requested new content at MarkEdit's verified empty source caret without capturing pixels or exporting source contents.

**Integrated continuation:** The original lower-level range primitive is now called only after
empty-caret checks; source-only generation refuses unseen-source rewrites and non-insert results.
Root completed the caller/schema/account/consent integration. Current setup and evidence are in
[the canonical guide](../../MAC_DEDICATED_INTEGRATIONS.md) and
[final verification](../../MAC_DEDICATED_VERIFICATION.md).

**Architecture:** Fixed JXA targets one exact running signed/app-approved MarkEdit process, one document and one native window. Fixed source JavaScript holds the actual CodeMirror state/view identity in RAM, compares it synchronously and issues one literal text dispatch. Native guards repeat before every bridge operation. No generic scripting API is exposed.

**Tech Stack:** Rust, JXA, public MarkEdit-api and CodeMirror source transaction APIs; Node synthetic refusal fixtures.

**Spec:** Parent task's approved no-screen Write design; existing IDE protocol privacy boundaries.

## Constraints and review focus

- No capture classification, pixels, source/path replies, configurable code, save/run, provider calls, Cargo, commit, push or live app execution in this subtask.
- Preserve exact process launch, explicit signed native read grant, native window/focus/geometry, account/consent cancellation supplied by the caller.
- Reject stale state including changes later undone, focus changes, multiple editors/carets/documents/windows, read-only/composing/foreign contexts, expiry and replay.
- Treat missing/failed mutation acknowledgement as uncertain; never retry.
- Parent will review and run integrated native checks.

## Task 1: Producer transaction

- [x] Write and run source refusal/transaction tests; observed missing-source failure before implementation and missing-fileKey failure before adding document hashing.
- [x] Implement fixed source snapshot/current/apply with immutable state comparison and one plain-text undoable dispatch.
- [x] Implement fixed JXA exact-process/document/window bridge and synthetic transport guards.
- [x] Run Node tests and inspect actual results: 13 production source/bridge tests passed.

## Task 2: Native boundary and handoff

- [x] Implement opaque Snapshot and supports/snapshot/current/apply API with guarded bounded subprocess I/O. Borrowed request serialization avoids additional plaintext Rust Value copies; subprocess input is wiping RAM.
- [x] Document root module registration and caller requirements, installation/Automation permission and observed verification boundary.
- [x] Format only owned files; send root source and test evidence. Root owns integrated caller/schema/server work and native verification.
