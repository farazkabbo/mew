import Darwin
import Foundation

/// Slots include in-flight native operations; sessions are keyed by the actual OS profile.
final class SafariSessions {
  static let shared = SafariSessions()
  private struct Entry {
    let session: NativeSession
    var touched: Date
  }
  private var sessions: [String: Entry] = [:]
  private let mutex = NSLock()
  private var connecting = Set<String>()
  private let connector: () throws -> Int32
  init(connector: @escaping () throws -> Int32 = SafariSessions.openGroupSocket) {
    self.connector = connector
  }
  func handle(
    _ envelope: [String: Any], context: SafariContext, deadline: DispatchTime, current: () -> Bool
  ) throws -> [String: Any] {
    guard current(), (try? boundedJSON(envelope, limit: safariFrameLimit + 256)) != nil else {
      throw RelayError.unavailable
    }
    // Safari and Technology Preview may both expose the default OS profile. Their
    // actual host process launches must keep independent connection epochs.
    let key = "\(context.pid):\(context.launchUnixMs):\(context.profile)"
    mutex.lock()
    let expired = sessions.filter { Date().timeIntervalSince($0.value.touched) >= 15 }.map(\.key)
    let closing = expired.compactMap { sessions.removeValue(forKey: $0)?.session }
    mutex.unlock()
    for session in closing { session.close() }
    guard current() else { throw RelayError.unavailable }
    if envelope["type"] as? String == "nebSafariConnect" {
      guard Set(envelope.keys) == ["type", "message"],
        let message = envelope["message"] as? [String: Any],
        Set(message.keys) == ["type", "version", "profileId"],
        message["version"] as? Int == 1, let profile = safariID(message["profileId"]),
        ["hello", "pair"].contains(message["type"] as? String ?? "")
      else { throw RelayError.invalid }
      mutex.lock()
      guard !connecting.contains(key) else {
        mutex.unlock()
        throw RelayError.changed
      }
      let previous = sessions.removeValue(forKey: key)?.session
      guard sessions.count + connecting.count < 8 else {
        mutex.unlock()
        throw RelayError.unavailable
      }
      connecting.insert(key)
      mutex.unlock()
      defer {
        mutex.lock()
        connecting.remove(key)
        mutex.unlock()
      }
      previous?.close()
      guard current() else { throw RelayError.unavailable }
      let fd = try connector()
      guard current() else {
        Darwin.close(fd)
        throw RelayError.unavailable
      }
      let session = try NativeSession(
        context: context, profile: profile, pair: message["type"] as? String == "pair", fd: fd,
        deadline: deadline)
      mutex.lock()
      // Another simultaneous connect for this OS profile must not overwrite its epoch.
      guard sessions[key] == nil, sessions.count < 8, current() else {
        mutex.unlock()
        session.close()
        throw RelayError.changed
      }
      sessions[key] = Entry(session: session, touched: Date())
      mutex.unlock()
      return ["type": "nebSafariConnected", "epoch": session.epoch]
    }
    mutex.lock()
    guard var entry = sessions[key], entry.session.context == context,
      safariID(envelope["epoch"]) == entry.session.epoch
    else {
      mutex.unlock()
      throw RelayError.changed
    }
    entry.touched = Date()
    sessions[key] = entry
    if envelope["type"] as? String == "nebSafariDisconnect" {
      guard Set(envelope.keys) == ["type", "epoch"] else {
        mutex.unlock()
        throw RelayError.invalid
      }
      sessions.removeValue(forKey: key)
      mutex.unlock()
      entry.session.close()
      return ["type": "nebSafariDisconnected", "epoch": entry.session.epoch]
    }
    mutex.unlock()
    guard current() else { throw RelayError.unavailable }
    do { return try entry.session.handle(envelope, deadline: deadline) } catch {
      mutex.lock()
      if sessions[key]?.session === entry.session { sessions.removeValue(forKey: key) }
      mutex.unlock()
      entry.session.close()
      throw error
    }
  }
  private static func openGroupSocket() throws -> Int32 {
    guard let group = Bundle.main.object(forInfoDictionaryKey: "NebSafariAppGroup") as? String,
      group.range(of: "^[A-Za-z0-9][A-Za-z0-9.-]{2,95}$", options: .regularExpression) != nil,
      let directory = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)
    else { throw RelayError.unavailable }
    let path = directory.appendingPathComponent("neb-safari.sock").path
    var metadata = stat()
    guard lstat(path, &metadata) == 0, metadata.st_mode & S_IFMT == S_IFSOCK,
      metadata.st_uid == geteuid(), metadata.st_mode & 0o077 == 0
    else { throw RelayError.unavailable }
    let fd = socket(AF_UNIX, SOCK_STREAM, 0)
    guard fd >= 0 else { throw RelayError.unavailable }
    do {
      var address = sockaddr_un()
      address.sun_family = sa_family_t(AF_UNIX)
      let bytes = Array(path.utf8) + [0]
      guard bytes.count <= MemoryLayout.size(ofValue: address.sun_path) else {
        throw RelayError.unavailable
      }
      withUnsafeMutableBytes(of: &address.sun_path) { target in target.copyBytes(from: bytes) }
      address.sun_len = UInt8(MemoryLayout<sockaddr_un>.size)
      let flags = fcntl(fd, F_GETFL)
      guard flags >= 0, fcntl(fd, F_SETFL, flags | O_NONBLOCK) == 0 else {
        throw RelayError.unavailable
      }
      let connected = withUnsafePointer(to: &address) {
        $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
          Darwin.connect(fd, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
        }
      }
      if connected != 0 {
        guard errno == EINPROGRESS else { throw RelayError.unavailable }
        var event = pollfd(fd: fd, events: Int16(POLLOUT), revents: 0)
        guard poll(&event, 1, 750) > 0 else { throw RelayError.unavailable }
        var failure: Int32 = 0
        var size = socklen_t(MemoryLayout<Int32>.size)
        guard getsockopt(fd, SOL_SOCKET, SO_ERROR, &failure, &size) == 0, failure == 0 else {
          throw RelayError.unavailable
        }
      }
      try PeerIdentity.authenticateServer(fd)
      return fd
    } catch {
      Darwin.close(fd)
      throw error
    }
  }
}
