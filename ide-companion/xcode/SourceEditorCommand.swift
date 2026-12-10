import AppKit
import XcodeKit

@objc(NebSourceEditorExtension)
final class NebSourceEditorExtension: NSObject, XCSourceEditorExtension {}

@objc(NebPreparedEditCommand)
final class NebPreparedEditCommand: NSObject, XCSourceEditorCommand {
  private func capture(_ buffer: XCSourceTextBuffer) throws -> SourceSnapshot {
    guard let lines = buffer.lines as? [String],
      let selections = buffer.selections as? [XCSourceTextRange]
    else { throw CompanionError.refused }
    return try SourceSnapshot.capture(
      buffer.completeBuffer, lines: lines,
      ranges: selections.map { ($0.start.line, $0.start.column, $0.end.line, $0.end.column) })
  }
  func perform(
    with invocation: XCSourceEditorCommandInvocation, completionHandler: @escaping (Error?) -> Void
  ) {
    let gate = CommandGate()
    invocation.cancellationHandler = { gate.cancel() }
    do {
      // This public API identifies the active Xcode at the user invocation, not a later focus change.
      guard invocation.commandIdentifier == "app.mew.desktop.xcode.apply" else {
        throw CompanionError.refused
      }
      let active = NSRunningApplication.runningApplications(
        withBundleIdentifier: "com.apple.dt.Xcode"
      ).filter { $0.isActive }
      guard active.count == 1 else { throw CompanionError.refused }
      let buffer = invocation.buffer
      let snapshot = try capture(buffer)
      var exchange = EditExchange(snapshot: snapshot, idePid: Int(active[0].processIdentifier))
      let client = try SocketClient.connect()
      try client.send(exchange.hello())
      try exchange.offer(client.receive(), now: SocketClient.now, uptime: SocketClient.uptime)
      client.deadline = min(client.deadline, exchange.deadline!)
      guard try capture(buffer) == snapshot else { throw CompanionError.refused }
      // Readiness does not authorize a mutation. Cancellation is rechecked under the final gate.
      try gate.check()
      try exchange.checkTime(now: SocketClient.now, uptime: SocketClient.uptime)
      try client.send(exchange.ready())
      try exchange.commit(client.receive(), now: SocketClient.now, uptime: SocketClient.uptime)
      let applied = gate.finish(
        {
          guard invocation.buffer === buffer, try self.capture(buffer) == snapshot else {
            throw CompanionError.refused
          }
          let replacement = try snapshot.replacing(buffer.completeBuffer, with: exchange.text!)
          try exchange.checkTime(now: SocketClient.now, uptime: SocketClient.uptime)
          // XcodeKit tracks this single staged mutation and commits it only on uncancelled success.
          buffer.completeBuffer = replacement
        }, completion: completionHandler)
      try? client.send(exchange.result(applied))
    } catch {
      _ = gate.finish({ throw error }, completion: completionHandler)
    }
  }
}
