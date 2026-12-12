# Safari native companion

Safari uses the same web media/privacy reader and native broker as the other browsers. Its
native messaging transport is different: an embedded Safari web extension receives requests
through `NSExtensionRequestHandling`, with the actual host from SafariServices and the profile
UUID from the OS. `TRANSPORT.md` specifies the bounded relay envelopes.

The handler opens only the configured app-group socket. Both sides authenticate the actual
native peer, exact executable path and signing publisher. The broker independently verifies
Safari's Apple signature, PID and process launch. JavaScript supplies none of those OS fields.
Each OS profile namespaces its JavaScript profile ID, and each connection has a fresh epoch.
Pairing approval, revocation, deadlines, exact native-window mapping, capture privacy and media
source checks remain in the shared Rust paths.

## Build and package

Build the normal Neb Mac app and browser web assets first. Package a **copy of the built app**,
using its canonical absolute path; the command embeds and signs the native extension and
updates the app's signed Info.plist and app-group entitlement. It also explicitly resigns
Neb's fixed `neb-browser-host` sibling with the same publisher before signing the containing
app, preserving Chrome/Firefox's mutual relay authentication. It does not install or launch it.

```sh
node browser-extension/build.mjs
node desktop/scripts/build-safari-companion.mjs \
  --app /absolute/canonical/path/Neb.app \
  --app-group YOURTEAMID.app.mew.desktop.shared \
  --identity 'Developer ID Application: Your Organization (YOURTEAMID)' \
  --team YOURTEAMID
```

Use an owner-controlled, provisioned group and the same publisher for Neb and its extension.
This optional step is deliberately separate from ordinary Mac builds. A bundle without the
`NebSafariAppGroup` key does not start the Safari listener. The release native authentication
refuses ad-hoc or mismatched publishers. Shipping still requires the owner's signing,
notarization and distribution workflow.

For a temporary local build, the script accepts `--development --identity -` with an explicit
local group identifier. That compiles the handler's development-only peer policy. The Rust
app must also be built in debug mode for its corresponding development policy. This proves
packaging/compilation; whether the OS grants the unsigned group container and loads the
extension remains a separate local acceptance check. Do not distribute this development build.
Apple documents [unsigned Safari development](https://developer.apple.com/documentation/safariservices/running-your-safari-web-extension)
and [app-group ownership](https://developer.apple.com/documentation/xcode/configuring-app-groups).

## Synthetic verification

The JavaScript tests run with the other browser-extension tests:

```sh
node --test browser-extension/test/*.test.mjs
```

The native session tests use only socket pairs and synthetic messages:

```sh
xcrun swiftc -module-cache-path /tmp/neb-safari-modules \
  -target arm64-apple-macosx14.0 -o /tmp/neb-safari-native-tests \
  browser-extension/safari/NativeSession.swift \
  browser-extension/safari/PeerIdentity.swift \
  browser-extension/safari/SafariSessions.swift \
  browser-extension/safari/NativeSessionTests.swift
/tmp/neb-safari-native-tests
```

They never open Safari, access a browser profile, capture a screen, or send native input.
The packaging integration was verified on a temporary copy of a real Neb.app, including a
linked native `.appex`, bundled web assets and deep/strict ad-hoc signature verification.
That is distinct from Safari loading and runtime acceptance.

## Owner acceptance

Enable the embedded extension in Safari using Apple's development instructions for an unsigned
local build, or the signed installation for release. No Chrome/Firefox native-host registration
is required. Open the extension popup, request pairing, then explicitly approve that profile in
Neb. Grant website media access separately.

Check normal versus private windows, separate Safari profiles, profile ID copying, reconnect,
revocation, browser/app restart, renamed or replaced bundles, wrong signatures, expired epochs,
window movement, active-tab changes and loaded inactive media tabs. Confirm an unknown private
state, unapproved profile or unavailable app-group channel refuses evidence. Verify that old
requests cannot mutate a replacement tab/player. The standard Screen Coach manual tests for
consent, permissions, secure focus, calls and OCR redaction still apply.

Once a browser media method or website handler has been invoked, cancellation cannot roll it
back. Expiry refuses late dispatch and stale completions; it does not promise instantaneous
revocation of an already dispatched operation. An uncertain mutation is never automatically
retried. Verify this boundary with the final signed browser installation.

## Safari background lifecycle

Safari MV3 background content is nonpersistent. The JavaScript transport opens a real
`runtime.connectNative` port and attaches its native message/disconnect listeners before its
asynchronous profile handshake. Neb's containing app uses the public
`SFSafariApplication.dispatchMessage` API after writing a Safari request. The push contains only
a fixed wake hint; it carries no URL, profile identifier, request, content or authority.
JavaScript discards its payload and starts one coalesced authenticated poll. A closed native
port invalidates the virtual connection, so old events cannot revive its epoch. Timers remain
a local fallback while the background is running; they are not the only request notification.

Apple documents [the native port and containing-app message route](https://developer.apple.com/documentation/safariservices/messaging-between-the-app-and-javascript-in-a-safari-web-extension).
The [dispatch API](<https://developer.apple.com/documentation/safariservices/sfsafariapplication/dispatchmessage(withname:toextensionwithidentifier:userinfo:completionhandler:)>)
targets the user's default Safari, including Technology Preview when that is the default.
These APIs do not establish a guarantee that an already unloaded MV3 page will recreate its
port, or that a nondefault Safari instance receives the wake. Verify loading, suspension,
closed-popup behavior, app/browser restart, separate profiles and default-browser variants
in the final installed artifact. An unavailable background remains a refusal; no stale
request or uncertain control is retried to conceal it.

The native wake is deliberately best-effort and bounded to one queued/in-flight hint. It
rechecks the authenticated host PID/launch, live bundle, request expiry and the current default
HTTPS handler's exact Safari bundle/path on the main queue. Unknown/nondefault browser state
skips the hint without launching anything. A hint coalesced behind an expired queued wake may
also be lost; the live authenticated poll remains the fallback. This is not a guarantee of
waking an unloaded background, nor authority to route controls to another Safari instance.
