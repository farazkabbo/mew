# Safari authenticated native companion

Continue the user-authorized Mac parity implementation. Starting checkpoint `670611c` has the non-Safari improvements tested and pushed. No release team credentials or personal Safari changes are authorized/needed for source compilation.

## Native boundary and ownership

- Root owns Rust `browser_companion/{protocol,auth,server,transport}.rs`, new `safari.rs`, target-specific Foundation features and local Settings status.
- Browser worker owns `browser-extension/safari/` Swift handler/metadata, `src/safari-native.js`, its runtime shim/tests, and `desktop/scripts/build-safari-companion.mjs`/packaging tests. Coordinate all shared edits.
- Actual extension executable: `Neb.app/Contents/PlugIns/NebSafariExtension.appex/Contents/MacOS/NebSafariExtension`; code identifier `app.mew.desktop.safari`.
- Main/extension Info key `NebSafariAppGroup`; socket basename `neb-safari.sock` inside the OS-provided group container. No guessed home path, shell, XPC helper or browser settings changes.

## Authentication and wire contract

The existing Chromium/Firefox listener keeps its exact sibling-helper plus real signed browser-parent proof; Safari is **not** admitted through that path. A separate group listener first authenticates the exact embedded extension's live socket process, valid code signature, path and matching publisher. The handler independently authenticates the exact containing Neb executable and publisher. Ad-hoc peers are development-only; release signatures must chain to Apple and share a nonempty team.

The extension obtains host PID/launch from public `SFSafariApplication.getHostApplication`, and the OS profile UUID from `SFExtensionProfileKey`. Missing profile means the documented default context; wrong-typed/present profile refuses. JavaScript cannot supply either field. Broker independently checks actual Safari/Technology Preview signature, process launch and liveness.

First length-prefixed frame (maximum 16 KiB) is exclusively:

`{type:"safariHostHello", version:1, hostPid, hostLaunchUnixMs, osProfile, profileId, epoch, pairRequested}`

`osProfile` is the lowercase OS UUID or `default`; `profileId` and `epoch` are 32 lowercase hex characters. No second Hello frame. Native profile = first 32 lowercase hex characters of SHA256(UTF8(`neb-safari-profile-v1\n` + osProfile + `\n` + JS profileId)). Origin is fixed `safari-extension://app.mew.desktop.safari/` plus osProfile. OS profiles remain independently pairable across reconnects. Requests/replies retain existing nonce, sequence, generation, bounded payload and document/player guards; the handler rewrites only the native/JS profile field at this boundary.

Safari background uses `sendNativeMessage` through a virtual port: `nebSafariConnect` → `nebSafariConnected(epoch)`; `nebSafariPoll(epoch)` → `nebSafariRequest(epoch,message)` or `nebSafariIdle`; `nebSafariResponse(epoch,message)` → idle; disconnect closes the exact session. At most eight OS-profile sessions and one pending request each. Poll up to 750ms; serialize response before the next poll. Stale epochs and unsolicited replies refuse. Native byte I/O uses absolute deadlines and bounded buffering.

## Safety and verification

- [x] Protocol framing/role/profile/epoch validation and deterministic cross-language profile-hash tests.
- [x] Mutual signature/path/publisher and host-launch tests with synthetic processes; no real browser reads.
- [x] Bounded virtual-port/session tests, wrong OS profile/epoch/reply, cancellation/reconnect and no uncertain mutation retries.
- [x] Optional group endpoint validates signed App Group entitlement and OS container; absence/configuration failure leaves other browsers usable with explicit local status.
- [x] Packaging produces a real `.appex` with copied extension assets, native handler, sandbox/group entitlements and fixed identifiers. Owner-configurable Team/AppGroup; unsigned source build is separate from signed runtime acceptance.
- [x] Independent security review, native/JS/workspace tests, strict Clippy, unsigned extension and Mac bundle build, CI and manual guide update.

Capture/media still use existing native process/window mapping, ordinary focus and private-state policies. Safari native transport alone does not authorize capture/input or website access. External-recorder exclusion and arbitrary native media enumeration remain separate documented OS limits.

## Final integration evidence (December 5)

- Main through `52c6e66` is merged, with Windows native safety helpers shared in the final tree.
- Full native suite: 662 app tests and 14 helper tests passed; two opt-in tests ignored. Strict
  all-target Clippy passed after the final Safari wake changes.
- Browser extension: 82 tests passed, including actual production Swift extension linking and
  synthetic socket/session tests. Native signature fixtures reject wrong-path/role and fake
  Safari peers. Capture/wake fixtures use synthetic data; no browser is queried or launched.
- Independent review resolved stale Mac callback authority, PID-only focus restoration,
  unbounded Safari wake queuing and unverified default-Safari wake routing. Optional wake
  coalescing can lose a hint; it is documented as best-effort and grants no execution authority.
- Workspace lint/types/tests, web production build, dependency audits and secret scan passed.
  Final bundle packaging and browser-suite closeout are recorded in the PR.

- Final Mac debug app rebuilt and its helper/containing-app development signatures verified.
  A temporary app copy embedded the real Safari extension and passed deep/strict signature
  checks. No installation, Safari launch or personal settings change was performed.
- Full browser run: 124 passed, two skipped, four failures. The settings fixture was updated
  for the new safe default; all 36 tests in the affected overlays/tour/tutor suites then
  passed with unchanged timeouts and no retries. Final-head CI remains a separate check.
