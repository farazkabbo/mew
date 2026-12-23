import { createContext, runInContext } from "node:vm";

import type { Page } from "@playwright/test";
import { describe, expect, it } from "vitest";

import { frameIntervals, startFrameRecorder, stopFrameRecorder } from "../../e2e/frame-recorder";

function fixture() {
  let now = 0;
  let serial = 0;
  const pending = new Map<number, (time: number) => void>();
  const context = createContext({
    window: {},
    performance: { now: () => now },
    requestAnimationFrame: (callback: (time: number) => void) => {
      pending.set(++serial, callback);
      return serial;
    },
    cancelAnimationFrame: (id: number) => pending.delete(id),
  });
  // Serialize each callback like page.evaluate: no module closure or captured helper exists.
  const page = {
    async evaluate(fn: (...args: never[]) => unknown, arg?: unknown) {
      context.arg = arg;
      return runInContext(`(${fn.toString()})(arg)`, context);
    },
  } as unknown as Page;
  const tick = (count = 1) => {
    for (let i = 0; i < count; i++) {
      now += 16.7;
      const callbacks = [...pending.values()];
      pending.clear();
      for (const callback of callbacks) callback(now);
    }
  };
  return { page, tick, pending, context };
}

describe("browser frame recorder lifecycle", () => {
  it("records only this measurement and cancels the idle recorder before drawing", async () => {
    const f = fixture();
    const idle = await frameIntervals(f.page, async () => f.tick(6));
    const drawing = await frameIntervals(f.page, async () => f.tick(6));
    expect(idle).toHaveLength(4);
    expect(drawing).toHaveLength(4);
    expect(f.pending.size).toBe(0);
  });

  it("isolates overlapping measurements and revokes already queued callbacks", async () => {
    const f = fixture();
    await f.page.evaluate(startFrameRecorder, "idle");
    const oldCallback = [...f.pending.values()][0]!;
    f.tick(6);
    await f.page.evaluate(startFrameRecorder, "drawing");
    expect(await f.page.evaluate(stopFrameRecorder, "idle")).toHaveLength(4);
    expect(f.pending.size).toBe(1);
    // Even a callback taken by the browser before cancellation cannot restart its old loop.
    oldCallback(1000);
    expect(f.pending.size).toBe(1);
    f.tick(6);
    expect(await f.page.evaluate(stopFrameRecorder, "drawing")).toHaveLength(4);
    expect(await f.page.evaluate(stopFrameRecorder, "idle")).toEqual([]);
    expect(f.pending.size).toBe(0);
  });

  it("removes its registry after the final recorder stops", async () => {
    const f = fixture();
    await frameIntervals(f.page, async () => f.tick(6));
    expect(runInContext("window.__nebFrameRecorders", f.context)).toBeUndefined();
  });

  it("cancels recording when the measured action throws, preserving its error", async () => {
    const f = fixture();
    const error = new Error("measured action failed");
    await expect(
      frameIntervals(f.page, async () => {
        f.tick(6);
        throw error;
      }),
    ).rejects.toBe(error);
    expect(f.pending.size).toBe(0);
  });
});
