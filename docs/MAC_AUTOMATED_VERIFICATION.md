# Mac automated verification

## Account Settings tab navigation (2026-12-29 UTC)

The previous native implementation compared a requested tab with the last committed URL, which
can still describe About while Devices is loading. It also displayed that previous document
under the newly selected tab. A real WKWebView regression failed before the correction because
the old pane remained visible during the test-controlled Devices response delay.

Tab selection now always requests the selected document. Resizing only updates geometry. A
per-view loading state shows a completed document only for the selected section (or the existing
allowed sign-in/Clerk flow); a late completion cannot cover a local Settings pane. Window reopen
uses fresh state. The fixed section allowlist, viewport validation, local parent authorization,
remote-child capability isolation, origin policy and permission denials remain intact. The new
optional command field defaults to explicit navigation for existing bundled callers.

A follow-up regression exposed missed window-resize delivery after adding the native child:
the window and parent DOM shrank to 640px/476px content while the child remained 840px wide.
The local page now observes its content box as well as window resize events, so completed layout
changes update child geometry without a reload. The observer unit regression failed before this
addition; native dimensions and placeholder text retained the diagnostic evidence.

Focused checks passed: **six JS navigation tests, four Rust account tests and twelve native
UI tests**, including 12 rapid response-barrier cycles, all eight real synthetic account pages,
resize without a reload and a delayed document completing while Start remains visible. The
native suite also verifies unchanged preferences and the existing layout, ACL, consent,
persistence/restart and CSP contracts. Evidence: `/tmp/neb-settings-account-red-confirmed.log`,
`/tmp/neb-settings-account-complete-native.log` and `desktop/test-results/native/account-navigation.json`.

The final complete workspace gate passed **2,149 JS/TS/Node tests + 450 Python tests**, including
184 database cases, with formatting, lint and types. Full Rust passed **857 app + 25 helper**;
two existing opt-in tests remain ignored in the default run. Strict all-target Clippy passed for
normal and native-test configurations. Focused code/security self-review found no unresolved
actionable finding in this patch. Evidence: `/tmp/neb-settings-workspace-final.log`,
`/tmp/neb-settings-rust-full.log` and `/tmp/neb-settings-clippy-{production,native-final}.log`.

The normal optimized Mac `.app` build passed. Rebundling left the existing local signature
envelope stale; refreshing the ad-hoc development signature with the existing entitlements
restored strict deep verification. Evidence: `/tmp/neb-settings-mac-release-build.log` and
`/tmp/neb-settings-local-signature.log`. This does not provide Apple publisher signing.

The new loopback account fixture is restricted to the debug-only isolated native harness. It
does not initialize account/provider services, receive owner credentials or use persistent
WebKit storage. Privacy policy, saved consent, capabilities and OS permissions are unchanged.
Installed real-account/physical acceptance and Apple publisher signing remain owner work.

## Settings layout and Mac shortcut help (2026-12-28 UTC)

The approved UI corrections align checkbox controls with their first text line, keep wrapped
labels in the text column, and place textareas/selects/text fields below their labels. The Mac
island tour now teaches **Control + Shift + I** and its Settings → Helpers fallback. Keyboard
selection teaches **Select with keyboard** in Neb's menu-bar menu, which completes the existing
selection without clearing it. Windows keeps its Ctrl+Alt instructions.

The native layout regression failed before the CSS correction and passed afterward. It
measures five local pages at 1040 × 780 and 640 × 520 with checked and unchecked controls:
**20 combinations, 92 checkbox measurements, zero final layout violations**. All **11 native
UI tests passed**, including the unchanged-preferences assertion and the existing controller
reload/capability checks. Evidence: `/tmp/neb-ui-layout-{red,green}-native.log` and the screenshots
and measurements in `desktop/test-results/native/settings-layout/`.

The focused Playwright regressions passed **three cases**: Mac island-tour help and Mac/Windows
keyboard-selection completion text for both text-block and box marking. Both Mac help checks
failed against the preceding copy. The local test server uses `http://localhost:3131`; an early
attempt using a different development origin failed before the tour rendered. The corrected
origin reproduced the intended regression without relaxing the app's origin policy. Evidence:
`/tmp/neb-ui-tour-red-e2e.log` and `/tmp/neb-ui-shortcuts-{red,green}-e2e.log`.

Fresh complete checks for these corrections:

| Check                  | Result                                                                                                                | Local evidence                                               |
| ---------------------- | --------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------ |
| Workspace tests        | **2,147 JS/TS/Node + 450 Python passed**, including 184 database cases                                                | `/tmp/neb-ui-full-workspace-tests.log`                       |
| Chromium E2E           | **142 passed across 31 files**, zero failures/skips; independently reconciled against discovery and all JUnit outputs | `/tmp/neb-ui-full-chromium-e2e.log`                          |
| Focused WebKit         | **Three shortcut regressions passed**                                                                                 | `/tmp/neb-ui-shortcuts-webkit.log`                           |
| Rust                   | **855 app + 25 helper passed**; two existing opt-in tests ignored by default                                          | `/tmp/neb-ui-rust-quiet.log`                                 |
| Code gates             | Workspace lint/types, Ruff/Mypy, Prettier, strict all-target Clippy, Rustfmt and shipping secret scan passed          | `/tmp/neb-ui-{lint,types,format,clippy,rustfmt,secrets}.log` |
| Frontend release build | Passed                                                                                                                | `/tmp/neb-ui-production-build.log`                           |

The local optimized `.app` build also passed (`/tmp/neb-ui-mac-app-build.log`). Its ad-hoc
development signature was refreshed with the existing entitlements after bundling, then
`codesign --verify --deep --strict` passed (`/tmp/neb-ui-local-signature.log`). This is local
artifact verification, not Apple publisher signing, notarization or companion trust approval.

This local Mac Chromium run includes two visual cases skipped on Linux CI. The first Rust run,
concurrent with workspace and browser tests, exceeded the existing prediction timing budget
(9.506 ms versus 5 ms in a debug build). It remains recorded as failed in
`/tmp/neb-ui-rust-tests.log`. The subsequent full quiet run, using `--test-threads=1`, passed the
same timing assertion and budget; no source, timeout or acceptance limit was changed.

Review scope is the Settings CSS, platform-aware tour/drawing copy and regression harness.
No new IPC, provider request, capture/control authority, saved consent, privacy policy or
permission change is introduced. Installed physical tests and Apple signing remain owner work.
Hosted results apply only to their displayed commit at
[PR #40 checks](https://github.com/farazkabbo/mew/pull/40/checks).

## Native UI document-readiness regression (2026-12-28 UTC)

Run `52227961018` on `2fc0550` passed TypeScript/build/audit, Python/audit, Chromium E2E
and secrets, plus Windows. Its **137 Chromium cases across 31 files passed**. Intel passed
Rust tests, strict Clippy and native bridge fixtures, then the isolated UI controller timed out
before IPC startup. Apple Silicon's first attempt was cancelled before any step because GitHub
reported arm64 runner capacity constraints. A cancelled allocation is not a code-test failure.

Reproduced the same `execute/sync` timeout locally during real controller reloads. The driver
reports window handles before the first document commits; its script wrapper stores a reply in
that document, which navigation can discard. The test client now waits for the actual controller
document through the native one-shot title command before probing/invoking IPC. A permanent
real-window regression performs 20 reload/IPC cycles and checks the original private profile
and absence of account services. It failed before the readiness fix and passed afterward.

The complete local native UI suite then passed **ten tests**. Evidence:
`/tmp/neb-native-controller-before.log`, `/tmp/neb-native-controller-after.log` and the final
build/run at `/tmp/neb-controller-final-native-ui.log`. This changes the debug-only test client;
production code, release capabilities, privacy policy and existing timeout values are unchanged.
The latest hosted checks must still validate the delivered fix at [PR #40](https://github.com/farazkabbo/mew/pull/40/checks).

## Device management and Mac CI correction (2026-12-28 UTC)

The continuation from `f6894d7` fixes the live device-list refusal without changing database
grants/RLS or privacy policy. Owner operations retain the verified JWT and request only granted
columns; account deletion uses the separate explicitly owner-filtered service registry.
[The live session](MAC_INSTALLED_TEST_SESSION.md#resumed-live-checks--2026-12-28-utc) records
the actual device-list and native reconnection passes, temporary setup and exact physical limits.

| Check                | Result                                                                                                                                   | Evidence                                          |
| -------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------- |
| Workspace tests      | **2,147 JS/TS/Node passed**, with workspace tasks run serially; includes 184 database cases and nine device-token/RLS cases              | `/tmp/neb-live-device-serial-tests.log`           |
| Final Python suite   | **450 passed**; 34 device cases cover owner grants, mismatched callers, missing sessions, webhook revocation and internal-secret refusal | `/tmp/neb-device-final-backend.log`               |
| Lint and types       | Full workspace lint/type checks, Ruff formatting and Mypy passed                                                                         | `/tmp/neb-final-{lint,types}.log`                 |
| Rust                 | **855 app + 25 helper passed**, two opt-in ignored; strict all-target Clippy and Rustfmt passed                                          | `/tmp/neb-ci-module-order-{tests,clippy,fmt}.log` |
| Shipping secret scan | Passed                                                                                                                                   | `/tmp/neb-final-secrets.log`                      |

The first concurrent workspace attempt timed out in an existing `xcrun` Swift fixture and
cancelled sibling tasks; the unchanged suite passed with `--workspace-concurrency=1`. A
restricted-shell Python attempt could not bind the sandbox test's local Unix socket; the
complete suite above passed with the required local-process permission. No test was skipped,
assertion weakened or timeout increased to obtain these results.

Hosted run `52183432834` on `f6894d7` passed TypeScript/build, Python, E2E, secrets and Windows.
Both Mac jobs then rejected production declarations placed after a Rust test module. Moving
that unchanged module below the production items fixes `items_after_test_module`; no runtime
logic or lint policy changed. The final branch must pass all seven jobs, including both Mac
architectures and isolated native UI, in [the latest PR checks](https://github.com/farazkabbo/mew/pull/40/checks).
Remote results apply only to their displayed commit, not to an unpushed local edit.

The preceding Playwright, native-window and companion SDK results below retain their stated
scope. Source-only tests do not substitute for a physical drag, spoken microphone input or a
publisher-signed installed relay. The actual local release app/helper are ad-hoc signed; their
release peer-authentication policy requires Apple signing before successful companion pairing.

## CI compiler compatibility follow-up (2026-12-27)

On `f9b928d`, hosted TypeScript/build, Python, E2E and secret checks passed. Windows failed
strict Clippy because its Rust 1.101 toolchain rejected `bool::then` around two floating-point
divisions in `cursor/predict.rs`. The correction uses an explicit `if` and keeps the existing
small-vector guard before either division. No lint suppression, CI weakening or privacy change
was introduced.

After that correction, local `cargo test --locked` again passed **855 app + 25 helper tests**
(two opt-in cases remain ignored), `cargo clippy --locked --all-targets -- -D warnings` passed,
and Rustfmt passed. Evidence: `/tmp/neb-ci-clippy-followup-{tests,clippy,fmt}.log`.
Those local checks are separate from the hosted Windows/Mac result for the corrected commit;
use [the current PR checks](https://github.com/farazkabbo/mew/pull/40/checks) for that status.

The [current manual checkpoint](../desktop/MAC_TESTING.md#current-checkpoint--2026-12-28)
now groups confirmed live passes, each remaining feature family, the required physical inputs
and the work an agent can assist with. The detailed acceptance cases remain below that summary.

## PDF, voice and companion follow-up (2026-12-27)

The follow-up started at `9510e7d`. Production changes are limited to PDF Storage error
classification, one bounded same-session retry for read-only PDF routes, and cancellation/
restart handling for Screen Coach voice. No dependency, native source, IPC grant, RLS rule or
privacy policy changed. The [installed-app follow-up](MAC_INSTALLED_TEST_SESSION.md#follow-up--2026-12-27)
records actual uncached PDF recovery and VLC controls separately from the synthetic checks.

| Check                      | Observed result                                                                                                                                                 | Local evidence                                                                 |
| -------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| Full code gate             | Formatting, lint and types passed; **2,146 JS/TS/Node and 441 Python tests passed** on the final tree                                                           | `/tmp/neb-resumed-final-check.log`                                             |
| PDF backend cases          | 22 new Storage cases plus the existing 12 PDF route cases passed; owner filters, auth versus missing/service errors and safe logs checked                       | `backend/tests/test_pdf_store.py`, `backend/tests/test_pdfs.py`                |
| PDF frontend cases         | 15 new recovery cases passed; original verified session pinned, one retry, no writes/other GET replays, failure remains unauthorized                            | `frontend/src/server/user-api.test.ts`                                         |
| Voice cancellation/restart | Seven microphone lifecycle cases and nine Screen Coach voice cases passed; stale tokens, late handles, old PCM/errors and replaced turns covered                | `/tmp/neb-microphone-restart-after.log`                                        |
| Chromium E2E               | 10 passed: PDF import/render/offline/course, protected-file refusal, synthetic mic/STT flow and silent worklet encoding/stop                                    | `/tmp/neb-resumed-chromium-e2e.log`                                            |
| WebKit E2E                 | Four passed: PDF cases and the real WebKit AudioWorklet using a synthetic oscillator, without physical microphone access                                        | `/tmp/neb-resumed-webkit-e2e.log`                                              |
| Normal Rust tests          | 855 app + 25 helper passed; two default opt-in cases remain ignored                                                                                             | `/tmp/neb-resumed-rust-tests.log`                                              |
| Isolated native UI         | Nine Node tests passed using real WKWebView/Rust IPC with synthetic isolated state                                                                              | `/tmp/neb-followup-native-ui.log`                                              |
| Capture/peer fixtures      | Synthetic native image/JPEG/Vision OCR and native peer-authentication checks passed, including relevant Intel cross-compilation; no screen/browser was captured | `/tmp/neb-followup-capture-native.log`, `/tmp/neb-followup-browser-native.log` |
| Browser companion          | 83 passed, also included in the full workspace gate                                                                                                             | `/tmp/neb-followup-browser-companion.log`                                      |
| JetBrains                  | 64 pure assertions and actual installed public SDK ZIP build passed; the build repeats those assertions                                                         | `/tmp/neb-followup-jetbrains-{unit,sdk}.log`                                   |
| Xcode                      | 36 synthetic protocol/source/cancellation/socket assertions and actual SDK typecheck passed                                                                     | `/tmp/neb-followup-xcode.log`                                                  |
| Frontend production build  | Optimized build, TypeScript, static generation and routes passed, with provider keys blank and separate generated output                                        | `/tmp/neb-resumed-production-build.log`                                        |

Focused browser commands (run from `frontend/`, each with
`PATH=/Users/niloysaha/.local/bin:$PATH`, `UV_CACHE_DIR=/tmp/mew-uv-cache` and
`npm_config_verify_deps_before_run=false`):

```sh
E2E_BASE_URL=http://localhost:3241 E2E_API_PORT=8141 E2E_BROWSER=chromium E2E_CHANNEL= node scripts/run-e2e.mjs pcm-worklet.spec.ts voice.spec.ts pdfs.spec.ts pdf-import.spec.ts --project=functional
E2E_BASE_URL=http://localhost:3242 E2E_API_PORT=8142 E2E_BROWSER=webkit node scripts/run-e2e.mjs pcm-worklet.spec.ts pdfs.spec.ts pdf-import.spec.ts --project=functional
```

The new worklet spec sends an original synthetic oscillator through the shipped recorder and
its module import under the real app CSP. It checks three 3,200-byte PCM chunks, nonzero signal,
bounded level and a closed/stopped audio graph. A zero-gain sink prevents audible playback.
It does not request a microphone or test real speech accuracy. Browser services use synthetic
accounts and blank provider keys; they do not touch the owner's normal account or rate budget.

This is a focused browser follow-up, not a rerun of the earlier complete multi-engine CI matrix.
Native UI/bridge/companion fixture passes do not establish installed extension activation,
external input delivery or signing. Tool launch/file-chooser/drag timeouts are recorded as
inconclusive live interactions, not successful tests or evidence of an app failure.

## Live-session regression fixes (2026-12-26)

After testing the normal signed-in Mac app, reran the code gate with the PDF cache fix and
the embedded-settings shortcut-status correction. No dependency, native IPC capability,
privacy policy or release-profile change was needed.

| Check                         | Observed result                                                                                                                                                                    | Local evidence                                       |
| ----------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------- |
| `pnpm check`                  | Formatting, lint and types passed; **2,122 JavaScript/TypeScript/Node + 419 Python tests passed**                                                                                  | `/tmp/neb-live-fixes-check.log`                      |
| PDF regression cases          | Image, text and course reads succeed when the backing store cannot immediately return the uploaded bytes; another owner cannot read the cached file                                | `backend/tests/test_pdfs.py`                         |
| Shortcut/hydration Playwright | **7 Chromium + 7 WebKit passed**, including unknown versus unavailable shortcut status                                                                                             | `/tmp/neb-live-{chromium,webkit}-regression.log`     |
| PDF/course Playwright         | **2 Chromium + 2 WebKit passed**, including password-protected PDF refusal                                                                                                         | `/tmp/neb-live-{chromium,webkit}-pdf-regression.log` |
| Focused code/security review  | Verified successful-storage-before-cache ordering, bounded owner-keyed storage, existing auth/refusal paths and no native capability expansion; no further actionable change found | Source and regression cases above                    |

Browser services used isolated ports, synthetic accounts and blank provider keys. Sandbox
process-start failures were rerun with local-process permission and are not counted as app test
failures or passes. No native source changed after the earlier **855 app + 25 helper** native
pass below. This is a focused rerun, not a new full browser/native CI matrix or production build.
Actual account/provider observations and the remaining cold-storage/input/release limits are
in [the installed-app session](MAC_INSTALLED_TEST_SESSION.md).

## Shortcut and direction-document refresh (2026-12-26)

Checked the working tree starting at `dae730d`: the Hub voice-copy fix and current-scope
documentation. The normal Mac app, Clerk configuration and manual-test servers stayed separate
from the synthetic browser services. No feature flags or privacy permissions were enabled in
the normal app for these checks.

| Check                                                   | Observed result                                                                                      |
| ------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| `pnpm check`                                            | Formatting, lint, type checks, 2,122 JavaScript/TypeScript/Node tests and 415 Python tests passed    |
| `cargo test --locked`                                   | 855 app tests and 25 helper tests passed; two app tests remain ignored by the default suite          |
| Existing `mac-shortcut.spec.ts` and `hydration.spec.ts` | Seven passed in Chromium and seven in WebKit, using distinct local ports and synthetic accounts      |
| Temporary Hub browser smoke                             | Two passed per engine: Mac/Windows voice text, no hydration/page errors and working Notes navigation |
| Documentation links and diff whitespace                 | Local link targets exist; `git diff --check` passed                                                  |

The ignored Rust cases are `threshold_sweep` and the native-auth loopback transport test.
The temporary Hub smoke used the actual flagged `/hub` route with `NEW_SHELL` enabled only in
its separate test server. It does not add four new committed CI cases. The existing regression
specs remain reproducible through `pnpm --filter @mew/frontend e2e mac-shortcut.spec.ts
hydration.spec.ts --project=functional`, with `E2E_BASE_URL`, `E2E_API_PORT` and `E2E_BROWSER`
set to isolated ports and the desired engine (`E2E_CHANNEL=` selects bundled Chromium locally).

This scoped refresh did not repeat the whole prior browser/native-UI matrix, a production build,
paid evals, installed-app interactions or Apple release signing. The earlier full-pass record
below retains its own scope and date. See [the full direction audit](PRODUCT_DIRECTION_REVIEW.md)
for roadmap gaps; passing these checks is not proof that those future features exist.

## Earlier full verification pass

This is the evidence ledger for the full verification pass that started at `48d3f36` on
`feature/macbook`. It maps the app's features to actual automated checks and explains what
those checks establish. The pass includes fixes and a new isolated native UI test profile;
results from the starting revision are not substituted for final-tree results.

**Source scope:** the code committed alongside the latest change to this report. Re-run the
checks after later source changes. The starting revision is
historical context, not the final result. Only complete observed commands are counted as
passes. Run logs below are local diagnostic artifacts, not packaged application files.
[The feature ledger](MAC_PARITY.md) describes implementation coverage;
[the core handoff](MAC_CORE_COMPLETION.md) describes the current source/control contracts.
[Repository setup](../README.md) explains the shared web/backend/desktop workspace.

## What the different checks mean

| Layer                         | What actually runs                                                                                             | What it can establish                                                                                                                       |
| ----------------------------- | -------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| Unit and state-machine tests  | Rust, JavaScript/TypeScript, Python and standalone producer fixtures with controlled inputs                    | Parsing, permissions policy, cancellation, state transitions, output validation and failure handling                                        |
| API integration               | Real local Next.js/FastAPI handlers with synthetic users, stores and mocked provider transports                | HTTP contracts, authorization, persistence, quotas, malformed input and degraded behavior                                                   |
| Database integration          | PGlite PostgreSQL with pgvector, actual migrations, roles and row-level-security rules                         | Cross-user isolation, grants, ownership, constraints and local migration compatibility                                                      |
| Browser E2E                   | Playwright drives real Chromium/WebKit pages and the local API; AI/speech responses are controlled             | Notebook interaction, drawing, saved/reloaded state, UI errors, keyboard behavior and browser compatibility                                 |
| Bundled overlay browser tests | The actual bundled HTML/JavaScript with native response CSP applied, but Tauri `invoke` stubbed                | Renderer behavior, event contracts, request arguments and CSP; not actual Rust IPC or native window behavior                                |
| Native bridge fixtures        | Actual C/Objective-C/Swift boundary compiled and exercised with generated buffers or disposable processes      | ABI, image/OCR behavior, identity/request refusals and platform compilation without reading the user's screen                               |
| Native UI E2E                 | The approved debug-only test profile uses real WKWebView windows and Rust command dispatch with isolated state | Real Settings persistence, caller refusals, generation cancellation and synthetic native image delivery; not normal account/service startup |
| Build and package checks      | Real frontend/native builds, archive checks and local ad-hoc signature verification                            | Buildability and integrity of those exact artifacts; not customer signing, notarization, installation or publication                        |

Passing one layer does not imply the next layer passed. In particular, browser overlay mocks
are not a test of the installed desktop app. An isolated native test profile is also distinct
from a normal signed installation using a real account and third-party applications.

## Tested environment

The local host was **ARM64 macOS 26.6.2**, with Xcode 27.3 (27C47), Rust 1.96.1,
Node 22.23.1, pnpm 12.14.0 and uv 0.11.3. The Mac deployment target remains 14.0.
The workspace uses Next.js 16.4.6, React 19.3.0 and Playwright 1.63.0 for this run.
Relevant native bridge fixtures also compile Intel targets; that is separate from running
the complete installed application on an Intel Mac. The CI matrix includes both Mac
architectures and Windows; its delivered-commit status is recorded separately below.

## Execution record

The branch includes `origin/main` through `52c6e66`, confirmed again by a fresh fetch before
delivery. The table records complete commands and their observed results. Unchanged backend/bridge
modules were tested during this pass; final native tests were rerun after the new native
profile and preview-policy changes. A repeated feature-enabled run does not add unique tests
to the default Rust total. Full browser reruns and final production builds have their own rows.

| Check                                                            | Observed result                                                                                                                                           | Local evidence                                                                                     |
| ---------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| Default native Rust suite                                        | **855 app + 25 helper tests passed**, zero failures; two opt-in cases excluded by the default invocation                                                  | `/tmp/neb-verify-native-default-final.log`                                                         |
| Native automation feature tests and strict Clippy                | **Passed**: the same 855 + 25 tests under `native-e2e`; default and feature all-target Clippy with `-D warnings` passed                                   | `/tmp/neb-verify-native-gates.json`, `/tmp/neb-verify-native-feature-tests.log`                    |
| Opt-in native transport/cursor cases                             | **2 passed**, zero failures/ignored, run separately against the unchanged transport/cursor implementation                                                 | `/tmp/neb-verify-native-ignored.log`                                                               |
| Actual Mac windows and Rust IPC                                  | **9 Node tests passed**, zero failures/skips, including the parent test and its seven subtests                                                            | `/tmp/neb-verify-native-e2e-run-final.log`, `desktop/test-results/native/`                         |
| Backend pytest                                                   | **415 passed**, zero failures/errors/skips                                                                                                                | `/tmp/neb-verify-backend-pytest.log` and JUnit XML                                                 |
| Backend lint, formatting and mypy                                | **Passed**: 133 formatted files and 132 typechecked source files                                                                                          | `/tmp/neb-verify-backend-{ruff,format,mypy}.log`                                                   |
| Python production dependency audit                               | **42/42 exact locked dependencies checked**, zero known vulnerabilities or skipped entries                                                                | `/tmp/neb-verify-backend-audit.json`                                                               |
| Native capture, sender identity, media peer and consent fixtures | **Passed**, including relevant Intel cross-compilation; only synthetic buffers/disposable peers                                                           | `/tmp/neb-verify-native-{capture,browser-auth,safari-auth,ide-auth,media-peer,source-consent}.log` |
| IDE/source companions                                            | **Passed**: JetBrains 64 assertions plus actual public SDK package build, Xcode 36 assertions/typecheck, headless Vim source/rewrite/protocol/performance | `/tmp/neb-verify-native-{jetbrains,jetbrains-sdk,xcode,macvim}.log`                                |
| Browser companion packages                                       | **Passed** build                                                                                                                                          | `/tmp/neb-verify-browser-packages.log`                                                             |
| Mac preview CSP regression                                       | **35 passed**, using the actual native response policy as well as the overlay document policy                                                             | `/tmp/neb-verify-csp-final.log`                                                                    |
| PDF cache and notebook acknowledgement regressions               | **6 passed** across the two focused unit files; typecheck and focused lint passed                                                                         | `/tmp/neb-verify-webkit-focused-unit.log`, `/tmp/neb-verify-webkit-typecheck.log`                  |
| Independent code/security review                                 | **No remaining actionable finding in the inspected scope**; native profile, URI policy, runner isolation and frontend fixes reviewed                      | `/tmp/neb-verify-final-security-review.md`, `/tmp/neb-verify-webkit-final.md`                      |
| JavaScript production dependency audit                           | **Zero advisories**; development advisories are disclosed separately below                                                                                | `/tmp/neb-verify-security-prod-delivery.json`                                                      |
| Complete Rust locked-dependency lookup                           | **542/542 registry versions checked**; remaining Linux/maintenance records disclosed below                                                                | `/tmp/neb-verify-rust-audit.json`                                                                  |

The final complete JavaScript/TypeScript workspace run passed **2,122 tests**: shared 630,
ink 194, desktop renderer 48, desktop Node 88, producer 40, database 183, frontend 856 and
browser companion 83. The 183 database tests run real local PGlite PostgreSQL, pgvector,
migrations and RLS; they are included in the total. Evidence:
`/tmp/neb-verify-workspace-final-test.log`. The JetBrains SDK build repeats its 64 pure fixtures
rather than adding 64 unique cases.
The cursor sweep explores 24 parameter combinations on synthetic traces; its trial rates are
tuning observations. Separate shipping-default replay assertions enforce false-intervention
and frame-time budgets. The two opt-in cases were run before the new UI profile but their
transport/cursor production modules were unchanged afterward.

| Final completion gate                                                   | Result                                                                                                                                                                    |
| ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rustfmt, feature release-refusal and normal dependency exclusion        | **Passed**: Rustfmt and full repository Prettier clean; release-like feature compilation refuses with the expected diagnostic; normal dependency tree excludes the driver |
| Full JavaScript/TypeScript tests, lint and typechecks after final fixes | **2,122 tests passed**; full workspace lint and typechecks passed                                                                                                         |
| Full Chromium functional E2E, including 22 Mac image comparisons        | **137 passed**, zero failures/errors/skips; all 30 fresh-service files reconciled from JUnit; original goldens unchanged                                                  |
| Full WebKit functional E2E                                              | **129 passed, 2 approved Chromium-only visual skips**, zero failures/errors; all 131 cases in 29 files reconciled from JUnit                                              |
| Firefox hosted/public-page smoke                                        | **15 passed**, zero failures/skips; app, hydration and Mac shortcut pages only                                                                                            |
| Isolated drawing performance benchmarks                                 | **Both passed** sequentially without competing builds: Chromium 244 frames, p95 16.7 ms; WebKit 9 frames, p95 18.0 ms; 0% dropped in each sample                          |
| Final local launch journey                                              | **1 passed** with fake model/auth and isolated local quota/revocation state                                                                                               |
| Shipped-source secret scan                                              | **Passed** (`pnpm scan:secrets`)                                                                                                                                          |
| Frontend production build                                               | **Passed**: optimized Turbopack compilation, TypeScript, static generation and routes                                                                                     |
| Normal release Mac bundle                                               | **Passed**: optimized ARM64 `Neb.app` built with normal production identity; local ad-hoc signature only                                                                  |
| Mac signature and packaged-resource integrity                           | **Passed**: production identifier, Mac 14.0 minimum, ARM64 app/helper, hardened ad-hoc deep/strict signature, 4 resource hashes, 3 ZIP CRCs and 18 source matches         |
| Remote CI for the delivered commit                                      | Read the live [PR checks](https://github.com/farazkabbo/mew/pull/40/checks) for the delivered HEAD; external CI status is separate from these local results               |

Normal Mac release-build evidence: `/tmp/neb-verify-mac-release-build.log`. Bundle identity,
signature and current-source resource checks: `/tmp/neb-verify-mac-bundle-integrity.json`
and `/tmp/neb-verify-mac-bundle-integrity.log`. The output is
`desktop/src-tauri/target/release/bundle/macos/Neb.app`; this local ad-hoc build is not
publisher-signed, notarized or a published download.

Drawing performance evidence: `/tmp/neb-verify-drawing-performance-final-gates.json` and
`/tmp/neb-verify-{chromium,webkit}-drawing-performance-final.log`. These benchmarks ran
sequentially after heavy builds finished. Chromium measured 244 frames, a 16.7 ms median
refresh interval (60 Hz), 16.7 ms p95 and 0% dropped frames. WebKit measured only **9 frames**,
a 17.0 ms refresh interval (59 Hz), 18.0 ms p95 and 0% dropped frames. Both passed the unchanged
budgets: p95 at most `refresh × 1.5 + 2 ms` and dropped frames at most 5%. The small WebKit
sample is a short regression check, not evidence of sustained performance or every Mac's
rendering behavior.

Final Chromium functional evidence: `/tmp/neb-verify-chromium-final-full.log` and
`/tmp/neb-verify-chromium-final-junit.json` (137 cases, zero skips/failures/errors).

Final frontend build evidence: `/tmp/neb-verify-frontend-build-final.log`. Final local
journey evidence: `/tmp/neb-verify-journey-final.log`; remote journey variables were unset,
and all model/account inputs were synthetic.

The initial Python audit command failed while bootstrapping its temporary `ensurepip`
environment, before auditing. The successful strict run audited the complete frozen production
export directly with `--no-deps --disable-pip`: every applicable dependency was exactly pinned,
all 42 were checked, and no advisory was ignored. The original tool error is retained in the
local audit log; it is not counted as a clean result or a vulnerability finding.

## Feature coverage ledger

The files below contain the actual tests, fixtures or explicitly identified production seams.
Rust tests are usually in the production module's `#[cfg(test)]` section. A link is a coverage
pointer, not proof that its final run has passed. Related source tests are grouped so this is
a reading guide rather than a list of every assertion. Native dispatch/count-storage limits
are called out below rather than inferred from a nearby state-machine test.

### Desktop identity, permissions and data

| Feature                                                          | Concrete automated coverage                                                                                                                                                                                                                                                          | Remaining boundary                                                                                            |
| ---------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------- |
| Main window, hosted origins, navigation and reminders            | [Native origin tests](../desktop/src-tauri/src/origin.rs), [reminders](../desktop/src-tauri/src/reminders.rs), [desktop bridge](../frontend/src/features/desktop/bridge.test.ts), [desk E2E](../frontend/e2e/desk.spec.ts)                                                           | Normal packaged startup, Dock/tray/notification delivery and permission prompts                               |
| Browser/device sign-in, ticket expiry, cancellation and sign-out | [Native sign-in lifecycle](../desktop/src-tauri/src/screen/sign_in.rs), [Mac transport](../desktop/src-tauri/src/screen/mac/auth.rs), [backend devices](../backend/tests/test_devices.py), [launch journey](../frontend/e2e-journey/journey.spec.ts)                                 | Real Clerk login, installed `neb://` routing and the login Keychain's prompts/ACLs                            |
| Native settings, privacy consent and unprivileged hosted child   | [Exact caller/page and atomic-patch tests](../desktop/src-tauri/src/screen/mac/settings.rs), [settings navigation](../desktop/scripts/mac-settings-navigation.test.mjs), [desktop settings E2E](../frontend/e2e/settings-desktop.spec.ts)                                            | Actual Settings/IPC assertions passed; the normal embedded account child's real login/layout remains separate |
| Global shortcuts and key instructions                            | [Mac native shortcut state](../desktop/src-tauri/src/mac_shortcut.rs), [Mac shortcut E2E](../frontend/e2e/mac-shortcut.spec.ts), [key hints](../frontend/e2e/keys.spec.ts), [shortcut sheet](../frontend/e2e/shortcuts.spec.ts)                                                      | Physical registration collisions, held-key delivery and actual microphone activation                          |
| Pause, disable, changed account and stale work                   | [Native runtime](../desktop/src-tauri/src/screen/mac/runtime.rs), [transport cancellation](../desktop/src-tauri/src/screen/mac/service_call.rs), [sign-in lifecycle](../desktop/src-tauri/src/screen/sign_in.rs), [deferred drawing](../desktop/src-tauri/src/screen/mac/drawing.rs) | OS event timing and real concurrent application/permission changes                                            |
| Database ownership and saved account data                        | [Real PGlite harness](../backend/supabase/tests/harness.ts), [RLS assertions](../backend/supabase/tests/rls.test.ts), [device tokens](../backend/supabase/tests/device-tokens.test.ts), [settings](../backend/supabase/tests/settings.test.ts)                                       | Hosted Supabase migration state, PostgREST/Storage and real Clerk tokens are not exercised                    |

### Capture, overlays and source provenance

| Feature                                                                       | Concrete automated coverage                                                                                                                                                                                                                                                                                                              | Remaining boundary                                                                                                          |
| ----------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| Window capture, visible-intent checks, OCR, redaction and bounded delivery    | [Native pipeline](../desktop/src-tauri/src/screen/mac/pipeline.rs), [capture session](../desktop/src-tauri/src/screen/mac/capture_session.rs), [C/Swift verification](../desktop/src-tauri/native/macos/tests/verify.sh), [shared redaction](../packages/shared/src/redact.test.ts)                                                      | Real ScreenCaptureKit permissions/revocation, GPU acquisition and indicator visibility                                      |
| Display composition, unsafe/occluded areas and coordinate systems             | [Display composition](../desktop/src-tauri/src/screen/mac/display_composite.rs), [display policy](../desktop/src-tauri/src/screen/mac/display_policy.rs), [capture ownership/crop tests](../desktop/src-tauri/src/screen/mac/capture_session.rs)                                                                                         | Actual multi-display/DPI/Spaces layouts, moving and minimized windows                                                       |
| Private/secure surfaces, native grants and call signals                       | [Whole-window privacy](../desktop/src-tauri/src/screen/mac/window_privacy.rs), [native app grants](../desktop/src-tauri/src/screen/mac/native_apps/mod.rs), [browser mode fixture](../desktop/src-tauri/src/screen/mac/browser_mode.test.cjs), [signed browser identity](../desktop/src-tauri/native/macos/tests/verify_browser_auth.sh) | Real producer Accessibility trees and every possible recorder/share application; unknown is refusal                         |
| Island, drawing, erasing, shapes and local controls                           | [Drawing](../desktop/src-tauri/src/screen/mac/drawing.rs), [island renderer state](../desktop/overlay-src/island-view.test.ts), [drawing renderer](../desktop/overlay-src/draw-view.test.ts), [bundled overlay E2E](../frontend/e2e/desktop-overlays.spec.ts)                                                                            | Real notch/safe-area placement, focus/click-through and physical input ownership                                            |
| Tutor ink, original-source anchors and re-placement                           | [Native annotation ACK/ownership](../desktop/src-tauri/src/screen/mac/annotate.rs), [screen ink planning](../packages/ink/src/tutor/screen/plan.test.ts), [ink E2E](../frontend/e2e/ink.spec.ts), [overlay E2E](../frontend/e2e/desktop-overlays.spec.ts)                                                                                | Actual source movement/scroll notifications and native overlay positioning                                                  |
| Circle selection, step playback, follow-ups and student ink                   | [Native Circle](../desktop/src-tauri/src/screen/mac/circle.rs), [shared Circle](../packages/shared/src/circle.test.ts), [Circle E2E](../frontend/e2e/circle.spec.ts), [overlay E2E](../frontend/e2e/desktop-overlays.spec.ts)                                                                                                            | Real screen/keyboard selection, native card focus and live speech                                                           |
| Clip preview, crop, save, destinations and stale preview replacement          | [Native Clip](../desktop/src-tauri/src/screen/mac/clip.rs), [preview URI guard](../desktop/src-tauri/src/screen/mac/preview_request.rs), [crop tests](../desktop/overlay-src/crop.test.ts), [clip E2E](../frontend/e2e/clips.spec.ts), [destination RLS](../backend/supabase/tests/clip-destinations.test.ts)                            | Native protocol delivery is separate from a browser CSP test; actual hosted storage/save synchronization remains separate   |
| Acquisition time, title, browser/player identity and mixed-source attribution | [Capture provenance](../desktop/src-tauri/src/screen/mac/capture_session.rs), [source metadata](../desktop/src-tauri/src/screen/mac/source_meta.rs), [shared link parser](../desktop/src-tauri/src/screen/source.rs), [browser media session fixtures](../browser-extension/test/media-session.test.mjs)                                 | Actual player/site clocks and native titles; mixed/unproved sources stay generic and secondary native titles may be omitted |

### Ask, study and notebook workflows

| Feature                                                           | Concrete automated coverage                                                                                                                                                                                                                                                               | Remaining boundary                                                                                                    |
| ----------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| Ask, streamed answers, errors and voice routing                   | [Native Ask](../desktop/src-tauri/src/screen/mac/ask.rs), [bounded device transport](../desktop/src-tauri/src/screen/mac/service_call.rs), [voice E2E](../frontend/e2e/voice.spec.ts), [tutor E2E](../frontend/e2e/tutor.spec.ts), [backend auth](../backend/tests/test_auth.py)          | Real Gemini/ElevenLabs answer quality, latency, billing, microphone and playback devices                              |
| Notes Check and notes synchronization                             | [Native study privacy tests](../desktop/src-tauri/src/screen/mac/study.rs), [notes E2E](../frontend/e2e/notes.spec.ts), [backend comparison](../backend/tests/test_notes_checks.py), [note-line RLS](../backend/supabase/tests/note-lines.test.ts)                                        | Real captured course material and model comparison quality                                                            |
| Walkthroughs, skill rechecks and resume                           | [Native study state](../desktop/src-tauri/src/screen/mac/study.rs), [tour E2E](../frontend/e2e/tour.spec.ts), [screen-learning E2E](../frontend/e2e/screen-learning.spec.ts), [walkthrough RLS](../backend/supabase/tests/walkthroughs.test.ts)                                           | Guide alignment and actions in real third-party screens                                                               |
| Quizzes, grading, review and learning progress                    | [Native quiz routing](../desktop/src-tauri/src/screen/mac/study.rs), [learner E2E](../frontend/e2e/learner.spec.ts), [Show-then-You E2E](../frontend/e2e/show-then-you.spec.ts), [moments E2E](../frontend/e2e/moments.spec.ts), [learner RLS](../backend/supabase/tests/learner.test.ts) | Paid grading/voice quality and actual screen capture input                                                            |
| Watch, help levels and temporary hold ownership                   | [Native study fake-clock/change tests](../desktop/src-tauri/src/screen/mac/study.rs), [shared coach machine](../packages/shared/src/coach-machine.test.ts), [live annotation E2E](../frontend/e2e/live-annotations.spec.ts)                                                               | Real acquisition cadence, device load and physical hold behavior                                                      |
| Notebook tree, local/offline persistence and cross-tab ink        | [Notebook tree E2E](../frontend/e2e/notebook-tree.spec.ts), [notebook E2E](../frontend/e2e/notebook.spec.ts), [tree RLS](../backend/supabase/tests/notebook-tree.test.ts), [shared tree](../packages/shared/src/notebook-tree.test.ts)                                                    | Real account synchronization/deployment and a larger uncontrolled user-data corpus                                    |
| PDF import, page rendering, courses and exam plans                | [PDF E2E](../frontend/e2e/pdfs.spec.ts), [import E2E](../frontend/e2e/pdf-import.spec.ts), [course E2E](../frontend/e2e/courses.spec.ts), [backend PDF tests](../backend/tests/test_pdfs.py), [course RLS](../backend/supabase/tests/courses.test.ts)                                     | Arbitrary external PDFs and live model-generated lessons are outside the synthetic corpus                             |
| Maths/chemistry/code checking and fallback                        | [Checker E2E](../frontend/e2e/check.spec.ts), [backend checker](../backend/tests/test_check.py), [shared validation](../packages/shared/src/check.test.ts)                                                                                                                                | Tests exercise local SymPy/Pyodide logic; they are not a claim of correctness for every student expression/program    |
| Intro, settings, keyboard accessibility, themes and visual layout | [App E2E](../frontend/e2e/app.spec.ts), [UI E2E and snapshots](../frontend/e2e/ui.spec.ts), [hydration regression](../frontend/e2e/hydration.spec.ts), [UI component tests](../frontend/src/components/ui/ui.test.tsx)                                                                    | Browser snapshots cover declared engine/OS baselines, not all native window geometry or assistive-technology behavior |
| Mew decision logging/classifier opt-in                            | [Mew v2 E2E](../frontend/e2e/mew-v2.spec.ts), [shared features](../packages/shared/src/mew-features.test.ts), [backend event tests](../backend/tests/test_mew_events.py)                                                                                                                  | A missing local model safely standing aside is distinct from validating a newly trained model's accuracy              |

### App control, companions, media and release

| Feature                                                              | Concrete automated coverage                                                                                                                                                                                                                                                                                                                           | Remaining boundary                                                                                                                                                                          |
| -------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Hand typing/clicks/keys/scrolling and per-event authorization        | [Native Hand](../desktop/src-tauri/src/screen/mac/hand.rs), [AX policy](../desktop/src-tauri/src/screen/mac/hand_policy_ax.rs), [ordinary/source input proof](../desktop/src-tauri/src/screen/mac/editor_input.rs), [shared write protocol](../desktop/src-tauri/src/screen/write_protocol.rs)                                                        | Actual Accessibility action delivery, keyboard layouts, installed producer text/Undo and physical stop latency                                                                              |
| Fixed Find/Save/New commands                                         | [Per-producer command policy](../desktop/src-tauri/src/screen/mac/app_command_policy.rs), [native dispatch source](../desktop/src-tauri/src/screen/mac/app_commands.rs), [Find-only whole-window proof](../desktop/src-tauri/src/screen/mac/window_privacy.rs)                                                                                        | The actual AX dispatcher is source-reviewed and compiled, not driven against real producer menus here; version/localization, confirmation and Save behavior remain installed-app acceptance |
| SHOW ME, CATCH ME, learning, replay and local counts                 | [Cursor runtime](../desktop/src-tauri/src/screen/mac/cursor_runtime.rs), [shared cursor tests](../desktop/src-tauri/src/screen/cursor/trace.rs), [count-file read fixtures](../desktop/src-tauri/src/screen/mac/counts.rs)                                                                                                                            | Synthetic replay does not establish real-user prediction quality or OS timing. Actual bounded count-file reads passed; account/Keychain scope and installed persistence remain separate     |
| Chores, file search, safe rename, theme and settings                 | [Native chores](../desktop/src-tauri/src/screen/mac/chores.rs), [rename guards](../desktop/src-tauri/src/screen/mac/chores_rename.rs), [fixed producer scripts](../desktop/src-tauri/src/screen/mac/chores.test.cjs)                                                                                                                                  | Real Finder/Spotlight/System Settings permissions and files; this pass does not rename the user's files                                                                                     |
| New source writing, literal replacement and approved excerpt rewrite | [Native source rules](../desktop/src-tauri/src/screen/mac/source_write.rs), [native consent](../desktop/src-tauri/src/screen/mac/source_consent.rs), [provider preprocessing/output tests](../frontend/src/server/screen-write.test.ts), [shared request schema](../packages/shared/src/screen-write.test.ts)                                         | Actual native consent display/focus restoration and installed source editor selection/Undo                                                                                                  |
| Source transport and disclosure timing                               | [Original-source/first-body tests](../desktop/src-tauri/src/screen/mac/service_call.rs), [real relay forwarder tests](../desktop/src-tauri/src/bin/neb-browser-host.rs), [broker rewrite](../desktop/src-tauri/src/ide_companion/rewrite.rs)                                                                                                          | The privacy commit point is first HTTP SDK acceptance of the approved immutable excerpt; accepted bytes cannot be recalled and no atomic socket-write claim is made                         |
| MarkEdit, Nova, MacVim, JetBrains and Xcode                          | [MarkEdit fixtures](../ide-companion/markedit/test.mjs), [Nova fixtures](../ide-companion/nova/tests/rewrite.test.cjs), [MacVim fixtures](../ide-companion/macvim/test.sh), [JetBrains fixtures/build](../ide-companion/jetbrains/test.sh), [Xcode fixtures](../ide-companion/xcode/test.sh)                                                          | Installed plugin activation, public API/version compatibility, native source focus and real Undo; Nova/Xcode explicit Apply differs from opt-in JetBrains/MacVim automatic Apply            |
| Browser profile/site/frame permissions and Safari transport          | [Bridge fixtures](../browser-extension/test/bridge.test.mjs), [frame guards](../browser-extension/test/frames.test.mjs), [runtime](../browser-extension/test/runtime.test.mjs), [Safari transport](../browser-extension/test/safari-native.test.mjs), [signed Safari roles](../desktop/src-tauri/native/macos/tests/verify_safari_auth.sh)            | Actual extension installation, browser/private-window/site behavior and signed Safari containing-extension loading                                                                          |
| Basic media, optional players, artwork and Spotify pins              | [Native media state](../desktop/src-tauri/src/screen/mac/media.rs), [fixed adapter fixtures](../desktop/src-tauri/src/screen/mac/media.test.cjs), [browser media](../browser-extension/test/media.test.mjs), [panel E2E](../frontend/e2e/desktop-overlays.spec.ts), [native peer proof](../desktop/src-tauri/native/macos/tests/verify_media_peer.sh) | Real Spotify/Apple Music/site versions and Automation grants; no generic Windows-style foreign media-session discovery or universal live skip flags                                         |
| Handoff preview, history, recipient scope and pickup                 | [Native Handoff](../desktop/src-tauri/src/screen/mac/handoff_runtime.rs), [shared Handoff](../packages/shared/src/handoff.test.ts), [backend Handoff](../backend/tests/test_handoffs.py), [Handoff RLS](../backend/supabase/tests/handoffs.test.ts)                                                                                                   | Real recipients/accounts/storage and installed app-opening/pickup; the local journey is not a live multi-user handoff                                                                       |
| Device allowance, refund, concurrent denial and revocation           | [Local launch journey](../frontend/e2e-journey/journey.spec.ts), [question-gate tests](../frontend/src/server/question-gate.test.ts), [quota RLS](../backend/supabase/tests/question-quota.test.ts), [backend quota](../backend/tests/test_quota.py)                                                                                                  | The fake model validates accounting/failure contracts, not actual provider behavior; the optional public-site portion is not run when no site is supplied                                   |
| Updates, direct-download app and companion packages                  | [Updater state/source rules](../desktop/src-tauri/src/updates.rs), [update manifest](../desktop/scripts/update-manifest.test.mjs), [package integrity/safety](../desktop/scripts/build-source-companions.test.mjs), [Safari packaging](../browser-extension/test/safari-packaging.test.mjs)                                                           | Customer download/Gatekeeper, Apple signing/notarization, real release hosting and installed old-to-new upgrade/rollback remain release acceptance                                          |

## Corrections made and checked

1. **Mac preview CSP.** The app-level response policy previously omitted `mewclip:` and
   `mewhandoff:` even though Mac native handlers generated those URLs. The overlay browser
   fixture also omitted that response policy, so its passing result did not cover the defect.
   The Mac-only correction and actual-header browser regressions are implemented. Native
   request-shape checks independently retain exact scheme/host/method restrictions; Handoff's
   existing bounded `?v=` cache-buster is preserved. The actual-header overlay regression passed 35/35; native URI tests and actual
   WKWebView synthetic-image delivery passed separately.
2. **Mac visual tests.** Twenty-two Darwin PNG baselines were already checked in, but the
   two screenshot tests skipped every non-Windows host. Mac Chromium comparisons are enabled
   again. Baseline paths no longer depend on functional/performance project names, and
   `updateSnapshots: "none"` prevents silently accepting new reference images. Any mismatch
   needs inspection; a new screenshot is not automatically proof that the UI is correct.
3. **Test isolation and artifacts.** Every default E2E file gets fresh local services and
   account/rate state. Chromium/WebKit use separate output/cache paths; the launch journey has
   its own artifacts. This prevents a concurrent run deleting another run's trace files.
   Production auth, origin checks, rate limits and persistence assertions are unchanged.
4. **Native UI coverage.** The new optional profile drives actual WKWebView windows and Rust
   IPC. Nine Node tests passed, including Settings normalization/save/reopen/process-restart
   persistence, denied caller and malformed/consent refusals, generation invalidation and native
   image scheme delivery. The normal app startup and external services are deliberately absent.
5. **Safari shortcuts and hydration.** Recording a shortcut now explicitly focuses its button,
   because a Safari mouse click alone need not do so. Exam-plan dates use deterministic UTC text
   for the server/initial client snapshot, then restore the browser's local date format. This
   prevents ICU/locale differences from replacing the hydrated page and losing prepaint theme.
   The regression uses a real British-English browser context and retains warning/error checks.
6. **New notebook indexing.** Recognition can finish before the server acknowledges a newly
   created notebook tree. A disposed-with-page Dexie live query now retries known-line sync at
   that acknowledgement, with zero additional recognition calls and the existing privacy gate.
7. **Offline PDF cache.** WebKit can reject valid Blob values in IndexedDB. New cache records
   store image bytes; reads reconstruct the PNG Blob and still accept historical Blob records.
   Byte-roundtrip, legacy-record and offline assertions cover this without a database migration.
8. **Cross-engine fixtures.** The PDF course helper selects a real synthetic file before its
   browser-origin upload, avoiding a WebKit intercepted synthetic-File body loss. Safari focus
   tests use Option+Tab, and the font-size assertion tolerates only CSS float serialization
   (`19.200001px` versus `19.2px`). Production upload checks, pixel baselines and privacy rules
   are unchanged.
9. **Strict dependency installation.** The first CI run stopped before tests because the new
   WebdriverIO dependency tree added unclassified Edge/Gecko driver lifecycle scripts. Both
   scripts are explicitly denied in `allowBuilds`; native automation uses the embedded
   loopback driver and does not need their downloads. Existing lifecycle and release-age
   restrictions stay enabled. A clean, disposable manifest-only workspace passed the frozen
   install with `CI=true` and `--config.strictDepBuilds=true`; evidence is retained in
   `/tmp/neb-verify-clean-install-final.log` and `/tmp/neb-verify-clean-install-final.json`.

## Repeat the checks

Run commands from the repository root with the pinned workspace tooling and the locked
environments. The local machine must have the browser binaries matching the installed
Playwright version. Do not substitute a remote site or real API keys into this synthetic pass.

```sh
pnpm format:check
pnpm --filter '!@mew/backend' -r lint
pnpm --filter '!@mew/backend' -r typecheck
pnpm --filter '!@mew/backend' -r test
pnpm --filter @mew/frontend build
pnpm scan:secrets
pnpm audit --prod --audit-level high

MACOSX_DEPLOYMENT_TARGET=14.0 cargo test --manifest-path desktop/src-tauri/Cargo.toml --locked
MACOSX_DEPLOYMENT_TARGET=14.0 cargo clippy --manifest-path desktop/src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo fmt --manifest-path desktop/src-tauri/Cargo.toml -- --check

# Negative gate: this must fail with the debug-only native-e2e diagnostic.
MACOSX_DEPLOYMENT_TARGET=14.0 cargo rustc --manifest-path desktop/src-tauri/Cargo.toml \
  --locked --features native-e2e --lib -- -C debug-assertions=no
# The normal production tree must not contain tauri-plugin-wdio-webdriver.
cargo tree --manifest-path desktop/src-tauri/Cargo.toml --locked --edges normal --no-default-features
```

On the Mac host, the synthetic opt-in transport and cursor sweep are separate from the default
suite. The sweep is CPU-heavy; finish it and other heavy native builds before measuring browser
drawing performance.

```sh
MACOSX_DEPLOYMENT_TARGET=14.0 cargo test --manifest-path desktop/src-tauri/Cargo.toml --locked -- --ignored

cd backend
APP_ENV=test GEMINI_API_KEY="" NEXT_PUBLIC_SUPABASE_URL="" \
  NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY="" SUPABASE_SECRET_KEY="" uv run --frozen pytest -ra
uv run --frozen ruff check .
uv run --frozen ruff format --check .
uv run --frozen mypy
uv export --frozen --no-dev --no-hashes --no-emit-project -o /tmp/neb-production-requirements.txt
uv run --frozen pip-audit --strict --no-deps --disable-pip -r /tmp/neb-production-requirements.txt
```

The following browser commands use isolated loopback services, no model/database keys and
fresh per-file account state. The default run includes the drawing benchmark; project-only
selection still preserves per-file isolation.

```sh
E2E_BROWSER=chromium E2E_CHANNEL=chrome E2E_BASE_URL=http://localhost:3190 E2E_API_PORT=8190 \
  pnpm --filter @mew/frontend e2e
E2E_BROWSER=webkit E2E_BASE_URL=http://localhost:3192 E2E_API_PORT=8192 \
  pnpm --filter @mew/frontend e2e

# The launch journey is a separate local API/account/quota flow, with a fake model.
env -u JOURNEY_BASE_URL -u JOURNEY_SITE_URL -u JOURNEY_DEVICE_TOKEN E2E_CHANNEL=chrome \
  pnpm --filter @mew/frontend journey
```

WebKit/Firefox supplemental runs exclude `voice.spec.ts`: its six tests depend on Chromium's
synthetic microphone flags, which must not accidentally cause another engine to record live
audio. The full Chromium run retains all six. The Firefox smoke checks hosted/public pages only;
Firefox is not a native Tauri renderer, so it is not used as evidence for native-only overlays.
Pixel baselines cover Chromium on Mac/Windows;
other engines and Linux do not have approved pixel baselines. The final report must state
discovery counts, executed counts and these exclusions separately.

The [native UI automation guide](../desktop/e2e/README.md) explains the isolated profile.
Run its suite from the repository root:

```sh
pnpm --filter @mew/desktop test:native-ui
```

The runner compiles the separate `neb-native-e2e` debug executable with the optional
`native-e2e` feature, then drives its embedded loopback WebDriver using WebdriverIO. The
compile-time overlay selects `app.mew.desktop.e2e`; it cannot use the production app identity.
The runtime accepts only its newly owned, canonical, same-user, 0700 temporary profile.
WKWebViews use incognito storage. Children receive a small environment whitelist, and the
runner kills only its owned children and removes its temporary profile on completion.
Logs and the real Settings screenshot copied before cleanup are under
`desktop/test-results/native/` (ignored by Git). The screenshot documents that native window;
it is separate from the 22 approved Chromium pixel comparisons.

This startup never invokes the normal account sign-in, Keychain, tray, global shortcut,
capture, microphone, media, companion or updater services. The real Settings IPC reuses
production normalization/persistence and caller checks; its feature-only absent-service hook
skips live service reconciliation. The synthetic image fixture reuses the real request-shape
guard and actual Mac CSP, with a generated 1×1 PNG. It does not authorize or display a captured
user image. A compile guard excludes the feature from release and non-Mac builds. The release-like
negative compilation returned the exact intended diagnostic, and the normal dependency tree
excluded `tauri-plugin-wdio-webdriver`. Evidence: `/tmp/neb-verify-native-release-guard.log`
and `/tmp/neb-verify-native-normal-tree.log`.

Do not run the normal application with automation privileges or point these tests at the
owner's data. Physical capture, shortcut behavior and installed third-party commands remain
separate acceptance work.

## Local release-build rehearsal

The normal optimized ARM64 app build used the production identifier `app.mew.desktop` and
Mac 14.0 minimum, with only `mew-desktop` and its `neb-browser-host` executable packaged.
The [Tauri ad-hoc signing option](https://v2.tauri.app/distribute/sign/macos/#ad-hoc-signing)
uses the local identity `-`; it is separate from a publisher certificate. The verification
environment omitted Apple publisher/notarization credentials.

```sh
MACOSX_DEPLOYMENT_TARGET=14.0 APPLE_SIGNING_IDENTITY=- \
  pnpm --filter @mew/desktop exec tauri build --bundles app \
  --config src-tauri/tauri.macos.conf.json
codesign --verify --deep --strict desktop/src-tauri/target/release/bundle/macos/Neb.app
```

The final bundle passed deep/strict local signature verification with hardened runtime.
Its four manifest entries matched SHA-256 hashes, all three ZIPs passed CRC checks, and
18 packaged source entries exactly matched the current checkout. These checks establish the
local artifact's build/integrity, without installing it or claiming downloaded Gatekeeper,
notarization, real account startup or old-to-new upgrade acceptance.

## Coverage limits that tests do not erase

The original count-storage module lacked dedicated tests. Three new `screen/mac/counts.rs`
fixtures now read actual temporary files: persisted known values are restored while unknown
keys are filtered; missing, corrupt, invalid-UTF-8 and directory inputs default safely; an
exact 16 KiB document is accepted while oversized valid prefixes are rejected. All three
passed in the final native suite. These tests do not exercise AppHandle/Keychain account
namespace selection, concurrent app writes or an installed user profile.

The external Accessibility dispatcher (`screen/mac/app_commands.rs`) is backed by tested
producer policies, source/Find-tree abstractions and compile checks. Those tests do not
actually press a third-party app's menu item. The isolated Settings/WKWebView profile must
not be described as testing that external operation.

## Dependency review

The two previously reported production `semver` advisories were fixed by compatible patches
(6.3.2 and 7.8.6). A fresh production JavaScript audit returned **zero advisories**. The complete
development tree still reports **6 high and 12 moderate advisories**, all beneath the test-only
`desktop > webdriverio` dependency. They concern archive/download/proxy or advanced HTML parser
paths (`extract-zip`, `basic-ftp`, `parse5`, `domutils` and related utilities). They are disclosed,
not ignored. Some currently require parent-major upgrades or have no patched release in the
audit response; an unverified major override was not forced into the test stack. The final
delivery lookup also returned the new `domutils` advisory `GHSA-67qx-9g9r-35qr`, increasing
the high count from the earlier five to six. It is retained in
`/tmp/neb-verify-security-dev-delivery.json`; no advisory was suppressed.

These tests connect explicitly to their owned loopback driver in classic WebDriver mode.
The inspected downloader returns before its download import on that path, and the tests never
invoke the advanced HTML parser. This narrows test exposure; it does not make the development
dependency tree advisory-free. WebdriverIO is a development dependency, and the Rust driver
plugin is optional/off by default and guarded out of release builds.

The full Cargo lock was checked against OSV with every **542 registry package/version pairs**
queried and the lock unchanged during lookup. Compatible patches corrected the reported
serde_json, URL, rustix, cookie and updater/Windows ZIP findings. Remaining records affect six
locked packages: one Linux GTK `glib` issue with two alias IDs, plus five unmaintained-package
notices (`chrono`, `proc-macro-error`, `zbus_names`, `zvariant`, `zvariant_derive`). The GTK issue
is not a Mac runtime dependency; a GTK major upgrade outside the parent contract was not
forced. Maintenance notices are distinct from vulnerability findings. The cross-platform lock
is therefore **not advisory-free**. Python's complete 42-entry frozen production export had no
known vulnerability in its successful strict audit. Audit results are time-sensitive snapshots,
not a promise about future advisories.

## What still needs real-world acceptance

Automated fixtures do not establish live model/speech quality, Clerk/Supabase deployment state,
installed third-party browser/editor/player behavior, TCC permission prompts, physical shortcut
and mouse stopping, every recorder/share scenario, real multi-display placement or source Undo.
The privacy policy continues to refuse unknown/private targets and unsupported commands.

The owner also retains Apple Team provisioning, publisher signing/notarization, a downloaded
DMG/Gatekeeper test and release/upgrade acceptance. Use [the Mac manual checklist](../desktop/MAC_TESTING.md)
for those steps. No test count here is a claim of universal app compatibility or proof that
every line of the repository is defect-free.
