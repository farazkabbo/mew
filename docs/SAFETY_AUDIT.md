# Safety audit (WS-1, 2026-12-05)

Every agent feature checked against the master plan's section 3 rules. **pass** = already true,
**fixed** = a gap closed in this run (with tests), **open** = still a gap (see KNOWN_ISSUES.md).

## Neb's hand, DO IT and typing

| Check                                        | Result                            | Evidence                                                                                                                                                                                                                                                                                                                                       |
| -------------------------------------------- | --------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Esc stops every action                       | pass                              | `win/input.rs` `escape_pressed`; checked in the glide, pauses, rests, typing loop                                                                                                                                                                                                                                                              |
| **Moving the mouse stops every action**      | **fixed**                         | `screen/stop.rs` (`MouseWatch`, 6 px at 96 DPI, scaled); a 25 ms watcher thread per hand run (`screen_hand.rs` `watch_for_stop`), so it also stops while neb waits for the model; typing checks it per key (`win/typing.rs`). Neb's own mouse borrows (right click, scroll, its own keys) are excluded (`borrowing`). Tests: `stop::tests` (7) |
| Stop latency < 100 ms                        | pass by design, not measured live | watcher 25 ms + one glide frame 16 ms or one key ≤ 40 ms; const-asserted in `stop::tests`. Measure on a laptop (KNOWN_ISSUES)                                                                                                                                                                                                                  |
| Irreversible controls need the user          | pass (stricter)                   | Neb's hand never presses buy/send/delete/sign in/install/… (`RISKY_WORDS` in Rust = `RISKY_LABEL` in TS): it points and says it's theirs                                                                                                                                                                                                       |
| **Enter after typing (may send/submit)**     | **fixed**                         | native task dialog, Cancel default, before Enter straight after neb typed (`enter_needs_confirming`); test `enter_after_typing_is_confirmed_first`                                                                                                                                                                                             |
| DO IT renames: confirm + undo                | pass                              | before→after table, Cancel default, undo log (`cursor_do.rs`, CURSOR_MODES decision 13)                                                                                                                                                                                                                                                        |
| Password / code / payment fields handed back | pass                              | `win/uia.rs` `IsPassword` → `Focus::Password`; typing refuses; capture refuses password fields; prompt forbids sign-in/payment pages                                                                                                                                                                                                           |
| Apps neb never acts in                       | pass                              | terminals and system windows (`NEVER_ACT_IN`); password managers never captured (`privacy/blocklist.rs`)                                                                                                                                                                                                                                       |
| **Action log for every step**                | **fixed**                         | `screen/action_log.rs` (memory only, 20 runs × 100 steps, labels redacted); Neb's hand records every click/scroll/type/key/open/confirm; DO IT records every chore; `neb.log` gets kind + outcome only. `Run::unannounced` is the zero-surprise check. Tests: 6                                                                                |
| Undo for file operations                     | pass                              | rename undo log, tray "Undo rename"                                                                                                                                                                                                                                                                                                            |
| Allowlist of actions                         | pass                              | DO IT: six executors only (`cursor/doit.rs`); hand: a fixed key list (`PlainKey`), one action per look, 80 steps / 15 min                                                                                                                                                                                                                      |
| An allowlist of **apps** (onboarding)        | open                              | today it's a denylist (terminals, system windows, blocked apps). The per-app allowlist UI is part of WS-0 onboarding (U5)                                                                                                                                                                                                                      |

## Prompt injection

| Check                                                             | Result             | Evidence                                                                                                                                                                              |
| ----------------------------------------------------------------- | ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Fixtures: web, PDF, email, terminal                               | **fixed**          | `packages/shared/src/injection.cases.json` (12 cases)                                                                                                                                 |
| Every screen prompt marks screen text as data                     | pass               | tutor, re-anchor, circle, read-question, walkthrough planner/checker, Notes Check, Neb's hand, SHOW ME/DO IT plan; `packages/shared/src/injection.test.ts`                            |
| Screen text can't become the goal                                 | pass               | `renderActInput` takes the goal from the user's words only; Notes Check JSON-escapes screen text into its `SCREEN` field                                                              |
| An obeying model can't press the bait                             | pass               | server: `frontend/src/server/injection.test.ts` (click → point/stop); desktop: `injection_fixtures_cannot_get_anything_pressed`                                                       |
| An obeying model can't say or type a command / ask for a password | pass               | `unsafeReasons` blocks it (server test)                                                                                                                                               |
| Navigation to an address read off the screen                      | open (prompt-only) | the server can't see screen text, so "open a site the page named" relies on the prompt. Anything after it that sends or submits is still refused, and Enter after typing is confirmed |

## CATCH ME

| Check                               | Result                   | Evidence                                                                                                  |
| ----------------------------------- | ------------------------ | --------------------------------------------------------------------------------------------------------- |
| Warns before the click (prediction) | pass                     | `cursor/predict.rs` (minimum-jerk endpoint), `posterior.rs` (motion × UIA prior); CURSOR_MODES "Measured" |
| False-warning rate < 2 %            | pass on synthetic traces | 0.67 % on 1,200 synthetic traces; real recorded traces still needed (KNOWN_ISSUES)                        |
| Never blocks the click              | pass                     | non-activating chip (`win/catch_chip.rs`)                                                                 |

## Desktop sign-in

| Check                                        | Result | Evidence                                                                                                 |
| -------------------------------------------- | ------ | -------------------------------------------------------------------------------------------------------- |
| State / challenge                            | pass   | the code is bound to the PKCE S256 challenge (`devices/tokens.py`); a `neb://` link alone proves nothing |
| PKCE verifier                                | pass   | `verifier_matches`, constant-time compare                                                                |
| Polling fallback                             | pass   | `redeem_waiting`                                                                                         |
| One-time codes                               | pass   | redeemed once, a wrong verifier burns the code, 60 s TTL                                                 |
| "Continue as…"                               | pass   | `features/desktop/AuthorizeDesktop.tsx`                                                                  |
| Codes survive a restart / many API instances | open   | in memory, single instance (documented in tokens.py)                                                     |

## Quota and limits

| Check                                   | Result | Evidence                                                                                                  |
| --------------------------------------- | ------ | --------------------------------------------------------------------------------------------------------- |
| 8 questions atomic in Postgres          | pass   | `reserve_question`: one guarded `UPDATE … WHERE used < limit` per user and per device, in one transaction |
| Failed answers refund                   | pass   | `refund_question` (only a reserved question, once); `question-gate.ts` refunds when no answer started     |
| Follow-ups inside one question are free | pass   | `startQuestion(asker, followUp)` groups in Redis with a cap                                               |
| Redis limits + daily cap + kill switch  | pass   | `rate-limit.ts`, `assertOpen` (`question-gate.ts`)                                                        |
| Tests                                   | pass   | `backend/tests/test_quota.py`, `frontend/src/server/question-gate.test.ts`                                |

## Privacy

| Check                                            | Result                                                              |
| ------------------------------------------------ | ------------------------------------------------------------------- |
| Screen seen only while the frame glows           | pass (`win/indicator.rs`)                                           |
| One `redact()` choke point for outbound text     | fixed in batch C (`packages/shared/src/redact.ts`, see LOCAL_AI.md) |
| Logs hold no screen text, audio, URLs or answers | pass; the new action log writes kinds and outcomes only             |
