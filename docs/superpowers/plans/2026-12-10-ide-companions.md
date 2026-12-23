# Xcode and JetBrains source-editor companions implementation plan

> Use subagent-driven-development for independent implementations, then review and integrate.

**Goal:** Let the approved IDE companions apply Neb's prepared text safely to a source buffer.

**Architecture:** Reuse the desktop's authenticated generation/account/capture path to prepare
one memory-only edit. User-invoked IDE commands perform a bounded two-phase transaction with
native peer authentication and exact source revision/selection checks. Xcode uses XcodeKit's
command model and App Groups; JetBrains uses its public Editor/WriteCommandAction API and
the existing signed helper. The chosen design is specified in `ide-companion/PROTOCOL.md`.

**Tech stack:** Existing Rust/serde/Security/Unix sockets, Java17 JetBrains SDK, Swift/XcodeKit.
No new paid service or production package dependency; Apple signing and manual activation stay
with the owner. Public API support is distinct from installed runtime acceptance.

- [x] Native worker: protocol, wiping pending store, exact-peer auth, bounded transports/helper,
      replay/order/deadline tests, optional App Group endpoint; no generic command authority.
- [x] JetBrains worker: public main-editor proof, pinned-helper UI, protocol client, atomic edit,
      build/package script and actual-Java synthetic tests using installed JBR/platform SDK.
- [x] Xcode worker: cancellable source command, revision/selection replacement policy, direct
      authenticated App Group client, packaging/typecheck scripts and synthetic Swift tests.
- [x] Integration owner: route Hand Type/Write through preparation for these IDEs, buffer writing
      streams until successful completion, stop planner afterward, truthful ready/applied notices,
      runtime cancellation/setup and local help/instructions. Test aborted/truncated streams never
      queue edits and non-IDE streaming behavior remains unchanged.
- [x] Integration-owner security/correctness review and regression fixes completed. The workers
      exhausted their usage limits, so an independent final review was unavailable; see
      `docs/MAC_IDE_COMPANIONS.md` for the actual findings and validation boundary.
- [x] Full native tests/Clippy, workspace checks, Java/Swift/transport fixtures, Mac build and local
      signature verification, automated desktop UI checks. No real source edits/capture or activation.
- [ ] Update parity/manual docs, commit/push feature/macbook, update PR40 and inspect final CI.
