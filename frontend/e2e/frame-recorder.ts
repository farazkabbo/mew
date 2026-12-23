import { randomUUID } from "node:crypto";

import type { Page } from "@playwright/test";

/** Self-contained browser callback: Playwright serializes it without module closures. */
export function startFrameRecorder(token: string): void {
  const w = window as unknown as { __nebFrameRecorders?: Map<string, () => number[]> };
  const recorders = (w.__nebFrameRecorders ??= new Map());
  recorders.get(token)?.();
  const frames: number[] = [];
  let active = true;
  let frame = 0;
  let last = performance.now();
  const tick = (now: number) => {
    if (!active) return;
    frames.push(now - last);
    last = now;
    frame = requestAnimationFrame(tick);
  };
  recorders.set(token, () => {
    active = false;
    cancelAnimationFrame(frame);
    return frames.slice(2);
  });
  frame = requestAnimationFrame(tick);
}

/** Stop only this run. A stale callback cannot join another recorder's sample array. */
export function stopFrameRecorder(token: string): number[] {
  const w = window as unknown as { __nebFrameRecorders?: Map<string, () => number[]> };
  const stop = w.__nebFrameRecorders?.get(token);
  w.__nebFrameRecorders?.delete(token);
  if (w.__nebFrameRecorders?.size === 0) delete w.__nebFrameRecorders;
  return stop?.() ?? [];
}

/** Browser frame intervals while an action runs; discard the two startup intervals. */
export async function frameIntervals(page: Page, during: () => Promise<void>): Promise<number[]> {
  const token = randomUUID();
  let frames: number[] = [];
  let failed = false;
  try {
    await page.evaluate(startFrameRecorder, token);
    await during();
  } catch (error) {
    failed = true;
    throw error;
  } finally {
    try {
      frames = await page.evaluate(stopFrameRecorder, token);
    } catch (error) {
      // A closed/navigated page has already discarded its callbacks. Keep the action's error.
      if (!failed) throw error;
    }
  }
  return frames;
}
