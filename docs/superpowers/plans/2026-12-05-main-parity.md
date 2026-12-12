# December 5 main safety parity on macOS

Continue the accepted Windows/Mac feature parity work in the shared branch. No live desktop input, personal capture, paid model calls or database migration execution.

## Scope and ownership

Mac Hand lifecycle and shared safety modules, native step confirmation, local step-by-step control and synthetic tests. Existing Safari transport changes stay with their owners. Shared routines/replay/text-first code is compiled where supported; no new UI is invented for features Windows has not wired.

## Steps

- [x] Inspect the Windows runtime, shared MouseWatch/action log/Co-pilot policies, Mac native event boundary, and local settings seam.
- [x] Add synthetic regressions for Quartz-point movement, own-pointer borrowing, stale run/account authorization, Cancel-default confirmation and mutating-step gates; observe failures before implementation.
- [x] Implement focused Mac lifecycle adapter: movement/Escape cancellation during requests and typing, bounded in-memory redacted action records and safe run cleanup.
- [x] Add explicit Next before mutating steps when stepByStep is enabled; confirm Enter immediately after typing; restore and freshly verify the original target before native input.
- [x] Expose the existing default-false shared setting in Mac local preferences and test its round trip.
- [x] Root runs native focused/full tests and strict Clippy. Run pure/JS tests here; independent source/security review follows. Record synthetic verification separately from manual OS acceptance.

## Validation boundaries

Physical pointer events, real focus restoration, dialog behavior, permissions, and input delivery still require the owner's manual Mac testing. Automated tests use synthetic coordinates, policy callbacks and mocked local settings. A successful confirmation is never reusable source/account authority.

## Implementation evidence

- Pure motion regression failed at the expected Quartz-point movement assertion before implementation; standalone Rust harness initially passed nine shared/Mac tests; terminal invalidation raised this to ten.
- Mac settings regression first failed because the control was absent; settings and native-script suites now pass 14 tests, including default-false/save behavior and Cancel-default/focus-restoration refusals.
- Mac Hand uses the shared Enter-after-typing helper, Co-pilot gate, MouseWatch and bounded redacted in-memory action log. DO IT records fixed chore kind/outcome and rename/theme undoability using the same log.
- Continuous mouse/Escape checks run every 25ms while the worker waits. Only pointer actions and synthetic Escape borrow the watch and re-base it afterward; text and ordinary keys keep physical-movement checks live. Runtime consent/generation/account and source authorization remain checked at dispatch.
- Final full Cargo tests (662 app + 14 helper, two opt-in ignored), strict Clippy and independent review passed. No real app input or screen capture was exercised by these fixtures.
- Shared routine/run replay/text-first modules exist in the merged tree. Windows has not wired their new UIs/runtime entrypoints; this port does not invent separate Mac UIs for them.
- Security review follow-up: completed runs now revoke queued input/speech/pointer tickets before scheduling separately guarded terminal cleanup. A failing actual-State ownership regression confirmed the issue; ten pure/shared tests now pass.
- Focus restoration now verifies the original bundle identifier and exact process launch time immediately before activation, closing PID reuse during a confirmation. Changed launch/bundle/termination cases failed before the fix and now refuse in mocked native-script tests; the combined settings/script suite remains 14/14.

- Independent review fixes: completed runs invalidate ordinary callback tickets; completion-only
  cleanup/error speech refuses replacement epochs. Dialog restoration verifies exact live
  bundle and launch identity as well as PID before activating the original app. Regression
  fixtures first failed, then passed after both fixes. Physical runtime acceptance is pending.
