# Batch A plan: WS-1 (safety) + WS-0 (island + cursor shell)

WS-1

- [ ] `screen/stop.rs`: pure "the user moved the mouse" check (slack, re-baseline after neb's own moves)
- [ ] Neb's hand + typing stop when the mouse moves (`screen_hand.rs`, `win/typing.rs`)
- [ ] Enter / Ctrl+Enter after neb typed: native confirm, Cancel default (`screen_hand.rs`)
- [ ] `screen/action_log.rs`: a step log for every hand / DO IT action (memory only; counts to neb.log)
- [ ] Injection fixtures `packages/shared/src/injection.cases.json` (web, PDF, email, terminal) + tests: prompts wrap them as data; an "obeying" fake model can't act on them (server gate
      and Rust `risky_label`)
- [ ] `docs/SAFETY_AUDIT.md`

WS-0

- [ ] `packages/shared/src/agent-shell.ts`: typed state machine S0–S18 (queueing, interrupts,
      confirm timeout), cursor companion maths (spring follow, fade, drive path), chips, autonomy
- [ ] tests for every transition and interrupt
- [ ] `frontend/src/server/flags.ts` (`NEW_SHELL` etc.), `/dev/island` prototype, `/hub` behind `NEW_SHELL`
- [ ] desktop: `NEW_SHELL` read by the shell; real-window work (U2–U7) recorded as partial
