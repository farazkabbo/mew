# How neb is built

Current Mac handoff: [core implementation, checks and acceptance](MAC_CORE_COMPLETION.md).
The basic media release scope is **Spotify, Apple Music and supported browser media**. Existing
optional adapters remain available. Source editing includes new writing, local literal replacement
and an explicitly approved bounded rewrite; MacVim also has default-off automatic Apply.
Use [setup and exact contracts](MAC_DEDICATED_INTEGRATIONS.md) for installation.
Automated checks, installed-app acceptance and Apple publisher signing are separate.

Background feasibility record: [OS and privacy boundaries](MAC_FINAL_FEASIBILITY.md). The core handoff above records the latest app-control and source-editing changes.

Current source update: [verified crop attribution](MAC_SOURCE_ATTRIBUTION.md). Display crops use exact ownership and pinned browser identities; mixed sources stay generic.

Additional browser brands reuse exact paired transport; approved document apps reuse strict native controls; Cog, Swinsian and VOX reuse the bounded player worker. See [adapter architecture and review](MAC_ADAPTER_CLOSEOUT.md).

The browser bridge selects one uniquely matching profile from a bounded stable connection set. Retained/display checks preserve the existing exact profile. Editor variants share the existing source ancestry contract; see [compatibility details](MAC_NATIVE_APPS.md).

Mac native-app approvals live in `desktop/src-tauri/src/screen/mac/native_apps/`. Capture and input consume fresh signed grants through separate window/control proofs. See [native app architecture](MAC_NATIVE_APPS.md).

A map for a developer joining the project: what each folder holds, how the pieces talk, and
where everything runs. For setting up your machine, use [ONBOARDING.md](../ONBOARDING.md). For
build status and past decisions, see [HANDOFF.md](HANDOFF.md).

The product is called **neb**. Its old name, **Mew**, is still all through the code: the repo,
package names (`@mew/…`) and the Python package `mew_api`. "Mew" is also the name of the gate
model that decides when the tutor speaks.

Notebook/chapter metadata travels through the tree-sync API. Page records and ink remain in
the current browser/webview's per-account IndexedDB; they are not restored to another device
by the tree API. Uploaded PDF originals, course material and learner progress have separate
cloud stores. The [installed-app test record](MAC_INSTALLED_TEST_SESSION.md) distinguishes
observed local persistence from verified account/RLS connectivity.

## Dedicated Mac producers

`source_access.rs` binds explicit signed read grants to one frontmost source window independently
of capture classification. `source_write.rs` calls the existing authenticated Write route with
`context: source_only` for new writing at an empty caret; shared validation forbids
image/material/monitor input. Literal replacement is a separate local-only path that retains the
raw supported whitespace and selected destination. `context: selected_source` is a separate strict
request for a user-approved excerpt of at most 2,000 UTF-16 units. `source_consent.rs` and native
`SourceConsent.m` retain the original source and collect the actual human decision in Neb's own
Cancel-first preview. The shared provider redactor must accept the exact rendered request unchanged.
Selected responses are buffered and validated before any replacement is offered.

MarkEdit uses fixed embedded source-CAS scripts; Nova/MacVim use `ide_companion/rewrite.rs` and the
authenticated bounded native relay. Source challenges run before dispatch and before the first
HTTP body read. Bytes already accepted by the SDK cannot be recalled from buffers or a provider;
source changes cancel subsequent work and prevent applying the result. Nova additionally matches
an independently read canonical native AXDocument digest and requires workspace Apply confirmation.
Its authority is document-bound trusted-producer evidence, not OS-attested XPC parentage. MacVim's
default-off process-scoped automatic Apply uses cheap identity/changedtick checks while waiting.

`app_command_policy.rs` enumerates fixed English producer menu routes. `app_commands.rs` retains
actual original AX source/window objects before confirmation and revalidates the same source,
command permit, runtime and deadline immediately before one AXPress/AXShowMenu. These commands
have their own native confirmation and explicit local Do intent; a model action is insufficient.
The Code Find widget has a distinct focused-query proof. Generic menu execution remains excluded.
[The core handoff](MAC_CORE_COMPLETION.md) describes the complete paths and acceptance limits.

`media_ipc.rs` implements private pinned mpv/IINA sockets; `media_local.rs` supplies kernel-attested
loopback TCP for fixed Clementine protobuf and Roon MOO/WebSocket adapters. Native peer/code
proof precedes credentials; two fresh matching snapshots and immediate identity rechecks precede
one control. Roon owns one explicitly selected zone session. No media provider authorizes capture,
source attribution or a general command proxy. [Contracts/setup](MAC_DEDICATED_INTEGRATIONS.md)
and [final verification](MAC_DEDICATED_VERIFICATION.md) record the complete scope.

## Mac capture source ownership

The Windows and Mac shells share the notebook, backend and wire formats. Native files under
`desktop/src-tauri/src/screen/mac/` establish which source a captured image may name. A matching
app label alone never grants capture or editing permission.

| File                                        | Responsibility                                                                                                                                                                   |
| ------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `capture_session.rs`                        | Owns the original target, account/session checks, source snapshots and acquisition dates; repeats live privacy checks before later use.                                          |
| `capture_provenance.rs`                     | Observes each actual approved window acquisition once, keeping only stable optional title/player evidence. Metadata failures do not mint authority.                              |
| `browser_source.rs` / `browser_playback.rs` | Pin one browser document and read its permitted playback through that exact account/profile/process/window/tab/document identity. No discovery can replace a captured source.    |
| `display_composite.rs`                      | Combines independently authorized windows on black and proves whether every pixel of a crop belongs to exactly one owner.                                                        |
| `source_meta.rs`                            | Applies ownership, current authorization, sanitization, redaction and source-link preferences. Internal video classification stays separate from optional persisted links/times. |
| `clip.rs` / `circle.rs` / `study.rs`        | Consume that source proof for the exact saved crop or whole-frame request. They refuse transport if the required permission/document proof fails.                                |
| `screen/clip_preview.rs`                    | Shared Windows/Mac compare-and-take for the displayed preview nonce. Native revisions and renderer generations isolate asynchronous replacement and cancellation.                |

The exact supported integrations and preserved boundaries are in
[the final feasibility ledger](MAC_FINAL_FEASIBILITY.md).

## What neb is

The current product and the future direction have different scopes. The shared study app and
native desktop tools are implemented; team spaces/work cards, shared live sessions and a complete
offline model/router system are not. Cached notebook data and native OCR do not make cloud tutor
answers or speech work offline. See [the implementation audit](PRODUCT_DIRECTION_REVIEW.md)
for the full three-pillar roadmap and the distinction between code, tests and installed acceptance.

An AI tutor for students, in two parts:

- **The notebook** (web app): the student writes by hand and talks. The tutor stays quiet until
  it's needed, then answers out loud and writes on the page in animated ink. It checks work,
  builds a course from the student's PDF, and tracks progress with spaced review.
- **Screen Coach** (desktop app, Windows and macOS): the student uses the platform's voice shortcut, circles an eligible source on
  screen and asks. neb explains it, step by step, drawing on top of the screen. What's useful
  gets saved into the notebook.

## The pieces

```
                 ┌──────────────── myneb.si (separate repo: neb_web) ───────────────┐
                 │  marketing site, waitlist, /download                              │
                 └───────────────────────────────┬──────────────────────────────────┘
                                                 │ "Get neb" / "Sign in"
                                                 ▼
 ┌──────────────┐   pages + /api/*   ┌──────────────────────────────┐   X-Internal-Secret  ┌──────────────────┐
 │ Browser      │ ─────────────────► │  frontend/ (Next.js 16)      │ ───────────────────► │ backend/ (FastAPI│
 │ (notebook)   │                    │  app.myneb.si on Vercel      │                      │ on Render)       │
 └──────────────┘                    │                              │                      │ SymPy, PDFs,     │
 ┌──────────────┐  Bearer mewdt_…    │  • Clerk sign-in             │                      │ quota, devices   │
 │ desktop/     │ ─────────────────► │  • calls Gemini + ElevenLabs │                      └────────┬─────────┘
 │ (Tauri, Rust)│  (device token)    │  • question gate, limits     │                               │ secret key
 │ Screen Coach │ ◄── shows the ──── │  • Upstash Redis (limits)    │                               ▼
 └──────────────┘    web app inside  └──────────────┬───────────────┘                      ┌──────────────────┐
                                                    │ the user's own Clerk token (RLS)     │ Supabase Postgres│
                                                    └─────────────────────────────────────►│ (+ storage)      │
                                                                                           └──────────────────┘
```

**The rules that hold it together:**

- **Keys stay on servers.** The browser and the desktop app only talk to the Next.js server.
  Only Next.js holds the Gemini and ElevenLabs keys. Browsers get single-use, 15-minute speech
  tokens. A secret scan (`pnpm scan:secrets`) fails the build if a key ends up in anything that
  ships.
- **Next.js → FastAPI** uses a shared secret (`INTERNAL_API_SECRET`, sent as
  `X-Internal-Secret`). FastAPI never takes requests from users directly.
- **Supabase is reached with the signed-in user's own Clerk token,** so row-level security (RLS)
  decides what each user can read and write. The service key (`SUPABASE_SECRET_KEY`) is
  server-only and used for a few things that have no user session: desktop device tokens,
  quotas, and course ingestion.
- **Clerk** is identity. A user's id is the token's `sub` claim (`user_…`), and every table
  keys rows on it.
- **The desktop app** signs in through the browser (PKCE and a `neb://` link), then holds an
  opaque device token (`mewdt_…`). The token is stored in Windows Credential Manager or the Mac login Keychain and checked
  on every request. See [DESKTOP_API.md](DESKTOP_API.md).

## Folders

| Folder                                       | What it is                                                                                                                                                                    |
| -------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`frontend/`](../frontend)                   | The web app: Next.js 16, React 19, TypeScript. Pages **and** the server API (`src/app/api`). Deployed to Vercel.                                                              |
| [`backend/`](../backend)                     | FastAPI (Python 3.12, managed with `uv`). Maths checks (SymPy), PDF ingestion and lessons, notes search, the question quota, desktop devices. Deployed to Render with Docker. |
| [`backend/supabase/`](../backend/supabase)   | The database: Postgres migrations (in order, never edited once applied) and Vitest suites that attack the RLS policies.                                                       |
| [`packages/shared/`](../packages/shared)     | `@mew/shared`: zod schemas, prompts and pure logic shared by the web app, the server and tests. Shared shapes go here, so the client and server agree.                        |
| [`packages/ink/`](../packages/ink)           | `@mew/ink`: framework-free ink, covering line segmentation, undo, and the tutor's handwriting animation.                                                                      |
| [`desktop/`](../desktop)                     | One Windows/Mac Tauri 2 project: Rust, Mac Swift helpers and small overlay pages. Screen Coach lives here. See [desktop/README.md](../desktop/README.md).                     |
| [`ml/`](../ml)                               | Training "Mew v2", a small gate model run in the browser, from labelled decisions. Optional, and has heavy dependencies.                                                      |
| [`loadtest/`](../loadtest)                   | k6 load test for the question limits.                                                                                                                                         |
| [`scripts/`](../scripts)                     | Repo tools: secret scan, design tokens and glyphs, staging helpers, the notify-email export.                                                                                  |
| [`design/u/`](../design/u)                   | The UI design boards that the U series implements.                                                                                                                            |
| [`docs/`](.)                                 | Specs, decisions and guides (listed at the end).                                                                                                                              |
| [`.github/workflows/`](../.github/workflows) | CI: format, lint, types and tests on every push (Ubuntu), plus model evals.                                                                                                   |

### Inside `frontend/src`

| Path                  | What's there                                                                                                                                                                                                                        |
| --------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `app/(site)/`         | Public pages: home, sign-in, sign-up, status, and the desktop finish page.                                                                                                                                                          |
| `app/(app)/`          | Signed-in pages: `desk` (home), `notebook`, `courses`, `review`, `settings`, `teach`, `desktop/authorize` (where the desktop app connects), and `dev` (UI previews).                                                                |
| `app/api/`            | The server API: tutor, voice (`stt`, `tts`), `screen/*` (the desktop app's questions), `devices/*` (desktop sign-in), notebooks, courses, quiz, quota, `webhooks/clerk`, and more.                                                  |
| `features/`           | UI by feature: `notebook`, `page` (the canvas), `tutor`, `voice`, `quiz`, `courses`, `moments`, `desk`, `desktop`, `quota`, `settings`, and so on.                                                                                  |
| `server/`             | Server-only code: `gemini.ts`, `elevenlabs.ts`, `question-gate.ts` (every AI question passes it), `limits.ts` and `rate-limit.ts`, `env.ts` (the checked environment), `csp.ts`, `fake-model.ts` (previews only), `device-auth.ts`. |
| `components/`, `lib/` | Shared UI parts and client helpers.                                                                                                                                                                                                 |
| `proxy.ts`            | Runs on every request: Clerk auth, which routes are public, and the CSP.                                                                                                                                                            |

Tests sit next to the code (`*.test.ts`, Vitest). Browser tests are in `frontend/e2e/`
(Playwright) and the launch journey in `frontend/e2e-journey/`.

### Inside `backend/src/mew_api`

| Path                          | What's there                                                                                        |
| ----------------------------- | --------------------------------------------------------------------------------------------------- |
| `main.py`                     | Builds the app (`create_app`), including middleware and trusted hosts.                              |
| `config.py`                   | Settings from the environment and the repo-root `.env.local`. It's strict in production.            |
| `deps.py`, `auth.py`          | The internal-secret check, and Clerk token checks for user calls.                                   |
| `routes/`                     | One file per area: `check`, `courses`, `notes`, `devices`, `quota`, `learner`, `pdfs`, `moments`, … |
| `checker/`                    | SymPy maths checking, run in worker processes.                                                      |
| `courses/`, `pdfs/`, `notes/` | PDF ingestion, lessons, notes search (embeddings plus full-text).                                   |
| `quota/`                      | Reserve, refund and finish for the 8 free questions, through Postgres functions.                    |
| `devices/`                    | Desktop sign-in codes and device tokens.                                                            |
| `supabase_rest.py`            | A small PostgREST client.                                                                           |

### Inside `desktop/`

| Path                            | What's there                                                                                                                             |
| ------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `src-tauri/src/lib.rs`          | App start: the main window (it shows the web app), the tray, hotkeys, deep links and the updater.                                        |
| `src-tauri/src/screen/`         | Screen Coach. Shared logic (geometry, protocol, marks, ink planning) with OS-specific Windows and macOS adapters.                        |
| `src-tauri/src/screen/win/`     | All Win32/WinRT calls: capture, OCR, input, credentials, HTTP, crypto, UI Automation. Each `unsafe` call is wrapped in a small function. |
| `src-tauri/src/screen/mac/`     | Mac capture, privacy proofs, native windows, settings, app input, source/IDE companions, media and account integration.                  |
| `src-tauri/src/screen/privacy/` | What's never captured or sent: password fields, private windows, blocklisted apps, redaction.                                            |
| `overlay-src/`                  | TypeScript for the overlay windows (ink, draw, pointer, notes panel), bundled into `shell/gen/`.                                         |
| `shell/`                        | The overlays' HTML and CSS, plus the generated JS.                                                                                       |

## Where it runs

| What                   | Where                                                        | Notes                                                                                                   |
| ---------------------- | ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------- |
| Website                | Vercel project `neb-web` → myneb.si                          | Separate repo `neb_web`. `LAUNCH_MODE` switches it between waitlist and open.                           |
| Web app                | Vercel project `neb-app` → app.myneb.si at launch            | Only previews exist so far (branch `feat/launch-limits`).                                               |
| API                    | Render (Docker, `backend/`)                                  | Test copy: service `mew`. Production comes from [render.yaml](../render.yaml) at launch.                |
| Database               | Supabase                                                     | Production `gvwynloprjomqqovpoem`. Test copy `qnhfzevygmlgfrbavswq`, in the separate `neb-staging` org. |
| Rate limits, daily cap | Upstash Redis                                                | Separate databases for test and production. Without Redis it falls back to memory.                      |
| Identity               | Clerk                                                        | The development instance for now.                                                                       |
| AI                     | Gemini (answers, embeddings), ElevenLabs (speech in and out) | Server-side only. Previews use the fake model.                                                          |
| Email                  | Resend                                                       | Website only: waitlist and "email me the link".                                                         |

Setting up the test copy is in [PREVIEW_SETUP.md](PREVIEW_SETUP.md). Launch steps and limits are
in [LAUNCH_LIMITS.md](LAUNCH_LIMITS.md).

## A question, end to end (desktop)

1. **The student asks.** They hold the keys, circle part of the screen and ask. The desktop app
   captures **only** that window, with violet edges showing while it captures. It covers
   password fields and private windows, then sends a JPEG and the question to
   `POST /api/screen/circle-ask` with its device token.
2. **The question gate** (`server/question-gate.ts`) checks, in order:
   - the kill switch and the daily cap;
   - whether this is a free follow-up;
   - a verified email;
   - the rate limits;
   - then it reserves a question in Postgres. That's 8 free per account **and** per computer,
     reserved atomically.
3. **The answer:** Gemini answers in a strict JSON schema, made of steps, each with speech and
   drawing actions. ElevenLabs speaks it.
4. **Finish or refund:** the reservation is finished if an answer started, or refunded if it
   failed first. The response carries `X-Neb-Questions-Left`.
5. **The overlays** draw the steps on screen, and the entry is saved to the notebook.

## Working here

- **One milestone at a time,** verified before moving on, with a short report. Security comes
  first.
- **Specs are binding.** Each feature series has a spec whose **Decisions** section must be
  followed. [CLAUDE.md](../CLAUDE.md) lists them: Screen Coach (S),
  Notes Check (N), Notebooks (K), the UI overhaul (U).
- **Ask before** adding a paid service or a major dependency. pnpm only installs versions at
  least 14 days old, and blocks install scripts. Don't work around that.
- **Never run local servers with the live keys** in `.env.local`. Use the test copy, or blank
  them (see `scripts/dev-staging.ps1`).
- **`pnpm check`** runs everything CI runs: format, lint, types and tests.

## The docs

| Doc                                                                                                                | Read it for                                              |
| ------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------- |
| [BUILD_BRIEF.md](BUILD_BRIEF.md)                                                                                   | The original product brief                               |
| [HANDOFF.md](HANDOFF.md)                                                                                           | Status, decisions, security invariants, recipes          |
| [FEATURES.md](FEATURES.md), [USAGE.md](USAGE.md)                                                                   | What's built and how to use it                           |
| [SCREEN_COACH.md](SCREEN_COACH.md) (+ S3, S3_2, NOTES_CHECK)                                                       | The desktop tutor                                        |
| [NOTEBOOKS_K.md](NOTEBOOKS_K.md)                                                                                   | Notebook tree, PDFs, drawn explanations, handwriting     |
| [NEB_APP_UI.md](NEB_APP_UI.md)                                                                                     | The UI system ("the desk")                               |
| [DESKTOP_API.md](DESKTOP_API.md), [DESKTOP_RELEASE.md](DESKTOP_RELEASE.md)                                         | The desktop app's API contract, and releasing it         |
| [LAUNCH_LIMITS.md](LAUNCH_LIMITS.md), [LAUNCH_TESTING.md](LAUNCH_TESTING.md), [PREVIEW_SETUP.md](PREVIEW_SETUP.md) | Launch: limits, testing, the test copy                   |
| [MAC_APP.md](MAC_APP.md)                                                                                           | Current Mac architecture, setup and compatibility limits |
