import Darwin
import Foundation

@main
struct NativeSessionTests {
  static func require(_ condition: @autoclosure () throws -> Bool, _ message: String) throws {
    if try !condition() { throw NSError(domain: message, code: 1) }
  }
  static func frame(_ body: [String: Any]) throws -> Data {
    let data = try boundedJSON(body)
    var size = UInt32(data.count).littleEndian
    var result = Data(bytes: &size, count: 4)
    result.append(data)
    return result
  }
  static func sendFrame(_ fd: Int32, _ body: [String: Any]) throws {
    let data = try frame(body)
    let count = data.withUnsafeBytes { send(fd, $0.baseAddress, $0.count, 0) }
    try require(count == data.count, "synthetic frame write")
  }
  static func readFrame(_ fd: Int32) throws -> [String: Any] {
    var header: UInt32 = 0
    try require(recv(fd, &header, 4, MSG_WAITALL) == 4, "synthetic header read")
    var body = Data(count: Int(UInt32(littleEndian: header)))
    let count = body.withUnsafeMutableBytes { recv(fd, $0.baseAddress, $0.count, MSG_WAITALL) }
    try require(count == body.count, "synthetic body read")
    return try JSONSerialization.jsonObject(with: body) as! [String: Any]
  }
  static func pair() throws -> (NativeSession, Int32) {
    var fds: [Int32] = [-1, -1]
    try require(socketpair(AF_UNIX, SOCK_STREAM, 0, &fds) == 0, "synthetic socketpair")
    let session = try NativeSession(
      context: SafariContext(pid: 42, launchUnixMs: 123, profile: "default"),
      profile: String(repeating: "1", count: 32), pair: true, fd: fds[0],
      epoch: String(repeating: "2", count: 32))
    let hello = try readFrame(fds[1])
    try require(
      hello["type"] as? String == "safariHostHello" && hello["hostPid"] as? Int == 42,
      "native hello")
    try require(
      hello["osProfile"] as? String == "default"
        && hello["profileId"] as? String == session.jsProfile, "OS profile hello")
    return (session, fds[1])
  }
  static func request(_ session: NativeSession) -> [String: Any] {
    [
      "type": "request", "version": 1, "profileId": session.nativeProfile,
      "nonce": String(repeating: "a", count: 32), "sequence": 1, "generation": 1,
      "operation": "probe",
    ]
  }
  final class RegistryFixture: @unchecked Sendable {
    let lock = NSLock()
    var peers: [Int32] = []
    var successes = 0
    func open() throws -> Int32 {
      var fds: [Int32] = [-1, -1]
      try require(socketpair(AF_UNIX, SOCK_STREAM, 0, &fds) == 0, "registry socket pair")
      lock.lock()
      peers.append(fds[1])
      lock.unlock()
      return fds[0]
    }
    func count() -> Int {
      lock.lock()
      defer { lock.unlock() }
      return peers.count
    }
    func succeeded() {
      lock.lock()
      successes += 1
      lock.unlock()
    }
    deinit { for peer in peers { Darwin.close(peer) } }
  }
  static func connect(_ registry: SafariSessions, _ context: SafariContext) throws -> String {
    let result = try registry.handle(
      [
        "type": "nebSafariConnect",
        "message": ["type": "hello", "version": 1, "profileId": String(repeating: "1", count: 32)],
      ], context: context, deadline: .now() + .seconds(2), current: { true })
    return result["epoch"] as! String
  }
  static func registryTests() throws {
    let admission = SafariAdmission()
    let permitLock = NSLock()
    var permits: [SafariPermit] = []
    DispatchQueue.concurrentPerform(iterations: 16) { _ in
      if let permit = admission.acquire() {
        permitLock.lock()
        permits.append(permit)
        permitLock.unlock()
      }
    }
    try require(permits.count == 8, "only eight pending OS lookups admitted")
    try require(admission.acquire() == nil, "callbacks retain their admission slot")
    permits.removeAll()
    for _ in 0..<8 { permits.append(admission.acquire()!) }
    permits.removeAll()
    let fixture = RegistryFixture()
    let registry = SafariSessions(connector: fixture.open)
    let context = SafariContext(pid: 42, launchUnixMs: 123, profile: "default")
    let first = try connect(registry, context)
    let replacement = try connect(registry, context)
    try require(first != replacement, "replacement has a fresh epoch")
    do {
      _ = try registry.handle(
        ["type": "nebSafariPoll", "epoch": first], context: context,
        deadline: .now() + .milliseconds(20), current: { true })
      fatalError("old epoch accepted")
    } catch RelayError.changed {}
    let other = SafariContext(
      pid: 42, launchUnixMs: 123, profile: "00000000-0000-0000-0000-000000000000")
    do {
      _ = try registry.handle(
        ["type": "nebSafariPoll", "epoch": replacement], context: other,
        deadline: .now() + .milliseconds(20), current: { true })
      fatalError("another OS profile inherited epoch")
    } catch RelayError.changed {}
    let relaunched = SafariContext(pid: 42, launchUnixMs: 124, profile: "default")
    do {
      _ = try registry.handle(
        ["type": "nebSafariPoll", "epoch": replacement], context: relaunched,
        deadline: .now() + .milliseconds(20), current: { true })
      fatalError("another host launch inherited epoch")
    } catch RelayError.changed {}
    for index in 0..<7 {
      _ = try connect(
        registry,
        SafariContext(
          pid: 42, launchUnixMs: 123,
          profile: String(format: "%08x-0000-0000-0000-000000000000", index)))
    }
    do {
      _ = try connect(
        registry,
        SafariContext(pid: 42, launchUnixMs: 123, profile: "ffffffff-0000-0000-0000-000000000000"))
      fatalError("ninth session accepted")
    } catch RelayError.unavailable {}
    try require(fixture.count() == 9, "session overflow refused before opening a socket")
    let hosts = RegistryFixture()
    let hostRegistry = SafariSessions(connector: hosts.open)
    let stable = SafariContext(pid: 42, launchUnixMs: 123, profile: "default")
    let preview = SafariContext(pid: 43, launchUnixMs: 456, profile: "default")
    let stableEpoch = try connect(hostRegistry, stable)
    let previewEpoch = try connect(hostRegistry, preview)
    let stableIdle = try hostRegistry.handle(
      ["type": "nebSafariPoll", "epoch": stableEpoch], context: stable,
      deadline: .now() + .milliseconds(10), current: { true })
    let previewIdle = try hostRegistry.handle(
      ["type": "nebSafariPoll", "epoch": previewEpoch], context: preview,
      deadline: .now() + .milliseconds(10), current: { true })
    try require(
      stableIdle["epoch"] as? String == stableEpoch
        && previewIdle["epoch"] as? String == previewEpoch,
      "independent Safari hosts retain separate default-profile sessions")
    let concurrent = RegistryFixture()
    let started = DispatchSemaphore(value: 0)
    let resume = DispatchSemaphore(value: 0)
    let racing = SafariSessions(connector: {
      let fd = try concurrent.open()
      started.signal()
      guard resume.wait(timeout: .now() + .seconds(3)) == .success else {
        Darwin.close(fd)
        throw RelayError.unavailable
      }
      return fd
    })
    let group = DispatchGroup()
    for index in 0..<16 {
      group.enter()
      DispatchQueue.global().async {
        defer { group.leave() }
        let identity = SafariContext(
          pid: 42, launchUnixMs: 123,
          profile: String(format: "%08x-0000-0000-0000-000000000000", index))
        if (try? connect(racing, identity)) != nil { concurrent.succeeded() }
      }
    }
    for _ in 0..<8 {
      try require(
        started.wait(timeout: .now() + .seconds(2)) == .success, "reserved connector started")
    }
    try require(
      started.wait(timeout: .now() + .milliseconds(20)) == .timedOut,
      "pending connectors count toward session cap")
    for _ in 0..<8 { resume.signal() }
    try require(group.wait(timeout: .now() + .seconds(3)) == .success, "concurrent connects finish")
    try require(
      concurrent.count() == 8 && concurrent.successes == 8, "only eight concurrent sockets/sessions"
    )
  }
  static func main() throws {
    try require(
      nativeProfileID("default", String(repeating: "1", count: 32))
        == "bafa3b4cb747550d177054f3ba3eea3c", "shared profile hash")
    try require(
      nativeProfileID("00000000-0000-0000-0000-000000000000", String(repeating: "1", count: 32))
        == "e66925ee729112f194b964dbe733934e", "OS profile isolation")
    try require(try safariOSProfile(nil) == "default", "absent OS profile")
    try require(
      try safariOSProfile(UUID(uuidString: "12345678-ABCD-0000-0000-123456789ABC")!)
        == "12345678-abcd-0000-0000-123456789abc", "OS profile canonicalization")
    do {
      _ = try safariOSProfile("12345678-abcd-0000-0000-123456789abc")
      fatalError("wrong typed OS profile accepted")
    } catch RelayError.invalid {}
    do {
      _ = try boundedJSON(["value": String(repeating: "x", count: 20_000)])
      fatalError("large message accepted")
    } catch RelayError.invalid {}
    do {
      _ = try boundedJSON(["value": Double.infinity])
      fatalError("non JSON accepted")
    } catch {}
    let (session, peer) = try pair()
    defer {
      session.close()
      Darwin.close(peer)
    }
    let command = request(session)
    try sendFrame(
      peer,
      [
        "type": "safariRequest",
        "deadlineUnixMs": Int64(Date().timeIntervalSince1970 * 1000) + 1500, "request": command,
      ])
    let polled = try session.handle(["type": "nebSafariPoll", "epoch": session.epoch])
    let translated = polled["message"] as! [String: Any]
    try require(
      translated["profileId"] as? String == session.jsProfile, "request profile translation")
    var response = translated
    response["type"] = "response"
    response["status"] = "error"
    response["error"] = "unavailable"
    response.removeValue(forKey: "operation")
    _ = try session.handle([
      "type": "nebSafariResponse", "epoch": session.epoch, "message": response,
    ])
    try require(
      try readFrame(peer)["profileId"] as? String == session.nativeProfile,
      "response profile translation")
    try sendFrame(
      peer,
      [
        "type": "safariRequest",
        "deadlineUnixMs": Int64(Date().timeIntervalSince1970 * 1000) + 1500, "request": command,
      ])
    _ = try session.handle(["type": "nebSafariPoll", "epoch": session.epoch])
    response["nonce"] = String(repeating: "b", count: 32)
    do {
      _ = try session.handle([
        "type": "nebSafariResponse", "epoch": session.epoch, "message": response,
      ])
      fatalError("mismatched reply accepted")
    } catch RelayError.invalid {}
    var byte: UInt8 = 0
    try require(recv(peer, &byte, 1, 0) == 0, "mismatch closes connection")
    let (fragmented, fragmentPeer) = try pair()
    defer {
      fragmented.close()
      Darwin.close(fragmentPeer)
    }
    _ = send(fragmentPeer, [UInt8(5)], 1, 0)
    let start = Date()
    do {
      _ = try fragmented.handle(
        ["type": "nebSafariPoll", "epoch": fragmented.epoch], deadline: .now() + .milliseconds(20))
      fatalError("partial frame accepted")
    } catch RelayError.unavailable {}
    try require(Date().timeIntervalSince(start) < 0.2, "absolute read deadline")
    let (closed, closedPeer) = try pair()
    Darwin.close(closedPeer)
    do {
      _ = try closed.handle(["type": "nebSafariPoll", "epoch": closed.epoch])
      fatalError("closed peer accepted")
    } catch RelayError.unavailable {}
    closed.close()
    let (expired, expiredPeer) = try pair()
    defer {
      expired.close()
      Darwin.close(expiredPeer)
    }
    try sendFrame(
      expiredPeer,
      [
        "type": "safariRequest", "deadlineUnixMs": Int64(Date().timeIntervalSince1970 * 1000) - 1,
        "request": request(expired),
      ])
    do {
      _ = try expired.handle(["type": "nebSafariPoll", "epoch": expired.epoch])
      fatalError("expired dispatch accepted")
    } catch RelayError.changed {}
    let (late, latePeer) = try pair()
    defer {
      late.close()
      Darwin.close(latePeer)
    }
    try sendFrame(
      latePeer,
      [
        "type": "safariRequest", "deadlineUnixMs": Int64(Date().timeIntervalSince1970 * 1000) + 20,
        "request": request(late),
      ])
    let latePolled = try late.handle(["type": "nebSafariPoll", "epoch": late.epoch])
    var lateResponse = latePolled["message"] as! [String: Any]
    lateResponse["type"] = "response"
    lateResponse["status"] = "error"
    lateResponse["error"] = "unavailable"
    lateResponse.removeValue(forKey: "operation")
    usleep(30_000)
    do {
      _ = try late.handle([
        "type": "nebSafariResponse", "epoch": late.epoch, "message": lateResponse,
      ])
      fatalError("expired response forwarded")
    } catch RelayError.changed {}
    let (brokenWrite, brokenPeer) = try pair()
    try sendFrame(
      brokenPeer,
      [
        "type": "safariRequest",
        "deadlineUnixMs": Int64(Date().timeIntervalSince1970 * 1000) + 1500,
        "request": request(brokenWrite),
      ])
    let brokenPoll = try brokenWrite.handle(["type": "nebSafariPoll", "epoch": brokenWrite.epoch])
    var brokenResponse = brokenPoll["message"] as! [String: Any]
    brokenResponse["type"] = "response"
    brokenResponse["status"] = "error"
    brokenResponse["error"] = "unavailable"
    brokenResponse.removeValue(forKey: "operation")
    Darwin.close(brokenPeer)
    do {
      _ = try brokenWrite.handle([
        "type": "nebSafariResponse", "epoch": brokenWrite.epoch, "message": brokenResponse,
      ])
      fatalError("closed peer write accepted")
    } catch RelayError.unavailable {}
    brokenWrite.close()
    let (doublePoll, doublePeer) = try pair()
    defer {
      doublePoll.close()
      Darwin.close(doublePeer)
    }
    try sendFrame(
      doublePeer,
      [
        "type": "safariRequest",
        "deadlineUnixMs": Int64(Date().timeIntervalSince1970 * 1000) + 1500,
        "request": request(doublePoll),
      ])
    _ = try doublePoll.handle(["type": "nebSafariPoll", "epoch": doublePoll.epoch])
    do {
      _ = try doublePoll.handle(["type": "nebSafariPoll", "epoch": doublePoll.epoch])
      fatalError("second pending poll accepted")
    } catch RelayError.invalid {}
    try registryTests()
    print("Safari native session synthetic tests passed")
  }
}
