import AppKit
import Foundation
import SafariServices

/// At most one optional wake may be queued or in flight. Missing completion disables future
/// hints rather than accumulating work; the authenticated socket remains the source of truth.
final class SafariWakeGate: @unchecked Sendable {
  private let lock = NSLock()
  private var busy = false
  func reserve() -> Bool {
    lock.lock()
    defer { lock.unlock() }
    guard !busy else { return false }
    busy = true
    return true
  }
  func release() {
    lock.lock()
    busy = false
    lock.unlock()
  }
}
private let safariWakeGate = SafariWakeGate()

/// Pure refusal policy, also exercised without querying or launching an installed browser.
func safariWakeAllowed(
  pid: Int32, expectedLaunch: UInt64, actualLaunch: Double,
  expires: UInt64, now: Double, bundle: String?, defaultBundle: String?, samePath: Bool,
  terminated: Bool
) -> Bool {
  guard pid > 0, expectedLaunch > 0, actualLaunch.isFinite, now.isFinite,
    now >= 0, Double(expires) > now, Double(expires) - now <= 15_000,
    abs(actualLaunch - Double(expectedLaunch)) <= 1,
    !terminated, samePath, bundle == defaultBundle
  else { return false }
  return bundle == "com.apple.Safari" || bundle == "com.apple.SafariTechnologyPreview"
}

/// This API addresses the default Safari version, not a PID. Skip the optional hint unless
/// its default browser path matches the already authenticated, live Safari process exactly.
/// Never open a browser to wake it. The hint carries no profile, request or content.
@_cdecl("neb_safari_wake")
public func nebSafariWake(_ pid: Int32, _ launchUnixMs: UInt64, _ expiresUnixMs: UInt64) {
  guard safariWakeGate.reserve() else { return }
  DispatchQueue.main.async {
    guard let app = NSRunningApplication(processIdentifier: pid),
      let launch = app.launchDate,
      let bundleURL = app.bundleURL,
      let probe = URL(string: "https://example.invalid"),
      let defaultURL = NSWorkspace.shared.urlForApplication(toOpen: probe),
      safariWakeAllowed(
        pid: pid, expectedLaunch: launchUnixMs,
        actualLaunch: launch.timeIntervalSince1970 * 1000,
        expires: expiresUnixMs, now: Date().timeIntervalSince1970 * 1000,
        bundle: app.bundleIdentifier, defaultBundle: Bundle(url: defaultURL)?.bundleIdentifier,
        samePath: bundleURL.resolvingSymlinksInPath().standardizedFileURL
          == defaultURL.resolvingSymlinksInPath().standardizedFileURL,
        terminated: app.isTerminated)
    else {
      safariWakeGate.release()
      return
    }
    SFSafariApplication.dispatchMessage(
      withName: "neb-poll", toExtensionWithIdentifier: "app.mew.desktop.safari", userInfo: [:]
    ) { _ in safariWakeGate.release() }
  }
}
