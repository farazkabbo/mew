# Mac integration review: December 5, 2026

This is a dated implementation/review record. For current behavior and remaining limits, use
[the parity ledger](MAC_PARITY.md) and [automatic-edit/app-control closeout](MAC_AUTOMATIC_CONTROL.md).

## Scope

Reviewed the Safari native transport, host/profile identity, request deadlines, native wake
hint, packaging roles, Mac Hand safety controls and their shared callers. The baseline is main
`52c6e66`, merged in `01ca3e3`; earlier Mac capture/media/app lookup review evidence remains in
the parity ledger. This is a focused correctness/security review of the integration, not a
claim of independently auditing every line of the entire repository.

The trust boundaries are extension → signed native handler → App Group socket → Rust broker,
and model proposal → shared action policy → fresh Mac source/account/consent checks → native
input. Browser pairing supplies evidence; it never grants capture, input or website access.

## Findings resolved

| Finding                                                          | Trigger and impact                                                             | Resolution                                                                                                                                             |
| ---------------------------------------------------------------- | ------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Completed Hand ticket remained current                           | Queued speech/pointer callback ran after completion and could resurface old UI | Active ownership requires running; completion revokes epoch/account before a separate guarded terminal-only callback.                                  |
| PID-only focus restoration                                       | Original target exited during a modal and its PID was reused                   | Restore checks exact bundle and launch identity, liveness and PID before activation; Rust freshly rechecks source/account afterward.                   |
| Unbounded Safari wake queue                                      | Repeated reconnects/timeouts queued main-thread work                           | One locked queued/in-flight hint; no growing queue.                                                                                                    |
| Wake could address default Safari rather than authenticated host | Safari versions/default browser changed or target exited                       | Recheck live PID/launch, expiry, exact Safari bundle and matching default HTTPS handler path before optional dispatch; skip unknown/nondefault states. |
| Browser intro test raced account save                            | Immediate reload preceded the debounced settings PATCH                         | Test waits for the actual successful settings response and saved onboarded value. No production timing or retries changed.                             |
| Older settings fixture omitted new output field                  | Exact saved-patch assertion lacked default-false stepByStep                    | Expected patch now includes the additive safe default, while the input fixture still tests older saved settings.                                       |

No remaining actionable security issue was found in the final reviewed Mac lifecycle/modal
fixes or Safari wake patch. This does not establish OS execution, release identity or all-site
compatibility. Wake hints are best-effort: coalescing behind an expired hint can lose another
hint; live polling remains the fallback. No skipped hint executes a request, and no uncertain
media control is retried. Already dispatched website operations cannot be rolled back.

## Automated evidence

- Workspace lint, type checks and tests passed: 626 shared, 194 ink, 183 Supabase function,
  844 frontend, 415 backend, 46 overlay, 53 desktop script and 82 extension tests.
- Final native tests: 662 app and 14 helper passed; two opt-in tests ignored. Strict
  all-target Clippy passed after the final Safari wake patch.
- Synthetic Swift capture/wake, JXA confirmation and peer-signature fixtures passed; no real
  capture, input or browser query was performed by these fixtures. Production Swift extension
  source linked; Intel capture/wake compilation is checked separately from ARM execution.
- Web production build passed. Production JavaScript and pinned Python dependency audits found
  no known vulnerabilities; shipped-output secret scan found nothing. The Python audit used
  the frozen production export directly because local ensurepip crashed during environment
  creation; dependency resolution was not relaxed.
- Final Mac debug app built; development helper and parent signatures verified. A temporary
  copy embedded the real Safari extension and passed deep/strict signature checks.
- Full browser run: 124 passed, two skipped, four failures. After correcting the stale settings
  fixture, all 36 tests in the affected overlay/tour/tutor suites passed with unchanged timeouts
  and no retries. The other three failures did not reproduce; no production change was made
  for them. Final-head CI is a separate verification record.

## Remaining acceptance and support limits

The owner still needs the [manual test guide](../desktop/MAC_TESTING.md): physical shortcuts,
mouse cancellation, focus/dialogs, real AX input, permissions, display scaling, browser media,
private/profile separation and signed Safari App Group loading. No personal Safari settings
were changed and no live migration or paid provider calls were performed.

Signing, notarization, final archive generation and signed updates require owner configuration.
The current source still has the explicit native producer/display/media limits in
[MAC_PARITY.md](MAC_PARITY.md). Unwired upstream routine/replay/Hub UIs remain unwired on both
platforms. See [the latest main map](MAC_MAIN_SYNC_2026-12-05.md) for each incoming workstream.

## CI follow-up

On `b43d187`, the full browser CI suite passed (128 passed, two skipped), as did Windows
native, Python, TypeScript and secret scanning. Both Mac architectures passed all 662 app and
14 helper tests, then CI's Rust 1.100 Clippy flagged a needless boolean guard. The local
Homebrew compiler is Rust 1.96.1 and did not flag that style. The guard now directly combines
the same consent, pause and generation predicates; no check was removed or relaxed. Native
tests and local strict Clippy were rerun after the correction. The latest-head CI outcome is
recorded in the PR rather than assumed from this earlier run.
