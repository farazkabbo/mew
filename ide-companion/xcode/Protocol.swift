import CoreFoundation
import Foundation

struct EditExchange {
  let snapshot: SourceSnapshot
  let session = UUID().uuidString.lowercased()
  let document = UUID().uuidString.lowercased()
  let idePid: Int
  private(set) var request: String?
  private(set) var text: String?
  private(set) var expires: Int64?
  private(set) var deadline: TimeInterval?
  var context: [String: Any] {
    [
      "version": 1, "session": session, "document": document, "revision": snapshot.revision,
      "start": snapshot.start, "end": snapshot.end, "length": snapshot.length,
    ]
  }
  func hello() -> [String: Any] {
    context.merging(["type": "hello", "ide": "xcode", "idePid": idePid]) { _, new in new }
  }
  static func integer(_ value: Any?) -> Int64? {
    guard let number = value as? NSNumber, CFGetTypeID(number) != CFBooleanGetTypeID(),
      !CFNumberIsFloatType(number)
    else { return nil }
    return number.int64Value
  }
  static func exact(_ object: [String: Any], keys: Set<String>) throws {
    guard Set(object.keys) == keys, integer(object["version"]) == 1 else {
      throw CompanionError.refused
    }
  }
  func echoes(_ object: [String: Any]) -> Bool {
    for key in ["session", "document", "revision"] {
      if object[key] as? String != context[key] as? String { return false }
    }
    for key in ["start", "end", "length"] {
      if Self.integer(object[key]) != Self.integer(context[key]) { return false }
    }
    return true
  }
  mutating func offer(_ object: [String: Any], now: Int64, uptime: TimeInterval) throws {
    try Self.exact(
      object, keys: Set(context.keys).union(["type", "request", "text", "expiresAtUnixMs"]))
    guard object["type"] as? String == "offer", echoes(object),
      let id = object["request"] as? String,
      UUID(uuidString: id)?.uuidString.lowercased() == id,
      let value = object["text"] as? String, (1...12000).contains(value.unicodeScalars.count),
      !value.unicodeScalars.contains(where: { $0.value < 32 && ![9, 10, 13].contains($0.value) }),
      let expiry = Self.integer(object["expiresAtUnixMs"]), expiry > now, expiry <= now + 120_000
    else { throw CompanionError.refused }
    request = id
    text = value
    expires = expiry
    deadline = uptime + 5
  }
  func ready() -> [String: Any] {
    context.merging(["type": "ready", "request": request!]) { _, new in new }
  }
  func checkTime(now: Int64, uptime: TimeInterval) throws {
    guard let expires, let deadline, now < expires, uptime < deadline else {
      throw CompanionError.refused
    }
  }
  func commit(_ object: [String: Any], now: Int64, uptime: TimeInterval) throws {
    try Self.exact(object, keys: Set(context.keys).union(["type", "request", "expiresAtUnixMs"]))
    guard object["type"] as? String == "commit", echoes(object),
      object["request"] as? String == request,
      Self.integer(object["expiresAtUnixMs"]) == expires
    else { throw CompanionError.refused }
    try checkTime(now: now, uptime: uptime)
  }
  func result(_ applied: Bool) -> [String: Any] {
    [
      "type": "result", "version": 1, "request": request!, "session": session, "document": document,
      "status": applied ? "applied" : "refused",
    ]
  }
}
