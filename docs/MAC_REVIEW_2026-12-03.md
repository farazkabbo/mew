# Multi-window capture and background browser media review

This is a dated implementation/review record. For current behavior and remaining limits, use
[the parity ledger](MAC_PARITY.md) and [automatic-edit/app-control closeout](MAC_AUTOMATIC_CONTROL.md).

Base: `5a1c958`, branch `feature/macbook`; `origin/main` remains `07bcb37` on 2026-12-03.
The owner requested further Mac equivalents before manual testing. This scoped correctness/
security review covers the new display compositor, positive per-source policy, normal/retained
capture use, browser discovery, bounded protocol and playback adapter arbitration. It does
not establish universal third-party app compatibility or real OS acceptance.

## Findings and corrections

| Finding                                                                        | Correction and evidence                                                                                                                               |
| ------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| Chrome/Brave companion and legacy adapters compared different timestamp epochs | Compare the original exact native process identity; regression failed before fix, passes for both adapters, rejects replaced launch/PID/window/source |
| Fractional subpixel source geometry inverted inward-rounded mask slices        | Empty inward regions stay black; reproduced panic and added synthetic regression for composition and masks                                            |
| Internal/new-tab browser windows aborted discovery elsewhere                   | Skip known internal/local-file URLs only in media discovery; capture probes unchanged; red/green discovery regression                                 |
| Minimized windows blocked unrelated visible players                            | Skip explicit minimized state and bind state in inventory; regression verifies visible discovery and mid-request minimization invalidation            |
| Native mapping could exceed the discovery deadline                             | Clamp main-queue callbacks/waits to the remaining shared deadline; no metadata reads after expiry                                                     |
| Expanded Display behavior could inherit old consent                            | Separate default-false `privacy.macMultiWindow` checkbox; false omitted from serialized settings; default/roundtrip/UI/policy tests                   |
| Composite provenance could attribute background content to a foreground video  | Omit single-app URL/playback metadata for multi-source frames and use generic display provenance; regression reproduced before fix                    |

## Boundaries verified in code

- Every acquired image comes from an individually approved native window; no raw display
  pixels are used. Known-source transparency and unknown occluders have black backing.
- Request validation binds approved identities and the ordered inventory. Before/after capture,
  OCR, encoding, delivery and retained Circle reuse recheck permissions, configuration, source
  identity and cancellation. Background approval replacement/removal has checkpoint regressions.
- Additional sources require positive ordinary-focus, exact native launch/window/geometry and
  blocklist evidence. Only inspected Chrome/Brave get bounded no-prompt background mode checks.
- Discovery uses approved connections, explicit origins, normal windows, bounded candidates and
  a shared deadline. It never creates capture grants. Selected source is freshly reread before
  publication; broker browser-alive checks and final native identity checks prevent PID reuse.
- Adapter deduplication requires the same process, native window and video. Different windows
  use unique-playing/sole-paused arbitration. Ambiguity refuses; no mutation retry/capability merge.
- Source/candidate/byte/window limits bound work. Slow AX/automation may conservatively refuse;
  actual timing and display behavior require the owner's OS acceptance.

No additional definite security defect remained in these inspected paths after remediation.
The independent reviewer ran the discovery regressions without real browser/capture activity;
root owns full native/workspace/packaging verification. Latest results are in
[the workflow record](MAC_IMPLEMENTATION_WORKFLOW.md).

## Limits still open

Display support is capped at four sources, one AX-focused window per process; unsupported,
private, unknown and unverified secondary windows remain black. Background display sources
cover supported native document apps and inspected Chrome/Brave, not all paired browser brands.
Multi-source per-region URL/playback attribution is not implemented. Media discovery covers
permitted active tabs in visible normal windows, not inactive/minimized/other-Spaces initial
sources. Native-player Automation denial/timeout can still prevent combined browser discovery.
Safari native integration, generic system media discovery, production signing/notarization and
signed-update acceptance remain separate. This is not exact unrestricted Windows equivalence.

## CI remediation review

A separate read-only review checked the later ws lockfile patch and native lint corrections.
Both existing ws ranges accept 8.23.0; no supply-chain policy or root manifest was changed.
Fixed-size slice chunks retain the existing validated-buffer behavior, and Watch error
propagation remains after cancellation/engagement checks and before success-state mutation.
The reviewer found a minimum-Rust-version incompatibility in the initially proposed atomic
rename; it was corrected by retaining the compatible API with three statement-scoped,
explained deprecation allowances. The Windows edits remove only unused imports/comments.
No further actionable finding remained in that reviewed follow-up.
