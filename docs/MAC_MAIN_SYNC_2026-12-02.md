# Latest Windows changes: Mac integration map

This is a dated implementation/review record. For current behavior and remaining limits, use
[the parity ledger](MAC_PARITY.md) and [automatic-edit/app-control closeout](MAC_AUTOMATIC_CONTROL.md).

Compared all 14 commits in `7f4d9fe..07bcb37`, including the merge commit. The changes touch
60 files. The branch includes them through merge `e275d69`; this map explains how behavior
from those commits reaches Mac rather than assuming a merge ports Windows-only code.

| Main commit | Change                                                                   | Mac integration                                                                                                                                                                                                |
| ----------- | ------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `71ead9e`   | Held voice and temporary Watch                                           | `mac_shortcut.rs`, `mac/ask.rs`, `mac/study.rs`; Mac gesture remains Control+Shift+Space. Exact ownership protects independently started/replacement sessions. Capture/call checks remain active.              |
| `e272fa4`   | DO IT changes light/dark appearance                                      | `mac/chores.js` uses fixed System Events appearance properties and reads back the result; no settings-page-only success.                                                                                       |
| `68f3174`   | Use action already returned by intent                                    | Shared intent/action schemas and `mac/ask.rs` → `mac/chores.rs`; a validated supplied action avoids an unnecessary second planner call.                                                                        |
| `3a3dfd4`   | Private release request timings                                          | `mac_log.rs`, instrumented voice/capture/intent/request phases. Typed timing records replace arbitrary content logging; debug builds leave the logger off.                                                     |
| `3702074`   | Rule-based selected-item renaming                                        | Shared `rename_rule.rs`, Mac `chores_rename.rs`/Finder JXA; local names, native confirmation, verified identities and atomic no-overwrite execution/undo.                                                      |
| `f35a4a4`   | Route every rename locally, spoken item and immediate theme confirmation | Shared routing/intent rules reused; Mac deterministic route precedes optional intent/planner action. Spoken item resolution is unique, not first match. Theme result is read back.                             |
| `cc0ce00`   | Five local Settings pages                                                | Mac bundled Settings sidebar groups Start, Talking & keys, Helpers, Privacy and More. Existing controls retain their native commands.                                                                          |
| `5a702a3`   | Prefix/suffix preserve original names                                    | Shared affix parser and planner reused by Mac; portable native fixtures cover the same transformations.                                                                                                        |
| `57ae074`   | Natural/question-form rename wording                                     | Shared intent and rule parsing reused, including locally recognized rename routing and model action validation.                                                                                                |
| `2c8f2f4`   | One native window with hosted account settings                           | Mac `settings_account.rs` embeds only fixed account sections. Capability and caller checks target the local webview, never the hosted child. Shared hosted settings sidebar and links come directly from main. |
| `78c5263`   | Off-main child creation, section links, desktop items                    | Mac async-dispatched account-view command, fixed section routing, native Window lookup after adding a child; Finder desktop inventory supported.                                                               |
| `1db47e0`   | Remove tracked Next cache artifact                                       | Main's removal reused unchanged; generated caches remain excluded from delivery.                                                                                                                               |
| `f003dcf`   | Settings test steps and handoff notes                                    | Main docs preserved. Mac manual guide and source map updated separately for actual Mac controls and permissions.                                                                                               |
| `07bcb37`   | Merge Settings/rename branch                                             | Included in `feature/macbook`; no additional independent feature hidden in the merge.                                                                                                                          |

Shared account, clip, study, Handoff and HTTP modules in this range also change settings wording
or diagnostics. Existing Mac credentials/service/cancellation adapters remain their platform
entry points; the native suite covers them. Native updater commands accept the exact local
webview after Settings becomes multi-view. Tests using the former `/settings#shortcuts` route
were corrected to main's actual `/settings?section=shortcuts` page contract.

This is a complete inventory of this **main sync range**, not a statement that every third-party
Mac application/browser behaves identically to Windows. The broader support set and remaining
Safari/system-media limits are in [MAC_PARITY.md](MAC_PARITY.md). Local verification and remote
CI results remain separate evidence.
