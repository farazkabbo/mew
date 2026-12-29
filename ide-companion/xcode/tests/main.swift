import Darwin
import Foundation

var checks = 0
func expect(_ condition: @autoclosure () -> Bool) {
  precondition(condition())
  checks += 1
}
func refuses(_ block: () throws -> Void) {
  do {
    try block()
    fatalError("expected refusal")
  } catch { checks += 1 }
}
let source = "a😀b\r\ncafe\u{301}\n"
let lines = ["a😀b\r\n", "cafe\u{301}\n"]
let snap = try SourceSnapshot.capture(source, lines: lines, ranges: [(0, 1, 0, 3)])
expect(snap.start == 1 && snap.end == 3 && snap.length == source.utf16.count)
let replaced = try snap.replacing(source, with: "new")
expect(replaced == "anewb\r\ncafe\u{301}\n")
expect(snap.revision.count == 64)
refuses { _ = try SourceSnapshot.capture(source, lines: lines, ranges: [(0, 2, 0, 3)]) }
refuses {
  _ = try SourceSnapshot.capture(source, lines: lines, ranges: [(0, 0, 0, 0), (1, 0, 1, 0)])
}
refuses { _ = try SourceSnapshot.capture(source, lines: lines, ranges: [(0, 5, 1, 0)]) }
refuses {
  _ = try SourceSnapshot.capture(source, lines: [source + "changed"], ranges: [(0, 0, 0, 0)])
}
let end = try SourceSnapshot.capture(source, lines: lines, ranges: [(2, 0, 2, 0)])
expect(end.start == source.utf16.count)
let changedSelection = try SourceSnapshot.capture(source, lines: lines, ranges: [(0, 0, 0, 0)])
expect(changedSelection != snap)
let changed = try SourceSnapshot.capture(
  "a😀c\r\ncafe\u{301}\n", lines: ["a😀c\r\n", lines[1]], ranges: [(0, 1, 0, 3)])
expect(changed != snap)
refuses { _ = try snap.replacing("a😀c\r\ncafe\u{301}\n", with: "new") }
var exchange = EditExchange(snapshot: snap, idePid: 123)
let request = UUID().uuidString.lowercased()
var offer = exchange.context.merging([
  "type": "offer", "request": request, "text": "😀new", "expiresAtUnixMs": Int64(11000),
]) { _, new in new }
try exchange.offer(offer, now: 10000, uptime: 100)
expect(
  Set(exchange.hello().keys) == [
    "type", "version", "ide", "session", "idePid", "document", "revision", "start", "end", "length",
  ])
var commit = exchange.context.merging([
  "type": "commit", "request": request, "expiresAtUnixMs": Int64(11000),
]) { _, new in new }
try exchange.commit(commit, now: 10001, uptime: 101)
refuses { try exchange.commit(commit, now: 11000, uptime: 101) }
refuses { try exchange.commit(commit, now: 10001, uptime: 105) }
commit["request"] = UUID().uuidString.lowercased()
refuses { try exchange.commit(commit, now: 10001, uptime: 101) }
commit["request"] = request
commit["extra"] = true
refuses { try exchange.commit(commit, now: 10001, uptime: 101) }
offer["text"] = "bad\0"
refuses {
  var other = exchange
  try other.offer(offer, now: 10000, uptime: 100)
}
offer["text"] = "ok"
offer["start"] = true
refuses {
  var other = exchange
  try other.offer(offer, now: 10000, uptime: 100)
}
var completions = 0
var mutations = 0
let cancelled = CommandGate()
cancelled.cancel()
expect(
  !cancelled.finish(
    { mutations += 1 },
    completion: { error in
      expect(error == nil)
      completions += 1
    }))
expect(!cancelled.finish({ mutations += 1 }, completion: { _ in completions += 1 }))
expect(completions == 1 && mutations == 0)
let late = CommandGate()
late.cancel()
expect(!late.finish({ mutations += 1 }, completion: { _ in completions += 1 }))
let stale = CommandGate()
expect(
  !stale.finish(
    {
      guard changed == snap else { throw CompanionError.refused }
      mutations += 1
    }, completion: { expect($0 != nil) }))
let staleSelection = CommandGate()
expect(
  !staleSelection.finish(
    {
      guard changedSelection == snap else { throw CompanionError.refused }
      mutations += 1
    }, completion: { expect($0 != nil) }))
let good = CommandGate()
expect(good.finish({ mutations += 1 }, completion: { expect($0 == nil) }))
good.cancel()
expect(mutations == 1)
let duringStage = CommandGate()
var stageError: Error?
expect(!duringStage.finish({ duringStage.cancel() }, completion: { stageError = $0 }))
expect(stageError != nil)

var sockets: [Int32] = [0, 0]
expect(socketpair(AF_UNIX, SOCK_STREAM, 0, &sockets) == 0)
let sender = try SocketClient(fd: sockets[0], deadline: SocketClient.uptime + 1)
let receiver = try SocketClient(fd: sockets[1], deadline: SocketClient.uptime + 1)
try sender.send(exchange.hello())
let received = try receiver.receive()
expect(received["session"] as? String == exchange.session)
// Header is little endian; oversized frame is refused before payload allocation/read.
var oversized = UInt32(131073).littleEndian
_ = withUnsafeBytes(of: &oversized) { Darwin.write(sender.fd, $0.baseAddress, $0.count) }
refuses { _ = try receiver.receive() }
// A partial frame cannot wait indefinitely.
receiver.deadline = SocketClient.uptime + 0.03
var partial = UInt32(4).littleEndian
_ = withUnsafeBytes(of: &partial) { Darwin.write(sender.fd, $0.baseAddress, $0.count) }
refuses { _ = try receiver.receive() }
print("Xcode synthetic source/protocol/cancellation/socket checks passed: \(checks)")
