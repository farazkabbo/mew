import CryptoKit
import Darwin
import Foundation

// See TRANSPORT.md. No message body, page metadata or authentication material is logged.
enum RelayError: Error { case unavailable, invalid, changed }
struct SafariContext: Equatable {
  let pid: Int32
  let launchUnixMs: Int64
  let profile: String
}
let safariFrameLimit = 16_384
func safariID(_ value: Any?) -> String? {
  guard let text = value as? String,
    text.range(of: "^[0-9a-f]{32}$", options: .regularExpression) != nil
  else { return nil }
  return text
}
func nativeProfileID(_ profile: String, _ jsProfile: String) -> String {
  SHA256.hash(data: Data("neb-safari-profile-v1\n\(profile)\n\(jsProfile)".utf8)).map {
    String(format: "%02x", $0)
  }.joined().prefix(32).description
}
func safariOSProfile(_ value: Any?) throws -> String {
  guard let value else { return "default" }
  guard let uuid = value as? UUID else { throw RelayError.invalid }
  return uuid.uuidString.lowercased()
}
func boundedJSON(_ value: Any, limit: Int = safariFrameLimit) throws -> Data {
  var nodes = 0
  func check(_ value: Any, _ depth: Int) -> Bool {
    nodes += 1
    if depth > 16 || nodes > 2048 { return false }
    if let text = value as? NSString { return text.length <= limit }
    if value is NSNumber || value is NSNull { return true }
    if let array = value as? [Any] {
      return array.count <= 2048 && array.allSatisfy { check($0, depth + 1) }
    }
    if let object = value as? [String: Any] {
      return object.count <= 64
        && object.allSatisfy { ($0.key as NSString).length <= 200 && check($0.value, depth + 1) }
    }
    return false
  }
  guard check(value, 0), JSONSerialization.isValidJSONObject(value) else {
    throw RelayError.invalid
  }
  let bytes = try JSONSerialization.data(withJSONObject: value)
  guard !bytes.isEmpty, bytes.count <= limit else { throw RelayError.invalid }
  return bytes
}

/// One socket owns one native profile epoch. Polling and writes are serialized and bounded.
final class NativeSession {
  let epoch: String
  let context: SafariContext
  let jsProfile: String
  let nativeProfile: String
  private let fd: Int32
  private let mutex = NSLock()
  private var closed = false
  private var pending: [String: Any]?
  private var pendingDeadline: Int64?
  init(
    context: SafariContext, profile: String, pair: Bool, fd: Int32,
    epoch: String = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased(),
    deadline: DispatchTime = .now() + .seconds(2)
  ) throws {
    self.context = context
    jsProfile = profile
    nativeProfile = nativeProfileID(context.profile, profile)
    self.fd = fd
    self.epoch = epoch
    let flags = fcntl(fd, F_GETFL)
    var noSignal: Int32 = 1
    guard flags >= 0, fcntl(fd, F_SETFL, flags | O_NONBLOCK) == 0,
      setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &noSignal, socklen_t(MemoryLayout<Int32>.size)) == 0
    else {
      closed = true
      Darwin.close(fd)
      throw RelayError.unavailable
    }
    do {
      try writeJSON(
        [
          "type": "safariHostHello", "version": 1, "hostPid": context.pid,
          "hostLaunchUnixMs": context.launchUnixMs, "osProfile": context.profile,
          "profileId": profile, "epoch": epoch, "pairRequested": pair,
        ], deadline: deadline)
    } catch {
      closed = true
      Darwin.close(fd)
      throw error
    }
  }
  deinit { close() }
  func close() {
    mutex.lock()
    defer { mutex.unlock() }
    if !closed {
      closed = true
      shutdown(fd, SHUT_RDWR)
      Darwin.close(fd)
    }
  }
  func handle(_ envelope: [String: Any], deadline: DispatchTime = .now() + .seconds(2)) throws
    -> [String: Any]
  {
    guard mutex.try() else { throw RelayError.unavailable }
    defer { mutex.unlock() }
    guard !closed, envelope["epoch"] as? String == epoch else { throw RelayError.changed }
    do {
      switch envelope["type"] as? String {
      case "nebSafariPoll":
        guard Set(envelope.keys) == ["type", "epoch"], pending == nil else {
          throw RelayError.invalid
        }
        guard let frame = try readJSON(deadline: min(deadline, .now() + .milliseconds(750)))
        else { return ["type": "nebSafariIdle", "epoch": epoch] }
        let now = Int64((Date().timeIntervalSince1970 * 1000).rounded(.down))
        guard Set(frame.keys) == ["type", "deadlineUnixMs", "request"],
          frame["type"] as? String == "safariRequest",
          let expires = frame["deadlineUnixMs"] as? Int64, expires > now, expires - now <= 15000,
          var request = frame["request"] as? [String: Any]
        else { throw RelayError.changed }
        guard request["type"] as? String == "request",
          request["profileId"] as? String == nativeProfile,
          request["version"] as? Int == 1, safariID(request["nonce"]) != nil,
          (request["sequence"] as? Int64 ?? 0) > 0, (request["generation"] as? Int64 ?? 0) > 0
        else { throw RelayError.invalid }
        pending = request
        pendingDeadline = expires
        request["profileId"] = jsProfile
        return [
          "type": "nebSafariRequest", "epoch": epoch, "message": request,
          "expiresAtUnixMs": expires,
        ]
      case "nebSafariResponse":
        guard Set(envelope.keys) == ["type", "epoch", "message"],
          var response = envelope["message"] as? [String: Any], let request = pending,
          let expires = pendingDeadline,
          response["type"] as? String == "response", response["profileId"] as? String == jsProfile,
          response["version"] as? Int == 1,
          response["nonce"] as? String == request["nonce"] as? String,
          response["generation"] as? Int64 == request["generation"] as? Int64,
          response["sequence"] as? Int64 == request["sequence"] as? Int64
        else { throw RelayError.invalid }
        let remaining = expires - Int64((Date().timeIntervalSince1970 * 1000).rounded(.down))
        guard remaining > 0, remaining <= 15000 else { throw RelayError.changed }
        response["profileId"] = nativeProfile
        try writeJSON(response, deadline: min(deadline, .now() + .milliseconds(Int(remaining))))
        pending = nil
        pendingDeadline = nil
        return ["type": "nebSafariIdle", "epoch": epoch]
      default: throw RelayError.invalid
      }
    } catch {
      closed = true
      shutdown(fd, SHUT_RDWR)
      Darwin.close(fd)
      throw error
    }
  }
  private func wait(_ events: Int16, deadline: DispatchTime) throws -> Bool {
    while true {
      let now = DispatchTime.now()
      guard now < deadline else { return false }
      let remaining = deadline.uptimeNanoseconds - now.uptimeNanoseconds
      var item = pollfd(fd: fd, events: events, revents: 0)
      let result = poll(&item, 1, Int32(min(remaining / 1_000_000 + 1, 2000)))
      if result > 0 {
        guard item.revents & Int16(POLLNVAL) == 0 else { throw RelayError.unavailable }
        return true
      }
      if result < 0 && errno != EINTR { throw RelayError.unavailable }
    }
  }
  private func transfer(
    _ data: inout Data, write: Bool, deadline: DispatchTime, idleAllowed: Bool = false
  ) throws -> Bool {
    var offset = 0
    while offset < data.count {
      guard try wait(write ? Int16(POLLOUT) : Int16(POLLIN), deadline: deadline) else {
        if idleAllowed && offset == 0 { return false }
        throw RelayError.unavailable
      }
      let count = data.withUnsafeMutableBytes { bytes -> Int in
        guard let base = bytes.baseAddress else { return -1 }
        return write
          ? send(fd, base.advanced(by: offset), bytes.count - offset, 0)
          : recv(fd, base.advanced(by: offset), bytes.count - offset, 0)
      }
      if count < 0 && [EINTR, EAGAIN, EWOULDBLOCK].contains(errno) { continue }
      guard count > 0 else { throw RelayError.unavailable }
      offset += count
    }
    return true
  }
  private func writeJSON(_ object: [String: Any], deadline: DispatchTime) throws {
    let body = try boundedJSON(object)
    var size = UInt32(body.count).littleEndian
    var frame = Data(bytes: &size, count: 4)
    frame.append(body)
    _ = try transfer(&frame, write: true, deadline: deadline)
  }
  private func readJSON(deadline: DispatchTime) throws -> [String: Any]? {
    var header = Data(count: 4)
    guard try transfer(&header, write: false, deadline: deadline, idleAllowed: true) else {
      return nil
    }
    let size = header.withUnsafeBytes { UInt32(littleEndian: $0.loadUnaligned(as: UInt32.self)) }
    guard size > 0, size <= safariFrameLimit else { throw RelayError.invalid }
    var body = Data(count: Int(size))
    _ = try transfer(&body, write: false, deadline: deadline)
    guard let object = try JSONSerialization.jsonObject(with: body) as? [String: Any] else {
      throw RelayError.invalid
    }
    return object
  }
}

/// A permit stays alive through an outstanding OS lookup and its eventual callback. Timeout
/// completes the Safari request but does not admit unlimited replacement OS lookups.
final class SafariAdmission {
  private let slots = DispatchSemaphore(value: 8)
  func acquire() -> SafariPermit? {
    guard slots.wait(timeout: .now()) == .success else { return nil }
    return SafariPermit(slots)
  }
}
final class SafariPermit {
  private let slots: DispatchSemaphore
  init(_ slots: DispatchSemaphore) { self.slots = slots }
  deinit { slots.signal() }
}
