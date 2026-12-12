# Safari native transport contract

The embedded native handler obtains host PID/launch from
`SFSafariApplication.getHostApplication`, and the profile from `SFExtensionProfileKey`.
JavaScript cannot supply either value. The dedicated broker authenticates the exact signed
embedded extension before accepting the first frame. The handler authenticates the exact
containing Neb process before writing any frame.

The first group-socket frame is bounded JSON with a little-endian UInt32 byte length:

```
{type:"safariHostHello",version:1,hostPid,hostLaunchUnixMs,osProfile,profileId,epoch,pairRequested}
```

`osProfile` is a lowercase OS UUID, or `default` only when the OS key is absent.
`profileId` is the extension's 32-character lowercase hexadecimal ID; `epoch` is a fresh
native-generated 32-character hexadecimal connection token. The native broker profile is the
first 32 hex characters of SHA-256 over UTF-8:
`neb-safari-profile-v1\n${osProfile}\n${profileId}`. Subsequent native requests use a Safari-only outer frame:
`{type:"safariRequest",deadlineUnixMs,request:<existing wire request>}`. The deadline comes from
the broker's actual remaining monotonic work budget converted at dispatch to Unix milliseconds.
Responses use the existing wire response protocol. The handler translates only the profile
ID; all other binding fields remain unchanged and the broker independently validates them.

The web extension uses these `sendNativeMessage` envelopes:

| JavaScript → handler                                | Handler → JavaScript                                                                                |
| --------------------------------------------------- | --------------------------------------------------------------------------------------------------- |
| `{type:"nebSafariConnect",message:helloOrPair}`     | `{type:"nebSafariConnected",epoch}`                                                                 |
| `{type:"nebSafariPoll",epoch}`                      | `{type:"nebSafariRequest",epoch,expiresAtUnixMs,message:request}` or `{type:"nebSafariIdle",epoch}` |
| `{type:"nebSafariResponse",epoch,message:response}` | `{type:"nebSafariIdle",epoch}`                                                                      |
| `{type:"nebSafariDisconnect",epoch}`                | `{type:"nebSafariDisconnected",epoch}`                                                              |

Invalid input or unavailable transport returns `{type:"nebSafariError"}` without echoing input.
Every operation is OS-profile scoped. A late operation cannot name another profile's epoch.
Polling has a 750 ms deadline and returns idle only if no frame header byte was read; partial
frames, mismatches, malformed input and uncertain writes close the session. A response must
match the one pending request. The web port awaits response completion before polling again.
There are at most eight native sessions and one pending request per session. Idle sessions
expire after 15 seconds; a reconnect creates a fresh epoch and closes the prior socket.

No URL, PID, profile UUID, filesystem path, code-signing requirement, arbitrary JavaScript or
DOM selector is accepted from JavaScript. Pairing approval remains in Neb. This transport
provides browser evidence; all native window, consent, call, focus, permission, capture,
redaction and input checks remain in the shared broker and Screen Coach paths.

The broker deadline is checked before JavaScript dispatch, invalidates the shared bridge epoch
through a local expiry timer, and is carried internally into serialized media controls. Both
isolated play/pause and MAIN-world skip refuse expired commands immediately before mutation.
The native handler refuses responses after that same absolute deadline. This prevents a late
browser API result or delayed script injection from reviving an expired native control. The
public Chrome/Firefox wire request schema is unchanged.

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
