# MacVim source companion

This optional Vimscript plugin inserts one prepared Neb **new-content** response at an empty
normal-mode source caret. It uses fixed buffer APIs and has no automatic mode. Source-only Write
uploads the user's instruction, not an image, existing source or path; selected ranges and requests
to rewrite, fix or continue unseen content refuse. See the
[canonical guide](https://github.com/farazkabbo/mew/blob/feature/macbook/docs/MAC_DEDICATED_INTEGRATIONS.md#macvim-explicit-apply) and
[verification record](https://github.com/farazkabbo/mew/blob/feature/macbook/docs/MAC_DEDICATED_VERIFICATION.md).

## Owner setup

No repository checkout is required. In Finder, right-click Neb.app → Show Package Contents →
`Contents/Resources/source-companions`. Copy the relevant ZIP to a writable folder outside the
app and extract it. The online reference links above describe architecture and acceptance; the
steps here are sufficient for installation.

1. Install `autoload/` and `plugin/` in a Vim package such as
   `~/.vim/pack/neb/start/neb-source/`. The production path requires the MacVim GUI, UTF-8,
   job/channel, blob conversion, SHA-256 and timer APIs. The inspected official release was
   [MacVim r184](https://github.com/macvim-dev/macvim/releases/tag/release-184), Vim 9.2.1252.
2. Connect Neb's account, enable Screen Coach, visible overlays and click/type consent, then
   explicitly approve signed MacVim for **reading** in Privacy → Other native apps. Keep exactly
   one UI window open, including hidden/minimized windows, and an ordinary local writable buffer
   focused. The plugin/read grant grants neither capture nor generic native input.
3. Run `:NebTrust`, choose your verified Neb.app, inspect app/helper hashes and explicitly choose
   Trust. Cancel is the default. Trust stays in RAM for this Vim process; restart or rebuilding
   Neb requires trust again. `:NebResetTrust` clears it. Development builds have no publisher pin.
4. Ask Neb for self-contained new content, then return to an empty normal-mode caret and run
   `:NebApply`. `<Plug>(NebApply)` is supplied for optional mappings. Although the local primitive
   can represent visual ranges, the native source-only flow rejects every nonempty selection.
5. Inspect the result and use normal Vim Undo if needed. `:NebCancel` and native Escape/stop cancel
   pending work; cancellation cannot undo an operation already dispatched.

## Source and transport contract

The signed UI is `org.vim.MacVim`; its exact bundled `Contents/MacOS/Vim` child identifies as
`Vim`. The inspected released executables use publisher team `WG3S88DD2E`. The helper derives the
UI PID through that actual producer chain; a plugin-reported PID is not authority. Native account,
consent, signed read grant, window/focus, lifetime and cancellation checks remain independent.

The plugin launches only `/usr/bin/codesign` for trust and trusted fixed
`neb-browser-host --macvim-editor`, using direct argv. No shell, remote expression, generated
command, terminal, save/build/run, clipboard, network listener or plugin telemetry is added.
The existing bounded Offer/Ready/Commit/Result protocol sends opaque IDs, digest and UTF-16
selection metadata, never source contents or filenames. Pending native text expires in two
minutes; each transaction has one five-second deadline and consumes the slot once.

Full source, changedtick, buffer/window/tab identity, caret/selection, mode, file options and
permissions are rechecked before mutation. Lifecycle autocommands invalidate work on focus,
buffer, tab, window, text, caret, insert or command-line changes. Terminal/prompt/quickfix/scratch,
read-only/remote/non-UTF-8/binary buffers, virtual positions, completion menus, macros, block
selections and disabled Undo refuse. Offsets convert Vim bytes to UTF-16 without splitting Unicode;
fileformat/endofline remain guarded while internal lines use LF.

One synchronous function uses fixed `setbufline`, `appendbufline` and `deletebufline` operations
without yielding. It starts one fresh Undo block while retaining history. Resource failure can
leave a partial change: a failed operation or lost ACK is uncertain, with no retry or automatic
Undo. Inspect before preparing a new request. No generated text is evaluated as Vimscript.

## Verification

Contributor-only checks with a repository checkout: `sh ide-companion/macvim/test.sh` runs production source/protocol functions on disposable synthetic
files and frames in clean headless Vim. It does not launch MacVim or prove GUI acceptance,
real publisher validation or packaged producer linkage. Verify activation, empty-caret insertion,
Unicode/CRLF, Undo, selected/read-only/terminal/focus refusal, cancellation and transport loss
separately in installed MacVim.

Public contracts: [jobs and direct argv](https://macvim.org/docs/channel.txt.html),
[source/Unicode primitives](https://macvim.org/docs/builtin.txt.html),
[Undo blocks](https://macvim.org/docs/undo.txt.html) and [official release](https://macvim.org/).
