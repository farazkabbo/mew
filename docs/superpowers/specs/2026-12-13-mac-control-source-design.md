# Mac app-control and selected-source closure

## Authorized outcome

Finish the feasible app-control/source editing differences identified after `4d6056a`, fix the
shared onboarding E2E failure, and deliver reviewed code, tests, current documentation and a
pushed branch. Installed producer acceptance and Apple publisher signing remain owner work.

## Design and privacy

- Keep the existing Tauri app, auth, generation/account/target/cancel boundaries and shared routes.
- Existing source-only new writing still uploads only instructions. Add an explicitly requested
  selected-source rewrite with a bounded exact selection, local redaction, native/producer
  Cancel-first preview consent and the same original source lease through generation/apply.
  Reject sensitive matches rather than overwriting them with placeholders. No whole buffer,
  paths, background extraction, argv/telemetry text, generic scripts or automatic source upload.
- Literal replacement uses the user's explicit replacement as data and does not need source upload.
- MacVim may use the existing bounded automatic source transaction with exact native host and
  source lease proof; Nova and Xcode cannot inherit it without an equivalent positive contract.
- App commands use a distinct fixed native command contract after an independently verified
  editable source/native field. Resolve only fixed standard menu items through public AX APIs;
  never dispatch arbitrary menu names or trust configurable keyboard shortcuts. Confirm side
  effects with Cancel as default and revalidate original target after consent. Right-click uses
  a supported source-bound public ShowMenu action and grants no arbitrary menu execution.
- Find widget editing needs its own positive editor path, excluding replace/terminal/command
  palettes and unknown webviews. Unsupported or missing metadata refuses.
- Diagnose onboarding failure from CI traces and reproduce it; retain API success, persistence,
  origin/auth/rate checks and real E2E assertions. Fix the root cause rather than adding delays.

## Acceptance

Each added path has a real caller, producer/native proof, bounded cancellation, synthetic
acceptance/refusal regressions and an independent correctness/security review. Run workspace,
backend, native and browser checks plus full model-free E2E, Mac bundle/companion/signature checks.
Reconcile old limitations with current behavior in documentation. Commit and push feature/macbook,
update PR40, verify exact remote SHA and inspect current CI without substituting old green runs.
