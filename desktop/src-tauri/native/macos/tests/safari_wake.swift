import Foundation

@main
struct SafariWakeTests {
  static func main() {
    let safari = "com.apple.Safari"
    func allowed(
      pid: Int32 = 42, launch: Double = 1000, expires: UInt64 = 3000,
      bundle: String? = "com.apple.Safari", defaultBundle: String? = "com.apple.Safari",
      samePath: Bool = true, terminated: Bool = false
    ) -> Bool {
      safariWakeAllowed(
        pid: pid, expectedLaunch: 1000, actualLaunch: launch, expires: expires,
        now: 2000, bundle: bundle, defaultBundle: defaultBundle, samePath: samePath,
        terminated: terminated)
    }
    precondition(allowed())
    precondition(allowed(launch: 1001))
    precondition(allowed(bundle: "com.apple.SafariTechnologyPreview",
      defaultBundle: "com.apple.SafariTechnologyPreview"))
    precondition(!allowed(pid: 0))
    precondition(!allowed(launch: 1002))
    precondition(!allowed(launch: .nan))
    precondition(!allowed(expires: 2000))
    precondition(!allowed(expires: 18000))
    precondition(!allowed(defaultBundle: "com.google.Chrome"))
    precondition(!allowed(defaultBundle: "com.apple.SafariTechnologyPreview"))
    precondition(!allowed(defaultBundle: nil))
    precondition(!allowed(bundle: nil, defaultBundle: nil))
    precondition(!allowed(bundle: "fake.safari", defaultBundle: "fake.safari"))
    precondition(!allowed(samePath: false))
    precondition(!allowed(terminated: true))
    precondition(allowed(bundle: safari))
    let gate = SafariWakeGate()
    let lock = NSLock()
    var admitted = 0
    DispatchQueue.concurrentPerform(iterations: 32) { _ in
      if gate.reserve() {
        lock.lock(); admitted += 1; lock.unlock()
      }
    }
    precondition(admitted == 1)
    gate.release()
    precondition(gate.reserve())
    precondition(!gate.reserve())
    print("Safari wake policy and bounded admission tests passed; no browser queried or launched.")
  }
}
