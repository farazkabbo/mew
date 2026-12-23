# Explicit local media integrations

Neb supports owner-configured **mpv, IINA, Clementine and Roon zone sessions**, supplementing its
eight built-in native-player adapters and approved browser media. Start with the
[canonical setup and privacy guide](https://github.com/farazkabbo/mew/blob/feature/macbook/docs/MAC_DEDICATED_INTEGRATIONS.md#configured-local-media-setup)
and [verification record](https://github.com/farazkabbo/mew/blob/feature/macbook/docs/MAC_DEDICATED_VERIFICATION.md).

## Owner setup

No repository checkout is required. In Finder, right-click Neb.app → Show Package Contents →
`Contents/Resources/source-companions`. Copy the relevant ZIP to a writable folder outside the
app and extract it. The online reference links above describe architecture and acceptance; the
steps here are sufficient for installation.

Extract `neb-media-setup.zip`. It contains `media-companion/setup.mjs` and this guide. Install
Node.js 22 or later separately; no Node package installation is needed. In Terminal, change to
the directory containing that extracted `media-companion` folder (the repository root also works
for contributors). Use the exact trusted already signed executable. Choose only the
provider you want. Setup verifies its signature and creates an owner-only code pin; it never
launches/queries a player, changes player settings, installs a daemon or starts a listener.

```sh
node media-companion/setup.mjs mpv /absolute/path/to/mpv
node media-companion/setup.mjs iina /Applications/IINA.app/Contents/MacOS/IINA
node media-companion/setup.mjs clementine /absolute/path/to/Clementine --settings /absolute/path/to/clementine-settings.json
node media-companion/setup.mjs roon /absolute/path/to/RoonAppliance --settings /absolute/path/to/roon-settings.json
```

For mpv/IINA, set the player's `input-ipc-server` yourself to the absolute socket path printed by
setup. IINA exposes this in advanced settings → Additional mpv options. Keep one instance/window
on the endpoint and the socket at `0600`. Signed CLI mpv works without an app bundle; unsigned
binaries refuse. Ad-hoc signatures qualify only through explicit owner pinning and do not prove
an Apple publisher. See [mpv JSON IPC](https://mpv.io/manual/stable/#json-ipc) and
[IINA's option](https://github.com/iina/iina/discussions/6032).

For Clementine, enable its own remote authentication and obtain the actual port/code. Create a
regular JSON file you own, set it to mode `0600` with `chmod 600 /absolute/path/to/clementine-settings.json`,
and enter the two actual numeric fields in your editor. Its shape is `{"port": YOUR_PORT,
"authCode": YOUR_CODE}`: replace both placeholders with numbers before running setup. The settings
input must be an owner-only `0600` regular JSON file with numeric `port` and `authCode` only.
Never pass the code as an argument. The resulting pin also retains that code. Neb uses the
[public protobuf contract](https://github.com/clementine-player/Clementine/blob/master/ext/libclementine-remote/remotecontrolmessages.proto),
without DBus, library/download requests or general remote-command access.

For Roon, create your own regular JSON settings file, set it to `0600` with
`chmod 600 /absolute/path/to/roon-settings.json`, and enter `{"port": YOUR_PORT}` with your actual
numeric port substituted. The private settings file initially contains numeric `port` only, for the actual local
API endpoint. Pin the process owning that connection (`Roon`, `RoonServer` or `RoonAppliance`).
Then run explicit setup mode in the same built Neb executable:

```sh
"/absolute/path/to/Neb.app/Contents/MacOS/mew-desktop" --configure-local-media roon
```

Enable **Neb local zone controls** in **Roon Settings → Extensions** while it waits up to two
minutes, then choose one printed zone number. Setup obtains/persists opaque core/zone IDs and the
Registered token without playback commands. No manual ID extraction, LAN discovery or guessed
port scan is needed. Normal reads require completed zone selection. Rerun the command to choose
a different zone. See the [official API](https://github.com/RoonLabs/node-roon-api) and
[transport service](https://github.com/RoonLabs/node-roon-api-transport).

## Authority, revocation and data

Pins are `$HOME/.neb-media/<producer>.json` (`0600`) in an owner-only `0700` directory. Setup
refuses existing pins, links, unsafe permissions/owners and unsigned binaries. A trusted update
requires explicitly removing the old pin and provisioning the new hash. Roon's separate
`roon-token.json` is private and tied to the core. Remove the pin to revoke access; disable the
player endpoint/extension yourself and remove its Roon token when clearing stored approval.

Unix sockets authenticate kernel peer UID/PID, birth, canonical executable and exact code pin.
TCP requires the established reverse kernel socket tuple to belong to the pinned process before
sending a Clementine code, Roon token or handshake. A listener, banner or reported PID is not
proof. Connections go only to the configured `127.0.0.1` port, without DNS/proxy/general relay.

Open Music explicitly with visible unpaused overlays. Closing/hiding it, account changes, pause,
reset and changed pins/processes/endpoints invalidate pending work. Two fresh matching snapshots
and an immediate identity check precede one fixed control; uncertainty never retries. **Roon
zone** controls the chosen zone session, not a proved current queue item or foreground source.
Clementine has no per-command ACK here, so dispatch does not prove execution.

Only bounded accepted title/artist/state reach the local panel. Raw paths/URLs become native
hashes; tokens, codes, core/zone IDs and executable paths never enter the renderer or logs. No
source is opened/evaluated or sent to a model, and no artwork is fetched through these providers.
mpv/IINA/Clementine do not report dynamic skip flags here; the panel discloses that limit. Roon
uses explicit transport capabilities. Media grants no capture or generic input authority.

## Verification

Contributor-only checks with a repository checkout: `node --test media-companion/setup.test.mjs` uses disposable files and mocked codesign. Native
fixtures cover bounded protocols, kernel peer/pin changes, cancellation, source/state guards and
one-dispatch uncertainty. They are not installed acceptance. Test disposable playback, all three
controls, ambiguity, updates, revocation, endpoint replacement, slow reads, account changes and
panel closure using [the owner checklist](https://github.com/farazkabbo/mew/blob/feature/macbook/desktop/MAC_TESTING.md#dedicated-source-and-configured-media-acceptance).
