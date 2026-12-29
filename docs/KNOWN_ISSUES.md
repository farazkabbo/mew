# Known issues and verification limits

## Current branch (reviewed 2026-12-28 UTC)

See [current status](STATUS.md) and [the complete direction review](PRODUCT_DIRECTION_REVIEW.md).
The main remaining product gaps are shared roadmap work, not unimplemented Mac ports:

- Team spaces, redacted work cards, duplicate coordination, automatic Handoff routing and
  shared live sessions are absent. Existing Handoff recipient access is narrower than team RLS.
- The new island's state machine/web prototype exists, but desktop overlays still use the
  existing island. Routine/replay engines have no complete recording/persistence/playback UI.
- Text-first selection is unwired. whisper.cpp, local semantic indexing, a general local model,
  tiered escalation and the proposed complete offline/egress workflow are not implemented.
- The shared frontend generation/TTS redactor is not a universal provider gateway: backend
  `GeminiEmbedder` calls its SDK directly. The full-document claim of one choke point for every
  Gemini text needs further implementation/verification; existing data contracts are unchanged.
- PR reminders lack desktop polling/bubble integration. Handoff lacks a dedicated native inbox,
  teams, email notifications and proper voice-speed changes; its web inbox works inside the app.
- Billing has quotas/plans, not checkout or Team subscriptions. Verify the actual hosted schema
  before enabling it; a committed migration or a historical deployment note is not deployment proof.
- The default quota is eight lifetime questions; daily is an explicit `QUOTA_WINDOW=daily`
  setting. “Eight daily questions” and “unlimited offline steps” are not the default product offer.
- The direction document's “never share screens” wording must be scoped to proposed work cards.
  Current Handoff can include explicitly reviewed/redacted screenshot moments. Privacy behavior
  has not been changed to reconcile a marketing sentence.

The Mac Hub shortcut-copy defect is fixed: it uses **Control + Shift + Space**, while Windows
keeps **Ctrl+Alt**. Supported Mac app/browser/media capabilities and OS/privacy boundaries are
in [MAC_PARITY.md](MAC_PARITY.md); do not infer universal app control from feature-family coverage.
The [installed-app session](MAC_INSTALLED_TEST_SESSION.md) verified real login, local persistence,
PDF/course ingestion, lesson/practice and quiz flows. The follow-up verified uncached PDF reads,
one injected session-refusal recovery, and actual VLC discovery/pause/play/previous/next controls.
OS capture/input, a spoken microphone question, physical shortcuts, live companion activation,
other installed players and publisher signing remain separate acceptance cases.
The [automated ledger](MAC_AUTOMATED_VERIFICATION.md) records its own coverage and limits.

Additional observed storage limits:

- Notebook/chapter metadata syncs, while page records and ink remain local to each browser/webview
  profile. Full cross-device ink/page restoration is not implemented; the tree API is not a backup.
- Initial authenticated PDF downloads returned upstream 400 after a successful upload. Seeding
  the existing owner-scoped cache fixes immediate page/course reads. Cold reads with that cache
  disabled now passed live. Storage authentication/service failures are classified separately
  from missing files, and PDF reads can renew the original verified session once after 401.
  An injected InvalidJWT refusal recovered live; the historical 400's exact cause remains unknown.
- Native Screen Coach reconnected through the ordinary notebook sign-out/browser sign-in flow;
  native Start now reports connected and all 15 local test pages remained. The real device-list
  refusal is fixed: owner requests respect the existing column grants and use JWT/RLS, while
  account deletion uses the separate explicitly owner-filtered service registry. No migration
  or expanded grant is required. One initial VLC discovery timed out and recovered after
  reopening Music while the player was running.
- The actual local release app and browser helper are ad-hoc signed with no Team ID. Release
  relay authentication requires anchored signatures and a matching publisher; only debug builds
  permit the documented ad-hoc development path. Successful installed browser/IDE pairing is
  blocked on owner signing for this artifact, beyond source/SDK verification. Safari is unconfigured.

## Historical Windows snapshot (2026-12-05)

The following entries preserve the original build record. They are not current deployment
assertions, and Windows-only details such as the denylist note must not be generalized to Mac's
positive producer/role checks. Use the current summary above for planning.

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
