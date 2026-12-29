import Darwin
import Foundation

final class SocketClient {
  let fd: Int32
  var deadline: TimeInterval
  init(fd: Int32, deadline: TimeInterval) throws {
    self.fd = fd
    self.deadline = deadline
    guard fcntl(fd, F_SETFL, O_NONBLOCK) == 0 else { throw CompanionError.unavailable }
    var yes: Int32 = 1
    guard
      setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &yes, socklen_t(MemoryLayout.size(ofValue: yes)))
        == 0
    else { throw CompanionError.unavailable }
  }
  deinit { close(fd) }
  static var uptime: TimeInterval { ProcessInfo.processInfo.systemUptime }
  static var now: Int64 { Int64(Date().timeIntervalSince1970 * 1000) }
  func wait(_ events: Int16) throws {
    let remaining = deadline - Self.uptime
    guard remaining > 0 else { throw CompanionError.unavailable }
    var descriptor = pollfd(fd: fd, events: events, revents: 0)
    let result = poll(&descriptor, 1, Int32(min(5000, ceil(remaining * 1000))))
    guard result > 0, descriptor.revents & events != 0, Self.uptime < deadline else {
      throw CompanionError.unavailable
    }
  }
  func transfer(_ bytes: UnsafeMutableRawPointer, count: Int, write: Bool) throws {
    var offset = 0
    while offset < count {
      try wait(write ? Int16(POLLOUT) : Int16(POLLIN))
      let result =
        write
        ? Darwin.write(fd, bytes.advanced(by: offset), count - offset)
        : Darwin.read(fd, bytes.advanced(by: offset), count - offset)
      if result < 0 && (errno == EAGAIN || errno == EINTR) { continue }
      guard result > 0 else { throw CompanionError.unavailable }
      offset += result
    }
  }
  func send(_ object: [String: Any]) throws {
    let payload = try JSONSerialization.data(withJSONObject: object, options: [.sortedKeys])
    guard (1...131072).contains(payload.count) else { throw CompanionError.refused }
    var size = UInt32(payload.count).littleEndian
    var frame = withUnsafeBytes(of: &size) { Data($0) }
    frame.append(payload)
    try frame.withUnsafeMutableBytes { try transfer($0.baseAddress!, count: $0.count, write: true) }
  }
  func receive() throws -> [String: Any] {
    var size: UInt32 = 0
    try withUnsafeMutableBytes(of: &size) {
      try transfer($0.baseAddress!, count: $0.count, write: false)
    }
    let count = Int(UInt32(littleEndian: size))
    guard (1...131072).contains(count) else { throw CompanionError.refused }
    var data = Data(count: count)
    try data.withUnsafeMutableBytes { try transfer($0.baseAddress!, count: $0.count, write: false) }
    guard String(data: data, encoding: .utf8) != nil,
      let object = try JSONSerialization.jsonObject(with: data) as? [String: Any]
    else { throw CompanionError.refused }
    return object
  }
  static func connect() throws -> SocketClient {
    guard let group = Bundle.main.object(forInfoDictionaryKey: "NebIDEAppGroup") as? String,
      !group.isEmpty,
      let container = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)
    else { throw CompanionError.unavailable }
    let path = container.appendingPathComponent("NebIDECompanion/ide.sock").path
    var address = sockaddr_un()
    address.sun_family = sa_family_t(AF_UNIX)
    let bytes = Array(path.utf8) + [0]
    guard bytes.count <= MemoryLayout.size(ofValue: address.sun_path) else {
      throw CompanionError.unavailable
    }
    withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: bytes) }
    address.sun_len = UInt8(MemoryLayout<sockaddr_un>.size)
    let fd = socket(AF_UNIX, SOCK_STREAM, 0)
    guard fd >= 0 else { throw CompanionError.unavailable }
    let client: SocketClient
    do { client = try SocketClient(fd: fd, deadline: uptime + 5) } catch {
      close(fd)
      throw error
    }
    let result = withUnsafePointer(to: &address) { pointer in
      pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) {
        Darwin.connect(fd, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
      }
    }
    if result != 0 {
      guard errno == EINPROGRESS else { throw CompanionError.unavailable }
      try client.wait(Int16(POLLOUT))
      var error: Int32 = 0
      var length = socklen_t(MemoryLayout<Int32>.size)
      guard getsockopt(fd, SOL_SOCKET, SO_ERROR, &error, &length) == 0, error == 0 else {
        throw CompanionError.unavailable
      }
    }
    try PeerIdentity.authenticateServer(fd)
    return client
  }
}
