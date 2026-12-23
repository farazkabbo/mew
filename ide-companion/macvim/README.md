# MacVim source companion

This optional Vimscript plugin applies prepared Neb text in a writable local MacVim buffer.
Source-only Write sends the user's instruction. Its supported edits are insertion at a caret
and literal replacement of a selection. A separate Visual-mode rewrite can share the exact selected
excerpt after Neb’s native preview and approval. See the
[canonical guide](https://github.com/farazkabbo/mew/blob/feature/macbook/docs/MAC_DEDICATED_INTEGRATIONS.md) and
[verification record](https://github.com/farazkabbo/mew/blob/feature/macbook/docs/MAC_CORE_COMPLETION.md#automated-verification).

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
4. For new content, prepare the text with Neb, return to a normal-mode caret, and run `:NebApply`.
   For literal replacement, give Neb the exact replacement text and use the Visual-mode
   `<Plug>(NebApply)` mapping on the destination selection.
5. To rewrite selected text, add `xmap <leader>nr <Plug>(NebRewrite)` to your Vim config. Select
   the text and invoke that mapping. Neb's own native dialog displays the exact excerpt after
   local protected-content checks. Cancel is the default; explicitly choose **Share and Rewrite**
   to authorize the one request. Selections larger than 2,000 UTF-16 units refuse.
6. To opt in for this MacVim process, run `:NebAutomaticOn` and confirm. An eligible prepared edit
   can apply automatically while the original caret or selection is still focused and unchanged.
   `:NebAutomaticOff` disables this mode. `:NebCancel` disables automatic editing and stops pending
   companion work. Use Vim Undo to reverse an edit that already applied.

## Source and transport contract

The signed UI is `org.vim.MacVim`; its exact bundled `Contents/MacOS/Vim` child identifies as
`Vim`. The inspected released executables use publisher team `WG3S88DD2E`. The helper derives the
UI PID through that actual producer chain; a plugin-reported PID is not authority. Native account,
consent, signed read grant, window/focus, lifetime and cancellation checks remain independent.

The plugin launches `/usr/bin/codesign` to verify its pinned Neb helper. It uses direct argv and
fixed helper modes for Apply, Watch and Rewrite. Prepared Apply sends opaque IDs, a digest and
UTF-16 selection metadata. Watch receives only an edit ID and retires that ID even when its
original source lease becomes stale. Apply has a five-second deadline and consumes each prepared
edit once.

Explicit Rewrite sends at most 2,000 UTF-16 units of the captured selection to the authenticated
local helper. Neb checks the excerpt locally before its own native preview. Choosing Share and Rewrite authorizes
one request containing the previewed excerpt and a fixed rewrite instruction. Cancel, expiry
or any source change closes the request. Two fresh producer challenges check the original changedtick,
identity and selection immediately before HTTP dispatch and its first body read. Approved bytes
accepted by the HTTP SDK can already be buffered or in transit and cannot be recalled; a changed
source prevents replacement. Automatic editing uses only prepared Apply.

Full source, changedtick, buffer/window/tab identity, caret/selection, mode, file options and
permissions are rechecked before mutation. Lifecycle autocommands invalidate work on focus,
buffer, tab, window, text, caret, insert or command-line changes. Terminal/prompt/quickfix/scratch,
read-only/remote/non-UTF-8/binary buffers, virtual positions, completion menus, macros, block
selections and disabled Undo refuse. Offsets convert Vim bytes to UTF-16 without splitting Unicode;
fileformat/endofline remain guarded while internal lines use LF. UTF-16 lengths use Vim's native
`utf16idx`; waiting checks use identity and changedtick without copying or hashing the buffer.
Watch performs signature checks in asynchronous jobs and captures full source only when an edit
is available for dispatch.

One synchronous function uses fixed `setbufline`, `appendbufline` and `deletebufline` operations
without yielding. It starts one fresh Undo block while retaining history. Resource failure can
leave a partial change: a failed operation or lost ACK is uncertain, with no retry or automatic
Undo. Inspect before preparing a new request. No generated text is evaluated as Vimscript.

## Verification

`sh ide-companion/macvim/test.sh` exercises the source mutation, preview and protocol in headless
Vim with disposable synthetic files and frames, including a near-four-million-unit capture and
repeated cheap current checks. Installed MacVim acceptance covers publisher
validation, preview and Undo, selection and focus changes, automatic editing and stopping,
and transport loss.

Public contracts: [jobs and direct argv](https://macvim.org/docs/channel.txt.html),
[source/Unicode primitives](https://macvim.org/docs/builtin.txt.html),
[Undo blocks](https://macvim.org/docs/undo.txt.html) and [official release](https://macvim.org/).
