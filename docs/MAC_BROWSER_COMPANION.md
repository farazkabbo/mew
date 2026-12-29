# Mac browser companion

Neb's Mac app keeps the same notebook and native Screen Coach as Windows. The companion is a
small, separately enabled browser extension. It fills a gap in public Mac APIs: a native app
cannot reliably infer whether every browser window is private or control every website's
player. The browser can report its own window state, while Neb verifies which native window
that report belongs to.

## What goes where

- `browser-extension/src`: browser-profile connection, permission requests and a fixed media
  probe. No screenshots, entered form text, notebook credentials or API keys cross this bridge.
- `desktop/src-tauri/src/browser_companion/protocol.rs`: bounded, versioned messages. Every
  reply must match a fresh request, connection, profile, sequence, generation and document.
- `browser_companion/auth.rs`: native process and code-signature checks. A browser name or
  message by itself cannot establish trust.
- `browser_companion/server.rs` and `transport.rs`: local Unix socket, explicit profile pairing and revocation.
  Pairings stay in the user's private application-support folder.
- `browser_companion/install.rs`: explicit per-user browser/channel native-host registration
  (see the matrix below). It refuses unrelated files and symlinks.
- `src/bin/neb-browser-host.rs`: the small helper connecting browser native messaging to Neb.
  It forwards bounded messages; it cannot call an API provider or capture a screen.
- `screen/mac/browser_bridge.rs`: matches a browser window to the exact native process launch,
  focused Accessibility window and unique Quartz geometry. Browser window IDs and Mac window
  IDs are different and are never interchangeable.

Capture still requires the existing local consent, Screen Recording and Accessibility
permissions, ordinary rather than password focus, call checks, target revalidation and OCR
redaction. Pairing does not grant any of those permissions. Missing, private, ambiguous,
changed or disconnected evidence refuses the operation.

## Multiple profiles in one browser

Each profile still pairs independently. Opening a second approved profile no longer makes
capture/Hand fail solely because the browser process has more than one companion connection.
A fresh probe inspects a stable bounded set of up to eight exact trusted connections under one
two-second deadline. One focused nonprivate profile window must uniquely match the actual
native window; a second match, changed profile/connection set, invalid reply, missing reply or
deadline expiry refuses. The selected window/tab/document is refreshed before the final native
check so earlier replies cannot survive changes while sibling profiles were queried.

Retained operations refresh their existing exact profile/connection/window/tab/document mapping
and never fall back to a sibling. Display checks likewise accept an exact existing binding when
an unrelated approved sibling is connected. This adds no private-window access, website grants
or ability to discover arbitrary background content. Hung or unknown sibling evidence can still
refuse a fresh probe; the implementation does not guess which window the sibling owns.

## Browser source attached to a captured frame

A companion-backed frame owns an immutable copy of its connection, profile, native target,
account/generation and browser window/tab/document identity. Capture checks that identity before
and after pixel processing. Later Circle/Clip/source metadata refreshes that exact identity;
a mutable discovery cache for a newer page cannot retarget an older screenshot.

A changed page, revoked/replaced connection, account change or mismatched document refuses the
saved browser source. Legacy Chrome/Brave capture can still use its inspected dictionary privacy
adapter without the companion, but browser title/URL attribution is omitted when no immutable
companion document identity was captured. Generic attribution is preferable to linking old pixels
to a newer page. Display composites keep their existing generic multi-source attribution.

## Local installation and pairing

1. Build the companion with `pnpm --filter @mew/browser-companion build`.
2. Build the Mac application and run the resulting `Neb.app`. Host installation requires the
   embedded helper beside the main executable in the app bundle.
3. In Neb Settings → More, choose the browser and select **Install local browser
   connection**. This registers only this user's native host; it does not force an extension
   into a browser or enable private access.
4. In a Chromium browser, load `browser-extension/dist/chromium` as an unpacked extension for
   development. In Firefox, load the generated Firefox manifest as a temporary development
   add-on. Distribution requires the browser's extension signing/publishing workflow.
5. Open the extension's toolbar and select **Pair this profile with Neb**. In Neb settings,
   refresh profiles, check the browser and signing publisher, then approve the intended profile.
   Each browser profile pairs separately. An ordinary reconnect cannot approve a new profile.
6. On a website where you want playback controls, choose **Enable media on this website** in
   the extension popup. The browser asks for that exact site's permission. A Mac hotkey cannot
   grant website access.
7. Revoke a pairing in Neb to remove native trust. Website permission can also be removed in
   the browser. Removing the native host registration alone does not erase saved pairings.

The development Chromium key in this repository is public extension identification material.
It is not an authentication secret. Production browser-store IDs must be configured in both
the extension and native allowlist. Development app signatures do not substitute for a signed,
notarized release from the owner's Developer ID team.

## Media boundaries

The extension selects a unique HTML audio/video player across at most 32 frames, inspecting
only exact origins the user permitted. The top-level document and selected frame each retain
independent identity. Embedded origins appear as separate permission buttons in the popup;
access to the outer website does not grant access to its cross-origin player.

Play/pause use fixed media methods. Next/previous are enabled only when a document-start hook
observed the website register that public MediaSession action. After granting access, reload
the page so the hook can observe registration. Unsupported browser APIs or absent handlers
leave these controls disabled without breaking ordinary playback. A dispatched skip that
changes the track invalidates the old player; it is never automatically repeated.

Artwork is optional. The extension fetches public image bytes without cookies or referrers,
refuses redirects, bounds time/bytes/dimensions, then converts them into a small JPEG. Native
code independently validates the JPEG before showing it. Artwork failure does not prevent
play/pause. Source and metadata changes rotate media identity, including sites that reuse one
stream URL for different tracks. Changed, private, ambiguous, disconnected or revoked evidence
refuses controls. Native requests never contain arbitrary JavaScript or DOM selectors.

Native media adapters also cover Spotify, Music, TV, VLC and QuickTime using inspected public
interfaces. QuickTime must first expose a playing, unmodified, local movie; an unseen paused
QuickTime document is refused because its public dictionary does not establish recording
absence. Recording stop/pause commands are never used. Native tests and JavaScript mocks do
not establish that every installed player version behaves identically.

## Safari boundary

Safari has a native containing extension, an authenticated App Group socket listener, shared
JavaScript readers and a packaging script. It uses OS-provided host/profile identity and the
existing explicit pairing policy. Chrome/Brave/Edge and Firefox retain their own native-host path.
See [Safari architecture and build evidence](MAC_SAFARI_FEASIBILITY.md) and
[packaging instructions](../browser-extension/safari/README.md).

The default app build leaves Safari unconfigured. Production needs the owner's Developer Team,
matching signing identity and App Group. Development-only ad-hoc compilation is supported, but
does not prove group access or installed Safari behavior. Pairing, profiles, suspension, private
windows and actual media/capture still need acceptance with the final artifact. The optional
data-free wake hint must never launch an unverified browser; nondefault/suspended Safari may
require reopening its extension. An already dispatched website operation cannot be rolled back.

## Manual acceptance

Use a synthetic lesson and a test media page, rather than private browsing data.

- Pair each profile independently; confirm an unapproved profile cannot provide evidence.
- Restart Neb and the browser; confirm the approved profile reconnects and revocation stops it.
- Open normal and private windows side by side; confirm private/unknown windows refuse capture.
- Move/resize a window, switch tabs during a request, navigate and restart the browser; stale
  windows, process IDs, documents and controls must never inherit permission.
- Grant one website media access, verify its unique player's play/pause, then remove access.
  Playback should become unavailable without another action being sent.
- Grant an embedded player's origin separately; test frame navigation, removal and two competing
  players. No old frame or player may inherit control.
- After granting access and reloading, test a site with registered next/previous handlers, then
  a site without them. Missing skip support must not disable ordinary play/pause.
- Check artwork changes, blocked image access and two tracks reusing one streaming URL. Old
  artwork/control identities must not carry onto the replacement track.
- Test Retina and external displays, including negative screen coordinates and overlapping
  browser windows. Ambiguous native mappings must refuse rather than guess.
- With a Circle card or keyboard drawing focused, confirm retained evidence stays tied to the
  original source. Closing/replacing the source must invalidate the session.
- Check TV, VLC and QuickTime movie controls with local synthetic media. Verify QuickTime
  recording documents are unavailable and that disabled skip controls remain disabled.

Automated checks are recorded in the branch's verification results. Browser installation,
real OS focus transitions and playback remain separate manual checks.

## Background and inactive-tab discovery (2026-12-04)

Opening Music can discover a permitted player in a visible browser window behind another app,
including a loaded inactive tab. The media-only `discover_media` operation checks at most eight
normal windows per profile, 32 tabs per window and 64 total tabs, with explicit origin grants.
Private/minimized windows and discarded/internal/local-file tabs are skipped. A window yields
one unique playing source or its sole paused source; competing playback refuses. Titles and
URLs are bounded before inventory serialization. Native code checks at most eight approved
connections under one shared deadline and independently verifies each visible native window.

Media/Control/Artwork revalidate the exact window, tab, document and player without activating
the tab. The capture Probe remains active-tab-only. Media discovery never populates capture
bindings or authorizes screen reading/input. Initially minimized/other-Spaces windows remain
outside initial discovery. Older companions retain their original foreground behavior.

Native read-only Automation denial/timeouts no longer prevent browser discovery. The failed
native provider is suspended for that panel session with an explicit warning; close/reopen
Music to retry it. Failed media controls are not retried or reclassified as successful reads.

For additional display capture, first establish the exact browser mapping through an explicit
foreground Ask/media operation. A separate display proof rechecks account, sole approved
profile, process launch, native window, active tab/document, ordinary AX focus and explicit
Display/multi-window consent. Focus alone and inactive media tabs do not grant capture. Changed
geometry, tabs or documents can require repeating the foreground operation.

## Minimized and off-screen media

Media discovery may inspect loaded permitted tabs in minimized normal browser windows. Native
media identity uses a separate all-window metadata inventory, with exact process launch and
unique geometry matching before publication and controls. A discarded/private/changed tab or
missing/ambiguous native window refuses. Capture probes still require an on-screen active tab;
media playback does not seed display-capture or input permission.

## Browser and channel registration matrix

The settings selector registers the fixed host filename under this user's
`~/Library/Application Support/` directory. It never installs an extension, edits a browser
profile, changes browser privacy settings, or substitutes browser-reported names for native
process identity. These are implemented registration/identity contracts, not live-browser
acceptance results.

| Settings selection                    | Native host subdirectory                                                                                                            | Exact eligible native browser identifiers                                                 |
| ------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| Chrome                                | `Google/Chrome/NativeMessagingHosts`                                                                                                | `com.google.Chrome`                                                                       |
| Chrome Beta                           | `Google/Chrome Beta/NativeMessagingHosts`                                                                                           | `com.google.Chrome.beta`                                                                  |
| Chrome Dev                            | `Google/Chrome Dev/NativeMessagingHosts`                                                                                            | `com.google.Chrome.dev`                                                                   |
| Chrome Canary                         | `Google/Chrome Canary/NativeMessagingHosts`                                                                                         | `com.google.Chrome.canary`                                                                |
| Brave                                 | `BraveSoftware/Brave-Browser/NativeMessagingHosts`                                                                                  | `com.brave.Browser`                                                                       |
| Brave Beta                            | `BraveSoftware/Brave-Browser-Beta/NativeMessagingHosts`                                                                             | `com.brave.Browser.beta`                                                                  |
| Brave Nightly                         | `BraveSoftware/Brave-Browser-Nightly/NativeMessagingHosts`                                                                          | `com.brave.Browser.nightly`                                                               |
| Edge                                  | `Microsoft Edge/NativeMessagingHosts`                                                                                               | `com.microsoft.edgemac`                                                                   |
| Edge Beta / Dev / Canary              | `Microsoft Edge Beta/NativeMessagingHosts`, `Microsoft Edge Dev/NativeMessagingHosts`, `Microsoft Edge Canary/NativeMessagingHosts` | `com.microsoft.edgemac.Beta`, `com.microsoft.edgemac.Dev`, `com.microsoft.edgemac.Canary` |
| Chromium                              | `Chromium/NativeMessagingHosts`                                                                                                     | `org.chromium.Chromium`                                                                   |
| Firefox / Developer Edition / Nightly | `Mozilla/NativeMessagingHosts`                                                                                                      | `org.mozilla.firefox`, `org.mozilla.firefoxdeveloperedition`, `org.mozilla.nightly`       |
| LibreWolf (signed builds)             | `LibreWolf/NativeMessagingHosts`                                                                                                    | `net.librewolf.librewolf`                                                                 |
| Waterfox                              | `Waterfox/NativeMessagingHosts`                                                                                                     | `net.waterfox.waterfox`                                                                   |
| Zen                                   | `Mozilla/NativeMessagingHosts` (shared with Firefox)                                                                                | `app.zen-browser.zen`                                                                     |
| Opera                                 | `Google/Chrome/NativeMessagingHosts`                                                                                                | `com.operasoftware.Opera`                                                                 |
| Vivaldi                               | `Vivaldi/NativeMessagingHosts`                                                                                                      | `com.vivaldi.Vivaldi`                                                                     |
| Arc                                   | `Arc/User Data/NativeMessagingHosts`                                                                                                | `company.thebrowser.Browser`                                                              |
| Safari / Technology Preview           | Embedded Safari app extension and App Group transport; no classic host registration                                                 | `com.apple.Safari`, `com.apple.SafariTechnologyPreview`                                   |

Chrome's older non-side-by-side Beta/Dev and enterprise channel installations share the
stable identifier and directory: select **Chrome** for those installations. Opera's documented
macOS registration shares Chrome's file; removing that connection disconnects both browsers.
The exact manifest can be installed repeatedly, but an unrelated registration is never adopted
or replaced. Pairings still bind each browser's native identifier, signing team and extension
profile separately. Removing a shared registration does not revoke those saved approvals.

All classic relay parents require a valid Apple-anchored signature, nonempty signing publisher
and exact identifier. This intentionally excludes unsigned/ad-hoc Chromium builds even though
a Chromium registration is offered. Browser channels do not inherit Chrome/Brave's inspected
Automation fallback: they need the paired companion and fresh native window mapping. Private,
unknown, stale, revoked or ambiguous evidence still refuses capture and control. Missing
extension APIs fail closed; missing MAIN-world MediaSession hook support disables skip actions.
Safari retains its separate containing-app, signed App Group and Apple platform identity rules.

The implemented list is bounded. Chrome for Testing, Opera GX/developer channels, Vivaldi
Snapshot, other Firefox forks and other Chromium derivatives are not enabled by an engine match.
Custom browser user-data directories are not accepted as registration paths. Browser policies,
minimum extension API versions and release extension signing can still prevent installation.
Live pairing, focus/window mapping, private-mode refusal and media behavior for every row remain
manual acceptance work; pure tests do not prove those OS/browser behaviors.

Registration evidence:

- [Chromium native-host lookup](https://chromium.googlesource.com/chromium/src/+/HEAD/chrome/common/chrome_paths.cc) uses the browser user-data directory plus `NativeMessagingHosts`.
- [Chromium Mac flavor chart](https://chromium.googlesource.com/chromium/src/+/HEAD/docs/mac/flavors_of_chrome.md) distinguishes side-by-side and historical shared Beta/Dev identities and directories.
- [Edge native messaging documentation](https://learn.microsoft.com/en-us/microsoft-edge/extensions/developer-guide/native-messaging) lists its per-channel macOS host directories.
- [Mozilla native manifest documentation](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_manifests#macos) specifies its shared macOS host location.
- [Opera native messaging documentation](https://help.opera.com/en/extensions/message-passing/) specifies Chrome's shared macOS host directory.
- [Brave channel identity documentation](https://support.brave.app/hc/en-us/articles/360039248271-Group-Policy) identifies Beta and Nightly bundles; [Bitwarden's maintained native integration](https://github.com/bitwarden/clients/blob/main/apps/desktop/src/main/native-messaging.main.ts) explicitly registers Brave channel and Vivaldi directories.
- [KeePassXC-Browser's maintained integration guide](https://github.com/keepassxreboot/keepassxc-browser/wiki/Troubleshooting-guide#macos) specifies Vivaldi and Arc's macOS host directories.

## LibreWolf, Zen and Waterfox continuation

The three additional settings choices use the existing Firefox companion build and configured
Firefox add-on IDs. No new extension permissions are requested. They require valid Apple-anchored
browser signatures, explicit profile pairing and the same native window/private-state/account
and immutable captured-document checks as the other companion browsers. Unsigned/ad-hoc builds,
unavailable extension APIs and ambiguous evidence refuse. This is implemented compatibility;
installed browser acceptance is still an owner test.

LibreWolf registers in its own fixed directory. A pre-existing symlink is refused by the existing
installer policy; Neb does not replace or delete the user's unrelated browser configuration.
Zen uses Mozilla's shared host location: installing/removing that registration affects the host
file Firefox also discovers, while saved per-browser/profile pairings remain separate. LibreWolf's
separate registration is unaffected. Brand-specific and `firefox.exe` family blocklist aliases
are enforced. Source labels remain LibreWolf/Zen rather than silently renaming them Firefox.

Sources: [Apple browser identity data](https://github.com/apple/password-manager-resources/blob/main/quirks/web-browser-extension-distribution-information.json),
[LibreWolf native messaging FAQ](https://librewolf.net/docs/faq/),
[Zen native-host lookup discussion](https://github.com/zen-browser/desktop/issues/10622).

Waterfox is explicitly present in the Windows browser-family inventory, so the Mac closeout also
adds its exact signed identifier and separate fixed `Waterfox/NativeMessagingHosts` location.
The upstream macOS directory provider explicitly chooses Waterfox for user native manifests;
it is not inferred from Firefox's engine. Its brand and Firefox-family blocklist aliases and
source labels follow the same native policy. The test-only Windows inventory is reconciled
against exact Mac companion identities so future named-family omissions fail the native suite.
Source: [Waterfox directory provider](https://github.com/BrowserWorks/Waterfox/blob/current/toolkit/xre/nsXREDirProvider.cpp),
[native manifest loader](https://github.com/BrowserWorks/Waterfox/blob/current/toolkit/components/extensions/NativeManifests.sys.mjs),
and the Apple browser identity data linked above.

Waterfox's upstream loader also supports a Mozilla compatibility fallback. Neb installs/removes
only its primary Waterfox host file and never removes another browser's shared registration.
To disable trust rather than merely remove one discovery path, revoke that profile in Neb;
removing a manifest alone does not erase profile pairing.
