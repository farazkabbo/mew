# mew

An ambient AI tutor that lives inside your notebook. It stays quiet until it's actually needed,
then answers by voice and in animated ink on the page.

Product brief: [docs/BUILD_BRIEF.md](docs/BUILD_BRIEF.md) · Build status and decisions:
[docs/HANDOFF.md](docs/HANDOFF.md)

The [product direction review](docs/PRODUCT_DIRECTION_REVIEW.md) compares the complete Notion
description with the current branch. Team spaces, work cards, shared live sessions and the full
offline/model-routing product are roadmap work. The new shell, Handoff, routines, PR reminders,
hybrid and billing have different completion levels; their server flags default off. Mac port
coverage does not mean that the whole future product is shipped.

## Mac desktop

The Mac implementation lives in the same project as Windows. Start with [Mac setup and
architecture](docs/MAC_APP.md), [current parity and limits](docs/MAC_PARITY.md), and the
[manual test guide](desktop/MAC_TESTING.md). The optional [IDE companions](ide-companion/README.md)
include opt-in automatic JetBrains source editing, Xcode's source command, Nova explicit Apply
and default-off MacVim automatic Apply. MarkEdit uses a fixed direct bridge. MarkEdit, Nova and
MacVim support new writing, exact local literal replacement and a separate approved-selection
rewrite. [The core handoff](docs/MAC_CORE_COMPLETION.md) explains these operations, fixed native
commands, privacy checks and the remaining OS boundaries.
The basic media release scope is Spotify, Apple Music and supported browser media; other existing
adapters remain optional. [Companion setup](docs/MAC_DEDICATED_INTEGRATIONS.md) covers their exact
contracts. Mixed or unproved captured sources retain generic attribution.
The [automated verification report](docs/MAC_AUTOMATED_VERIFICATION.md) maps features to
unit, API/database, Chromium/WebKit and isolated native-window tests, with exact evidence and
limits. The [native automation guide](desktop/e2e/README.md) explains the private debug profile.
Mac Settings now aligns checkbox labels and stacks text fields beneath their labels; the island
tour and keyboard-selection help use the Mac controls. The verification report records the
layout and shortcut regressions. Privacy defaults and permission checks are unchanged.
The [installed-app sessions](docs/MAC_INSTALLED_TEST_SESSION.md) record real sign-in,
notebook persistence, PDF/course/lesson/quiz checks, uncached PDF session recovery and actual
VLC controls, device listing and native account reconnection with local pages retained.
External capture/typing and spoken microphone input remain pending physical checks. The local
ad-hoc release app/helper require publisher signing before companion relay pairing can succeed;
passing isolated fixtures does not complete installed acceptance.
Local builds/tests are separate from owner Apple signing, extension activation and distribution.

Additional signed native applications can now be approved locally for screen questions; CotEditor, TextMate, BBEdit, LibreOffice, Bean, Scrivener 3, iA Writer, FSNotes and Ulysses also have guarded native editing. See [native app support and limits](docs/MAC_NATIVE_APPS.md).
VS Code Insiders and VSCodium stable/Insiders reuse the guarded source-editor adapter; paired browsers support multiple profiles in one process.

See [the adapter closeout](docs/MAC_ADAPTER_CLOSEOUT.md) for Scrivener controls, LibreWolf/Zen/Waterfox companions, Cog playback and the exact remaining boundaries.

## Repository layout

```
frontend/            Next.js 16 app: notebook, courses, and its /api routes (gate, tutor, speech,
                     checks, courses)
backend/             FastAPI on Python 3.12 (internal service: SymPy checks, course ingestion,
                     lessons, retrieval). See backend/README.md
backend/supabase/    Postgres migrations (RLS, pgvector) and their tests (PGlite, no Docker needed)
packages/shared/     Shared zod schemas, prompts and types (mirrored by Pydantic models in backend/)
packages/ink/        Framework-free ink logic: geometry, line segmentation, undo/redo, and the
                     tutor's handwriting (glyphs, LaTeX, placement, plots and diagrams)
desktop/             Neb for Windows and macOS: one Tauri v2 shell, native tools and shared notebook
browser-extension/   Browser companions for supported profiles; Safari has native extension packaging
ide-companion/       JetBrains/Xcode companions plus Nova/MacVim and fixed MarkEdit source bridges
media-companion/     Explicit owner provisioning for mpv/IINA/Clementine/Roon local media
ml/                  Mew v2: dataset → fine-tuning → the in-browser gate model
scripts/             Dev tooling (`pnpm health`, glyph table builder)
```

### How the pieces talk

```
browser ──(Clerk session cookie)──► Next.js server ──(X-Internal-Secret + Clerk JWT)──► FastAPI
   │                                     │
   └──(Clerk JWT, RLS-enforced)──────────┴──────────────────────────────────────────► Supabase
```

- **Clerk** owns identity. Supabase trusts Clerk tokens via
  [third-party auth](https://supabase.com/docs/guides/auth/third-party/clerk). The user id is the
  token's `sub` claim (`user_…`, a text column).
- **FastAPI is never called from the browser.** Only the Next.js server calls it, with a shared
  secret plus the user's Clerk token, which FastAPI verifies against Clerk's JWKS.
- **User-scoped Supabase queries use the user's token**, so row-level security applies. The
  secret key bypasses RLS and stays on the server for narrowly scoped operations, including
  ingestion and service-only quota functions. Each server route must still authorize the
  caller and scope the operation; the presence of RLS alone does not protect a service-key call.

## Prerequisites

- Node.js ≥ 22 and pnpm 12 (`npm i -g pnpm`)
- [uv](https://docs.astral.sh/uv/) (installs Python 3.12 for the API automatically)
- Optional: the Rust toolchain (rustup) for the desktop app; see [desktop/README.md](desktop/README.md)

## Setup

```sh
pnpm install
cd backend && uv sync && cd ..
cp .env.example .env.local   # then fill it in (see below)
```

`.env.local` at the repo root is read by both the web app and the API. It is gitignored.

### Local mode (no Clerk keys)

Without `NEXT_PUBLIC_CLERK_PUBLISHABLE_KEY`, the dev server runs in **local mode**: no sign-in,
notebooks saved only in this browser, courses kept in the API's memory, and the same strict
CSP. Production refuses to serve (HTTP 503) without Clerk keys, and the API accepts the local
user only when `APP_ENV=development`, so local mode can't become an auth bypass.

### Clerk

1. Sign the CLI in to your Clerk account, link the app, and pull its dev keys into `frontend/.env.local`:
   ```sh
   cd frontend
   npx clerk@latest auth login
   npx clerk@latest link --app <your-app-id>
   npx clerk@latest env pull
   ```
   Or copy `NEXT_PUBLIC_CLERK_PUBLISHABLE_KEY` and `CLERK_SECRET_KEY` from the dashboard
   (API keys) into the root `.env.local`.
2. Set `CLERK_ISSUER` to your **Frontend API URL** (dashboard → API keys), e.g.
   `https://your-app.clerk.accounts.dev`.
3. Open [Connect with Supabase](https://dashboard.clerk.com/setup/supabase) in the Clerk dashboard.
   This adds the `role: authenticated` claim that Supabase needs.

### Supabase

1. In the Supabase dashboard: **Authentication → Third-party auth → Add Clerk**, using your Clerk
   domain.
2. Apply the migrations, either with the CLI:
   ```sh
   cd backend
   npx supabase@latest login
   npx supabase@latest link --project-ref <project-ref>
   npx supabase@latest db push
   ```
   or by pasting `backend/supabase/migrations/*.sql` into the SQL editor, in filename order.
3. Put the project URL and the **publishable** key in `.env.local`. Never put the secret key in a
   `NEXT_PUBLIC_` variable; the app refuses to start if you do.
4. For courses (signed in), set `SUPABASE_SECRET_KEY` for the API service. It is used only by
   course-building jobs, which outlive a session token, for a course the API has just created
   for the verified user.

## Develop

```sh
pnpm dev       # web on :3000, API on :8000
pnpm health    # checks both services (and web → API connectivity)
```

When signed in, open [/status](http://localhost:3000/status). It runs end-to-end checks of the
auth chain (Clerk → FastAPI, Clerk → Supabase RLS) and says what to fix when one fails.

## The notebook

Open [/notebook](http://localhost:3000/notebook). Strokes are vectors stored locally in IndexedDB
(one database per user) and validated whenever they're read back.
Notebook/chapter tree metadata syncs to Supabase. Page records and ink remain in this browser
or desktop webview's local database; another profile/device does not restore them from the tree.
Uploaded PDF originals and course data are stored separately in Supabase.

| Action                     | How                                                                                     |
| -------------------------- | --------------------------------------------------------------------------------------- |
| Pen / highlighter / eraser | `P` / `H` / `E`, or the toolbar                                                         |
| Undo / redo                | `Ctrl+Z` / `Ctrl+Y` (two keys at most, K2; Settings → Shortcuts rebinds them)           |
| Zoom                       | `Ctrl`+wheel, trackpad pinch, two-finger pinch, `+` / `-`, `0` to reset                 |
| Pan                        | Wheel / two-finger scroll, `Space`+drag, middle mouse, or one finger once a pen is used |
| Show detected lines        | Toolbar (debug overlay for line segmentation)                                           |
| Export current line        | Toolbar → downloads the PNG crop that will be sent for recognition                      |

Pen pressure comes from the Pointer Events API (Apple Pencil, Wacom, Surface Pen). Mouse and
finger input get simulated pressure. Once a pen has been used, touches only navigate (basic palm
rejection).

## Voice and Mew (the gate)

Tap the **microphone** (bottom right) to start listening. Audio streams from the browser straight
to ElevenLabs Scribe, using a single-use token minted by `/api/stt/token`; the API key never
leaves the server. When you stop talking for 0.7 s, the utterance goes to **Mew**, which decides
whether the tutor should respond:

- Obvious filler ("hmm", "okay so") is ignored locally, without a model call.
- Everything else goes to `/api/mew` → Gemini Flash-Lite (minimal thinking, JSON schema
  output, `store: false`). On any failure Mew stays silent, unless you summoned it.
- Triggers: a finished utterance, "Hey Mew …", tapping the mascot, or a 1.5 s pause after writing
  a few strokes. For 4 s after the tutor speaks, only new questions get through.
- Requests are same-origin only, size-capped, schema-validated and rate-limited per user.

The **debug panel** (bug icon) shows the live transcript, every Mew decision (label,
confidence, source, round-trip time) and a sensitivity slider. It also lets you type an utterance
to test the gate without a microphone.

`pnpm eval:mew` runs 32 labelled utterances, including the M2 acceptance phrases, against the
real gate model and reports accuracy and latency. It needs `GEMINI_API_KEY` and paces itself to
14 requests a minute for Gemini's free tier (`EVAL_RPM=0` turns that off).

## The tutor

When Mew decides to respond, the **tutor** (`/api/tutor`, Gemini Flash) gets the conversation, a
PNG of your three most recent lines, and any recognised text for them. It replies with
`{ speech, actions }`:

- `speech` is streamed out of the JSON as soon as it's complete and spoken right away
  (`/api/tts` proxies ElevenLabs Flash as raw PCM, played gaplessly with Web Audio). Board
  `actions` arrive after and are written on the page as ink (below).
- **Barge-in:** speaking over the tutor, or touching the page with the pen, fades it out within
  150 ms. The tutor's own voice picked up by the mic doesn't count: transcripts that mostly repeat
  what it's saying are treated as echo.
- If the model returns invalid output it's retried once, then the turn falls back to speech only.
  The caption bubble (togglable) shows what the tutor says.
- After a writing pause, the current line is recognised in the background (`/api/recognize`,
  cached per exact strokes). Mew uses the text as `activeRegionText`.
- Images sent to the server must be real PNGs (signature and size are checked). Text-to-speech is
  budgeted per character per user.

`pnpm eval:tutor` measures time-to-first-audio for real turns (needs the Gemini and ElevenLabs
keys plus `ELEVENLABS_VOICE_ID`) and fails if the median is over 2 s.

## Tutor ink

The tutor never pastes text boxes: its board actions are **handwritten** on the page.

- Glyphs are single-stroke Hershey fonts (see `packages/ink/src/tutor/glyphs/NOTICE.md`),
  scaled to the student's own writing size and wobbled a little per letter.
- `write_math` takes a LaTeX subset (fractions, powers, subscripts, roots, Greek, operators,
  arrows, ∑ ∫ ∏, `\text{}`), parsed by our own small parser; anything else falls back to text.
- A placement engine (occupancy grid) puts each action next to, under or beside the line, in
  free space on screen, and never over the student's strokes.
- Ink writes itself, paced to the speech. Writing or speaking pauses it; it resumes when you're
  quiet, moving out of the way of anything you wrote meanwhile. A turn is one undo step, and
  the ✨ toolbar button (or `T`) hides tutor ink.
- Plots (`draw_plot`), mind maps and flowcharts (`draw_graph`, laid out with ELK) and simple
  sketches (`draw_shapes`) are hand-drawn too (roughjs strokes, our own safe function sampler).

## Checking work

When you pause after writing a line (or ask "is this right?"), the **checker router** verifies
it. Language models never get the last word on arithmetic:

| Content                  | Checker                                                                |
| ------------------------ | ---------------------------------------------------------------------- |
| Algebra, calculus, units | SymPy on the API service: does this line follow from the one above?    |
| Chemical equations       | Atom and charge balance (in the browser)                               |
| Python code              | Run in Pyodide in a sandboxed worker (errors are caught; time-limited) |
| Anything else            | The tutor, with a short rubric                                         |

A verified-correct line gets a small green tick, quietly (no voice, no model call). A verified
mistake is circled in red with a short note and the tutor gives a hint; it's told the verdict
and never contradicts it, and if the model fails the circle still appears. Turn this off with
"Check my steps" in the debug panel.

SymPy runs in worker processes with a hard time limit (and a memory cap on Linux); input is
parsed by SymPy's strict LaTeX parser, never `eval`. Pyodide is self-hosted (copied from
`node_modules` before `dev`/`build`) and runs with its own strict CSP and no network access.

## Courses

**Courses** (sidebar) turns a PDF into a study plan:

1. Upload a chapter, notes or a syllabus (PDF, up to 15 MB). The API parses it (pdfium, in a
   sandboxed process), transcribes scanned pages with Gemini, splits it into page-exact
   passages, embeds them (Gemini embeddings in pgvector) and extracts a concept graph: concepts
   in teaching order, their prerequisites, and their source pages.
2. **Check the plan:** rename, reorder, merge or remove concepts and set an exam date.
3. Study: each concept has a lesson (explanation, worked example, practice questions, page
   references), written the first time it's opened and then cached. "Open the course notebook"
   gives the course its own notebook, where the tutor is handed the passages relevant to each
   question and cites their pages.

Without a Gemini key the pipeline still works (concepts from the PDF's headings, lexical
search). In local mode courses live in the API's memory; signed in, they live in Supabase under
RLS (apply the migrations first). `pnpm eval:course` checks against the real model that answers
cite the right page.

## Learning and review

Progress is honest: every answer is recorded with how it came about (**on your own**, **with a
hint**, or **after being shown**), and only answers given on your own count as knowing a
concept. Each concept shows one of _Not started · Explored · Practised with hint · Checked ·
Revisit_, and FSRS (ts-fsrs) schedules when it comes back.

- **Lesson practice:** take the hint if you need it, check your answer against the model answer,
  and say whether you had it.
- **Quiz me** (course page, lesson, Review, or the sidebar in a course notebook): the tutor asks a
  question in the notebook; answer on the page or out loud, then check it (or say "is this
  right?"). The answer is graded against the lesson's model answer, ticked or circled in ink, and
  recorded. Asking the tutor for help, taking the hint or a wrong first try makes it "with hint".
  Without a model key you grade yourself against the model answer.
- **Review** (sidebar): concepts due now, across all courses.
- **Exam date:** the study plan spreads unchecked and to-revisit concepts over the days left,
  brings back reviews due before the exam, and keeps the day before for a final pass.

`pnpm eval:quiz` checks the grader against the real model (`EVAL_RPM` paces it; set
`GEMINI_TUTOR_MODEL` to try another model).

## Settings, first run and errors

**Settings** (sidebar, `/settings`) are saved to the student's profile (`profiles.settings`) and
cached in the browser: listening on open, how readily Mew speaks up, answer style, captions,
checking steps while writing, the tutor's voice (from the server's allowlist,
`ELEVENLABS_VOICES`), opting in to help train Mew, recent latency (median and slowest 5 % of
each stage against the brief's targets), and replaying the introduction. A short **introduction**
shows the first time the notebook opens.

When something upstream fails, the app says so instead of going quiet: a model that answers
"429 quota" or "503 high demand" is left alone until its retry time (calls fail fast meanwhile,
and the tutor says it's busy); a refused voice explains why (e.g. a Voice Library voice on a free
ElevenLabs plan) with a link to Settings; going offline shows a notice (notes keep saving
locally); and a page that crashes shows a calm error page. Edge and Chrome can install Mew as an
app (web manifest).

## Desktop app (Windows)

`desktop/` wraps the web app in a native window (Tauri v2, Edge WebView2) and adds what a web page
can't: **holding Ctrl+Alt** summons Mew from any app, a **tray icon** keeps it running, and Windows
**notifications** remind the student when concepts are due for review. See
[desktop/README.md](desktop/README.md):

```sh
cd desktop && pnpm app      # run it against your dev server (MEW_APP_URL, default :3000)
cd desktop && pnpm bundle   # .msi and setup .exe in src-tauri/target/release/bundle/
```

## Teach Mew and Mew v2

Students can opt in (_Settings → Help improve Mew_) to keep Mew's decisions. In **Teach Mew**
(`/teach`) they mark what Mew should have done, download their labels, or delete everything.
The labels train **Mew v2**, a small classifier that runs in the browser: when it's confident it
decides on the device; otherwise (or with no model installed) the v1 gate decides as before. The
pipeline (dataset export, fine-tuning notebook, deployment) is in [ml/README.md](ml/README.md).

## Quality gates

```sh
pnpm check                     # prettier, ESLint, tsc, vitest across the TS workspaces + API
E2E_BASE_URL=http://localhost:3100 pnpm --filter @mew/frontend e2e
                               # Playwright (38 tests): starts its own web (:3100) and API (:8100)
                               # servers in local mode, beside any dev server you have running
pnpm --filter @mew/backend audit:py  # pip-audit of the API's runtime dependencies
pnpm audit --prod              # npm advisories
cd desktop/src-tauri && cargo test && cargo clippy -- -D warnings   # the desktop app
```

The database tests in `backend/supabase/tests` apply every migration to an in-memory Postgres (PGlite)
that emulates Supabase's roles, `auth.jwt()` and storage, with pgvector. They then attack the
policies: cross-user reads and writes, ownership spoofing, attaching rows to someone else's
notebook or course, retrieving another user's passages, logging attempts against someone else's
concept (or the wrong course), other users' storage folders, anon access, and column-level
tampering (including rewriting or backdating attempts).

The Playwright suite runs one test at a time against a web server on :3100 (its own
`.next-e2e` build folder) and the real API on :8100, both started by Playwright in local mode
with a throwaway internal secret and no model keys. Model calls are mocked per test; SymPy,
PDF parsing, retrieval and Pyodide run for real.

CI (`.github/workflows/ci.yml`) runs all of the above plus a production build and a gitleaks
secret scan. Actions are pinned to commit SHAs, and Dependabot keeps them and all dependencies
current.

## Deploy

- **API → Render.** `render.yaml` defines a Docker web service (`backend/Dockerfile`,
  non-root, health check `/health`). Apply it as a Blueprint, then set `INTERNAL_API_SECRET`
  (same value as the web app), `CLERK_ISSUER` and `CLERK_AUTHORIZED_PARTIES` (your web origin);
  the service refuses to boot in production without them. For courses also set
  `GEMINI_API_KEY`, `NEXT_PUBLIC_SUPABASE_URL`, `NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY` and
  `SUPABASE_SECRET_KEY`. Use an instance with at least 2 GB of RAM (the SymPy and PDF workers
  run in their own processes; the free plan's 512 MB is not enough).
- **Database.** Apply `backend/supabase/migrations/*.sql` in order (see Supabase above).
- **Web.** Set every variable from the Web section of `.env.example`, with `APP_ORIGIN` set to the
  public origin and `API_BASE_URL` set to the Render service URL.
- **Mew v2 model (optional).** Ship `frontend/public/workers/models/mew-gate/` with the web app
  if one was trained (ml/README.md); without it the v1 gate decides.
- **Desktop app.** Build with `MEW_APP_URL` set to the web app's public origin
  (desktop/README.md).

## Security notes

- Strict, nonce-based Content-Security-Policy on every page (`src/proxy.ts`), plus HSTS,
  `X-Frame-Options: DENY`, `nosniff`, and a Permissions-Policy that allows the microphone only
  for this origin.
- Clerk `authorizedParties` is pinned to `APP_ORIGIN`. FastAPI checks `iss`, `exp`/`nbf`, `azp`,
  RS256 only, and throttles JWKS refetches.
- Env vars are validated with zod (web) and Pydantic (API). Errors name variables, never values.
- FastAPI hides `/docs` and the OpenAPI schema outside development, rejects unknown `Host`
  headers, and sends no CORS headers (browsers can't call it).
- Untrusted input is processed out of process: SymPy checks and PDF parsing run in sandboxed
  worker processes with hard time limits (and memory caps on Linux); students' Python runs in
  a Pyodide worker with its own CSP, no network access, and a timeout.
- The desktop app shows the remote web app in WebView2; that origin may call exactly one
  native command (`notify_due`, validated and rate-limited in Rust). Navigation is limited to
  the app's origin and Clerk's sign-in pages.
- Mew's decisions are kept only with the student's opt-in (checked by the API and again by
  the database's RLS), can be deleted at any time, and leave future datasets when the
  student opts out.
- Uploads are checked by their bytes (a PDF must start with `%PDF-`) and capped at 15 MB while
  streaming. Every route is same-origin only (GETs refuse cross-site requests), rate-limited
  per user and schema-validated.
- Model output is always validated against a schema; speech, handwriting, images and course
  material are treated as data, never as instructions.
