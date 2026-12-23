# Mac app control and browser coverage

The owner requested implementation, reviews, tests, commit and push of the remaining
macOS-supported parity work. Manual acceptance and Apple signing remain owner tasks.
This continues the existing approved monorepo architecture on `feature/macbook`.
The refreshed Windows baseline is `52c6e66`; no newer main commits were available.

## Implementation decisions

- Extend the existing public Accessibility and companion seams. A blanket native-app
  allowlist expansion would also authorize embedded terminals and unknown webviews;
  it is rejected. Editor input needs its own exact source-pane proof on every event.
- VS Code/Cursor source editing must cover both textarea and current EditContext
  implementations. Verify the actual input, Monaco root, main editor part, owning
  standard nonmodal window and process. Restrict pointer actions and keyboard commands
  to that proven editor. Terminal, REPL, chat, debugger, credential, readonly and
  unknown contexts remain denied. Missing Accessibility metadata is not permission.
- Extend browser host registration, authenticated bundle families, blocked-app aliases,
  provenance labels and local settings together. Chrome, Brave and Edge channels,
  Vivaldi, Opera and Arc must use documented host lookup paths. Firefox variants share
  Mozilla registration. Browser classification alone does not create pairing, private
  window evidence or website permission.
- Poll native music adapters independently under the existing shared deadline. Denied
  or timed-out adapters are suspended individually for that panel generation; healthy
  players and browser discovery remain available. Ambiguous/cancelled/changed evidence
  still refuses. Failed mutations are never retried or replaced with another player.
- Retain app-specific public media adapters. The public Now Playing API publishes an
  application's own state; it does not establish a global foreign-session reader.
  Do not introduce private media APIs or invent dynamic skip-availability properties.
- Distinguish implementation coverage from universal app support. Xcode/JetBrains
  require a positive source-pane contract before granting input; a generic editable
  text role or localized label is insufficient to distinguish an executable console.

## Ownership and sequence

1. App-control worker: editor proof, per-event AX integration and synthetic regressions.
2. Browser worker: host registration, authentication/policy family mappings, settings,
   browser matrix and tests.
3. Media worker: independent native adapters, shared deadlines, direct control identity
   and regressions; audit other claimed gaps against actual Windows implementation.
4. Integration owner: public-source verification, reachability review, serialized Cargo
   tests/Clippy, workspace checks, native bridge tests and Mac application build.
5. Independent correctness/security reviews after source freeze; fix findings and rerun
   affected checks. Update the parity ledger and acceptance guide, commit/push and update
   PR #40. Preserve explicit remaining boundaries rather than call them completed.

## Verification

Observe failing regressions before implementation. Cover terminal/readonly/secure/editor
identity changes, pointer containment, command restrictions, browser-family blocklists,
host paths/symlinks/conflicts and independent native-provider failures. Run the complete
local native suite, strict Clippy, workspace format/lint/types/tests, extension fixtures,
synthetic native/signature checks and model-free automated UI tests. Build the Mac app
and verify its local development signature. Verify final Windows, Apple Silicon, Intel,
browser, TypeScript, Python and secret CI checks after publishing.

No personal document inspection, real screen capture/input, paid model calls, credential
changes, manual OS acceptance or Apple Developer configuration belong to this pass.
