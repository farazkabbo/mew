# Product direction: implementation review

Reviewed **2026-12-26** against `feature/macbook`, starting at `dae730d` with upstream
baseline `52c6e66` included. Source: the complete user-supplied export of the Notion direction
document dated December 23, 2026, sections 1–10. This is a local implementation review; it does
not claim that the connected Notion page was edited or that another repository was inspected.

**The existing study app and desktop feature families have implementations. The complete
multiplayer, offline and model-routing product described in the direction document does not.**
Those roadmap gaps also exist in the Windows baseline. Mac port coverage, roadmap completion,
installed-app acceptance and Apple release signing are separate questions.

Here, **implemented** means a runtime path exists in source, **partial** means components exist
but the complete workflow is missing, and **planned** means the described product workflow was
not found. None of these labels substitutes for testing with installed applications or live services.

## 1. Existing product and architecture

The repository is one monorepo: Next.js 16/React 19 frontend and server routes, FastAPI on
Python 3.12, Supabase Postgres/RLS/pgvector, shared TypeScript schemas and ink, and one Tauri v2
desktop project with Windows and Mac adapters. Clerk, Gemini and ElevenLabs remain external
services. See [architecture](ARCHITECTURE.md), [feature inventory](FEATURES.md) and
[Mac implementation and limits](MAC_PARITY.md).

The review baseline contains **1,709 tracked files** and **32 SQL migrations**, rather than the
direction document's 1,345-file count. File count is a dated inventory, not a completion measure.
The `agent_tasks` migration adds allowance counters and task usage logs; it does not implement
a team task queue or multiplayer session service.

Mac is implemented on this branch, rather than merely a proposal under “Not started.” It reuses
the hosted notebook, API, model contracts and desktop feature protocols. OS adapters supply
capture, privacy, native windows, app input, media and secure account storage. Normal website
download distribution is supported by the project; publisher signing, notarization, extension
activation and real update delivery remain owner acceptance/release work.

| Desktop action          | Mac                                             | Windows                                      |
| ----------------------- | ----------------------------------------------- | -------------------------------------------- |
| Bring notebook forward  | Control + Shift + N                             | Existing Windows summon gesture              |
| Show/hide island        | Control + Shift + I                             | Double-tap left Ctrl + left Alt              |
| Ask about screen        | Hold Control + Shift + Space; release to submit | Hold left Ctrl + left Alt; release to submit |
| Circle save/destination | Command + S / Command + D                       | Existing Windows Circle controls             |
| Cancel                  | Escape or Stop all screen tasks                 | Escape; mouse movement stops Hand            |

These Mac shortcuts are native, require Neb to be running and can fail registration if another
app owns them. The Mac notebook disables the Windows Control+Option hold gesture; use the neb
dot for notebook questions. Fixed native shortcuts and customizable notebook shortcuts differ.
The Hub now uses the existing hydration-safe platform detector for its voice instructions.
Sources: [shortcut implementation](../desktop/src-tauri/src/mac_shortcut.rs),
[shortcut help](../frontend/src/features/shortcuts/SummonShortcutHelp.tsx).

Handwriting recognition, calibration and correction learning exist. Tutor ink uses Hershey
glyphs and can match writing size and pen width; it does not generate pages in the user's own
handwriting. Sources: [calibration](../frontend/src/features/handwriting/Calibration.tsx),
[tutor glyphs](../packages/ink/src/tutor/glyphs/font.ts),
[size matching](../packages/ink/src/tutor/handwriting.ts).

## 2. Experimental workstreams

Server gates default off. For a server-gated workflow, both `<NAME>_ENABLED=1` and a matching
`<NAME>_BETA_USERS` entry are required. A flag cannot finish an unwired workflow. Handoff has
its own gate; native consent and settings are additional independent requirements.
Do not assume that the server `COPILOT` flag controls every local step-by-step setting.
Sources: [flags](../frontend/src/server/flags.ts), [Handoff gate](../frontend/src/server/handoff.ts),
[Mac Hand controls](../desktop/src-tauri/src/screen/mac/hand_controls.rs).

| Workstream               | Current implementation                                                                     | Remaining work                                                                                                               |
| ------------------------ | ------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------- |
| Handoff                  | Mac timeline, review/send and pickup; server storage/membership routes; web viewer/inbox   | Dedicated desktop inbox, teams, email notifications, pitch-preserving voice speed; live model eval evidence remains separate |
| New shell                | Shared S0–S18 state machine, `/dev/island` prototype, flagged `/hub`                       | Replace desktop overlay wiring; complete the Hub's unfinished task/run views                                                 |
| Co-pilot/routines/replay | Native step-by-step confirmation gates; pure routine recording/matching and replay modules | Connect recording, persistence, playback and replay UI to a usable workflow                                                  |
| PR reminders             | GitHub connection, review/walkthrough routes and timing rules                              | Configure a GitHub App and wire desktop polling/reminder bubble                                                              |
| Hybrid                   | Shared outbound text redaction; native OCR; text-first decision function                   | Wire text-only Circle requests, device selection and later local-model/router work                                           |
| Billing                  | Question/task allowances, reserve/refund/finish, usage route, plan definitions             | Verify deployed migration state; payment/checkout/subscriptions and Team entitlement workflow                                |

Sources: [Handoff scope](HANDOFF_FEATURE.md), [Mac Handoff](../desktop/src-tauri/src/screen/mac/handoff_runtime.rs),
[Hub](../frontend/src/features/shell/Hub.tsx), [routine engine](../desktop/src-tauri/src/screen/cursor/routine.rs),
[replay engine](../desktop/src-tauri/src/screen/cursor/run_replay.rs),
[GitHub routes](../frontend/src/server/github-routes.ts),
[text-first decision](../desktop/src-tauri/src/screen/text_first.rs),
[plan definitions](../packages/shared/src/plans.ts).

Migration files and old deployment notes are not proof of the current hosted database state.
This review did not apply migrations, activate flags or invoke paid model evals.

## 3. Pillar 1: multiplayer milestones M1–M6

These labels refer to the direction document's multiplayer milestones. They are different from
the older M1–M6 cursor-mode milestones in [CURSOR_MODES.md](CURSOR_MODES.md).

| Milestone                      | Status             | What is missing                                                                                                                    |
| ------------------------------ | ------------------ | ---------------------------------------------------------------------------------------------------------------------------------- |
| M1: team spaces/membership/RLS | Planned            | Team schema, invitations, join/leave flows and cross-team authorization tests                                                      |
| M2: Contact/Task state cards   | Planned            | Per-app sharing opt-in, local card production/redaction, storage, seven-day expiry and “What my neb shared” edit/delete/unshare UI |
| M3: duplicate checks           | Planned            | Team-card matching before an action, nonblocking island alert, false-positive measurement and seeded end-to-end acceptance         |
| M4: tool-trial cards           | Planned            | Local trial detection, teammate retrieval and measured two-second delivery                                                         |
| M5: next-person routing        | Partial foundation | Explicit Handoff exists; automatic end-of-day routing, schedule/ownership policy and recipient selection are absent                |
| M6: shared live sessions       | Planned            | Session membership, shared action authority, initiator attribution and coordinated stop/conflict behavior                          |

No team-space/work-card schemas, routes or live coordination workflow were found in the current
frontend/backend/migrations. Personal notebook synchronization and Handoff recipient membership
are not implementations of team spaces. The plan catalogue also marks shared notebooks and
background tasks unshipped. Sources: [migrations](../backend/supabase/migrations/),
[Handoff routes](../backend/src/mew_api/routes/handoffs.py),
[feature catalogue](../packages/shared/src/plans.ts).

Personal notebook sync currently means tree metadata. Page records and ink remain in each
browser/webview's local database, so even complete personal cross-device page restoration must
not be inferred from that label. The [installed-app session](MAC_INSTALLED_TEST_SESSION.md)
verified this boundary and records real PDF/course/lesson/quiz tests separately from this audit.

### Privacy wording needs a scope correction

“Work cards share only redacted text” is a proposed card policy. The broader “nebs never share
screens” statement does not describe existing Handoff: its reviewed package can contain included,
redacted screenshot moments. In the Mac draft, selected moments have crop bytes and can be
included in the final package. Sending is explicit; this is not automatic screen sharing.
Sources: [Mac draft construction](../desktop/src-tauri/src/screen/mac/handoff_runtime.rs),
[package construction](../desktop/src-tauri/src/screen/handoff/package.rs).

Use: **“Proposed team work cards are text-only. Handoff can include screenshot moments selected
in its review flow.”** This documentation correction leaves existing privacy behavior unchanged.
Automatic background card creation or routing would need its own approved consent design.

## 4. Pillar 2: offline/local model

The direction document names `LOCAL_AI_HYBRID.md`, but that full L1–L7 specification is absent
from this checkout. The export supplies the intended tools and L7 goal; it does not define every
intermediate milestone's acceptance criteria. Do not invent an exact L3–L6 implementation status.

| Capability                | Current code                                                               | Limit                                                                                                 |
| ------------------------- | -------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| Local screen reading      | Windows OCR/UI Automation; Mac Apple Vision OCR and Accessibility adapters | Eligible-source and permission checks still apply; local OCR is not a complete offline assistant      |
| Outbound redaction, L1    | Shared `redact()` on provider text; native image masking                   | This is not proof that every future transport passes an L7 egress gate                                |
| Text-first, L2            | `text_first::choose` and tests                                             | Only its module declaration is referenced outside that file; Circle text-only dispatch is unwired     |
| Local voice               | Cloud speech integration exists                                            | whisper.cpp and confidence-based local/cloud fallback were not found                                  |
| Local semantic search     | Notebook data can be stored locally; server retrieval/embeddings exist     | No on-device ONNX embedding index across notes, cards and Handoffs was found                          |
| Local small-model answers | Rules and optional in-browser Mew classifier exist                         | No Foundry Local runtime or general local answer/action model was found                               |
| Full offline mode         | Cached notebook editing and some local rules/actions exist                 | No complete offline voice/search/answers/routines workflow, grey island badge and cloud-work queue    |
| Egress acceptance, L7     | Provider redaction/unit checks and CI exist                                | No end-to-end network-denial/router-bypass acceptance gate for the proposed offline product was found |

Mac OCR source: [ScreenCapture.swift](../desktop/src-tauri/native/macos/ScreenCapture.swift).
Other evidence: [local AI status](LOCAL_AI.md), [local Mew cascade](../frontend/src/features/mew/local-gate.ts),
[Mew HTTP fallback](../frontend/src/features/mew/gate.ts),
[server embeddings](../backend/src/mew_api/courses/embeddings.py), [CI workflows](../.github/workflows/).

**L1 scope gap:** frontend generation/TTS uses the shared redactor, but FastAPI's
[`GeminiEmbedder._call`](../backend/src/mew_api/courses/embeddings.py) builds text parts and calls
`client.models.embed_content` directly. It does not use the TypeScript provider gateway. The
direction document's claim of one choke point for every Gemini text therefore exceeds the
verified implementation. This review records the existing course/retrieval transport; it does
not silently change that data contract or claim a full provider-egress audit.

The local Mew classifier falls back when its model is missing, slow or insufficiently confident.
Its implementation is not proof that weights are deployed or that all filler is always filtered
without a cloud call. Likewise, “local mode” means development without configured identity/storage;
it is not the proposed full offline mode. Handwriting generation in the cloud remains proposed.

## 5. Pillar 3: inference and performance

The restricted `/api/screen/plan` path really does accept a sentence and at most 40 control names,
not a screenshot. This is one planning route, not a property of every screen operation. Neb's
Hand, Circle questions and other visual workflows can still need images under their own policy.
Source: [strict planning schema](../packages/shared/src/screen-plan.ts).

| Direction claim                                | Assessment                                                                                                 |
| ---------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| Tier 0 rules/local actions                     | Existing foundation: local cursor logic, guarded commands and deterministic chores                         |
| Tier 1 local small model                       | Optional Mew gate is narrower; general local answers, element selection and card matching are missing      |
| Tier 2/3 model router                          | Existing model configuration and routing helpers are not the proposed local/mid/frontier escalation system |
| Plan once, execute locally                     | Present in bounded cursor paths; not a universal plan executor across all apps                             |
| Zero-cloud saved routines/cache                | Some answer caching and bounded replays exist; user-created routine persistence/playback is unwired        |
| Speculative local cursor motion while speaking | Not found as a runtime workflow                                                                            |
| Team memory                                    | Depends on unimplemented team cards and coordination                                                       |

The 0.12 ms/frame and 0.16% CPU numbers come from the historical Windows cursor measurements in
[CURSOR_MODES.md](CURSOR_MODES.md). They are not current Mac benchmarks or end-to-end voice latency.
The document's 70% local steps, 300 ms local latency, 700 ms voice-to-motion and fivefold token
reduction remain **targets**. No new measurements or cost comparisons were run for this review.

## 6. Pricing, status and competitive statements

The code defaults to **eight questions in a lifetime window**. A daily window is supported by
`QUOTA_WINDOW=daily`, and the count is configurable with `FREE_QUESTION_LIMIT`; daily reset is
not the default. Quotas normally apply in production, or development with `NEB_QUOTA=on`.
Source: [limits](../frontend/src/server/limits.ts).

The eight-per-day Free offer and per-seat Team offer in section 9 are pricing proposals. Team
entitlements, checkout, subscriptions and the team product are absent. Some deterministic local
operations cost no question; this does not establish an unlimited offline product. Do not change
limits or enable billing merely to match an open pricing sketch.

Sections 3–6 and 8–10 describe future direction, build order, targets and unresolved choices.
Section 7 correctly calls several items “being built,” but the comparison table in section 2
and positioning sentence present team coordination, hybrid inference and offline operation as
existing advantages. Label those cells **planned** until their acceptance criteria pass.

The Skydive launch date is December 14, 2026; its official announcement adds Windows availability
on December 18. Its current help page also describes guidance and screen annotation, so “Skydive
only does the task” is too broad. Pricing, regions and promotions change; cite the dated primary
sources instead of treating the original comparison as permanent:
[announcement](https://openai.com/index/meet-skydive/),
[current Mac/Windows guide](https://help.openai.com/en/articles/20001745-using-skydive-on-mac-and-windows).
These sources were checked on the review date. No claim about an unannounced API or future team
product can be established by this code audit.

## 7. Acceptance and next steps

1. Use [the Mac checklist](../desktop/MAC_TESTING.md#1-open-the-correct-app) to validate the
   existing app, beginning with sign-in and restart. Follow one checkpoint at a time.
2. Record real permissions, shortcuts, capture/privacy, notebook persistence, basic media and
   app-control results independently of automated fixtures. Apple release work is separate.
3. Keep the three-pillar roadmap separate from Mac parity. Completing either needs explicit
   workflow implementation, integration tests and the direction document's measured acceptance.
4. Resolve the open product decisions before implementing automatic sharing/routing, local-model
   downloads or paid Team billing. This review does not authorize those changes.

This audit inspected the supplied full export and relevant code/configuration. It did not inspect
`neb_web`, a different local branch, the live hosted database, unpublished model weights or real
team behavior. Automated results are recorded in [the verification ledger](MAC_AUTOMATED_VERIFICATION.md);
synthetic success does not establish installed-app acceptance or model quality.
