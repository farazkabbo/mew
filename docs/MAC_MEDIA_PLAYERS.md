# Mac media player adapters

Current Mac handoff: [core implementation, checks and acceptance](MAC_CORE_COMPLETION.md).
The basic media release scope is **Spotify, Apple Music and supported browser media**. Existing
optional adapters remain available. Source editing includes new writing, local literal replacement
and an explicitly approved bounded rewrite; MacVim also has default-off automatic Apply.
Use [setup and exact contracts](MAC_DEDICATED_INTEGRATIONS.md) for installation.
Automated checks, installed-app acceptance and Apple publisher signing are separate.

Neb's island uses the same product UI as Windows. macOS reads supported players through fixed
public interfaces rather than Windows GSMTC. Opening the panel is explicit; closing it,
pausing/revoking consent or changing account invalidates queued results. The current producer
sweep and exact exclusions are in [the completion record](MAC_APP_MEDIA_COMPLETION.md).

## Eight built-in native players

| Player      | Public adapter                                          | Controls                                                |
| ----------- | ------------------------------------------------------- | ------------------------------------------------------- |
| Spotify     | Existing scripting dictionary                           | Play/pause, next, previous; optional artwork/pins       |
| Apple Music | Existing scripting dictionary                           | Play/pause, next, previous                              |
| Apple TV    | Existing scripting dictionary                           | Play/pause, next, previous                              |
| VLC         | Inspected scripting dictionary                          | Play/pause, next, previous                              |
| QuickTime   | Verified playing unmodified local movie                 | Movie play/rate pause; recording stop/pause is excluded |
| Cog         | `Cog.sdef` currentEntry/playerState                     | Play/pause, next, previous                              |
| Swinsian    | Released 3.1.0 `Swinsian.sdef` currentTrack/playerState | Play/pause, nextTrack, previousTrack                    |
| VOX         | Released 3.8.1 `Vox.sdef` track/uniqueID/playerState    | Play/pause, next, previous                              |

Approved browser profiles use existing bounded HTML audio/video/MediaSession companion adapters.
These are separate from native provider permission and cannot confer capture grants.

## Four configured local providers

| Provider   | Public contract                         | Owner setup / limits                                                                             |
| ---------- | --------------------------------------- | ------------------------------------------------------------------------------------------------ |
| mpv        | Private Unix JSON IPC                   | Signed CLI executable and exact code pin; fixed source/state reads and pause/weak skip controls  |
| IINA       | Configured mpv IPC                      | Exact signed IINA peer and private socket; one instance/window per endpoint                      |
| Clementine | Authenticated local protobuf            | Explicit port/code in private settings file; established kernel peer proof before authentication |
| Roon zone  | Local official MOO/1 WebSocket services | Owner-enabled Registered token, explicit core/zone selection and zone-session controls           |

[Provisioning instructions](MAC_DEDICATED_INTEGRATIONS.md#configured-local-media-setup) include
the exact `setup.mjs` and Neb Roon configuration commands. All four retain local secrets/source
identity, require fresh native peer/code/source checks and never retry an uncertain mutation.
Roon reports explicit capabilities; mpv/IINA/Clementine do not report dynamic skip flags through
these contracts. No provider grants capture or attribution authority.

## Source and state

Cog (`org.cogx.cog`) supplies a loaded entry, explicit playing/paused state and finite nonnegative
length. Swinsian (`com.swinsian.Swinsian`) supplies current track UUID/location/name/artist/duration
and explicit enum state. VOX (`com.coppertino.Vox`) supplies track URL/unique ID/title/artist/total
time and integer state **1=playing, 0=paused**. Wrong types, missing identities, stopped/unknown
states, invalid sources and malformed metadata refuse. Missing optional artists are accepted;
zero-length loaded live/tracker sources do not pretend their duration is known.

Raw source paths and new producer IDs stay in the scripting process and become SHA-256 identities.
They are never opened, sent to a renderer, logged or evaluated as executable source. Only accepted
local/HTTPS source forms qualify. Titles/artists reject URL and common user/volume path forms,
including case variants. No artwork API is invented where the dictionary lacks one.

## Discovery and command delivery

The fixed eight-ID allowlist is prefiltered using public `NSRunningApplication` metadata.
Absent players are never launched or contacted. Duplicate bundle instances refuse. Every JXA
read independently establishes PID/launch/source; controls recheck those and playback state
immediately before one fixed command. Permission/timeout/uncertain mutations are never retried
or redirected to another player.

All native subprocess reads share the original three-second deadline, including elapsed prefilter
time. Only running, unsuspended providers divide that budget. Adding absent players does not
create extra osascript startups or shorten the other providers' shares. Synchronous AppKit
metadata calls are not preemptible, so this is not a hard wall-time guarantee for the OS itself.
Denied/timed-out providers remain suspended for the current panel session; explicit reopen resets
that session. Playing/paused arbitration preserves existing ambiguity refusals and browser rules.

For the eight built-in adapters, existing Automation purpose text covers playback reads/controls.
The four dedicated providers instead require explicit owner configuration. Neither path adds global
media keys, arbitrary socket/command relays, private frameworks or Control Center scraping.

## Skip availability in the UI

The inspected Swinsian, VOX, Cog and VLC dictionaries define next/previous commands without
current enabled flags. Spotify/Music/TV's existing adapter also does not read dynamic flags.
Neb retains those commands and shows **“This player doesn't report skip availability.”** A native
error/permission notice takes precedence. Queue position or repeat state is not treated as an
explicit availability flag. QuickTime has known absent skip commands; browser/companion paths
use their observed capabilities.

The shared optional `skip_capabilities_reported` field records this distinction. Older/Windows
producers omit it without changing their booleans or parser behavior. It is presentation evidence,
not permission to dispatch; the native selected track and worker still authorize each control.

## Primary release evidence

- [Cog dictionary](https://github.com/losnoco/Cog/blob/main/Cog.sdef) and
  [bundle configuration](https://github.com/losnoco/Cog/blob/main/Cog.xcodeproj/project.pbxproj).
- [Swinsian producer feed](https://www.swinsian.com/sparkle/sparklecast.xml) and
  [3.1.0 release archive](https://www.swinsian.com/sparkle/Swinsian_3.1.0.zip), containing exact
  `com.swinsian.Swinsian` Info.plist and `Swinsian.sdef`.
- [VOX producer feed](https://cdn.vox.rocks/vox-player/releases/update.xml) and
  [3.8.1 build 3810.7 archive](https://cdn.vox.rocks/vox-player/releases/versions/VOX-3810.7.zip),
  containing exact `com.coppertino.Vox` Info.plist and `Vox.sdef`.

| Artifact            | SHA-256                                                            |
| ------------------- | ------------------------------------------------------------------ |
| Swinsian archive    | `833ff479f7d9c65382b42508f65393aa0219b198622c41a50c4d600246d68706` |
| Swinsian dictionary | `d90f53c5d43fcf840978dbf787578f09eca1e9a9898452545d3ceed71328795a` |
| VOX archive         | `705e2ab12eacd423cbcabd0844c338f419af4aaf4ab446a044148c453a66cb5b` |
| VOX dictionary      | `3af24cbc9697206569080c14721d6541d44196d3868a2fe414b0ea869bd8c275` |

Archives were inspected as data; no player was installed, launched or queried. This is source
contract evidence, not Apple signature validation or real installed-player interoperability.

## Verification and owner acceptance

The exact production JXA is exercised in 37 VM tests: reads, all three fixed commands, optional
artists/live duration, source/ID/state/process changes, malformed/private metadata, property
failures and one-dispatch uncertain mutations. Rust tests cover exact player/hash/label evidence,
running-provider budgets, suspension, cancellation and arbitration. Parser and browser tests
verify the notice, precedence, enabled buttons and actual outgoing synthetic control action.

Owner checks for each new player: use disposable audio, grant requested Automation, verify state
and controls, change song or quit/relaunch during dispatch, then deny/revoke permission. Test two
playing players, multiple paused players and failed controls; nothing uncertain may repeat. Check
actual latency and absence of paths in the UI. Follow [the full Mac guide](../desktop/MAC_TESTING.md).
