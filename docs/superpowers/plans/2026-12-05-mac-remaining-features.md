# Remaining Mac implementation gaps

The owner requested completion of the remaining code features, excluding manual OS testing
and Apple Developer/signing requirements. Continue the existing monorepo and feature branch;
main remains `52c6e66`, already included in `a769afe`.

## Design decisions

- Use public per-window Accessibility metadata to authorize additional display sources. Do not
  simply remove source limits or reuse one process's focused field for every window. Bound
  enumeration/tree traversal, refuse ambiguous geometry, password controls, malformed metadata,
  stale process/window state and deadline expiry. Read roles/structure, never document values.
- Replace the four-source/one-process selection shortcut with separately proven windows under
  the compositor's existing bounded inventory/memory/time budgets. Foreground capture and
  native input retain their own focus checks; browser normal/private proof stays independent.
- Use a separate metadata-only all-window inventory for browser media, including off-screen
  windows when the OS provides unique usable geometry. Keep capture inventories on-screen.
  Minimized media discovery/control keeps exact connection/profile/process/window/tab/document/
  player identity and never grants capture or input.
- Extend ordinary native-control role handling and positively identified editor capture sources.
  Editor capture permission does not authorize typing into an embedded terminal. Preserve the
  stricter input producer policy until the actual target supports an independent input proof.
- Retain public native-player adapters. Apple's documented Now Playing interfaces publish an
  app's own media; no generic foreign-session consumer is established by those APIs. Do not
  use private MediaRemote calls, spoof skip availability, or claim unsupported players work.

Alternatives rejected: unrestricted monitor acquisition would include unknown/private content;
changing a process cap without per-window evidence would copy one window's authorization;
private media APIs would introduce an unsupported system dependency. An explicit browser
companion and validated per-player adapters remain the existing compatibility approach.

## Work and ownership

1. Root: public API/Windows/source audit; plan; focused ordinary-role/editor capture policy;
   media-only native inventory; all Cargo/build checks and final integration.
2. Display worker: metadata-only window proof, selector/compositor/capture revalidation and
   regression tests. No screen capture or real native input in tests.
3. Media worker: minimized/off-screen media discovery/retention/control regressions and code;
   exact stale/private/ambiguous refusal coverage. Node tests only; root serializes Cargo.
4. Independent security/correctness review after source freeze; resolve findings and rerun
   affected checks. Update inventory and review evidence, commit/push and update existing PR.

## Verification

Regression-first pure/native/Node tests for ordinary and secure focus, duplicate app windows,
five-or-more sources, bounded/malformed/expired window trees, stale/reused identities,
minimized/off-screen media and unchanged capture refusal. Then workspace formatting/lint/types/
tests, full native tests, strict Clippy, synthetic native checks, Mac bundle build/development
signature verification and final-head Windows/ARM/Intel/browser CI. No personal browser data,
paid model calls, actual desktop input/capture or signing-team setup.

## API evidence

- [Apple AX attributes](https://developer.apple.com/documentation/applicationservices/carbon_accessibility/attributes): application windows and element/window relationships.
- [Apple standard roles](https://developer.apple.com/documentation/applicationservices/carbon_accessibility/roles): ordinary control roles; secure text has its own protected subrole.
- [Apple secure text field](https://developer.apple.com/documentation/applicationservices/kaxsecuretextfieldsubrole): protected input must refuse.
- [CG optionAll](https://developer.apple.com/documentation/coregraphics/cgwindowlistoption/optionall): on-screen and off-screen window metadata; not capture authorization.
- [Now Playing](https://developer.apple.com/documentation/mediaplayer/mpnowplayinginfocenter): publishing the app's playback information; not evidence of a public Windows-style foreign-session adapter.

Record concrete results and any genuine platform boundary after implementation. Do not replace
an unimplemented code gap with a manual-testing item or silently label it complete.

## Approval and execution

Automatic review initially rejected the wider capture policy; the owner explicitly approved
it on 2026-12-06 and requested continuation on 2026-12-10. The production implementation now
lives in `desktop/src-tauri/src/screen/mac/window_privacy.rs` with source-specific pipeline
guards, a shared 128-source bound and versioned local consent. Old four-source approvals do
not silently widen. The superseded prototype files were removed; Git retains their history.

Independent source review drove modal/empty-tree/malformed-metadata refusals, compatible
role/subrole pairs, exact CG fencing, per-source sampling and stable browser-ID selection.
See `docs/MAC_CAPTURE_2026-12-10.md` for current evidence and remaining support boundaries.
