# Native Mac UI automation

Run `pnpm --filter @mew/desktop test:native-ui` on a Mac with an available desktop session.
This builds the separate `neb-native-e2e` binary and drives its actual WKWebView windows using
WebdriverIO's standard WebDriver client and Tauri's embedded loopback driver. Node's built-in
test runner supplies the assertions; no WDIO service, CLI, mock plugin or paid driver is used.

The `native-e2e` Cargo feature is optional and disabled by default. Compilation refuses release
and non-Mac builds. Its entry point always uses the isolated harness, never the installed app's
setup. An explicit canonical owner-only temporary profile, loopback driver port and synthetic
account-server port are required; there
is no fallback to the user's profile. Every test window uses an in-memory WebKit data store.
The harness never initializes SignIn/Keychain, tray/shortcuts, screen capture, media polling,
browser/IDE services, updater or external app control. Its controller has six scoped actions
(inspect, cancel, open/close Settings, select an allowlisted page and resize to two fixed sizes)
and a capability granted only to its exact local control webview.

Tests exercise the real Settings page, actual Rust status/update handlers and capability
denials, consent/validation refusals, configuration persistence, generation cancellation,
window close/reopen, a real process restart and custom image schemes under the production Mac
CSP. The generated 1x1 native image fixture reuses the production URI guard; it does not stand
in for capture authorization, live previews, permission prompts or third-party app testing.
Because no background services are installed, a feature-only runtime cut point omits service
reconciliation after real settings normalization/persistence/generation changes.

The controller waits for its actual loaded document before probing the IPC bridge. The embedded
driver exposes window handles before the first navigation commits, and its ordinary script
result is stored in that document; an early navigation can discard the result. A real-window
regression exercises 20 controller reload/IPC cycles. The suite now reports twelve Node tests.
Readiness checks and capability assertions remain required; no script timeout is increased.

The account-navigation regression uses the actual child WKWebView with original HTML from an
ephemeral loopback server. A test-controlled response barrier checks 12 About → Devices → About
cycles, all eight account sections, resize without reloading, late completion after returning
to a local pane and closing/reopening with a pending document. Native title, visibility and
bounds are read through the scoped debug controller;
the embedded driver cannot directly address a window after a second webview is added. The hosted
child receives no Settings capability, and configuration is unchanged by this test. The fixture
does not initialize real account services, pass credentials or use persistent WebKit data.

The form-layout regression measures all five local Settings pages at 1040 × 780 and
640 × 520, with checked and unchecked controls: 20 combinations and 92 checkbox measurements.
It checks first-line alignment, wrapped-label indentation, fields below their labels and
horizontal overflow. Checkbox states change only in the isolated document; no change event
or Save action is sent, and the test asserts that native preferences remain identical.
Screenshots and measurements are retained under `desktop/test-results/native/settings-layout/`.

Only the test child processes are stopped. The private profiles are deleted and synthetic app
logs and a real Settings screenshot retained in `desktop/test-results/native/`. Normal builds and capabilities remain separate.
The owner still verifies TCC prompts, live authentication/providers, real app selection/Undo,
physical shortcuts/cancellation and Apple-signed distribution.

The [full verification ledger](../../docs/MAC_AUTOMATED_VERIFICATION.md) records observed
results, dependency audit findings and the other browser, backend, native and packaging checks.
