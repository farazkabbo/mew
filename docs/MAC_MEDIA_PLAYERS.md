# Mac media player adapters

Neb's island media panel uses the same product UI as Windows. macOS reads supported players
through fixed public interfaces rather than Windows GSMTC. Opening the panel is explicit;
closing it, pausing/revoking consent or changing account invalidates queued results.

## Native players

| Player      | Public adapter                          | Controls                                                |
| ----------- | --------------------------------------- | ------------------------------------------------------- |
| Spotify     | Existing scripting dictionary           | Play/pause, next, previous; optional artwork/pins       |
| Apple Music | Existing scripting dictionary           | Play/pause, next, previous                              |
| Apple TV    | Existing scripting dictionary           | Play/pause, next, previous                              |
| VLC         | Inspected scripting dictionary          | Play/pause, next, previous                              |
| QuickTime   | Verified playing unmodified local movie | Movie play/rate pause; recording stop/pause is excluded |
| Cog         | `Cog.sdef` currentEntry/playerState     | Play/pause, next, previous                              |

Approved browser profiles use the existing bounded HTML audio/video/MediaSession companion
adapters. They are separate from native provider permission and cannot confer capture grants.

## Cog behavior

Exact producer `org.cogx.cog` is discovered only if already running. Its current entry supplies
source, title, optional artist and finite nonnegative length; playing/paused are explicit states.
Stopped, unknown, missing, malformed or changed evidence refuses. Zero-length live streams and
loaded tracker formats can have a valid identity without pretending their duration is known.

Source paths stay in the scripting process and become SHA-256 identities; they are never opened,
sent to a renderer, logged or passed as executable source. Only safe local/HTTPS source forms
are accepted. Required titles and optional artists reject source URLs and common user/volume path forms. No artwork
API or dynamic skip-availability flag is invented when the public dictionary lacks one.

Before each control, the exact PID/launch/source/state is reread. A failed or uncertain mutation
is never retried or redirected to another player. All native providers share one absolute read
budget; permission/timeouts suspend only that adapter for the current panel session. Ambiguous
playing/paused candidates refuse instead of selecting an arbitrary source. No player is launched
by discovery or command targeting.

The macOS Automation purpose text covers requested browser/file/appearance tasks and playback
reads/controls. The system and existing native consent still decide whether access is available.

## Verification and acceptance

Actual fixed-JXA fixtures test reads and commands, source/state/process changes, unsafe metadata,
property failures, optional artists, tracker/live formats and one-dispatch uncertain mutations.
Rust checks validate Cog's hashed identity and player presentation through the normal provider
selection. These synthetic fixtures do not establish installed-player runtime behavior.

Owner checks: open Cog with disposable audio, grant requested Automation permission, verify
playing/paused display and each control, switch songs before dispatch, then revoke permission or
quit/relaunch during a pending operation. Repeat ambiguity with another native player and test
radio/metadata changes. No uncertain control should repeat. Other players retain their existing
manual cases in [the Mac test guide](../desktop/MAC_TESTING.md).

Public sources: [Cog scripting dictionary](https://github.com/losnoco/Cog/blob/main/Cog.sdef),
[Cog bundle configuration](https://github.com/losnoco/Cog/blob/main/Cog.xcodeproj/project.pbxproj).
