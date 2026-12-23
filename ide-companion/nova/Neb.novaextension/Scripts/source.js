const core = require("./core");

// The public TextEditor object excludes terminal/task/debug consoles. Never use AX or keys.
class Source {
  constructor(nova, api, editor, live, onInvalidated = () => {}) {
    this.nova = nova;
    this.api = api;
    this.editor = editor;
    this.live = live;
    this.document = editor && editor.document;
    this.stamp = 0;
    this.invalid = false;
    this.queued = false;
    this.changes = 0;
    this.hazard = false;
    this.listeners = [];
    try {
      core.requireValue(api.TextEditor.isTextEditor(editor) && this.document);
      this.path = this.document.path;
      this.uri = this.document.uri;
      this.syntax = this.document.syntax;
      const invalid = () => {
        this.stamp++;
        this.invalid = true;
        if (this.queued) this.hazard = true;
        else onInvalidated();
      };
      this.listeners.push(
        editor.onDidChange(() => {
          this.stamp++;
          if (this.queued) this.changes++;
          else {
            this.invalid = true;
            onInvalidated();
          }
        }),
      );
      this.listeners.push(
        editor.onDidChangeSelection(invalid),
        editor.onDidDestroy(invalid),
        this.document.onDidChangePath(invalid),
        this.document.onDidChangeSyntax(invalid),
      );
      this.captured = this.read();
      core.requireValue(!this.invalid);
    } catch (error) {
      this.close();
      throw error;
    }
  }

  shape() {
    const doc = this.document;
    return (
      this.live() &&
      this.api.TextEditor.isTextEditor(this.editor) &&
      this.nova.workspace.activeTextEditor === this.editor &&
      this.editor.document === doc &&
      this.nova.workspace.textEditors.includes(this.editor) &&
      Array.isArray(this.nova.workspace.debugSessions) &&
      this.nova.workspace.debugSessions.length === 0 &&
      doc.isRemote === false &&
      doc.isClosed === false &&
      doc.isUntitled === false &&
      typeof this.path === "string" &&
      this.path.startsWith("/") &&
      doc.path === this.path &&
      doc.uri === this.uri &&
      doc.syntax === this.syntax &&
      typeof doc.uri === "string" &&
      doc.uri.startsWith("file:///") &&
      this.nova.fs.access(this.path, this.nova.fs.W_OK) === true
    );
  }

  read() {
    core.requireValue(this.shape());
    const selections = this.editor.selectedRanges,
      length = this.document.length;
    core.requireValue(
      Array.isArray(selections) &&
        selections.length === 1 &&
        Number.isSafeInteger(length) &&
        length >= 0 &&
        length <= 4000000,
    );
    const source = this.document.getTextInRange(new this.api.Range(0, length));
    // Refuse hosts whose character indices do not agree with our UTF-16 wire contract.
    core.requireValue(source.length === length);
    const value = core.snapshot(source, selections[0].start, selections[0].end, this.stamp);
    const path = this.nova.path.normalize(this.path);
    core.requireValue(
      typeof path === "string" && (path.startsWith("/Users/") || path.startsWith("/Volumes/")),
    );
    const id = core.digest("neb:nova-source:v1\0" + path).slice(0, 32);
    value.document = `${id.slice(0, 8)}-${id.slice(8, 12)}-${id.slice(12, 16)}-${id.slice(16, 20)}-${id.slice(20)}`;
    core.requireValue(this.shape());
    return value;
  }

  current() {
    try {
      return !this.invalid && !this.queued && core.equal(this.captured, this.read());
    } catch (_) {
      return false;
    }
  }

  async apply(text, expiry, deadline) {
    core.text(text);
    let now = Date.now();
    if (!this.current() || now >= expiry || now >= deadline) return false;
    const s = this.captured;
    const expected = s.source.slice(0, s.start) + text + s.source.slice(s.end);
    try {
      await this.editor.edit((edit) => {
        // Nova invokes this callback immediately to collect ONE atomic, undoable edit.
        // The public API has no CAS parameter. Changes observed after queueing are uncertain.
        const currentTime = Date.now();
        core.requireValue(
          currentTime >= now && currentTime < expiry && currentTime < deadline && this.current(),
        );
        now = currentTime;
        this.queued = true;
        edit.replace(new this.api.Range(s.start, s.end), text, this.api.InsertTextFormat.PlainText);
      });
      core.requireValue(this.queued);
      const finished = Date.now();
      if (
        !this.shape() ||
        this.hazard ||
        this.changes > 1 ||
        finished < now ||
        finished >= expiry ||
        finished >= deadline
      )
        return "unknown";
      const length = this.document.length;
      if (!Number.isSafeInteger(length) || length !== expected.length) return "unknown";
      const result = this.document.getTextInRange(new this.api.Range(0, length));
      return result === expected && this.shape() && !this.hazard && this.changes <= 1
        ? true
        : "unknown";
    } catch (_) {
      return this.queued ? "unknown" : false;
    }
  }

  close() {
    this.invalid = true;
    for (const listener of this.listeners) listener.dispose();
    this.listeners = [];
    if (this.captured) this.captured.source = "";
  }
}
module.exports = { Source };
