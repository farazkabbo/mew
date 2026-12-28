# Installed Mac app test sessions

## Resumed live checks — 2026-12-28 UTC

Continued from `f6894d7` with the normal ARM64 release bundle and the owner's existing account.
The owner approved AppleScript **only for app activation**, which made the real foreground
TextEdit target reachable without changing Neb's focus or privacy checks. The app's native
executable was unchanged; the local frontend/API included the device-management correction.

| Area                 | Observed result                                                                                                                                                                                                                                                                                                                                                                                              |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Signed-in devices    | The embedded Settings page initially failed with an API 401. After the client fix and normal API restart, it displayed the real **This Mac** record and connection/last-use dates; `/v1/devices` returned 200. No existing device was revoked.                                                                                                                                                               |
| Native reconnection  | Used the ordinary notebook Sign out → Continue with browser → approve the existing account flow. Native Start then reported **Screen Coach has a connected native account**. The original notebook remained; the disposable notebook retained two chapters and all 15 local pages. No credential was read or entered by the agent.                                                                           |
| Island and selection | Opened the actual toolbar through Helpers, selected Rectangle, activated the approved TextEdit document and opened the drawing overlay. The tool's drag still produced no usable selection/card. Capture, redaction, screen answers and Neb typing are **not** recorded as passed. Restored Freehand.                                                                                                        |
| Microphone           | The live toolbar switched its microphone on and off, a real `/api/stt/token` request returned 200, and the webview's microphone permission prompt appeared. The approved Allow action was attempted, but the control tool reported a window change/capture error. No committed transcript, spoken answer or microphone-quality pass is claimed.                                                              |
| Browser registration | Chrome's local native host was installed through More and independently observed on disk. More reported zero connected/pending profiles. Removed that temporary registration through the UI and verified the manifest was gone. No browser extension/profile trust was created.                                                                                                                              |
| Companion signing    | `codesign` reported `Signature=adhoc` and no Team ID for both the actual release app and its helper. The release peer verifier requires anchored signatures and a matching publisher; the ad-hoc exception is debug-only. This release artifact cannot complete browser/IDE relay authentication before signing. Safari was explicitly unconfigured. No check was relaxed to make pairing appear successful. |

### Device-management fix and review

The existing database deliberately does not grant the authenticated role SELECT on `user_id`
or `token_hash`. Filtering on the former, or returning wildcard columns after revocation, is
therefore refused even for the correct owner. User operations now select only permitted columns
and use the verified owner's JWT with the existing RLS policies. The store rejects a missing
session or a different caller before HTTP. There is **no migration, new grant or service-key
fallback** for user operations.

The account-deletion webhook uses the separate service registry and an explicit `user_id`
predicate, since that deleted owner no longer has a session. Regression tests exercise the real
route and preserve its internal-secret requirement. Database fixtures retain cross-owner,
private-column, unauthorized update and unrevoking refusals. Focused code/security review
followed both caller paths; no additional actionable finding remained in this diff.

### Cleanup and next physical inputs

Saved visible overlays, Screen Coach and click/type back to **off** through Settings; verified
the persisted values independently. Focused-window scope, call/microphone pause, redaction,
blocked apps and zero additional app approvals were preserved. CATCH ME and Handoff stayed off.
The temporary host registration is removed, the selection tool is cleared and Freehand restored.
Native account sign-in remains connected. The app and normal localhost servers remain running;
system volume/mute were unchanged.

The next physical step is one rectangle around **Two plus two equals four.** in the disposable
TextEdit document. The resulting card unlocks the remaining typed screen/answer/save/control
checks. A real spoken question, real global shortcuts/cancellation, pen/display/recording
observations and signed installed companions remain acceptance work. The [current checkpoint](../desktop/MAC_TESTING.md#current-checkpoint--2026-12-28)
keeps these distinct from automated coverage and the publisher-signing blocker.

## Follow-up — 2026-12-27

Resumed from `9510e7d` using the same normal ARM64 Mac bundle and real signed-in account.
The hosted frontend and local API included this follow-up's fixes; the native executable did
not change. Earlier passes below were retained rather than counted as new live observations.

| Area                 | Observed result                                                                                                                                                                                                                                                                                                                                                             |
| -------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Cold PDF downloads   | With both PDF caches disabled in a disposable local diagnostic factory, the synthetic PDF rendered in the Mac app and eight real Supabase Storage reads returned 200. Owner/session checks and RLS remained active.                                                                                                                                                         |
| PDF session recovery | A second run injected exactly one Storage 400 `InvalidJWT` response. The updated API classified it as 401, the frontend renewed the original verified Clerk session once, and eight subsequent real uncached Storage reads returned 200. The Mac app visibly displayed the PDF text. This is an injected-failure integration test, not proof of the historical 400's cause. |
| VLC media controls   | Opened a two-track playlist of original nonmusical test tones. Neb displayed the actual VLC track; Pause, Play, Next and Previous changed VLC's real playback state/track, independently checked in VLC. One initial discovery timed out; reopening Music while VLC was playing recovered. Playback was stopped afterward.                                                  |
| Screen selection     | Opened only the disposable TextEdit document and activated the actual selection overlay. The computer-control tool could not reliably deliver the physical drag through that overlay. No successful screen image/redaction or Neb-generated typing is claimed. The owner chose to continue independent checks.                                                              |
| Microphone           | Automated cancellation/restart and browser audio-engine checks passed. A real spoken question and microphone quality remain unverified. An earlier token request returning 200 does not establish microphone recording or transcription.                                                                                                                                    |
| Companions           | Browser/native peer fixtures, JetBrains's real SDK package build and Xcode's SDK/type checks passed. Installing, pairing and operating the extensions in live browser/IDE profiles was not completed.                                                                                                                                                                       |

The test notebook now has **two chapters and 15 local pages**, including the additional synthetic
PDF imports. Existing notebooks/documents were not changed. The one-shot diagnostic factory is
an ignored local test artifact; the normal API was restored after the PDF check. It adds no
shipping endpoint, auth bypass, service-key fallback or RLS change.

### Fixes and review

Storage 400 authentication/service failures no longer appear to the user as a missing PDF.
Read-only PDF metadata/image/text requests can renew their original verified session and retry
once after 401. Uploads, writes and other GETs (including lesson generation) are never replayed.
Missing objects remain missing; unsuccessful renewal remains unauthorized; upstream error text
and tokens do not enter the new logs or client errors.

Screen Coach voice cancellation now invalidates pending token/microphone/socket completions,
stops late microphone handles and prevents old transcripts from being submitted in a new turn.
A new gesture can replace an old one still starting or waiting for its committed transcript.
Regression tests failed before each fix and passed afterward. Focused code/security review
traced caller identity, retry boundaries, late completions and cleanup; no further actionable
finding remained in that scope. See the [automated ledger](MAC_AUTOMATED_VERIFICATION.md) for
the commands and exact test boundaries.

### Cleanup and remaining acceptance

Restored visible overlays, Screen Coach and click/type to **off**, restored **Freehand**, and
restarted Neb to clear the temporary selection session. The cleanup used the documented local
preference file after the UI tool timed out; only those three consent values changed. Focused
window scope, call/microphone pause, blocked apps and optional redaction preferences were
preserved. No new macOS permission grant, native app approval or browser/IDE pairing was made.
System volume/mute were unchanged. The normal app and localhost web/API services remain running.

Physical selection/capture/redaction, actual Neb typing, a spoken microphone question, live
companion activation and other installed producers remain open acceptance cases. The current
native Settings view also reported Screen Coach's separate native account as disconnected;
verify/reconnect that scoped account before resuming cloud Screen Coach actions. Browser/Clerk
sign-in and the live PDF/account checks above succeeded. Do not infer native Screen Coach
connectivity from that browser session alone.

## Initial session — 2026-12-26

This records observed interactions with the normal **Neb 0.1.7 release bundle on ARM64 macOS
26.6.2**, using a real signed-in account and the configured services. It is separate from the
isolated native automation profile and from Apple publisher signing/notarization.

Source started at `dae730d` on `feature/macbook`. The frontend and API included the local fixes
described below; the native executable was unchanged. Neb used `http://localhost:3000`, with
FastAPI on `127.0.0.1:8000`. The app and these two servers were left running for the owner.
No claim is made about an installed production download or a deployed backend update.

## Observed results

| Area                 | Result and evidence                                                                                                                                                                                                                                                                   |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Account              | The owner completed browser sign-in. The normal Mac app reached the desk. `/status` passed Clerk sign-in, FastAPI token verification and an owner-scoped Supabase/RLS profile query.                                                                                                  |
| Notebook structure   | Created the disposable **Mac acceptance 2026-12-26** notebook, Notes/Review chapters and another Notes page. Desk and chapter/page navigation reflected the changes.                                                                                                                  |
| Basic ink/history    | Simple canvas input created replay history. Undo reset it; Redo restored it. Returning to the page retained the history; replay entered its running state. This was mouse input, not handwriting or pressure validation.                                                              |
| Search               | The jump palette found the test notebook, chapters and pages. Enter opened the highlighted page.                                                                                                                                                                                      |
| Restart persistence  | Quit the normal app and relaunched it. Authentication, notebook structure and the original local ink/replay history remained.                                                                                                                                                         |
| Notebook tutor       | Asking on sparse test ink produced “What question are you working on?”; the tutor and recognition requests returned 200. This checks live delivery, not general model accuracy.                                                                                                       |
| PDF import           | The first three-page synthetic PDF exposed the storage-read problem below. After the fix, another import returned success; all three image and text requests returned 200, and the PDF text was visibly rendered under the notebook canvas.                                           |
| Course ingestion     | The successful PDF became course material. Study showed three proposed concepts, their descriptions, prerequisites and page references. Accepting the plan opened the study list.                                                                                                     |
| Lessons and practice | Opened Forces and Net Force. The generated explanation, source references, worked example and three practice questions appeared. Entered “Net force”, revealed the model answer, selected “I had it” and observed “Recorded: correct on your own.” A second question's hint appeared. |
| Quiz                 | Quiz me generated a question about Newton's first law. Hint and Show answer displayed the expected hint and model answer. End quiz was invoked; return navigation to the desk succeeded. A complete scored quiz was not attempted.                                                    |
| Spaced review        | Review showed the test course, the checked Forces concept scheduled to return in three days and a new unpractised Newton's Laws concept. This verifies the saved practice result reached the review UI, not the long-term scheduling quality.                                         |
| Unified Settings     | Opened account settings inside native Settings. Light appearance saved; restored the original **Same as this device** appearance. The account Shortcuts page displayed the corrected Mac instructions and the capability-limited status message.                                      |
| Island/media UI      | The actual island toolbar and Music panel were observed. With no active media, Previous/Play/Next were disabled and the empty-state message appeared. No external player playback or seek was tested.                                                                                 |

The disposable notebook was left in the account with **two chapters and nine local pages**:
three ordinary chapter pages and two imports of the three-page test PDF. Generated course and
practice progress were also left for inspection. The TextEdit fixture and PDF are under the
ignored `desktop/src-tauri/target/manual-acceptance/` directory. No existing user notebook or
document was deleted or edited.

## Defects fixed during this session

### Immediate PDF page/course reads

A successful upload was followed by failed page reads and “couldn't become course material”.
The live logs showed successful storage upload/metadata operations, but initial authenticated
storage downloads returned 400 and the API consequently returned 404. The upstream reason for
those storage responses was not established.

After a successful upload, the API now seeds its existing **bounded, owner-keyed PDF cache**
with the bytes it already validated and stored. Immediate image, text and course requests no
longer require a second download. Regression cases cover all three routes when the store cannot
immediately return bytes, plus cache isolation between owners. Existing parsing limits, session
verification, storage/RLS credentials and cache limits are unchanged.

The live retest verified rendering and subsequent course/lesson generation. This does not prove
that an uncached cloud download after cache eviction or a backend restart will always succeed;
the original upstream 400 remains a separate diagnostic limit. A direct browser navigation to
the authenticated image API was refused by the existing cross-site request guard; that is not
a cold-storage test, and the guard was not bypassed.

### Misleading Mac shortcut warning

The embedded account-settings webview intentionally lacks the main window's native shortcut
status capability. Its unknown result previously looked like a failed shortcut registration.
The help now distinguishes **unknown**, **unavailable** and **registered**. The actual embedded
Settings view displayed the new message. No IPC capability or permission was added.

The Hub also uses platform-appropriate voice instructions, and the settings description now
scopes the two-key rule to notebook shortcuts rather than all native shortcuts.

## Privacy and cleanup

The owner explicitly approved temporary visible overlays, Screen Coach and, separately, guarded
click/type in the disposable TextEdit file. All three settings were restored to **off** and
saved. The original capture scope, call pause, blocked apps and optional email/phone redaction
choices were preserved; there were zero additional native-app approvals. CATCH ME and Watch
were not enabled. No macOS permission grant was changed, and system volume/mute were unchanged.

No Neb-generated click or text insertion was completed in TextEdit. Simulated global keys were
inconclusive; intermittent computer-control screenshot failures also interrupted some native
observations. These are not recorded as successful capture/input tests. The temporary overlay
session was cleared by quitting/relaunching the app.

## Storage boundary discovered during testing

A separate browser profile saw the notebook/chapter names but did not have this Mac webview's
pages or ink. That matches the current local-first design: **notebook/chapter tree metadata
syncs; page records and ink stay in the current browser/webview's IndexedDB**. Same-origin tabs
can share local state; a separate browser profile or device cannot restore those pages from the
tree alone. Uploaded PDF originals and course data are separately stored in Supabase.

Sources: [repository](../frontend/src/features/notebook/repository.ts),
[page opening](../frontend/src/features/notebook/NotebookApp.tsx), and
[PDF storage migration](../backend/supabase/migrations/20261102000000_notebook_pdfs.sql).
This is a shared web/Windows/Mac product boundary, not a Mac port regression.

## Automated checks and remaining acceptance

The complete code gate passed: **2,122 JavaScript/TypeScript/Node tests and 419 Python tests**,
with formatting, lint and type checks. The earlier native run passed **855 app + 25 helper
tests**; no native source changed afterward. Focused Playwright reruns passed **nine Chromium
and nine WebKit cases** across shortcuts, hydration and PDF/course workflows. See
[the automated ledger](MAC_AUTOMATED_VERIFICATION.md) for commands, earlier native UI coverage
and exact limits. Focused code/security review found no additional actionable defect in these
fixes; the unresolved cloud-read diagnostic above is retained explicitly.

Not established by this session: physical global-key delivery, microphone/audio quality, genuine
handwriting/pressure, screen capture/redaction on external windows, Neb's actual external clicks
or typing, native SHOW/DO/CATCH scenarios, browser/IDE companion activation, media playback,
multiple displays, capture visibility in recording software, update delivery, Intel installed-app
behavior or Apple signing/notarization. Those remain named acceptance cases in
[the checklist](../desktop/MAC_TESTING.md); they must not be inferred from the passes above.

The full Notion direction is still broader than the implemented product. Team spaces, work
cards, shared live sessions and complete offline/model routing remain roadmap work; see
[the direction review](PRODUCT_DIRECTION_REVIEW.md).
