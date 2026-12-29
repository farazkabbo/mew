const core = require("./core");
const MAX = 131072;

class Wire {
  constructor(process) {
    this.process = process;
    this.reader = process.stdout.getReader();
    this.writer = process.stdin.getWriter();
    this.pending = new Uint8Array(0);
    this.closed = false;
    this.exit = new Promise((resolve) => process.onDidExit(resolve));
  }

  async take(length) {
    while (this.pending.length < length) {
      const next = await this.reader.read();
      core.requireValue(
        !next.done &&
          next.value instanceof Uint8Array &&
          next.value.length > 0 &&
          this.pending.length + next.value.length <= MAX + 4,
      );
      const joined = new Uint8Array(this.pending.length + next.value.length);
      joined.set(this.pending);
      joined.set(next.value, this.pending.length);
      this.pending.fill(0);
      next.value.fill(0);
      this.pending = joined;
    }
    const value = this.pending.slice(0, length),
      rest = this.pending.slice(length);
    this.pending.fill(0);
    this.pending = rest;
    return value;
  }

  async read() {
    const header = await this.take(4);
    const length = new DataView(header.buffer).getUint32(0, true);
    header.fill(0);
    core.requireValue(length > 0 && length <= MAX);
    const bytes = await this.take(length);
    try {
      return JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
    } finally {
      bytes.fill(0);
    }
  }

  async write(value) {
    const bytes = new TextEncoder().encode(JSON.stringify(value));
    core.requireValue(bytes.length > 0 && bytes.length <= MAX);
    const frame = new Uint8Array(bytes.length + 4);
    new DataView(frame.buffer).setUint32(0, bytes.length, true);
    frame.set(bytes, 4);
    bytes.fill(0);
    try {
      await this.writer.write(frame);
    } finally {
      frame.fill(0);
    }
  }

  close() {
    if (this.closed) return;
    this.closed = true;
    this.pending.fill(0);
    this.pending = new Uint8Array(0);
    try {
      this.process.kill();
    } catch (_) {
      /* Already exited. */
    }
    this.reader.cancel().catch(() => {});
    this.writer.abort().catch(() => {});
  }

  async finish() {
    await this.writer.close();
    core.requireValue((await this.exit) === 0);
  }
}
module.exports = { Wire, MAX };
