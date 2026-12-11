# Mac source sync: December 5, 2026

This is a dated implementation/review record. For current behavior and remaining limits, use
[the parity ledger](MAC_PARITY.md) and [automatic-edit/app-control closeout](MAC_AUTOMATIC_CONTROL.md).

This records the latest inspected Windows baseline, `origin/main` at `52c6e66`, merged into
`feature/macbook` by `01ca3e3`. A feature being present in source does not establish installed
OS behavior. The Mac and Windows use the same web app, backend and shared contracts; separate
native adapters implement the operating-system operations.

## What came from main

| Main commit | Change                                                                                     | Mac integration                                                                                                                                                                                                                                                                                           |
| ----------- | ------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `a679d4b`   | Agent plan, status, owner safety rules                                                     | Shared project documents retained; unfinished work remains labeled unfinished.                                                                                                                                                                                                                            |
| `6bb665b`   | Shared shell state, outbound redaction, injection fixtures, reminder timing and plan table | Same shared TypeScript modules and tests used by both apps.                                                                                                                                                                                                                                               |
| `275f993`   | Native mouse stop, action log, Enter confirmation and Co-pilot policies                    | Mac adapter implements physical movement polling, synthetic pointer borrowing, Cancel-default Enter confirmation, Next gates, local setting and bounded memory-only redacted logs. Shared routines, replay and text-first policies are present; upstream has not wired their new UIs/runtime entrypoints. |
| `df23317`   | Web flags, redaction, injection checks, island/Hub prototype                               | Same hosted web source on both platforms; new workstreams stay off by default. Prototype source is not a shipped native Hub.                                                                                                                                                                              |
| `1924e35`   | GitHub App review reminders and walkthroughs                                               | Same hosted account and server routes, behind PR_REMINDERS. Owner GitHub configuration remains required.                                                                                                                                                                                                  |
| `7574e7d`   | Agent task allowance, reserve/refund/finish and usage                                      | Same server implementation, behind BILLING_ENABLED. The migration is included; it was not applied to a live database in this work.                                                                                                                                                                        |
| `52c6e66`   | Handoff fixtures, environment examples and known issues                                    | Shared files retained; real model/provider evaluation is separate from model-free tests.                                                                                                                                                                                                                  |

## Additional Mac work

Safari now has a native containing extension, App Group transport, OS-provided host/profile
identity, explicit broker pairing and a packaging script. The existing Chromium/Firefox path
remains separate. Tests cover framing, expiry, stale identities, bounded sessions and refusals;
a signed installed Safari session still needs owner acceptance. See
[Safari implementation](MAC_SAFARI_FEASIBILITY.md).

Mac Hand separates lifecycle policy and confirmation/logging controls from its worker. Each
native input still requires fresh source/account/consent authorization. Confirmation is not
reusable permission. Logs omit content from disk diagnostics; the bounded action history is
memory-only. Browser expiry does not undo a website operation already dispatched.

## Verification and remaining work

Final command results are recorded in [the review](MAC_REVIEW_2026-12-05.md) and PR closeout. Automated coverage includes
shared/web/backend tests, native Rust tests, strict Clippy, browser companion tests, synthetic
Swift/JXA checks and a Mac bundle build. These checks use synthetic content; no personal
browser data, real desktop input, live database mutation or paid model calls are part of them.

Use [the manual test guide](../desktop/MAC_TESTING.md) for physical shortcuts, permissions,
focus, pointer cancellation, dialogs, multi-display capture, real website/player behavior and
Safari installation. Apple signing/notarization, signed updates and provider configuration
remain owner release gates.

Full Windows equivalence is not claimed. The supported native-producer list, four-source /
one AX-focused window per process display policy, initial minimized/other-Spaces discovery,
external-recorder visibility and absence of a generic public system-wide media adapter remain
explicit Mac support boundaries in [the parity ledger](MAC_PARITY.md). They must not be
misreported as merely untested features.
