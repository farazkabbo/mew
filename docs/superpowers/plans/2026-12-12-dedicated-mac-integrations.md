# Dedicated Mac integrations implementation record

**Goal:** Extend source writing and native media through explicitly configured public producer
contracts without changing capture or input privacy. Owner authorization includes the dedicated
plugins/local bridges and supersedes earlier no-new-setup restrictions.

**Final architecture:** Eight built-in media adapters plus private pinned mpv/IINA IPC,
authenticated kernel-attested local Clementine TCP and owner-paired Roon zone sessions; fixed
MarkEdit source CAS and explicit Nova/MacVim source companions; authenticated source-only Write
for new content at an empty caret with no image/source/material upload. Nova uses positive
workspace confirmation and independent native AXDocument binding, not XPC parent attestation.

**Spec:** [design](../specs/2026-12-12-dedicated-mac-integrations-design.md).
**Owner guide:** [setup/contracts](../../MAC_DEDICATED_INTEGRATIONS.md).
**Evidence:** [final verification and review](../../MAC_DEDICATED_VERIFICATION.md).

## Constraints retained

- Same Tauri project/branch and shared routes; no new backend, database or model credentials.
- Exact signed native read grants and independent source/capture capabilities; plugins never grant pixels.
- Account, consent, generation, focus/process/window and cancellation checks remain current.
- No content/path/token logs, arbitrary commands/proxies, player launch or uncertain retry.
- Automated development uses synthetic/disposable content, not real app/player/provider queries.
- Installed acceptance, publisher signing/notarization and distribution are separate owner work.

## Completed implementation and local verification

- [x] mpv/IINA: private configured pins/sockets, real peer UID/PID/code/start proof, bounded fixed
      property reads and controls, source/state freshness, actor budget/arbitration and fixtures.
- [x] Clementine: private port/auth setup, kernel-attested established TCP before authentication,
      fixed protobuf subset, fresh matching snapshots and one-dispatch controls without false ACK claims.
- [x] Roon: pinned WebSocket MOO/1 registry/pairing/ping/transport, private token, explicit owner
      core/zone setup and inventory selection, zone-session capabilities, production Wire fixtures.
- [x] Nova: explicit source extension, trust, binary relay, source/lifecycle guards, Cancel-first
      workspace confirmation and native canonical AXDocument match before Offer/Commit. Public queue
      semantics remain documented as lacking revision CAS; no automatic mode or XPC-parent claim.
- [x] MacVim: explicit plugin, trust/reset, signed GUI/Vim chain, source/changedtick/lifecycle
      guards, bounded transaction, literal synchronous buffer changes and Undo; no automatic mode.
- [x] MarkEdit: fixed published EditorView/immutable-state bridge, opaque single-use source lease,
      exact signed native read/window/focus checks, direct source-only caller and synthetic fixtures.
- [x] Shared native/auth/schema/server integration: no-image source-only new-content request,
      conservative pre-model refusal, insert-kind/empty-caret enforcement, stream completion and cancellation.
- [x] Independent correctness/security review; identified protocol/auth/source/packaging findings
      fixed and rechecked. Review scope/limitations are recorded separately from installed acceptance.
- [x] Native/workspace/overlay/producer/bridge/auth gates, strict lint/types/Clippy, frontend build
      and focused package tests. Exact observed totals are maintained in the verification record.
- [x] Owner guides, current support tables, historical exclusions and optional packaged ZIP/manifest
      workflow documented; no checkout required for shipped owner setup.

## Delivery tracking

Root integration owner handles the final rebuilt app/resources/signature and secret/format/link
checks, commit/push, PR update and exact remote SHA/CI confirmation. Those delivery outcomes must
be recorded when observed, not inferred from a previous local or remote green run. Owner installed
checks remain in [Mac testing](../../../desktop/MAC_TESTING.md#dedicated-source-and-configured-media-acceptance).
