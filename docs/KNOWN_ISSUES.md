# Known issues (agent build, 2026-12-05)

Nothing here is a failing test: every suite passed at the end of the run. These are gaps,
things left unwired, and decisions for the owner.

## Needs the owner

1. **Apply the migration** `backend/supabase/migrations/20261205000000_agent_tasks.sql`
   (staging first) before turning on `BILLING_ENABLED`. Without it, reserving an agent task
   fails, and with the flag on, DO IT says the allowance can't be checked.
2. **Stripe / paid plans**: not added (a paid service; ask first). `plans.ts` lists Pro as
   "being built" and nothing can be bought.
3. **GitHub App**: create one (Pull requests: read, Metadata: read; callback
   `/api/github/callback`), then set `GITHUB_APP_CLIENT_ID`, `GITHUB_APP_CLIENT_SECRET` and
   `GITHUB_TOKEN_SECRET` (≥ 40 chars). The review list only covers repos the App is installed on.
4. **WS-9 website**: blocked. It's in the `neb_web` repo, its launch branch stays frozen, and
   `NEB_SITE_CHORD_STYLE.md` wasn't attached.
5. **Missing specs**: `LOCAL_AI_HYBRID.md`, `neb-rate-limit-prompt.md` and
   `neb-claude-code-prompt.md`. The work followed the master plan's text instead.

## Built but not wired into the live app

6. Desktop island U2–U7: the S0–S18 machine is in `@mew/shared` and the web prototype, but the
   Tauri overlay windows still run the old island.
7. Routines (`cursor/routine.rs`) and run replay (`cursor/run_replay.rs`) have no UI yet:
   nothing records, saves or plays them in the app.
8. L2 text-first (`screen/text_first.rs`): the circle-ask route has to accept a text-only body
   first.
9. The PR reminder bubble on the desktop: the server routes and timing rules exist, but the
   desktop doesn't poll or show them.
10. Handoff desktop inbox: not built.

## Not measured or not run

11. Handoff evals (`pnpm eval:handoff`): not run, because `.env.local` holds a live Gemini key.
    Run it with a test key.
12. Cloud calls per question before and after L1/L2: not measured (`docs/LOCAL_AI.md`).
13. How fast a mouse move stops the hand: the watcher checks every 25 ms, but this wasn't timed
    on a real machine.
14. CATCH ME is tested on synthetic traces only. It needs real recorded ones.

## Deliberate trade-offs

15. Handoff voice speed was skipped: Web Audio `playbackRate` changes the pitch. Doing it
    properly needs ElevenLabs' speed setting or a time-stretch.
16. Moving the mouse now stops Neb's hand, which breaks the old "keep using your mouse while it
    works" behaviour. Rule 1 (stoppable) wins.
17. Desktop link codes still live in process memory (unchanged), so a server restart drops a
    sign-in that's in progress.
18. A PR walkthrough costs one question from the student's allowance.
19. Apps are blocked by a denylist (terminals, system windows, blocked apps), not an allowlist,
    for now (`SAFETY_AUDIT.md`).
20. Opening an address read off the screen is held back by the prompt only: the server never
    sees screen text, so it can't check where the address came from.
