# Broader standard native application support

The owner authorized completing remaining supported Mac work, with tests/reviews, documentation,
commit/push on feature/macbook. Manual acceptance and Apple signing remain owner work.

## Design and constraints

Use a default-empty, device-local registry of explicitly approved running native apps. Approval
pins exact native executable path, live code identifier and CDHash, with separate read/control
scope. A native confirmation defaults to Cancel; app updates require reapproval. Native settings
commands authorize only the bundled settings webview. No model/hosted page can approve an app.

This replaces adding guessed bundle IDs with a reusable standard Accessibility contract. Existing
built-in apps and browser profiles keep their existing paths. An additional app must have a
positively verified signed native process and a complete ordinary nonmodal window tree without
secure fields, embedded web areas, unknown structures or incomplete metadata. Capture and retained
use repeat fresh proofs. Per-event Hand uses a short native lease after full worker-side checking,
then repeats same target/registry/consent/focus/ancestry/hit/control checks. Browser approvals cannot
bypass profile/site/private-state evidence. Known terminal/system/sensitive families remain excluded. Unknown eligible apps are read-only;
control is positively restricted to CotEditor, TextMate, BBEdit and LibreOffice. Metadata does not
prove the purpose of every unknown application.

No new cloud service, dependency family, raw monitor capture, command runner or private Apple API.
The remaining foreign-media/skip-flag/external-recorder/Xcode API limits remain recorded honestly.

## Parallel implementation ownership and API

1. Registry/auth worker owns `screen/mac/native_apps/` and narrow additions to
   `browser_companion/auth.rs`. Public Rust API: `setup(app)`, `configured(app,bundle,control)`,
   `grant(app,&ProcessIdentity,control)->Option<Grant>`, `Grant::{process_matches,current}`.
   `Grant` is opaque and native-minted. `current(app,process,control)` checks current registry
   identity and live signed process. Native command `mac_native_apps(window,request)` scopes the
   exact local settings webview; request actions status/list/approve/remove.
2. Window/control worker owns `window_privacy.rs` strict-native proof and new
   `native_controls.rs`. `window_privacy::native_current(target,deadline)` disallows web areas;
   `native_controls::matches(expected,app,window,target,action,label,deadline)` supplies bounded
   per-event standard native control/focus/path/hit proof. Tests cover refusal/races.
3. Settings worker owns new bundled native-app settings JS, corresponding local HTML section,
   Node UI tests and desktop test script inclusion. Approve request carries
   `{candidate:{pid,launch,bundleId,codeHash},control}`; revoke carries opaque `id`. Native list
   returns `{grants:[{id,name,publisher,bundleId,control}],candidates:[{pid,launch,bundleId,codeHash,name,publisher,controlSupported}]}}`.
   Initial status lists saved approvals; only explicit List queries running apps.
4. Integration owner wires modules, capability/commands, runtime setup, capture/display/retained
   proof, privacy focus, Hand leases/controls and eligible cursor observation. No global bundle-
   only grant and no automatic classification of an unknown app as browser-free.
5. Run meaningful red/green fixtures, focused then full tests/Clippy/workspace checks, SDK and
   signed transport fixtures, Mac build and local signature verification, model-free UI checks.
6. Independent code/security reviews, regression fixes, current docs/README/local notes update,
   commit/push and PR40 update. Inspect exact remote head/CI separately.

## Rulings

- Device-local approvals persist across accounts like privacy settings; every operation still
  requires its current native account/consent generation. Revocation invalidates active work.
- Native app approval is not a browser profile approval. Unsupported web content remains refused.
- Compatibility is based on actual metadata/control proofs; no promise of every application,
  every version or a successful installed action is inferred from a build or synthetic test.

## Implemented continuation

See [current support, review findings and limits](../../MAC_NATIVE_APPS.md). Security review
required the positive control catalogue; follow-up confirmed its enforcement. Flow review found
no additional confirmed defect. DOM-marker refusal gained a red/green regression fixture.
