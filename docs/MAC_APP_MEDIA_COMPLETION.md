# Mac app-control and media completion

Updated December 11, 2026. Branch `feature/macbook` includes freshly fetched Windows baseline
`origin/main` at `52c6e66`. This is the current app/media handoff. Earlier milestone reports and
their test counts are historical. Installed-app acceptance and Apple publisher signing remain
owner work.

## What changed

The same Tauri application now supports **nine optional native control producers**: CotEditor,
TextMate, BBEdit, LibreOffice, Bean, Scrivener 3, iA Writer, FSNotes and **Ulysses**. This is an
extension of the existing signed, local, opt-in control path. Built-in Office/iWork, TextEdit,
Preview, Finder, browser and IDE adapters remain separate and are not counted in those nine.
Eligible additional native apps can still request read-only approval.

Named, focused native **lists** now have the same six vertical selection keys as native tables
and outlines: Up, Down, Home, End, Page Up and Page Down. List typing, Enter, Backspace, Tab,
horizontal navigation, direct container clicks and command shortcuts remain refused. Each event
still requires the original signed grant, complete whole-window proof, safe ancestors, actual
focus, current account/consent and the short native lease. A role name alone grants no authority.

The island supports **eight native players**: Spotify, Apple Music, Apple TV, VLC, QuickTime,
Cog, **Swinsian** and **VOX**. Existing paired-browser and permitted-site media paths remain.
The new players use their actual released scripting dictionaries for reads and fixed commands.
Player discovery consults only public running-process metadata; absent players are never
launched or given an AppleEvent. The original three-second native subprocess budget includes prefilter elapsed time and is divided among
running, unsuspended providers, so adding absent adapters does not shorten existing players'
slices. The synchronous AppKit metadata calls are not themselves preemptible; this is not a hard wall-time guarantee for an unresponsive OS. PID, launch and source are rechecked immediately before every command.

Native scripting dictionaries often expose next/previous commands without reporting whether each
is currently enabled. Those buttons stay usable, and the panel now says **“This player doesn't
report skip availability.”** Permission/other notices take precedence. Browser evidence and
QuickTime's known lack of skip commands retain their exact booleans. The optional wire field
`skip_capabilities_reported` leaves older and Windows payloads compatible.

## App-control sweep

The released identity is necessary but insufficient: the app must expose a positive control
contract fitting the existing privacy policy. The following candidates were reconciled against
the actual Windows Hand key vocabulary and Mac control proofs.

| Producer                                                      | Evidence and final decision                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ulysses                                                       | The [producer](https://ulysses.app/) links [Mac App Store release 1225570693](https://apps.apple.com/app/ulysses/id1225570693?platform=mac). [Apple's release metadata](https://itunes.apple.com/lookup?id=1225570693&entity=macSoftware) identifies `com.ulyssesapp.mac`, version 42.1. [Producer VoiceOver guidance](https://help.ulysses.app/en_US/accessibility/using-ulysses-with-voiceover) documents native writing/organization support. Exact identity added; actual signed runtime and AX proof remain mandatory. Legacy/Setapp/helper/case variants are not implicitly approved. |
| SubEthaEdit                                                   | The [official archive](https://subethaedit.net/SubEthaEdit.zip) identifies release 5.2.4 as `de.codingmonkeys.SubEthaEdit.MacFULL`. [Tagged source](https://github.com/subethaedit/SubEthaEdit/tree/SubEthaEdit-MacFull-5.2.4) confirms native text plus configurable scripts/shortcuts. No inspected stable source-only AX marker separates its main editor from script surfaces. Identity is resolved; generic control remains excluded.                                                                                                                                                  |
| MarkEdit                                                      | [Official release 1.38.0](https://github.com/MarkEdit-app/MarkEdit/releases/tag/v1.38.0) identifies `app.cyan.markedit`. Its dictionary exposes JavaScript evaluation; source uses CodeMirror in a shared webview with extensions, scripts and previews. A `.cm-content` class does not uniquely establish the main source buffer. No new generic WebKit/CodeMirror authority is granted.                                                                                                                                                                                                   |
| Nisus Writer Pro                                              | [Producer menus](https://nisus.com/pro/help/The-Nisus-Writer-Pro-Menus.html) describe executable macros in ordinary Untitled documents and Run Selection as Macro. Native text appearance cannot establish a distinct safe editor. No source-only control adapter was proved.                                                                                                                                                                                                                                                                                                               |
| Smultron                                                      | [Producer](https://www.peterborgapps.com/smultron/) documents shell commands. Its [official 14.5.1 archive](https://www.peterborgapps.com/downloads/Smultron14.zip) identifies `com.peterborgapps.Smultron14`; bundled menus include Run Current Text. No verified source-only AX binding separates command surfaces. No generic control added.                                                                                                                                                                                                                                             |
| Nova, CodeEdit, MacVim, terminals and unsupported web editors | No blanket native role or publisher approval substitutes for a positive main-source contract. Existing supported Monaco/JetBrains/Xcode adapters keep their dedicated rules.                                                                                                                                                                                                                                                                                                                                                                                                                |

The downloaded bundles were inspected as data, never installed or launched. Signature metadata
inspection does not establish Apple chain validity, notarization or installed compatibility.
These exclusions are missing verified producer contracts, not claims that future adapters are
impossible. No verified adapter from this sweep remains partly wired or behind a placeholder.

## Media contract sweep

[The player guide](MAC_MEDIA_PLAYERS.md) describes supported state/source behavior and controls.
Swinsian 3.1.0 and VOX 3.8.1 were inspected from producer release archives, including Info.plist
and their actual `.sdef` dictionaries. Source paths and producer track IDs stay in the scripting
process and become bounded SHA-256 identities. Renderer metadata rejects URL/path-shaped values.
A changed/unknown source refuses; an uncertain mutation is never repeated or redirected.

| Candidate or difference   | Final decision                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| ------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Swinsian / VOX            | Implemented end to end with exact released IDs, fixed reads/commands, source hashing, native arbitration, island labels and synthetic refusal tests.                                                                                                                                                                                                                                                                                                                                            |
| IINA / mpv                | [IINA 1.5.2](https://github.com/iina/iina/tree/v1.5.2) has no scripting dictionary in the inspected complete source inventory. [mpv IPC](https://mpv.io/manual/stable/#json-ipc) requires an explicitly configured socket/FD; IINA plugins require installation. No default exact-process endpoint was verified. No arbitrary socket or plugin/service setup is introduced.                                                                                                                     |
| Roon                      | Its [public API](https://github.com/RoonLabs/node-roon-api) requires a separately registered, authorized and paired extension. This is a different service/pairing integration, outside the existing local native adapter contract.                                                                                                                                                                                                                                                             |
| Clementine / Strawberry   | [Clementine](https://github.com/clementine-player/Clementine) and [Strawberry](https://github.com/strawberrymusicplayer/strawberry) expose MPRIS/DBus in the inspected source, without a verified native Mac dictionary. No new DBus service or guessed endpoint is added.                                                                                                                                                                                                                      |
| Audirvāna                 | Current producer download/feed requests returned HTTP 403 during the sweep. An old user scripting example does not establish the current read/control contract. Not implemented or called OS-impossible.                                                                                                                                                                                                                                                                                        |
| Fidelia / foobar2000      | Fidelia documents a separate remote bridge; no native scripting contract was obtained. The official foobar2000 2.26.3 DMG was listed without mounting using a verified temporary upstream extractor: no scripting dictionary/terminology/resource was present in its 194-path inventory, and extracted Info.plist (`com.foobar2000.mac`) has no scripting definition/enabled flag or URL schemes. No built-in native playback contract was verified; neither player is advertised as supported. |
| Generic foreign sessions  | Inspected [MPNowPlayingInfoCenter](https://developer.apple.com/documentation/mediaplayer/mpnowplayinginfocenter) and [MPRemoteCommandCenter](https://developer.apple.com/documentation/mediaplayer/mpremotecommandcenter) documentation concerns an app's own playback. No verified public GSMTC-style foreign-session enumeration adapter is implemented. Private frameworks, Control Center scraping and undirected media keys remain excluded.                                               |
| Dynamic native skip flags | Inspected Swinsian/VOX/Cog/VLC dictionaries expose commands without current enabled flags. The panel discloses this reporting limit; queue guesses are not substituted for evidence.                                                                                                                                                                                                                                                                                                            |

## Exact remaining boundaries

Every Windows feature family has a reachable Mac path in [the parity map](MAC_PARITY.md).
**Literal identical third-party coverage is not established.** Windows can address media sessions
and deliver app input through different OS interfaces; Mac coverage follows the verified
adapters above. Unsupported producers are explicit compatibility limits rather than hidden stubs.

The unchanged privacy policy still refuses private/ambiguous/unknown source evidence, unrestricted
monitor pixels, arbitrary unknown-app control, unsafe command surfaces and unproved source
attribution. Known app/device call detection cannot prove no possible recorder exists. Universal
invisibility to all third-party recorders is unverified. Xcode keeps its explicit source command;
JetBrains automatic editing is implemented through its own source companion. These restrictions
are not claims that macOS lacks general capture/input APIs.

Manual installed-app tests, real Automation/Accessibility/Screen Recording behavior, browser/IDE
extension activation, publisher signing/notarization and release acceptance remain owner work.
Follow [the Mac manual guide](../desktop/MAC_TESTING.md); it includes this completion's new cases.

## Verification record

- Native: **799 app + 21 helper tests passed**; two opt-in tests ignored. Strict all-target
  Clippy and Rust formatting passed.
- Workspace: **2,478 tests passed** (2,063 JavaScript/TypeScript + 415 Python). Workspace lint,
  TypeScript checks and Python mypy (132 source files) passed.
- Browser: **33/33 desktop-overlay cases passed**. The new notice/control case first exposed
  a fixture click inside the existing debounce; advancing the synthetic clock fixed the fixture,
  without changing production timing or dropping the dispatch assertion. This is not a new
  full notebook UI run. Isolated test servers stopped afterward.
- Native fixtures: synthetic capture/JPEG/OCR/FFI, Safari wake policy, Intel bridge
  cross-compilation and signed browser/Safari/IDE authentication checks passed. JetBrains's
  64 and Xcode's 36 synthetic assertions passed.
- Final Mac debug `.app` built and passed deep/strict local ad-hoc signature verification.
  Apple publisher credentials/signing/notarization were not used.
- Shipped-output secret scanning, repository formatting and Git whitespace checks passed.
- Separate read-only correctness and security/privacy reviews traced the current diff and its
  callers, exact downloaded media dictionaries, signed app grants, cancellation, source hashing,
  provider budgets, one-dispatch mutations and old/Windows payload compatibility. No actionable
  findings remained. An additional documentation review checked counts, exclusions and 167 local
  link destinations; none were missing. The review's synchronous AppKit timing caveat is
  explicitly recorded above.

Synthetic tests exercise production policies and fixed scripts; they do not prove input receipt
or interoperability with installed paid/third-party applications. Remote CI is checked against
the actual pushed commit, separately from local results and earlier green runs. The PR delivery
record reports that current remote state; local evidence is not substituted for remote success.
