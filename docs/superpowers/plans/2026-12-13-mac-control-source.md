# Mac control and source editing closure plan

Base: `4d6056a2a6b252e3d6922dc8bbcf9469d4086237`; branch `feature/macbook`.
Spec: [design](../specs/2026-12-13-mac-control-source-design.md).

## Global constraints

Privacy, authorization and bounded producer/source contracts in the spec bind every task.
Use synthetic/disposable fixtures only; no installed app capture/input, paid provider calls,
real database mutation or Apple publisher credentials. User authorized commit/push. Preserve
unrelated and ignored local work. Root serializes Cargo and final app resource generation.

## Tasks

1. Diagnose and fix onboarding E2E persistence acknowledgment failure; regression then full E2E.
2. Add positive fixed app-command/menu and Find-widget contracts, side-effect consent and exact
   source/process/window checks; preserve arbitrary menu/keyboard refusals.
3. Complete literal selected replacement and consented/redacted selected-source rewrite through
   MarkEdit and explicit Nova/MacVim producer flows; keep source_only unchanged.
4. Complete feasible MacVim automatic transactions with exact native host/source/watch contracts;
   document any producer that genuinely lacks the required public background ownership API.
5. Independent code/security review and focused re-review of fixes.
6. Full local gates, current docs/manual cases, bundle/resources/signature, commit/push/PR and
   exact current remote verification. Record actual results in the completion report.
