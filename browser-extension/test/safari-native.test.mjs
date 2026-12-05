import test from "node:test";
import assert from "node:assert/strict";
import { safariNativeRuntime } from "../src/safari-native.js";
const profileId = "a".repeat(32),
  epoch = "b".repeat(32);
function fixture() {
  const calls = [],
    scheduled = [];
  let reply = { type: "nebSafariIdle", epoch };
  const wakeMessages = [],
    wakeDisconnects = [];
  let rawClosed = false;
  const wakePort = {
    onMessage: { addListener: (listener) => wakeMessages.push(listener) },
    onDisconnect: { addListener: (listener) => wakeDisconnects.push(listener) },
    disconnect: () => {
      rawClosed = true;
      for (const listener of wakeDisconnects) listener();
    },
  };
  const runtime = {
    connectNative: () => wakePort,
    sendNativeMessage: async (_, message) => {
      calls.push(message);
      return message.type === "nebSafariConnect" ? { type: "nebSafariConnected", epoch } : reply;
    },
  };
  const native = safariNativeRuntime(runtime, {
    schedule: (fn, ms) => {
      const task = { fn, ms };
      scheduled.push(task);
      return task;
    },
    cancel: (task) => {
      if (task) task.cancelled = true;
    },
  });
  const port = native.connectNative("fixed.host");
  return {
    calls,
    scheduled,
    port,
    wake: (message = {}) => {
      for (const listener of wakeMessages) listener(message);
    },
    rawDisconnect: () => wakePort.disconnect(),
    rawClosed: () => rawClosed,
    runtime,
    set reply(value) {
      reply = value;
    },
    poll: async () => {
      const task = scheduled.find((t) => !t.cancelled && t.ms !== 2500);
      task.cancelled = true;
      await task.fn();
      await new Promise(setImmediate);
    },
  };
}
test("Safari virtual port forwards a scoped request and completes its response before polling again", async () => {
  const f = fixture();
  await f.port.postMessage({ type: "pair", version: 1, profileId });
  const request = {
    type: "request",
    profileId,
    sequence: 1,
    nonce: "c".repeat(32),
    generation: 1,
    version: 1,
    operation: "probe",
  };
  f.reply = {
    type: "nebSafariRequest",
    epoch,
    expiresAtUnixMs: Date.now() + 2000,
    message: request,
  };
  let handled = false;
  f.port.onMessage.addListener(async (message) => {
    assert.deepEqual(message, request);
    f.reply = { type: "nebSafariIdle", epoch };
    await f.port.postMessage({
      ...message,
      type: "response",
      status: "error",
      error: "unavailable",
    });
    handled = true;
  });
  await f.poll();
  assert.ok(handled);
  assert.deepEqual(
    f.calls.map((message) => message.type),
    ["nebSafariConnect", "nebSafariPoll", "nebSafariResponse"],
  );
  assert.equal(f.calls[0].message.type, "pair");
  f.port.disconnect();
});
test("Safari virtual port refuses another epoch, profile, oversized reply and late disconnected results", async () => {
  for (const reply of [
    { type: "nebSafariIdle", epoch: "c".repeat(32) },
    { type: "nebSafariRequest", epoch, message: { type: "request", profileId: "c".repeat(32) } },
    { type: "nebSafariIdle", epoch, excess: "x".repeat(20000) },
  ]) {
    const f = fixture();
    let closed = 0,
      handled = 0;
    f.port.onDisconnect.addListener(() => closed++);
    f.port.onMessage.addListener(() => handled++);
    await f.port.postMessage({ type: "hello", version: 1, profileId });
    f.reply = reply;
    await f.poll();
    assert.equal(handled, 0);
    assert.equal(closed, 1);
  }
  const f = fixture();
  let release,
    handled = 0;
  await f.port.postMessage({ type: "hello", version: 1, profileId });
  f.port.onMessage.addListener(() => handled++);
  f.runtime.sendNativeMessage = () =>
    new Promise((resolve) => {
      release = resolve;
    });
  const pending = f.poll();
  f.port.disconnect();
  release({ type: "nebSafariRequest", epoch, message: { type: "request", profileId } });
  await pending;
  assert.equal(handled, 0);
});

test("Safari drops requests whose broker deadline expired before JavaScript dispatch", async () => {
  const f = fixture();
  let called = 0,
    closed = 0;
  await f.port.postMessage({ type: "hello", version: 1, profileId });
  f.port.onMessage.addListener(() => called++);
  f.port.onDisconnect.addListener(() => closed++);
  f.reply = {
    type: "nebSafariRequest",
    epoch,
    expiresAtUnixMs: Date.now() - 1,
    message: { type: "request", profileId },
  };
  await f.poll();
  assert.equal(called, 0);
  assert.equal(closed, 1);
});

test("Safari expiry revokes a deferred handler and never schedules a retry", async () => {
  const f = fixture();
  let release,
    closed = 0;
  await f.port.postMessage({ type: "hello", version: 1, profileId });
  f.reply = {
    type: "nebSafariRequest",
    epoch,
    expiresAtUnixMs: Date.now() + 1000,
    message: { type: "request", profileId },
  };
  f.port.onDisconnect.addListener(() => closed++);
  f.port.onMessage.addListener(
    () =>
      new Promise((resolve) => {
        release = resolve;
      }),
  );
  await f.poll();
  const expiry = f.scheduled.find((task) => !task.cancelled && task.ms > 100 && task.ms < 2500);
  assert.ok(expiry);
  expiry.fn();
  release();
  await new Promise(setImmediate);
  assert.equal(closed, 1);
  assert.equal(f.calls.filter((message) => message.type === "nebSafariPoll").length, 1);
  assert.equal(f.calls.at(-1).type, "nebSafariDisconnect");
});

test("Safari native wake polls without running timers and never executes push payloads", async () => {
  const f = fixture();
  let handled = 0;
  f.port.onMessage.addListener(() => handled++);
  await f.port.postMessage({ type: "hello", version: 1, profileId });
  f.wake({ type: "request", operation: "control" });
  await new Promise(setImmediate);
  assert.equal(f.calls.filter((message) => message.type === "nebSafariPoll").length, 1);
  assert.equal(handled, 0);
  f.port.disconnect();
  assert.ok(f.rawClosed());
  f.wake({ name: "neb-poll" });
  await new Promise(setImmediate);
  assert.equal(f.calls.filter((message) => message.type === "nebSafariPoll").length, 1);
});

test("Safari wake bursts coalesce and a disconnected native port revokes pending results", async () => {
  const f = fixture();
  let release,
    calls = 0,
    handled = 0,
    disconnected = 0;
  await f.port.postMessage({ type: "hello", version: 1, profileId });
  f.runtime.sendNativeMessage = async (_, message) => {
    f.calls.push(message);
    if (message.type !== "nebSafariPoll") return { type: "nebSafariIdle", epoch };
    calls++;
    if (calls === 1)
      return new Promise((resolve) => {
        release = resolve;
      });
    return { type: "nebSafariIdle", epoch };
  };
  f.port.onMessage.addListener(() => handled++);
  f.port.onDisconnect.addListener(() => disconnected++);
  f.wake({ name: "neb-poll", userInfo: {} });
  for (let i = 0; i < 100; i++) f.wake({ messageName: "neb-poll" });
  assert.equal(calls, 1);
  release({ type: "nebSafariIdle", epoch });
  await new Promise(setImmediate);
  assert.equal(calls, 2);
  f.wake({ excessive: "x".repeat(300) });
  await new Promise(setImmediate);
  assert.equal(calls, 2);
  f.rawDisconnect();
  f.wake({});
  await new Promise(setImmediate);
  assert.equal(calls, 2);
  assert.equal(disconnected, 1);
  assert.equal(handled, 0);
});

test("disconnecting the real Safari port suppresses a late authenticated poll reply", async () => {
  const f = fixture();
  let release,
    handled = 0,
    closed = 0;
  await f.port.postMessage({ type: "hello", version: 1, profileId });
  f.runtime.sendNativeMessage = async (_, message) => {
    if (message.type === "nebSafariPoll")
      return new Promise((resolve) => {
        release = resolve;
      });
    return { type: "nebSafariIdle", epoch };
  };
  f.port.onMessage.addListener(() => handled++);
  f.port.onDisconnect.addListener(() => closed++);
  f.wake({ name: "neb-poll" });
  f.rawDisconnect();
  release({
    type: "nebSafariRequest",
    epoch,
    expiresAtUnixMs: Date.now() + 1000,
    message: { type: "request", profileId },
  });
  await new Promise(setImmediate);
  assert.equal(handled, 0);
  assert.equal(closed, 1);
});
