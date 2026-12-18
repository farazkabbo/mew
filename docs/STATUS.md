# neb build status (master plan, 2026-12-05)

Current Mac handoff: [core implementation, checks and acceptance](MAC_CORE_COMPLETION.md).
The basic media release scope is **Spotify, Apple Music and supported browser media**. Existing
optional adapters remain available. Source editing includes new writing, local literal replacement
and an explicitly approved bounded rewrite; MacVim also has default-off automatic Apply.
Use [setup and exact contracts](MAC_DEDICATED_INTEGRATIONS.md) for installation.
Automated checks, installed-app acceptance and Apple publisher signing are separate.

Background feasibility record: [OS and privacy boundaries](MAC_FINAL_FEASIBILITY.md). The core handoff above records the latest app-control and source-editing changes.

Current source update: [verified crop attribution](MAC_SOURCE_ATTRIBUTION.md). Display crops use exact ownership and pinned browser identities; mixed sources stay generic.

Current Mac adapter closeout: [supported paths, verification and boundaries](MAC_ADAPTER_CLOSEOUT.md).

The December 11 continuation also adds Monaco editor variants, opt-in Bean controls and multi-profile browser selection; see [current compatibility](MAC_NATIVE_APPS.md).

Branch continuation, 2026-12-11: `feature/macbook` adds [broader native app support](MAC_NATIVE_APPS.md). The main-branch baseline below is historical and does not include this branch. Owner manual acceptance and Apple signing remain separate.

Checked against the code on `main` at `07bcb37`. Legend: **done** / **partial** / **missing**.
The plan's baseline (section 1) matches the code, with the notes below.

## Baseline check (section 1)

| Claim                                                           | Status                                    | Evidence                                                                                                                             |
| --------------------------------------------------------------- | ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| Neb's hand (clicks and types when asked)                        | done                                      | `desktop/src-tauri/src/screen/screen_hand.rs`, `win/mouse.rs`, `win/typing.rs`                                                       |
| SHOW ME / DO IT / CATCH ME                                      | done                                      | `screen/cursor/*`, `cursor_run.rs`, `cursor_do.rs`, `docs/CURSOR_MODES.md`                                                           |
| Privacy frame, private windows, blocked apps, pause             | done                                      | `screen/privacy/*`, `win/indicator.rs`                                                                                               |
| 8 free questions, atomic in Postgres                            | done                                      | `migrations/20261112000000_question_quota.sql` (`reserve_question`: one guarded `UPDATE`)                                            |
| Redis limits, daily cap, kill switch                            | done                                      | `frontend/src/server/question-gate.ts`, `rate-limit.ts`, `limits.ts`                                                                 |
| Desktop sign-in (PKCE, polling, one-time codes, "Continue as…") | done                                      | `backend/src/mew_api/devices/tokens.py`, `features/desktop/AuthorizeDesktop.tsx`                                                     |
| Handoff                                                         | partial (flagged off)                     | `docs/HANDOFF_FEATURE.md` "Not built yet"                                                                                            |
| Mac app                                                         | implemented on branch, acceptance pending | `feature/macbook`; native tools, browser companions, automatic JetBrains and explicit Xcode editing; [current ledger](MAC_PARITY.md) |

## Workstreams

| WS                                           | Status before this run | Evidence / gap                                                                                                                                                                                                                                                                                                                                                 |
| -------------------------------------------- | ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| WS-0 island + cursor shell                   | partial                | An island exists (`overlay-src/island.ts`, `screen/screen_island.rs`) and neb's cursor exists (`win/cursor_layer.rs`), but not the S0–S18 state machine, `/dev/island`, the Hub or `NEW_SHELL`.                                                                                                                                                                |
| WS-1 audit and harden                        | partial                | Esc stops the hand and typing; risky controls refused (`RISKY_WORDS`); password fields refused (`win/uia.rs`); every screen prompt marks screen text as data (`prompts/screen.ts` `UNTRUSTED_SCREEN`). **Gaps:** no mouse-move stop, no per-step action log, Enter after typing can send without confirming, no injection fixture suite, no `SAFETY_AUDIT.md`. |
| WS-2 Handoff                                 | partial                | H-pieces built; missing: 10-fixture evals, desktop inbox, voice speed.                                                                                                                                                                                                                                                                                         |
| WS-3 Co-pilot, replay, show me how, routines | partial                | DO IT replay (`cursor/replay.rs`) and SHOW ME fading (`cursor/lesson.rs`) exist; Co-pilot, step logs, routines missing.                                                                                                                                                                                                                                        |
| WS-4 PR reminders                            | missing                | no GitHub code                                                                                                                                                                                                                                                                                                                                                 |
| WS-5 hybrid L1–L2                            | partial                | Windows OCR exists (`win/ocr.rs`); redaction exists only for Handoff (`handoff.ts` `redactText`); no single outbound `redact()` choke point.                                                                                                                                                                                                                   |
| WS-8 pricing/quotas                          | partial                | question quota done; agent-task allowance, plans and billing missing.                                                                                                                                                                                                                                                                                          |
| WS-9 website                                 | missing here           | the site is the separate `neb_web` repo (and memory says leave its launch branch alone).                                                                                                                                                                                                                                                                       |
| WS-6, 7, 10, 11                              | not in this run        |                                                                                                                                                                                                                                                                                                                                                                |

## Specs that were not attached

`LOCAL_AI_HYBRID.md`, `NEB_SITE_CHORD_STYLE.md`, `neb-rate-limit-prompt.md` and
`neb-claude-code-prompt.md` aren't in the repo or the upload. WS-5 and WS-9 follow the master
plan's own text instead.

## Batch order

A: WS-1 + WS-0 → B: WS-3 + WS-2 → C: WS-4 + WS-5 L1–L2 → D: WS-8 (+ WS-9 blocked, see above).
No commits (owner commits at the end). All new features behind flags, off by default.

## After this run (2026-12-05, uncommitted)

| WS                         | Now         | What was built                                                                                                                                                                                                                                                  |
| -------------------------- | ----------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| WS-1 audit and harden      | done        | Moving the mouse stops the hand and typing (`screen/stop.rs`); per-step action log in memory (`action_log.rs`); Enter after typing asks first, Cancel the default; 12 injection fixtures run by shared, frontend and Rust tests; `docs/SAFETY_AUDIT.md`.        |
| WS-0 island + cursor shell | partial     | S0–S18 state machine, cursor follow/drive maths and context chips in `@mew/shared` `agent-shell.ts`; `/dev/island` prototype; the Hub at `/hub` behind `NEW_SHELL`. The desktop windows (U2–U7) still use the old island.                                       |
| WS-3 Co-pilot etc.         | partial     | Co-pilot step-by-step gate in the hand (setting `stepByStep`, off by default), autonomy levels, retry/ask logic (`cursor/copilot.rs`), routines record/find (`cursor/routine.rs`), run replay beats (`cursor/run_replay.rs`). Routine and replay UIs not wired. |
| WS-2 Handoff               | partial     | 10-fixture eval written (`frontend/evals/handoff.eval.ts`), not run (live key). Voice speed skipped (pitch). Desktop inbox not built.                                                                                                                           |
| WS-4 PR reminders          | done (flag) | GitHub App sign-in (state + PKCE), sealed token, review-request list, 2–4 line walkthrough (costs one question), reminder timing rules; behind `PR_REMINDERS`. Desktop reminder bubble not wired.                                                               |
| WS-5 L1–L2                 | partial     | L1 done: one `redact()` on every Gemini and ElevenLabs text. L2: `text_first::choose` built, not wired; calls per question not measured (`docs/LOCAL_AI.md`).                                                                                                   |
| WS-8 pricing/quotas        | partial     | Agent-task allowance (migration, backend routes, frontend reserve/refund/finish on `screen/act`), `/api/usage`, plan table with "being built" features; behind `BILLING_ENABLED`. No Stripe (paid service: owner decides). Migration not applied.               |
| WS-9 website               | blocked     | Separate repo, launch branch frozen, spec missing.                                                                                                                                                                                                              |

Open problems: `docs/KNOWN_ISSUES.md`. Safety results: `docs/SAFETY_AUDIT.md`.
