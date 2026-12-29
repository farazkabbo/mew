import CryptoKit
import Foundation

enum CompanionError: Error { case unavailable, refused }
struct SourceSnapshot: Equatable {
  let revision: String
  let start: Int
  let end: Int
  let length: Int
  static func capture(_ text: String, lines: [String], ranges: [(Int, Int, Int, Int)]) throws
    -> SourceSnapshot
  {
    guard text.utf16.count <= 4_000_000, lines.joined() == text, ranges.count == 1 else {
      throw CompanionError.refused
    }
    let range = ranges[0]
    func offset(_ line: Int, _ column: Int) throws -> Int {
      // Xcode also represents the end of a newline-terminated document as (lines.count, 0).
      if line == lines.count && column == 0 { return text.utf16.count }
      guard line >= 0, line < lines.count, column >= 0 else { throw CompanionError.refused }
      let units = Array(lines[line].utf16)
      let trailing =
        units.last == 10
        ? (units.count > 1 && units[units.count - 2] == 13 ? 2 : 1) : (units.last == 13 ? 1 : 0)
      guard column <= units.count - trailing else { throw CompanionError.refused }
      return lines.prefix(line).reduce(0) { $0 + $1.utf16.count } + column
    }
    let start = try offset(range.0, range.1)
    let end = try offset(range.2, range.3)
    guard start <= end, boundary(text, start), boundary(text, end) else {
      throw CompanionError.refused
    }
    return SourceSnapshot(
      revision: SHA256.hash(data: Data(text.utf8)).map { String(format: "%02x", $0) }.joined(),
      start: start, end: end, length: text.utf16.count)
  }
  static func boundary(_ text: String, _ offset: Int) -> Bool {
    let units = Array(text.utf16)
    guard offset >= 0 && offset <= units.count else { return false }
    return offset == 0 || offset == units.count || !(0xD800...0xDBFF).contains(units[offset - 1])
      || !(0xDC00...0xDFFF).contains(units[offset])
  }
  func replacing(_ text: String, with replacement: String) throws -> String {
    guard text.utf16.count == length,
      SHA256.hash(data: Data(text.utf8)).map({ String(format: "%02x", $0) }).joined() == revision,
      (1...12000).contains(replacement.unicodeScalars.count),
      !replacement.unicodeScalars.contains(where: {
        $0.value < 32 && ![9, 10, 13].contains($0.value)
      }),
      Self.boundary(text, start), Self.boundary(text, end)
    else { throw CompanionError.refused }
    return (text as NSString).replacingCharacters(
      in: NSRange(location: start, length: end - start), with: replacement)
  }
}

// Serializes cancellation and the final source check/replacement/completion. No retry path.
final class CommandGate {
  private let lock = NSRecursiveLock()
  private var cancelled = false
  private var completed = false
  func cancel() {
    lock.lock()
    cancelled = true
    lock.unlock()
  }
  func check() throws {
    lock.lock()
    defer { lock.unlock() }
    guard !cancelled && !completed else { throw CompanionError.refused }
  }
  func finish(_ operation: () throws -> Void, completion: (Error?) -> Void) -> Bool {
    lock.lock()
    defer { lock.unlock() }
    guard !completed else { return false }
    completed = true
    guard !cancelled else {
      completion(nil)
      return false
    }
    do {
      try operation()
      guard !cancelled else { throw CompanionError.refused }
      completion(nil)
      return true
    } catch {
      completion(error)
      return false
    }
  }
}
