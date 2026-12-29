const test = require("node:test");
const assert = require("node:assert/strict");
const trust = require("../Neb.novaextension/Scripts/trust.js");
function fixture(fault) {
  const calls = [],
    config = new Map();
  const api = {
    Process: class {
      constructor(command, options) {
        assert.equal(command, "/usr/bin/codesign");
        assert.equal(options.shell, false);
        assert.deepEqual(options.stdio, ["ignore", "pipe", "pipe"]);
        calls.push(options.args);
        this.args = options.args;
      }
      onStdout(callback) {
        this.stdout = callback;
      }
      onStderr(callback) {
        this.stderr = callback;
      }
      onDidExit(callback) {
        this.exit = callback;
      }
      kill() {}
      start() {
        const path = this.args.at(-1),
          helper = path.endsWith("/neb-browser-host");
        if (this.args[0] === "--display") {
          const id = helper ? "app.mew.desktop.browser-host" : "app.mew.desktop";
          this.stderr("Identifier=" + (fault === "wrongID" ? "impostor" : id));
          this.stderr("CDHash=" + (fault === "changed" ? "b" : "a").repeat(40));
        }
        this.exit(fault === "invalidSignature" ? 1 : 0);
      }
    },
  };
  const nova = {
    config: {
      get: (k) => config.get(k),
      set: (k, v) => config.set(k, v),
      remove: (k) => config.delete(k),
    },
    workspace: {
      showFileChooser(message, options, cb) {
        cb(["/Applications/Neb.app"]);
      },
      showActionPanel(message, options, cb) {
        assert.equal(options.buttons[0], "Cancel");
        cb(fault === "cancel" ? 0 : 1);
      },
    },
  };
  return { api, nova, calls, config };
}
test("trust pins exact signed app and helper builds with cancel as default", async () => {
  const f = fixture();
  await trust.choose(f.nova, f.api);
  const pin = await trust.saved(f.nova, f.api);
  assert.equal(pin.helper, "/Applications/Neb.app/Contents/MacOS/neb-browser-host");
  assert.equal(f.calls.length, 8);
  trust.reset(f.nova);
  await assert.rejects(trust.saved(f.nova, f.api));
});
test("impostors, unsigned builds, cancelled trust and changed build pins fail closed", async () => {
  for (const fault of ["wrongID", "invalidSignature", "cancel"]) {
    const f = fixture(fault);
    await assert.rejects(trust.choose(f.nova, f.api));
    assert.equal(f.config.size, 0);
  }
  const good = fixture();
  await trust.choose(good.nova, good.api);
  const changed = fixture("changed");
  changed.nova.config = good.nova.config;
  await assert.rejects(trust.saved(changed.nova, changed.api));
  for (const path of [
    "Neb.app",
    "/Applications/Neb.app/../Neb.app",
    "/Applications/Fake.app",
    "/Applications//Neb.app",
  ]) {
    await assert.rejects(trust.resolve(good.api, path));
  }
  assert.throws(() => trust.field("Identifier=a\nIdentifier=b", "Identifier"));
});
