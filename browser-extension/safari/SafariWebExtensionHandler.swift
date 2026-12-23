import AppKit
import Darwin
import Foundation
import SafariServices

private final class Completion {
  private let mutex = NSLock()
  private var completed = false
  let deadline = DispatchTime.now() + .seconds(2)
  func live() -> Bool {
    mutex.lock()
    defer { mutex.unlock() }
    return !completed && DispatchTime.now() < deadline
  }
  func finish(_ context: NSExtensionContext, _ message: [String: Any]) {
    mutex.lock()
    if completed {
      mutex.unlock()
      return
    }
    completed = true
    mutex.unlock()
    let item = NSExtensionItem()
    item.userInfo = [SFExtensionMessageKey: message]
    context.completeRequest(returningItems: [item], completionHandler: nil)
  }
}

/// The OS fields are taken only from SafariServices and NSExtensionItem, never from the envelope.
@objc(SafariWebExtensionHandler)
final class SafariWebExtensionHandler: NSObject, NSExtensionRequestHandling {
  private static let admission = SafariAdmission()
  func beginRequest(with context: NSExtensionContext) {
    guard let permit = Self.admission.acquire() else {
      let response = NSExtensionItem()
      response.userInfo = [SFExtensionMessageKey: ["type": "nebSafariError"]]
      context.completeRequest(returningItems: [response], completionHandler: nil)
      return
    }
    let completion = Completion()
    let done: ([String: Any]) -> Void = { message in completion.finish(context, message) }
    guard context.inputItems.count == 1,
      let item = context.inputItems.first as? NSExtensionItem,
      let info = item.userInfo,
      let envelope = info[SFExtensionMessageKey] as? [String: Any],
      (try? boundedJSON(envelope, limit: safariFrameLimit + 256)) != nil
    else {
      done(["type": "nebSafariError"])
      return
    }
    let profile: String
    do { profile = try safariOSProfile(info[SFExtensionProfileKey]) } catch {
      done(["type": "nebSafariError"])
      return
    }
    // A stalled OS host lookup cannot create unlimited native work or keep a request alive.
    DispatchQueue.global().asyncAfter(deadline: completion.deadline) {
      done(["type": "nebSafariError"])
    }
    SFSafariApplication.getHostApplication { host in
      DispatchQueue.global(qos: .userInitiated).async {
        defer { withExtendedLifetime(permit) {} }
        guard completion.live(),
          ["com.apple.Safari", "com.apple.SafariTechnologyPreview"].contains(
            host.bundleIdentifier ?? ""),
          host.processIdentifier > 0,
          let launch = host.launchDate, launch.timeIntervalSince1970.isFinite,
          launch.timeIntervalSince1970 > 0,
          launch.timeIntervalSince1970 < Double(Int64.max / 1000)
        else {
          done(["type": "nebSafariError"])
          return
        }
        let identity = SafariContext(
          pid: host.processIdentifier,
          launchUnixMs: Int64((launch.timeIntervalSince1970 * 1000).rounded(.down)),
          profile: profile)
        do {
          done(
            try SafariSessions.shared.handle(
              envelope, context: identity, deadline: completion.deadline, current: completion.live))
        } catch { done(["type": "nebSafariError"]) }
      }
    }
  }
}
