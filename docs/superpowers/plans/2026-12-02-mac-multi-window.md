# Mac multi-window capture implementation plan

**Goal:** Bring display-scope Mac capture closer to Windows by including independently verified
visible document windows, while keeping unknown/private/blocked content black.

**Architecture:** Capture each approved window independently through ScreenCaptureKit. Compose
in native front-to-back order on a black display canvas. Never acquire raw background pixels.
The immutable request binds the ordered visible inventory and approved full native identities;
every later policy sample must reproduce those identities and recheck browser mode. At most
four sources participate; only the exact focused document window of each identified producer
can contribute. Other windows remain black, including their overlap with approved content.

**Tech Stack:** Existing Rust/Tauri Mac adapters, public AX metadata, inspected no-prompt Chrome/
Brave AppleEvents, ScreenCaptureKit, existing in-memory OCR/redaction pipeline.

The owner requested the Windows-equivalent behavior and told us to continue implementation;
this uses the existing display-scope consent. It does not add automatic background monitoring
or change the default focused-window scope. Safari remains separate.

- [x] Add failing synthetic compositor tests: two approved windows, unsafe occlusion, different
      scales/negative coordinates, transparency, source replacement and cancellation.
- [x] Implement bounded composition in `mac/display_composite.rs`; integrate through
      `pipeline::NativeService` and preserve mandatory redaction before encoding.
- [x] Bind `Monitor.approved` in native validation. Add `display_policy.rs` for bounded positive
      background identity/focus evidence; only inspected Chrome/Brave get additional native mode
      evidence. Unknown candidates never become approved by exclusion.
- [x] Integrate initial browser filtering and fresh before/after policy checks in
      `capture_session.rs`, including retained Circle consumers.
- [x] Fix independently reproduced mixed-epoch browser-media identity bug and review remaining
      browser/media behavior without weakening capture's foreground authorization.
- [x] Run targeted red/green tests, full native tests/Clippy, workspace gates, native bridge checks
      and packaging. Get focused code/security review; correct docs/manual cases, then commit/push.

The existing foreground window must remain available when another unsupported app is present.
Changed/reordered windows, process replacement, revoked permissions and cancellation invalidate
pending results. Multi-window annotations must retain all included source bindings, not merely
pass an acquisition-time check. Synthetic tests do not replace OS acceptance.
