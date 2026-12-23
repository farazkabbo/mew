# Dedicated Mac integrations: verification and review

This is the **December 12 integration snapshot**, not the final results for later source/control
changes. Use [the current core handoff](MAC_CORE_COMPLETION.md#automated-verification) for current
counts, audit findings, E2E results and review closure. Prior passed gates and dependency-audit
results below apply only to their original tree.

December 12, 2026. This record covers the dedicated integration change after `8b4e352` on
`feature/macbook`. The fetched Windows baseline is `origin/main` at `52c6e66`, already included
in this branch. The [integration guide](MAC_DEDICATED_INTEGRATIONS.md) describes setup, data
boundaries and producer-specific limitations; the [manual guide](../desktop/MAC_TESTING.md)
is the owner's installed-app checklist.

## Implemented scope

- Private, explicitly code-pinned mpv/IINA Unix sockets, including signed CLI mpv; bounded
  fixed reads and play/pause/next/previous commands through the existing island actor.
- Explicitly pinned local Clementine remote protocol and owner-paired local Roon core/zone
  controls. Roon is a zone-session contract, not a claim of current queue-item provenance.
- MarkEdit's fixed public source bridge; Nova and MacVim source companions through the existing
  authenticated IDE relay. New source-only Write inserts new content at an empty caret and
  uploads only the user's instruction. It grants no capture or generic input authority.
- Companion ZIPs, installation guides and SHA-256 manifest included in Mac app resources.
  Installation, trust and enabling a producer endpoint remain deliberate owner actions.

## Automated gates

Final observed results are recorded here after the corresponding command completes. These
are synthetic/code checks, not installed producer acceptance.

| Gate                                                                                           | Result                                                                                                                               |
| ---------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `cargo test --manifest-path desktop/src-tauri/Cargo.toml --locked` with deployment target 14.0 | 824 app tests and 22 helper tests passed; two existing opt-in tests remain ignored by the default suite                              |
| Strict all-target Clippy and Rust formatting                                                   | Passed                                                                                                                               |
| Workspace JavaScript/TypeScript tests plus final companion/package fixtures                    | 2,108 passed                                                                                                                         |
| `uv run --frozen pytest` in backend                                                            | 415 passed                                                                                                                           |
| Workspace lint, TypeScript checks and Python mypy                                              | Passed; mypy checked 132 source files                                                                                                |
| Production dependency audit                                                                    | No known vulnerabilities reported                                                                                                    |
| Frontend optimized production build                                                            | Passed with Next.js 16.4.6/Turbopack                                                                                                 |
| Desktop overlays in Chrome                                                                     | 33/33 passed; isolated local servers stopped afterward                                                                               |
| Synthetic native bridge                                                                        | Capture/JPEG/Vision OCR/FFI, Safari wake policy and Intel cross-compilation passed; no real screen captured                          |
| Signed peer fixtures                                                                           | Browser, Safari and IDE sender/host acceptance and refusal fixtures passed                                                           |
| Dedicated media peer fixture                                                                   | Accepted TCP tuple plus listener-only/wrong/closed descriptor and invalid geometry refusals passed; Intel C cross-compilation passed |
| IDE fixtures                                                                                   | JetBrains 64 assertions, Xcode 36 assertions and MacVim source/protocol runner passed                                                |
| Mac debug app, bundled companions and local ad-hoc signature verification                      | Passed; three bundled ZIPs passed CRC, safe-path and SHA-256/source equality checks                                                  |
| Shipped-source secret scan, repository formatting and whitespace                               | Passed before final documentation reconciliation; repeated for delivery                                                              |

The default ignored native cases are the slow cursor threshold-tuning sweep and the separately
opted-in native auth loopback test. Existing browser/IDE signed socket fixtures and the new
media tuple fixture run separately. An initial Python run hit the sandbox's socket restriction
in its multiprocessing timeout-recovery test; the full suite then passed with synthetic socket
permission. The frontend build initially stalled under sandbox restrictions and passed when
rerun with build permissions. Neither required a production behavior change.

The JavaScript total reconciles 629 shared, 194 ink, 183 database-policy, 850 frontend, 83 browser,
48 desktop overlay, 88 desktop script/native-JavaScript and 33 dedicated producer/setup tests.
Final focused runs cover packaging/setup changes after the first full workspace run.

## Separate code and security reviews

Independent reviewers traced the changed production callers, legacy Windows/image request
compatibility, public producer protocols, signed source grants, account/runtime cancellation,
source/zone identity, one-dispatch controls and plugin transaction behavior. Review findings
were addressed and re-reviewed:

| Finding                                                                      | Resolution                                                                                                                                                                                                                                                           |
| ---------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ordinary settings saves could leave an open music panel permanently stale    | Applying settings closes and clears the prior media session; fresh visibility is required before discovery resumes                                                                                                                                                   |
| MacVim visual fixture was not actually in Visual mode under the Ex runner    | Normal-mode fixture invokes fixed callbacks from real Visual mode; production guards remain intact                                                                                                                                                                   |
| Source-only generation could invent a replacement for unseen selected source | Native empty-caret checks, conservative request refusal before model invocation and replacement-kind rejection before text streaming                                                                                                                                 |
| Nonfinite native geometry could evade ordinary comparisons                   | Finite, positive native bounds are required before AX queries                                                                                                                                                                                                        |
| Companion builder could replace unrelated custom output                      | Require empty output or intact recognized prior-generated artifact manifest/hashes; refuse symlinks, aliases into source and changed directory identity before replacement                                                                                           |
| Bundled guides linked absent repository-only files                           | Complete standalone owner setup and public reference/checklist URLs included in archives                                                                                                                                                                             |
| Nova sibling process inventory did not establish XPC host ownership          | Contract explicitly uses a trusted producer with workspace-local Cancel-first Apply and native canonical regular-file AXDocument digest checks before Offer and Commit; process birth ordering rejects stale services but is not described as XPC parent attestation |

No confirmed actionable correctness/security finding remains from these focused reviews.
The public Roon SDK was separately reconciled with registration, pairing, transport, queue and
control fields. Four additional fixtures exercise actual production WebSocket framing and
request/snapshot handling, correlation/refusal, unsolicited pairing/ping and one-dispatch control
across success, missing, denied and incorrect acknowledgements. These do not replace actual
player pairing or kernel-attested transport acceptance.

## Verification boundary

No installed editor/player was launched, queried, captured or controlled to obtain these results.
No paid model calls, real account data or Apple publisher credentials were used by the fixtures.
Local ad-hoc signature checks establish bundle integrity only. Real Automation/Accessibility/
Screen Recording permission behavior, SDK/runtime interoperability, native focus/Undo, Nova
AXDocument population/path normalization, player endpoints and owner acceptance remain manual.
Apple publisher signing, notarization and release acceptance remain the owner's responsibility.
Windows and Intel CI outcomes are checked against the pushed commit separately from this local
Apple Silicon result; an older green run is not evidence for this change.
