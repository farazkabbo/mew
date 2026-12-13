# Dedicated Mac source and media integrations

The owner authorized implementation, dedicated plugins/configured local bridges, tests, reviews,
documentation and branch delivery. This supersedes the earlier no-new-plugin/setup assumption,
not the existing privacy policy. Installed acceptance and Apple publisher signing remain owner
work. Current [setup/contracts](../../MAC_DEDICATED_INTEGRATIONS.md) and
[verification/review](../../MAC_DEDICATED_VERIFICATION.md) describe the resulting implementation.

## Implemented design

Eight built-in media adapters remain: Spotify, Music, TV, VLC, QuickTime, Cog, Swinsian and VOX.
Four configured providers supplement them, through the existing explicit island Music actor:

- mpv/IINA use private fixed Unix sockets, exact executable/identifier/CDHash pins, kernel peer
  UID/PID, process birth and fresh source/state checks. Signed CLI mpv needs no app bundle.
  Owner-only directories/pins/sockets are mandatory. A socket's broad producer authority is
  never exposed as a general command proxy. Unsigned binaries refuse.
- Clementine uses fixed public protobuf and explicit owner-configured loopback port/authentication.
  Established reverse kernel TCP tuple attribution to the pinned process precedes code disclosure.
  Reads suppress playlist songs/download mode; only fixed playback controls are exposed.
- Roon uses official MOO/1 registry/pairing/ping/transport services over pinned bounded WebSockets.
  The owner runs the same Neb executable's explicit setup command, enables the extension in Roon
  and selects one displayed zone. Native code persists opaque core/zone IDs and a private token.
  The unit of authority is a **zone session**, not an invented current queue-item identity. Two
  fresh matching snapshots include returned ordered queue IDs, metadata/state and explicit flags.

No LAN discovery, guessed endpoint, DNS/proxy, player launch, general command relay or new backend
is introduced. Secrets are used only after native peer verification. Reads share bounded budgets;
configuration/process/source changes invalidate identity; one uncertain mutation never retries.

## Source-only new writing

The explicit Write intent has a reachable source-only form for MarkEdit, Nova and MacVim. It sends
only the user's instruction/app label, not screenshot, source buffer, path, selection text or gathered
material. Server checks conservatively refuse requests depending on unseen content and non-insert
results. Native/source guards require an empty caret. Existing image-based clients retain behavior.

All three require an existing exact signed native **read** grant, one focused ordinary source
window, current account/consent and cancellation guards. They do not join capture classification
or receive generic native/browser input authority. Installing a producer never grants pixels.

- MarkEdit uses fixed embedded JXA/source programs to reach its published actual EditorView.
  Immutable CodeMirror state, selection and one-use nonce are compared synchronously before one
  literal source transaction. Model/config text cannot supply executable JavaScript. No plugin
  or separate service installation is needed.
- Nova uses the existing bounded IDE transaction and explicit Apply, with a workspace-local
  Cancel-first confirmation before source snapshot/helper launch. Actual active TextEditor and
  canonical local document identity are independently matched to the exact focused native
  AXWindow's AXDocument before Offer and Commit. Signed main/runtime location and birth checks
  are supporting producer evidence, **not OS-attested XPC parentage**. Missing/directory/remote
  document evidence refuses. Public queued atomic edits expose no revision CAS; changed or
  uncertain completion never retries. No automatic mode is implemented.
- MacVim uses a signed GUI/Vim parent chain, exact source/buffer/window/tab/changedtick/selection/
  mode/options and lifecycle guards. Fixed synchronous buffer primitives form one Undo block.
  Terminal/command/macro/remote/readonly and ambiguous contexts refuse. No automatic mode exists.

Nova/MacVim retain the existing one-slot, two-minute pending lifetime and five-second bounded
Offer/Ready/Commit/Result transaction. All mutations use normal source Undo, never save/build/run
or an interpreter. A missing ACK can mean the operation happened; no automatic rollback is claimed.

## Packaging and owner activation

The Mac app includes optional Nova, MacVim and media-setup ZIPs, standalone guides and a SHA-256
manifest. Extraction needs no checkout; media provisioning needs separately installed Node22+
and no downloaded Node packages. Installation, trust, player settings and Roon extension approval
remain explicit owner actions. MarkEdit's fixed bridge is built in. Setup and tests cannot claim
installed editor/player interoperability, real permission behavior or publisher signing.

## Rejected alternatives and acceptance

Generic native text/WebKit approval cannot establish source versus command surfaces. Private media
frameworks, undirected media keys, arbitrary scripts/sockets and background capture are excluded.
SubEthaEdit/CodeEdit, unsafe macro/command surfaces, Strawberry/DBus and arbitrary unsupported
producers have no implemented dedicated contract; their exclusion is not a claim of OS impossibility.

Each implemented adapter has a reachable caller, owner setup/packaging, production-policy fixtures,
separate correctness/security review and truthful installed acceptance instructions. Preserve the
legacy shared schema, privacy, account/cancel behavior and Windows paths. The verification record
contains final gate results; remote CI is evaluated against the actual delivered revision separately.
