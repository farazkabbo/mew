# Mac native code map

The notebook UI and backend are shared with Windows. This directory supplies native Mac
behavior: permissions, windows, capture, input and local application integration. Shared
validation and state machines stay in the parent `screen` directory.

Read [the parity ledger](../../../../../docs/MAC_PARITY.md) and
[manual guide](../../../../MAC_TESTING.md) before changing a feature. Start at `mod.rs` for
module declarations, then follow the feature's caller rather than reading every file in order.

| Area                    | Main entry points                                                                              | Responsibility                                                                     |
| ----------------------- | ---------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| Consent and lifecycle   | `runtime.rs`, `settings.rs`, `settings_account.rs`                                             | Local settings, cancellation generations and the unprivileged hosted account child |
| Screen questions        | `ask.rs`, `service_call.rs`                                                                    | Voice ownership, validated intent routing, authenticated bounded requests          |
| Capture and privacy     | `capture_session.rs`, `display_policy.rs`, `display_composite.rs`, `pipeline.rs`, `privacy.rs` | Revalidate target/permissions, acquire only authorized pixels, OCR/redact locally  |
| Native browser evidence | `browser_bridge.rs`, `browser_mode_native.rs`                                                  | Bind approved browser evidence to the actual native process/window                 |
| Drawing and tutoring    | `drawing.rs`, `circle.rs`, `annotate.rs`, `overlay.rs`                                         | Scoped selection, tutor steps, ink and focus-safe panels                           |
| Saving                  | `clip.rs`, `source_meta.rs`                                                                    | Preview/crop, saved entries and exact source attribution                           |
| Learning                | `study.rs`                                                                                     | Notes Check, quizzes, walkthroughs and Watch                                       |
| Input and guidance      | `hand.rs`, `actions.rs`, `cursor_runtime.rs`, `cursor_ax.rs`                                   | Independently authorize each native input or observed control                      |
| Local chores            | `chores.rs`, `chores_rename.rs`, `chores.js`                                                   | Allowlisted actions, Finder inventory, confirmation and safe renaming              |
| Media                   | `media.rs`, `companion_media.rs`, `media_discovery.rs`, `media_thumbnail.rs`                   | Known native players, scoped browser playback and bounded artwork                  |
| Handoff                 | `handoff_runtime.rs`, `handoff_crypto.rs`                                                      | Local encrypted timeline, package preparation and confirmed receiving              |

The transport lives outside this directory in `src/browser_companion/`: `protocol.rs` defines
bounded messages, `auth.rs` authenticates native peers, `server.rs` owns pairing/jobs,
`transport.rs` owns socket deadlines and wire sequencing, and `install.rs` registers only the
local host. That bridge cannot grant capture/input permission.

Most files have local `#[cfg(test)]` modules. Run the whole native suite for cross-module
changes; Node tests also cover fixed JXA adapters and bundled settings behavior. Synthetic tests
must not query personal windows or deliver real desktop input.

## Dedicated source and media contracts

Read [the setup and architecture guide](../../../../../docs/MAC_DEDICATED_INTEGRATIONS.md)
for the optional source/media producers. `source_access.rs` authorizes only dedicated source
operations; it cannot grant capture or generic input. `source_write.rs` calls the existing
authenticated Write service without an image or document content. `markedit_source.rs` owns
the fixed MarkEdit bridge. Nova/MacVim use the shared `ide_companion` broker outside this
directory; only JetBrains has its separately enabled automatic source mode.

`media_ipc.rs` owns private mpv/IINA Unix sockets and local media lifecycle. `media_local.rs`
adds explicitly pinned IPv4 loopback peers; `media_clementine.rs` and `media_roon.rs` contain
fixed producer protocols. These adapters join the existing media actor and cancellation budget.
Roon targets an owner-selected zone session and does not establish current-item provenance.
None of these modules may become a general script/command/socket proxy.
