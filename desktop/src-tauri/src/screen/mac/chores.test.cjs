const { readFileSync } = require("node:fs");
const { runInNewContext } = require("node:vm");
const { test } = require("node:test");
const assert = require("node:assert/strict");
const source = readFileSync(__dirname + "/chores.js", "utf8");
function fixture(options = {}) {
  const path = (name) => `file:///Users/student/${name}`;
  const paths = options.items ?? [path("Desktop/notes.pdf"), path("Desktop/photo.jpg")];
  const selected = options.selected ?? [paths[0]];
  const item = (url) => ({ url: () => url });
  const container = { url: () => options.folder ?? path("Desktop/"), items: () => paths.map(item) };
  const finder = {
    running: () => true,
    frontmost: () => options.frontmost !== false,
    selection: () => selected.map(item),
    insertionLocation: () => container,
  };
  let dark = options.dark ?? false;
  const writes = [],
    dialogs = [];
  const preferences = {};
  Object.defineProperty(preferences, "darkMode", {
    get: () => () => dark,
    set(value) {
      writes.push(value);
      if (!options.themeRefused) dark = value;
    },
  });
  const app = {
    displayDialog(message, settings) {
      dialogs.push({ message, settings });
      return { buttonReturned: options.button ?? "Rename", gaveUp: options.gaveUp };
    },
  };
  const Application = (id) => {
    if (id === "com.apple.finder") return finder;
    if (id === "com.apple.systemevents") return { appearancePreferences: preferences };
    throw new Error("unexpected app");
  };
  Application.currentApplication = () => app;
  const context = {
    Application,
    ObjC: { import() {}, unwrap: (x) => x },
    $: {
      NSRunningApplication: {
        runningApplicationWithProcessIdentifier(pid) {
          assert.equal(pid, 42);
          return {
            bundleIdentifier: options.bundle ?? "com.example.editor",
            launchDate: { timeIntervalSinceReferenceDate: options.launch ?? 800000001.25 },
            isTerminated: options.terminated ?? false,
            activateWithOptions(flags) {
              assert.equal(flags, 2);
              return !options.restoreRefused;
            },
          };
        },
      },
      NSURL: {
        URLWithString(raw) {
          const u = new URL(raw);
          return {
            scheme: u.protocol.slice(0, -1),
            host: u.hostname,
            path: decodeURIComponent(u.pathname),
          };
        },
      },
    },
  };
  runInNewContext(source, context);
  return { call: (args) => JSON.parse(context.run(args)), writes, dialogs };
}
test("selected Finder items stay local and preserve selection metadata", () => {
  const f = fixture();
  assert.deepEqual(f.call(["items", "selected"]), {
    items: [{ path: "/Users/student/Desktop/notes.pdf", selected: true }],
  });
});
test("named Finder item lookup reads the active desktop or folder rather than guessing a window", () => {
  const f = fixture({ selected: [] });
  assert.deepEqual(f.call(["items", "named"]).items, [
    { path: "/Users/student/Desktop/notes.pdf", selected: false },
    { path: "/Users/student/Desktop/photo.jpg", selected: false },
  ]);
  const folder = fixture({
    folder: "file:///Users/student/Documents/",
    items: ["file:///Users/student/Documents/essay.txt"],
  });
  assert.equal(folder.call(["items", "named"]).items[0].path, "/Users/student/Documents/essay.txt");
});
test("Finder changes, unknown modes and oversized selections refuse before mutation", () => {
  assert.throws(() => fixture({ frontmost: false }).call(["items", "selected"]), /Finder/);
  assert.throws(() => fixture().call(["items", "arbitrary"]), /mode/);
  assert.throws(
    () =>
      fixture({ selected: Array.from({ length: 501 }, () => "file:///x") }).call([
        "items",
        "selected",
      ]),
    /500/,
  );
  assert.throws(
    () => fixture({ items: ["https://example.com/a"] }).call(["items", "named"]),
    /file/,
  );
});
test("theme changes use only a boolean requested state and verify actual readback", () => {
  const f = fixture({ dark: false });
  assert.deepEqual(f.call(["theme", "true"]), { ok: true, dark: true, changed: true });
  assert.deepEqual(f.writes, [true]);
  assert.deepEqual(f.call(["theme", "true"]), { ok: true, dark: true, changed: false });
  assert.deepEqual(f.writes, [true]);
  assert.throws(() => f.call(["theme", "eval()"]), /theme/);
  assert.deepEqual(fixture({ themeRefused: true }).call(["theme", "true"]), {
    ok: false,
    dark: false,
    changed: false,
  });
});
test("rename confirmation makes Cancel the default", () => {
  const f = fixture();
  f.call(["confirm", "synthetic before → after"]);
  assert.equal(f.dialogs[0].settings.defaultButton, "Cancel");
  assert.equal(f.dialogs[0].settings.cancelButton, "Cancel");
});

test("Hand confirmation defaults to Cancel and requires explicit approval plus focus restoration", () => {
  for (const button of ["Next", "Press Enter"]) {
    const f = fixture({ button });
    assert.equal(
      f.call([
        "hand_confirm",
        "Neb",
        "Question",
        button,
        "42",
        "com.example.editor",
        "800000001.25",
      ]).confirmed,
      true,
    );
    assert.equal(f.dialogs[0].settings.defaultButton, "Cancel");
    assert.equal(f.dialogs[0].settings.cancelButton, "Cancel");
    assert.equal(f.dialogs[0].settings.givingUpAfter, 120);
    for (const options of [
      { button: "Cancel" },
      { button, gaveUp: true },
      { button, restoreRefused: true },
      { button, bundle: "com.example.replacement" },
      { button, launch: 800000002.25 },
      { button, terminated: true },
    ]) {
      assert.equal(
        fixture(options).call([
          "hand_confirm",
          "Neb",
          "Question",
          button,
          "42",
          "com.example.editor",
          "800000001.25",
        ]).confirmed,
        false,
      );
    }
  }
  assert.throws(() => fixture().call(["hand_confirm", "Neb", "Question", "Send", "42"]));
  assert.throws(() => fixture().call(["hand_confirm", "Neb", "Question", "Next", "-1"]));
});
