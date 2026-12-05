# Safari companion: implemented source and acceptance boundary

Updated 2026-12-04. The Safari companion now has a real native app extension, authenticated
app-group socket transport, shared JavaScript reader, native broker integration and packaging
script. This replaces the earlier template-only feasibility result. Safari loading, app-group
access and actual browser behavior still require owner acceptance with the intended signatures.

## Architecture

The handler in `browser-extension/safari/SafariWebExtensionHandler.swift` gets the actual
host application through `SFSafariApplication.getHostApplication`. JavaScript cannot supply the
host PID or launch date. The OS-provided `SFExtensionProfileKey` establishes the Safari profile;
an absent key means the default profile, while a present wrong-typed key refuses the message.
Apple documents the [native messaging boundary](https://developer.apple.com/documentation/safariservices/messaging-between-the-app-and-javascript-in-a-safari-web-extension).

The native handler connects only to `neb-safari.sock` inside the configured app-group container.
It verifies Neb's actual socket peer, executable path, process launch and signing publisher.
The Rust broker independently verifies the exact embedded extension peer and Safari's native
Apple-signed process identity. This is a separate listener and authentication path: Chrome and
Firefox keep their existing browser-parent authentication.

A native hash namespaces the JavaScript profile ID under the OS Safari profile. Every socket
has a fresh epoch. Explicit pairing approval and revocation remain in Neb; a reconnect cannot
approve a new profile. A bounded native long poll carries the existing request/reply protocol.
The Safari-specific wrapper preserves the broker's absolute deadline through delayed browser
APIs and serialized controls, so a late completion cannot revive an expired media mutation.
See [the transport contract](../browser-extension/safari/TRANSPORT.md).

Browser IDs remain distinct from Quartz window IDs. Shared native mapping, consent, private
state, focus, calls, permissions, capture indicator and OCR redaction checks still govern
Screen Coach. The transport supplies evidence; it does not grant capture or input permission.

## Packaging and owner configuration

The [packaging script](../desktop/scripts/build-safari-companion.mjs) compiles the real native
handler for every architecture in a built Neb.app, embeds its `.appex` and Safari web assets,
merges the configured app group into Neb's entitlements, sets `NebSafariAppGroup` in the signed
bundle metadata, then signs and verifies the extension and containing app. It never installs,
launches or changes Safari settings. Use a copy of the built app for packaging.

Release packaging requires the owner's real Developer Team, matching signing identity and
Team-prefixed app group. The default build has no configured Safari group and does not open a
Safari endpoint. Configuring the signed capability and loading the extension are explicit
release/acceptance steps, not source-code substitutes. Apple explains
[app-group ownership](https://developer.apple.com/documentation/xcode/configuring-app-groups).

A development-only ad-hoc build compiles without paid credentials. Apple also documents
[unsigned Safari extension development](https://developer.apple.com/documentation/safariservices/running-your-safari-web-extension).
That does not establish release publisher trust or prove the OS will grant the unsigned group
container. Both the extension's development flag and the Rust debug build are required for the
ad-hoc development policy. Do not distribute this build.

## Evidence and remaining acceptance

Verified locally without opening Safari or using browsing data:

- The real native extension linked for macOS 14 on Apple Silicon and Intel targets.
- Synthetic socket-pair tests exercise profile hash compatibility, OS UUID typing, bounded
  frames, native/JavaScript profile translation, epoch/reply binding, partial reads, expired
  deadlines, uncertain writes and closed peers.
- JavaScript tests exercise the virtual native port, request expiry, late browser API refusal,
  serialized mutation expiry, pairing and unchanged shared browser paths.
- A temporary copy of a real Neb.app was packaged with the native `.appex` and web assets;
  deep/strict ad-hoc code-signature verification passed.

These results demonstrate source/build and synthetic protocol behavior. They do not establish
Safari's installed runtime behavior. The owner still needs to verify group access, extension
loading, normal/private windows, separate profiles, pairing/revocation, restarts, late messages,
window/tab/document changes and real media/capture behavior with the final signed artifact.
Follow [the Safari build and acceptance guide](../browser-extension/safari/README.md), then the
standard Mac manual tests. No personal Safari settings, profiles or Developer accounts were
changed during implementation.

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
