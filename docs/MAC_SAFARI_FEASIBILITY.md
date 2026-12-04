# Safari companion: native integration boundary

Reviewed 2026-12-04 against the installed Xcode 27.2 SDK and Apple's current public
SafariServices documentation. Safari remains **unimplemented in the authenticated native
broker**. The existing Safari JavaScript bundle is not a working Safari connection.

## What the local toolchain can do

A paid Apple Developer membership is not necessary to compile a macOS Safari extension or
try an unsigned extension locally. Apple documents the developer setting that temporarily
allows unsigned extensions. Release signing and notarization remain a separate requirement.
[Apple: running a Safari web extension](https://developer.apple.com/documentation/safariservices/running-your-safari-web-extension)

Apple's converter successfully generated a macOS containing app and native `.appex` from
`browser-extension/dist/safari`. The temporary probe lives outside the repository under
`/tmp/neb-safari-converter-probe`; it was not launched or installed. Its default native handler
only echoes input, so it is deliberately not copied into production source. The unsigned
containing-app and extension build succeeded with `CODE_SIGNING_ALLOWED=NO` and
`CODE_SIGNING_REQUIRED=NO`. The converter initially generated inconsistent parent/extension
bundle IDs; correcting the temporary parent ID to `app.mew.desktop.safari.probe` allowed
embedded-binary validation to pass. Compilation alone would not make that template a Neb relay.

## Why the existing native host does not work for Safari

Chrome and Firefox launch `neb-browser-host`, which connects to Neb's private Unix socket.
Neb authenticates the exact sibling helper executable, its signing publisher, and its live,
signed browser parent. Pairing then approves that browser publisher and extension profile.
The helper independently authenticates Neb before forwarding messages.

Safari instead delivers JavaScript native messages to a sandboxed app extension. The host-name
argument does not select a Chromium/Firefox native host. Messages in the other direction use
the containing macOS app's `SFSafariApplication.dispatchMessage` API and the web extension's
native port. Safari 17 provides an OS profile UUID in `SFExtensionProfileKey` to the handler.
[Apple: Safari native messaging](https://developer.apple.com/documentation/safariservices/messaging-between-the-app-and-javascript-in-a-safari-web-extension)

That app extension is not the sibling `neb-browser-host` process with a browser parent expected
by `browser_companion/auth.rs`. Its sandbox also cannot simply share Neb's existing private
Application Support directory. The broker's configured origin allowlist accepts only the
configured Chromium and Firefox identities. Adding `com.apple.Safari` to a browser list does
not resolve any of these transport or ownership requirements.

## Minimum safe implementation still required

1. Package a real Safari native app extension in the signed Neb bundle, including shared web
   assets, a fixed extension identifier, native handler, and explicit sandbox entitlements.
2. Implement a dedicated authenticated IPC channel between that native handler and Neb. A
   suitable public mechanism is an app-group XPC service or group-container Unix socket.
   Validate the actual connecting process's exact embedded extension, code signature and
   publisher; authenticate Neb to the handler too. Do not trust a claimed bundle ID, PID,
   profile UUID, URL, or ordinary same-user socket access.
3. Provision an owner-controlled app group for release. Apple's macOS group naming convention
   can bind container access to a Developer Team ID. Development and release authentication
   must remain separate; an unsigned build cannot establish a release publisher identity.
   [Apple: app groups](https://developer.apple.com/documentation/xcode/configuring-app-groups)
4. Bind the OS-provided Safari profile key to the extension profile and connection epoch.
   Route outgoing requests and replies to that exact profile; reject other profiles, stale
   replies and unsolicited payloads. Reconnects cannot approve new profiles. Preserve the
   existing bounded framing, nonce, generation, sequence and document checks.
5. Establish and revalidate Safari's actual native process launch and window ownership through
   that trusted extension path. The current browser-parent proof is not available by merely
   launching a helper from the containing app. Keep browser window IDs distinct from Quartz
   window IDs; reject ambiguous native process/window mappings and unknown/private state.
6. Integrate this adapter into the broker without changing Chrome/Firefox authentication.
   Add native transport/identity/refusal tests plus real Safari tests for sandbox access,
   profiles, restart, private windows, navigation, disconnection, revocation and media control.

The native IPC adapter, profile routing, exact Safari ownership proof, broker integration and
runtime verification are implementation work still outstanding. This is not solely a missing
Developer Team ID. No insecure fallback, arbitrary localhost relay, sandbox exception or
synthetic successful pairing is introduced to conceal that gap.

## Evidence and validation limits

The investigation inspected `browser_companion/auth.rs`, `transport.rs`, `protocol.rs`,
`src/bin/neb-browser-host.rs`, `screen/mac/browser_bridge.rs`, the extension runtime and the
installed SafariServices headers. It generated and compiled a temporary Apple template; it did
not access Safari profiles, change Safari settings, enable an extension, read browsing data,
or test an authenticated Safari connection. Full Xcode build results are recorded separately
in the closeout verification; generated templates and build products remain outside Git.
