const test = require("node:test");
const assert = require("node:assert/strict");
const { Wire, MAX } = require("../Neb.novaextension/Scripts/wire.js");
function frame(value) {
  const bytes = Buffer.from(JSON.stringify(value));
  const data = Buffer.alloc(bytes.length + 4);
  data.writeUInt32LE(bytes.length);
  bytes.copy(data, 4);
  return data;
}
function fixture(chunks) {
  const output = [];
  const reader = {
    async read() {
      return chunks.length
        ? { value: new Uint8Array(chunks.shift()), done: false }
        : { done: true };
    },
    async cancel() {},
  };
  let exited;
  const writer = {
    async write(value) {
      output.push(Buffer.from(value));
    },
    async abort() {},
    async close() {
      exited(0);
    },
  };
  const process = {
    stdout: { getReader: () => reader },
    stdin: { getWriter: () => writer },
    kill() {},
    onDidExit(callback) {
      exited = callback;
    },
  };
  return { wire: new Wire(process), output };
}
test("strict framing handles fragmented UTF-8 and adjacent frames", async () => {
  const first = frame({ text: "😀" }),
    second = frame({ type: "commit" });
  const { wire, output } = fixture([
    first.subarray(0, 2),
    first.subarray(2, 7),
    Buffer.concat([first.subarray(7), second]),
  ]);
  assert.deepEqual(await wire.read(), { text: "😀" });
  assert.deepEqual(await wire.read(), { type: "commit" });
  await wire.write({ type: "ready" });
  assert.deepEqual(output[0], frame({ type: "ready" }));
  await wire.finish();
  wire.close();
  wire.close();
});
test("truncated, zero, oversized and invalid UTF-8 frames are refused", async () => {
  for (const data of [
    Buffer.from([0, 0, 0, 0]),
    Buffer.from([1, 0, 2, 0]),
    Buffer.from([1, 0, 0, 0, 0xff]),
    Buffer.from([2, 0, 0, 0, 0x7b]),
  ]) {
    const { wire } = fixture([data]);
    await assert.rejects(wire.read());
    wire.close();
  }
  const { wire } = fixture([]);
  await assert.rejects(wire.write({ text: "x".repeat(MAX) }));
  wire.close();
});
