# Mac continuation review — 2026-12-02

This is a dated implementation/review record. For current behavior and remaining limits, use
[the parity ledger](MAC_PARITY.md) and [automatic-edit/app-control closeout](MAC_AUTOMATIC_CONTROL.md).

This is a historical review. Safari source and the latest main sync are updated in
[the current parity ledger](MAC_PARITY.md) and [December 5 sync map](MAC_MAIN_SYNC_2026-12-05.md).

## Scope and baseline

The branch includes `origin/main` through `07bcb37` (merge `e275d69`). This review covers the
continuation after `fb40c94`, together with the reachable shared callers affected by that sync.
It combines focused correctness/security reviews, local integration inspection and automated
checks. It is not a claim that every line in the entire Mac branch received an independent
line-by-line audit, or that mocked browser tests establish real macOS acceptance.

The implementation map is [MAC_PARITY.md](MAC_PARITY.md). The owner-facing acceptance checklist
is [desktop/MAC_TESTING.md](../desktop/MAC_TESTING.md). Keep the shared web app, protocols and
server in this repository; native adapters provide the operating-system-specific behavior.

## Confirmed findings addressed

| Finding                                                                    | Impact                                                             | Correction and regression coverage                                                                                                                                           |
| -------------------------------------------------------------------------- | ------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Capture and media supplied unrelated generations to one connection counter | Legitimate later browser requests could be rejected permanently    | Broker assigns a connection-local wire epoch, validates replies, then restores the native job's cancellation generation; real Unix socket test alternates native generations |
| Darwin timeout updates after peer closure                                  | A complete buffered browser reply could fail with EINVAL           | Nonblocking I/O and `poll` share an absolute deadline; buffered-close and fragmented-frame tests                                                                             |
| Helper assumed default Cargo output and offline caches                     | Custom target folders and fresh developer machines could not build | Respect `CARGO_TARGET_DIR`; offline mode only when requested; build-plan tests                                                                                               |
| Generic browser media lost its identity during capture/save                | Playback/source attribution worked only for legacy YouTube         | Bind connection/window/tab/document/player through capture and saved metadata; source-comparison tests                                                                       |
| Changed/unavailable media latched indefinitely                             | Read-only discovery could not recover a new track                  | Recover transient identity changes through polling, without retrying mutations; error-policy tests                                                                           |
| Overlapping optional-permission refreshes                                  | Old hook state could overwrite newer grants                        | Serialize refreshes and resnapshot permissions when each starts; race regression                                                                                             |
| Optional MAIN-world skip probe failure broke ordinary playback             | Browser/version limitations disabled supported play/pause          | Disable unsupported skip only, revalidate permissions/source and preserve playback; rejection/revocation tests                                                               |
| Streaming sites reused one source URL for successive tracks                | Artwork/control identities could carry onto a different track      | Rotate identity on bounded MediaSession metadata changes, revalidate after awaits; reused-stream and artwork-change tests                                                    |
| Spoken rename chose the first matching stem                                | Ambiguous names could choose the wrong local item                  | Unique exact full-name/stem matching before unique substring; portable cross-platform and Unicode fixtures                                                                   |
| Releasing held voice could stop unrelated sessions                         | Manually started/replaced microphone or Watch lost ownership       | Exact gesture/epoch tickets; ownership regression tests; Escape registration precedes microphone state mutation                                                              |
| Hosted Settings shared the privileged window                               | A broad window capability would authorize its remote child         | Capability targets only the bundled parent webview; exact caller/page guard; hosted child has no native capability and denies hardware permissions                           |

## Security and privacy checks

- Browser/profile names are labels. Native process launch identity, signed sibling authentication,
  explicit profile approval and exact native-window mapping establish the local bridge boundary.
- Fixed, bounded protocol operations cannot supply arbitrary scripts, selectors, capture/input
  commands or provider credentials. Request and reply identity are independently validated.
- Embedded-origin access requires its own browser permission. Private/ambiguous/changed sources
  refuse. Revocation and navigation are checked before and after asynchronous work.
- Artwork uses bounded credential-free fetch, local JPEG conversion and independent native
  validation. An image failure does not authorize a different source or repeated controls.
- Finder renames retain local inventory, require native confirmation, verify home scope and
  inode/device identity, refuse protected paths/symlinks, and use no-overwrite operations/undo.
- The release logger accepts only fixed phase names and timings, with private bounded files.
  Capture text, file names, URLs, transcripts and account/provider secrets are not log inputs.

No additional definite security defect was found in these reviewed paths after remediation.
This statement is scoped to the paths above, not a universal security guarantee.

## Verification

The latest 14-commit main range is reconciled in
[the integration map](MAC_MAIN_SYNC_2026-12-02.md). Final automated results and commands are recorded in the latest section of
[MAC_IMPLEMENTATION_WORKFLOW.md](MAC_IMPLEMENTATION_WORKFLOW.md). Earlier records describe their
own commits and must not be substituted for current checks.

## Remaining implementation and acceptance boundaries

- Safari's native containing extension/transport is not implemented. Its generated source
  bundle alone is not Safari support. Production signing also awaits the owner's Apple team.
- macOS has no implemented generic public system-wide media adapter matching Windows GSMTC.
  Supported native apps and explicitly paired/permitted browser players form the support set;
  absent public skip handlers and ambiguous players remain unavailable.
- Physical shortcuts/input, capture/Automation/microphone permissions, actual browser installs,
  native media layouts, Spaces/displays and authenticated provider flows require manual testing.
- The local app uses an ad-hoc development signature. Developer ID signing, notarization,
  public DMG download and signed-update acceptance remain release gates.
- New native CI jobs must actually pass on Windows and both Mac architectures before those
  platforms can be reported as verified. Local Apple Silicon results do not establish that.

These are explicit limits. Do not label the branch exact universal Windows feature equivalence
or a production-ready public Mac release on the strength of the local suite alone.
