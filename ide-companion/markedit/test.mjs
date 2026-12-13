import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import vm from "node:vm";
import { createHash } from "node:crypto";

const program = readFileSync(new URL("source.js", import.meta.url), "utf8");
const token = "a".repeat(32);
const file = "b".repeat(64);
function fixture(text = "hello 🌍\nworld") {
  let now = 1000;
  let dispatches = 0;
  const listeners = new Map();
  const root = { contains: (node) => node === content };
  const content = {
    contains: (node) => node === content,
    addEventListener: (name, callback) => listeners.set(name, callback),
    removeEventListener: (name) => listeners.delete(name),
  };
  const document = {
    activeElement: content,
    hasFocus: () => true,
    querySelector: (selector) => (selector === "#editor > .cm-editor" ? root : null),
    querySelectorAll: (selector) => (selector === ".cm-editor" ? [root] : []),
  };
  function state(value, from = 0, to = 5) {
    const doc = {
      length: value.length,
      toString: () => value,
      sliceString: (start, end) => value.slice(start, end),
      eq: (other) => value === other.toString(),
    };
    const current = {
      doc,
      selection: { ranges: [{ from, to }], main: { from, to } },
      readOnly: false,
      facet: () => false,
      update(spec) {
        const { from: start, to: end, insert } = spec.changes;
        const next = state(
          value.slice(0, start) + insert + value.slice(end),
          start + insert.length,
          start + insert.length,
        );
        return { state: next, newDoc: next.doc };
      },
    };
    return current;
  }
  const view = {
    dom: root,
    contentDOM: content,
    hasFocus: true,
    composing: false,
    state: state(text),
    dispatch(transaction) {
      dispatches++;
      view.state = transaction.state;
    },
  };
  const api = {
    editorView: view,
    editorConfig: { readOnlyMode: false },
    codemirror: {
      state: {
        EditorState: { readOnly: {} },
        Transaction: { userEvent: { of: (value) => value } },
      },
      commands: { isolateHistory: { of: (value) => value } },
    },
  };
  const context = vm.createContext({
    MarkEdit: api,
    document,
    location: { origin: "http://localhost" },
    Date: { now: () => now },
    setTimeout: () => 1,
    clearTimeout: () => {},
    addEventListener: () => {},
    removeEventListener: () => {},
  });
  vm.runInContext("globalThis.top = globalThis; globalThis.self = globalThis", context);
  const call = (request) =>
    JSON.parse(vm.runInContext(`(${program})(${JSON.stringify(request)})`, context));
  const snapshot = () => call({ operation: "snapshot", token, file });
  const current = () => call({ operation: "current", token, file });
  const apply = (text = "replacement") => call({ operation: "apply", token, file, text });
  return {
    call,
    snapshot,
    current,
    apply,
    view,
    api,
    document,
    listeners,
    evaluate: (code) => vm.runInContext(code, context),
    state,
    setNow: (value) => {
      now = value;
    },
    count: () => dispatches,
  };
}

test("source snapshot exposes only opaque identity, revision and selection", () => {
  const f = fixture();
  const value = f.snapshot();
  assert.equal(value.status, "ready");
  assert.equal(value.token, token);
  assert.match(value.revision, /^[a-f0-9]{64}$/);
  assert.equal(value.revision, createHash("sha256").update("hello 🌍\nworld").digest("hex"));
  assert.equal(value.start, 0);
  assert.equal(value.end, 5);
  assert.equal(value.length, "hello 🌍\nworld".length);
  assert.equal(JSON.stringify(value).includes("hello"), false);
  assert.equal(JSON.stringify(value).includes(file), false);
  assert.equal(f.current().status, "current");
});

const bridgeProgram = readFileSync(new URL("bridge.js", import.meta.url), "utf8");
function bridgeFixture() {
  const source = fixture();
  const process = {
    isTerminated: false,
    isActive: true,
    bundleIdentifier: "app.cyan.markedit",
    launchDate: { timeIntervalSince1970: 100000 },
  };
  const bounds = { x: 10, y: 20, width: 800, height: 600 };
  const window = {
    visible: () => true,
    miniaturized: () => false,
    bounds: () => bounds,
    id: () => 77,
  };
  let path = "/Users/student/notes.md";
  const doc = { file: () => path, evaluate: ({ javaScript }) => source.evaluate(javaScript) };
  let windows = [window],
    documents = [doc],
    count = 1,
    input;
  const context = vm.createContext({
    ObjC: { import() {}, unwrap: (value) => value },
    $: {
      NSFileHandle: {
        fileHandleWithStandardInput: {
          get readDataToEndOfFile() {
            return input;
          },
        },
      },
      NSString: { alloc: { initWithDataEncoding: (data) => data } },
      NSUTF8StringEncoding: 4,
      NSRunningApplication: {
        runningApplicationWithProcessIdentifier: (pid) => (pid === 42 ? process : null),
        runningApplicationsWithBundleIdentifier: () => ({ count }),
      },
    },
    Application(pid) {
      assert.equal(pid, 42);
      return { windows: () => windows, documents: () => documents };
    },
  });
  vm.runInContext(bridgeProgram, context);
  const call = (request) => {
    input = JSON.stringify({
      source: program,
      target: { bundle: "app.cyan.markedit", pid: 42, launch: 100000, window: 55, bounds },
      request,
    });
    return JSON.parse(vm.runInContext("run()", context));
  };
  return {
    source,
    process,
    bounds,
    call,
    snapshot: () => call({ operation: "snapshot", token }),
    setPath: (value) => {
      path = value;
    },
    setCount: (value) => {
      count = value;
    },
    setWindows: (value) => {
      windows = value;
    },
    setDocuments: (value) => {
      documents = value;
    },
  };
}

test("fixed bridge binds the document and keeps source and paths out of replies", () => {
  const f = bridgeFixture();
  const snapshot = f.snapshot();
  assert.equal(snapshot.status, "ready");
  assert.match(snapshot.file, /^[a-f0-9]{64}$/);
  assert.equal(JSON.stringify(snapshot).includes("student"), false);
  assert.equal(f.call({ operation: "current", token, file: snapshot.file }).status, "current");
  assert.equal(
    f.call({ operation: "apply", token, file: snapshot.file, text: "hello" }).status,
    "applied",
  );
});

test("fixed bridge refuses missing/replaced/inactive processes and ambiguous documents/windows", () => {
  for (const change of [
    (f) => {
      f.process.isTerminated = true;
    },
    (f) => {
      f.process.isActive = false;
    },
    (f) => {
      f.process.launchDate.timeIntervalSince1970++;
    },
    (f) => {
      f.process.bundleIdentifier = "app.cyan.markedit.fake";
    },
    (f) => f.setCount(2),
    (f) => f.setWindows([]),
    (f) => f.setWindows([{}, {}]),
    (f) => f.setDocuments([]),
    (f) => f.setDocuments([{}, {}]),
    (f) => f.setPath("https://example.com/source.md"),
  ]) {
    const f = bridgeFixture();
    change(f);
    assert.equal(f.snapshot().status, "refused");
    assert.equal(f.source.count(), 0);
  }
});

test("fixed bridge refuses a changed document path without applying to its replacement", () => {
  const f = bridgeFixture();
  const snapshot = f.snapshot();
  f.setPath("/Users/student/another.md");
  assert.equal(
    f.call({ operation: "apply", token, file: snapshot.file, text: "replacement" }).status,
    "refused",
  );
  assert.equal(f.source.count(), 0);
});

test("one synchronous source dispatch replaces the bound range and consumes token", () => {
  const f = fixture();
  f.snapshot();
  assert.equal(f.apply("Hi").status, "applied");
  assert.equal(f.view.state.doc.toString(), "Hi 🌍\nworld");
  assert.equal(f.count(), 1);
  assert.equal(f.apply().status, "refused");
  assert.equal(f.count(), 1);
});

test("immutable state identity rejects edits, selection changes, and change then undo", () => {
  for (const mutate of [
    (f) => {
      f.view.state = f.state("changed");
    },
    (f) => {
      f.view.state = f.state("hello 🌍\nworld", 1, 1);
    },
    (f) => {
      f.view.state = f.state("hello 🌍\nworld");
    },
  ]) {
    const f = fixture();
    f.snapshot();
    mutate(f);
    assert.equal(f.apply().status, "refused");
    assert.equal(f.count(), 0);
  }
});

test("focus loss invalidates the lease even after focus returns", () => {
  const f = fixture();
  f.snapshot();
  f.listeners.get("blur")();
  assert.equal(f.current().status, "refused");
  assert.equal(f.apply().status, "refused");
  assert.equal(f.count(), 0);
});

test("wrong token, changed local document, expiry and replaced editor refuse", () => {
  for (const mutate of [
    (f) => f.call({ operation: "apply", token: "c".repeat(32), file, text: "x" }),
    (f) => f.call({ operation: "apply", token, file: "d".repeat(64), text: "x" }),
    (f) => {
      f.setNow(121001);
      return f.apply();
    },
    (f) => {
      f.api.editorView = { ...f.view };
      return f.apply();
    },
  ]) {
    const f = fixture();
    f.snapshot();
    assert.equal(mutate(f).status, "refused");
    assert.equal(f.count(), 0);
  }
});

test("read only, composition, unfocused, nested editor and foreign document refuse", () => {
  for (const mutate of [
    (f) => {
      f.api.editorConfig.readOnlyMode = true;
    },
    (f) => {
      f.view.state.readOnly = true;
    },
    (f) => {
      f.view.composing = true;
    },
    (f) => {
      f.view.hasFocus = false;
    },
    (f) => {
      f.document.querySelectorAll = () => [{}, {}];
    },
    (f) => {
      f.document.querySelector = () => null;
    },
    (f) => {
      f.document.activeElement = {};
    },
  ]) {
    const f = fixture();
    mutate(f);
    assert.equal(f.snapshot().status, "refused");
    assert.equal(f.count(), 0);
  }
});

test("multiple carets and surrogate-splitting ranges refuse", () => {
  const multi = fixture();
  multi.view.state.selection.ranges.push({ from: 1, to: 1 });
  assert.equal(multi.snapshot().status, "refused");
  const split = fixture();
  split.view.state = split.state("hello 🌍\nworld", 7, 7);
  assert.equal(split.snapshot().status, "refused");
});

test("strict request shape, controls and oversized replacements refuse without dispatch", () => {
  for (const text of ["", "x\0y", "x\u001by", "x".repeat(12001)]) {
    const f = fixture();
    f.snapshot();
    assert.equal(f.apply(text).status, "refused");
    assert.equal(f.count(), 0);
  }
  const f = fixture();
  assert.equal(f.call({ operation: "snapshot", token, file, command: "run" }).status, "refused");
});

test("replacement is literal data and a filtered or failed dispatch is uncertain", () => {
  const f = fixture();
  f.snapshot();
  const literal = "`${globalThis.pwned = true}`; </script> \u2028";
  assert.equal(f.apply(literal).status, "applied");
  assert.equal(f.view.state.doc.toString().startsWith(literal), true);
  for (const dispatch of [
    () => {},
    () => {
      throw new Error("private source error");
    },
  ]) {
    const failed = fixture();
    failed.snapshot();
    failed.view.dispatch = dispatch;
    assert.equal(failed.apply().status, "uncertain");
    assert.equal(failed.apply().status, "refused");
  }
});

test("local file binding is hashed without returning a path or accepting commands", () => {
  const f = fixture();
  const path = "/Users/student/notes.md";
  const reply = f.call({ operation: "fileKey", value: path });
  assert.deepEqual(reply, { file: createHash("sha256").update(path).digest("hex") });
  assert.equal(JSON.stringify(reply).includes("student"), false);
  assert.equal(
    f.call({ operation: "fileKey", value: "https://example.com/file" }).status,
    "refused",
  );
  assert.equal(f.call({ operation: "fileKey", value: path, command: "run" }).status, "refused");
});
