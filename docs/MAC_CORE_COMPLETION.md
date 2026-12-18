# Mac core implementation and acceptance

This is the current core handoff for `feature/macbook`. The branch includes `origin/main`
through `52c6e66`, verified again before delivery.
The release target for media is **Spotify, Apple Music and supported browser media**.
Existing optional adapters are retained; this work adds no players or new media setup requirements.
The shared notebook, account/API features and existing Screen Coach workflows remain in the
same Tauri project as Windows. Installed-app testing and Apple publisher signing are owner work.

## App control

Native Hand now has a separate contract for fixed standard commands. The student's own local
request must explicitly ask for the operation in **Do** mode. A model action or a request in
Show mode cannot grant this permission. A Cancel-first native dialog names the one operation
and explains that the application may run its own configured behavior, such as save tasks.

Before that dialog, Neb retains the actual focused source control, editor and window. Save
also requires a canonical existing local document identity. After confirmation, it checks the
same source objects/document, account, runtime, source approval, focus and exact unique enabled
menu item again. It invokes the fixed public Accessibility action once, rather than sending a
configurable keyboard chord. Cancellation, deadline, permit expiry and source identity are
checked after the last potentially blocking proof. An uncertain OS result is never retried.

The accepted English menu routes are producer-specific. VS Code and VSCodium stable/Insiders
support Find, Save and New Text File (the latter also implements a new source tab). TextEdit,
CotEditor and TextMate have their verified standard routes; BBEdit adds its verified Save.
Cursor retains its source context-menu path, but does not inherit another producer's menu
labels. Changed, localized, ambiguous or undocumented items refuse. Existing adapters and
ordinary input do not acquire new generic menu authority.

Opening a source context menu ends that Hand operation. Neb does not inherit permission to
execute its menu items. Other confirmed new/save operations also finish after one operation.
The Monaco Find continuation has a distinct query-only proof: the exact writable Find input
must belong to the verified visible Find dialog, original source editor and workbench. Replace
mode, command palettes, terminal/chat/webview ancestry and any unrelated dialog remain refused.
The independent whole-window privacy scan must identify that same dialog and query.

## Source editing

There are three distinct operations:

| Operation                  | Data sent to a provider                                                | How it applies                                                                             |
| -------------------------- | ---------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| New source writing         | The user's instruction only                                            | Inserts new content at an empty caret                                                      |
| `Replace selection with …` | None for this local literal path                                       | Replaces the chosen range with the exact supported literal, without trimming or truncation |
| Rewrite selected source    | Only the explicitly approved bounded selection and rewrite instruction | Replaces the same original range after the complete validated result                       |

The original `source_only` request contract remains unchanged. Contextual rewriting uses a
separate strict `selected_source` request with at most 2,000 UTF-16 units, window scope and no
screenshot, document path, whole buffer or gathered material. Local native checks and the
shared provider redactor both refuse protected content rather than silently replacing source
with redaction placeholders. Hidden formatting/control characters and invalid or oversized
model results refuse before any partial replacement is disclosed or applied.

A producer acknowledgement is not evidence of human consent. Neb's own native Cancel-first
preview displays the exact approved excerpt and records the user's decision. The source must
retain its original immutable state, revision, selection and lifetime through the owned modal
transition and return to the same source. A third app, another control, extra focus transition,
source change, expired session or account/permission change cancels the pending edit. No
ordinary source lease relaxes its focus rules to make this flow succeed.

The original source lease is checked during request preparation and dispatch. Once approved
text is accepted for transmission, it cannot be recalled from networking buffers or a provider.
A later source change cancels future work and prevents applying the replacement; it never
causes newly changed text to be collected or shared. This is not a claim of an atomic document
check and socket write. The native preview explains this before the user chooses to share.

MarkEdit uses its fixed public source bridge and immutable editor-state transaction. Nova and
MacVim use their explicitly trusted producer packages and the signed native relay. The relay
covers the entire arm/resume/verify/offer/ready/commit/result exchange, with bounded waits and
single-use nonces. Their plugins still recheck the original source before one literal change.
An uncertain or queued outcome is not automatically retried.

MacVim's optional automatic mode is disabled by default and process-scoped. It retains a
source lease captured before preparation and uses the bounded metadata watcher; it never
collects context or approves disclosure automatically. Polling uses cheap source identity,
changedtick and selection checks, with native UTF-16 counting and full validation at the edit.
CRLF byte positions and exclusive Visual selections use the actual buffer representation.
Nova and Xcode retain explicit Apply under their supported public APIs.

## Automated verification

The completion record below is updated with observed final-tree results before delivery.
Synthetic tests and compilation do not establish installed-app interoperability.

| Gate                                                                      | Result                                                                                                                                                                    |
| ------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Native unit/relay regressions, strict Clippy and formatting               | 849 app tests and 25 helper tests passed; 2 existing opt-in tests ignored; strict Clippy and Rustfmt passed                                                               |
| Workspace tests, lint and typechecks                                      | 2,120 JavaScript/TypeScript tests passed; lint and typechecks passed                                                                                                      |
| Backend tests and mypy                                                    | 415 tests passed; 132 source files checked                                                                                                                                |
| Complete browser E2E                                                      | 133 passed; 2 existing Windows-only screenshot skips; all 135 tests across 30 files accounted for, including the drawing benchmark                                        |
| Native consent/peer/capture/IDE fixtures                                  | Passed: consent phase/focus, signed browser/Safari/IDE fixtures, capture/OCR, media peer, Xcode, JetBrains and headless Vim; ARM execution and relevant Intel compilation |
| Frontend and Mac app builds, package integrity and local ad-hoc signature | Passed optimized frontend build, Mac debug app bundle, deep/strict local ad-hoc verification; 4 resource SHA-256 hashes, 3 ZIP CRCs and 18 exact source entries verified  |
| Independent code/security review and finding closure                      | Findings corrected and independently re-reviewed; no remaining actionable finding in the scoped app-command, source transport/relay and E2E review                        |

The two ignored native tests require separate opt-in environments; they were not silently
counted as passes. Browser screenshot checks restricted to Windows are reported as skips on
this Mac. No installed producer was launched or controlled for these automated checks.

The production dependency gate (`pnpm audit --prod --audit-level high`) passed with no high
or critical advisory. Two moderate transitive `semver` advisories remain
([GHSA-rfgr-cjwv-66j6](https://github.com/advisories/GHSA-rfgr-cjwv-66j6), versions 6.3.1 and
7.8.5). This gate does not mean the dependency tree has no advisories.

## Review closure

Independent app-control and security review checked the final retained source/window/document
binding, explicit local Do request, Cancel-first confirmation, unique producer menu routes,
single dispatch, final cancellation/deadlines and query-only Find proof. Findings about late
dispatch, retargeting, generic command authority and menu continuation were corrected.

Independent source review checked native consent separately from producer acknowledgements,
the actual provider redactor, exact literal preservation, original immutable source through
focus changes, cheap MacVim polling and complete visible replacement validation. It also found
and closed the actual native helper's missing two verification exchanges and the first-body-read
source guard. The final transport review confirmed caller-thread proof and refusal before the
first source bytes are accepted by the HTTP SDK; it did not claim atomic socket transmission.

The E2E review checked complete test coverage, real persistence assertions, test-only credentials and
unchanged production rate rules. Its cancellation finding was fixed: a Playwright exit status
of 130 or 143 stops the runner immediately. Review evidence concerns inspected code and
synthetic fixtures; installed OS behavior remains owner acceptance.

## E2E corrections

The original introduction failure was a development-server manifest race: Webpack could expose
an empty manifest and return HTML 500 for a valid settings update before the API handler ran.
The test server now uses Next's default Turbopack path, avoiding the observed shared Webpack manifest race.
The test still requires a successful API acknowledgement and persistent account state.

The complete suite also exposed synthetic tests sharing one local user's production-style
notebook/course rate budget. Resetting account contents alone does not reset that budget; a fast
full suite can spend 120 course reads per minute across independent scenarios. Setup now resets
test data directly in its isolated backend through an ephemeral authenticated loopback service.
Persistence assertions observe the real browser write and then read account state once.

The default full E2E runner discovers the complete test inventory through Playwright and runs
each file sequentially with fresh services, local data and rate state. An independent actual
Playwright discovery check reconciled all 135 test IDs across 30 files: each is selected exactly
once, including the drawing benchmark. Direct arguments still run the ordinary targeted CLI.
Real browser requests retain normal authentication,
origin checks and production rate rules. No production quota is increased, no retry hides an error
and no assertion is dropped to obtain a pass. Final observed results belong in the table above.

## Owner acceptance

Use [the Mac checklist](../desktop/MAC_TESTING.md) and the standalone companion guides. Test real
permissions and revocation, signed producer versions, source changes during generation, Undo,
Escape and movement cancellation, fixed native commands, Find, original document binding,
explicit excerpt consent, literal whitespace/Unicode/CRLF and optional MacVim automatic mode.
For basic media, test Spotify, Apple Music and one supported paired browser/site. Additional
player integrations are not required for the basic release acceptance scope.

Publisher signing, notarization, extension activation/provisioning and direct-download release
acceptance remain owner steps. Unsupported producers and uncertain/private source evidence
continue to refuse. This record makes no universal third-party compatibility promise.
