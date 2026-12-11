# Automatic Mac source editing and app control closeout

The owner authorized implementing remaining public-API capabilities, especially automatic
JetBrains editing, while retaining owner manual acceptance/signing. Keep the existing branch.
Use the Mew port/conventions/security/review skills and focused red/green regressions.

## Design decisions

- Reuse the existing exact-peer authenticated source transaction; do not inject keys or invoke
  arbitrary IDE actions. An explicitly enabled JetBrains application service uses a bounded
  metadata-only long poll through the signed helper. Availability is not mutation authority.
- Automatic Hello is distinguished from explicit Apply. Before offer and commit, native code
  checks the original captured content/input stamp and mouse-motion counter as well as normal
  target/account/consent guards. The plugin repeats exact source/selection/frame checks on EDT.
- Keep manual Apply and Xcode's public user-invoked command compatible. No background XcodeKit
  buffer API, private media API, raw monitor privacy bypass or fictitious skip flags.
- Finder navigation may open a positively identified ordinary folder only. Packages, applications,
  scripts, symlinks and arbitrary files do not inherit execution authority. Existing rename and
  confirmation flow remains separate.
- Update current entry docs and affected guides with actual behavior and public-API/policy limits.
  Mark historical audit documents as historical rather than rewriting their evidence.

## Work and validation

1. Add bounded strict availability messages/helper mode and connection limits without taking
   pending edits or keeping Escape reserved for idle watchers. Test protocol/identity/order.
2. Implement disposable opt-in application watcher, startup hookup, explicit enable/disable and
   trust-reset cancellation; reuse guarded atomic editing. Test actual auto transaction fields,
   cancellation/deadlines/lost acknowledgments and source checks; build against installed SDK.
3. Extend Finder ordinary-folder navigation with final path/package/identity checks and synthetic
   refusal regressions. Reconcile broader existing app capabilities against Windows handlers.
4. Review correctness/security, fix findings, run native tests/Clippy, workspace gates, Java/Swift
   fixtures, UI tests, Mac build/signature verification. Do not activate real extensions or edit
   real IDE documents. Record concrete limits rather than claiming universal app compatibility.
5. Update README, desktop/IDE/browser/parity/setup/manual/current status docs; commit/push and
   update PR40 with the final implementation and observed checks. Inspect remote CI separately.

## Implementation outcome

The metadata wait, exact prepared IDs, automatic source lease/events/startup/disposal, native
source-order/input checks, explicit enable/disable/trust reset, Finder folder proof and Back
mapping are implemented. Public-API research and the classified policy/API boundaries are in
`docs/MAC_AUTOMATIC_CONTROL.md`. Final delivery records fresh checks, commit and remote status.
