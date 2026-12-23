const test = require("node:test");
const assert = require("node:assert/strict");
const { Source } = require("../Neb.novaextension/Scripts/source.js");
class Range {
  constructor(start, end) {
    this.start = start;
    this.end = end;
  }
}
function fixture() {
  const events = {};
  const listen = (key) => (callback) => {
    events[key] = callback;
    return {
      dispose: () => {
        delete events[key];
      },
    };
  };
  const document = {
    path: "/Users/synthetic/code.js",
    uri: "file:///Users/synthetic/code.js",
    syntax: "javascript",
    isRemote: false,
    isClosed: false,
    isUntitled: false,
    source: "a😀b\r\n",
    get length() {
      return this.source.length;
    },
    getTextInRange(range) {
      return this.source.slice(range.start, range.end);
    },
    onDidChangePath: listen("path"),
    onDidChangeSyntax: listen("syntax"),
  };
  const editor = {
    document,
    selectedRanges: [new Range(1, 3)],
    onDidChange: listen("text"),
    onDidChangeSelection: listen("selection"),
    onDidDestroy: listen("destroy"),
    edits: 0,
    async edit(callback) {
      callback({
        replace: (range, text, format) => {
          assert.equal(format, "plain");
          editor.edits++;
          document.source =
            document.source.slice(0, range.start) + text + document.source.slice(range.end);
          events.text();
        },
      });
    },
  };
  const nova = {
    workspace: { activeTextEditor: editor, textEditors: [editor], debugSessions: [] },
    path: { normalize: (value) => value },
    fs: { W_OK: 2, access: () => true },
  };
  const api = {
    Range,
    TextEditor: { isTextEditor: (value) => value === editor },
    InsertTextFormat: { PlainText: "plain" },
  };
  return {
    nova,
    api,
    editor,
    document,
    events,
    capture: (live) => new Source(nova, api, editor, live || (() => true)),
  };
}

test("only one focused writable local source editor is eligible", () => {
  for (const fault of [
    "remote",
    "closed",
    "untitled",
    "readonly",
    "multi",
    "unfocused",
    "debug",
    "foreign",
    "split",
  ]) {
    const f = fixture();
    if (fault === "remote") f.document.isRemote = true;
    if (fault === "closed") f.document.isClosed = true;
    if (fault === "untitled") f.document.isUntitled = true;
    if (fault === "readonly") f.nova.fs.access = () => false;
    if (fault === "multi") f.editor.selectedRanges.push(new Range(4, 4));
    if (fault === "unfocused") f.nova.workspace.activeTextEditor = null;
    if (fault === "debug") f.nova.workspace.debugSessions.push({});
    if (fault === "foreign") f.api.TextEditor.isTextEditor = () => false;
    if (fault === "split") f.editor.selectedRanges = [new Range(2, 3)];
    assert.throws(() => f.capture(), fault);
    assert.equal(Object.keys(f.events).length, 0);
  }
});

test("one native atomic edit preserves literal text and reports applied", async () => {
  const f = fixture(),
    source = f.capture();
  assert.equal(source.current(), true);
  assert.equal(await source.apply("${notASnippet} 😀", Date.now() + 5000, Date.now() + 5000), true);
  assert.equal(f.document.source, "a${notASnippet} 😀b\r\n");
  assert.equal(f.editor.edits, 1);
  assert.equal(source.current(), false);
  assert.equal(await source.apply("again", Date.now() + 5000, Date.now() + 5000), false);
  source.close();
  assert.equal(source.captured.source, "");
  assert.equal(Object.keys(f.events).length, 0);
});

test("event changes invalidate even when restored before commit", async () => {
  for (const key of ["text", "selection", "destroy", "path", "syntax"]) {
    const f = fixture(),
      source = f.capture();
    f.events[key]();
    assert.equal(source.current(), false, key);
    assert.equal(await source.apply("safe", Date.now() + 5000, Date.now() + 5000), false, key);
    assert.equal(f.editor.edits, 0, key);
    source.close();
  }
});

test("full source, focus, range and cancellation are rechecked inside edit callback", async () => {
  for (const fault of ["source", "selection", "focus", "cancel", "readonly"]) {
    const f = fixture();
    let live = true;
    const source = f.capture(() => live);
    f.editor.edit = async (callback) => {
      if (fault === "source") f.document.source = "changed";
      if (fault === "selection") f.editor.selectedRanges[0] = new Range(0, 0);
      if (fault === "focus") f.nova.workspace.activeTextEditor = null;
      if (fault === "cancel") live = false;
      if (fault === "readonly") f.nova.fs.access = () => false;
      callback({ replace: () => f.editor.edits++ });
    };
    assert.equal(await source.apply("safe", Date.now() + 5000, Date.now() + 5000), false, fault);
    assert.equal(f.editor.edits, 0, fault);
    source.close();
  }
});

test("an uncertain queued edit is never represented as refused or retried", async () => {
  for (const fault of ["rejection", "changed", "selection", "focus", "doubleChange"]) {
    const f = fixture(),
      source = f.capture();
    f.editor.edit = async (callback) => {
      callback({
        replace: (range, text) => {
          f.editor.edits++;
          f.document.source = "a" + text + "b\r\n";
        },
      });
      if (fault === "rejection") throw new Error("synthetic private failure");
      if (fault === "changed") f.document.source = "different";
      if (fault === "selection") f.events.selection();
      if (fault === "focus") f.nova.workspace.activeTextEditor = null;
      if (fault === "doubleChange") {
        f.events.text();
        f.events.text();
      }
    };
    assert.equal(
      await source.apply("safe", Date.now() + 5000, Date.now() + 5000),
      "unknown",
      fault,
    );
    assert.equal(await source.apply("again", Date.now() + 5000, Date.now() + 5000), false, fault);
    assert.equal(f.editor.edits, 1, fault);
    source.close();
  }
});
module.exports = { fixture };
