import AppKit
import Darwin
import Foundation
import Security

/// OS peer credentials and live code validity, independent of any JavaScript input.
enum PeerIdentity {
  static func authenticateServer(_ fd: Int32) throws {
    var uid: uid_t = 0
    var gid: gid_t = 0
    var pid: pid_t = 0
    var length = socklen_t(MemoryLayout<pid_t>.size)
    guard getpeereid(fd, &uid, &gid) == 0, uid == geteuid(),
      getsockopt(fd, SOL_LOCAL, LOCAL_PEERPID, &pid, &length) == 0,
      length == MemoryLayout<pid_t>.size, pid > 0
    else { throw CompanionError.unavailable }
    let extensionURL = Bundle.main.bundleURL.resolvingSymlinksInPath()
    let appURL = extensionURL.deletingLastPathComponent().deletingLastPathComponent()
      .deletingLastPathComponent()
    guard extensionURL.lastPathComponent == "NebXcodeExtension.appex",
      Bundle.main.bundleIdentifier == "app.mew.desktop.xcode", appURL.pathExtension == "app"
    else { throw CompanionError.unavailable }
    let expected = appURL.appendingPathComponent("Contents/MacOS/mew-desktop")
      .resolvingSymlinksInPath().path
    let before = try processSnapshot(pid)
    guard before.path == expected else { throw CompanionError.unavailable }
    let selfCode = try ownCode()
    let peerCode = try code(pid)
    let ownTeam = try team(selfCode)
    let peerTeam = try team(peerCode)
    #if NEB_XCODE_DEVELOPMENT
      guard ownTeam == peerTeam else { throw CompanionError.unavailable }
      let requirement = "identifier \"app.mew.desktop\""
    #else
      guard let ownTeam, ownTeam.range(of: "^[A-Z0-9]{10}$", options: .regularExpression) != nil,
        peerTeam == ownTeam
      else { throw CompanionError.unavailable }
      let requirement =
        "identifier \"app.mew.desktop\" and anchor apple generic and certificate leaf[subject.OU] = \"\(ownTeam)\""
    #endif
    var rule: SecRequirement?
    guard SecRequirementCreateWithString(requirement as CFString, [], &rule) == errSecSuccess,
      SecCodeCheckValidity(peerCode, SecCSFlags(rawValue: kSecCSStrictValidate), rule)
        == errSecSuccess,
      try processSnapshot(pid) == before
    else { throw CompanionError.unavailable }
  }
  private struct ProcessSnapshot: Equatable {
    let path: String
    let seconds: UInt64
    let micros: UInt64
  }
  private static func processSnapshot(_ pid: pid_t) throws -> ProcessSnapshot {
    var info = proc_bsdinfo()
    guard
      proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, &info, Int32(MemoryLayout<proc_bsdinfo>.size))
        == MemoryLayout<proc_bsdinfo>.size,
      info.pbi_pid == UInt32(pid), info.pbi_uid == geteuid()
    else { throw CompanionError.unavailable }
    var bytes = [CChar](repeating: 0, count: 4096)
    guard proc_pidpath(pid, &bytes, UInt32(bytes.count)) > 0 else {
      throw CompanionError.unavailable
    }
    return ProcessSnapshot(
      path: URL(fileURLWithPath: String(cString: bytes)).resolvingSymlinksInPath().path,
      seconds: info.pbi_start_tvsec, micros: info.pbi_start_tvusec)
  }
  private static func ownCode() throws -> SecCode {
    var value: SecCode?
    guard SecCodeCopySelf([], &value) == errSecSuccess, let value,
      SecCodeCheckValidity(value, SecCSFlags(rawValue: kSecCSStrictValidate), nil) == errSecSuccess
    else { throw CompanionError.unavailable }
    return value
  }
  private static func code(_ pid: pid_t) throws -> SecCode {
    var value: SecCode?
    guard
      SecCodeCopyGuestWithAttributes(
        nil, [kSecGuestAttributePid as String: pid] as CFDictionary, [], &value) == errSecSuccess,
      let value
    else { throw CompanionError.unavailable }
    return value
  }
  private static func team(_ code: SecCode) throws -> String? {
    var value: CFDictionary?
    var staticCode: SecStaticCode?
    guard SecCodeCopyStaticCode(code, [], &staticCode) == errSecSuccess, let staticCode,
      SecCodeCopySigningInformation(
        staticCode, SecCSFlags(rawValue: kSecCSSigningInformation), &value) == errSecSuccess,
      let dictionary = value as? [String: Any]
    else { throw CompanionError.unavailable }
    return dictionary[kSecCodeInfoTeamIdentifier as String] as? String
  }
}
