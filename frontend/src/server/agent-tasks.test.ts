import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
const apiFetch = vi.fn();
vi.mock("./api-client", async (original) => ({
  ...(await original<Record<string, unknown>>()),
  apiFetch: (...args: unknown[]) => apiFetch(...args) as unknown,
}));

import { ApiError } from "./api-client";
import { reserveAgentTask } from "./agent-tasks";

const TASK = "55555555-5555-4555-8555-555555555555";

beforeEach(() => apiFetch.mockReset());

describe("agent tasks (WS-8 quota)", () => {
  it("reserves one task with the configured limit, and refunds it by id", async () => {
    apiFetch.mockResolvedValueOnce({ taskId: TASK, remaining: 2 });
    const task = await reserveAgentTask("user_1");
    expect(apiFetch.mock.calls[0]?.[0]).toBe("/v1/agent-tasks/reserve");
    expect(apiFetch.mock.calls[0]?.[2]).toMatchObject({ body: { userId: "user_1", limit: 3 } });
    expect(task.remaining).toBe(2);
    apiFetch.mockResolvedValueOnce({ changed: true });
    await task.refund();
    expect(apiFetch.mock.calls[1]?.[0]).toBe(`/v1/agent-tasks/${TASK}/refund?user=user_1`);
  });

  it("says plainly when the free tasks are used up", async () => {
    apiFetch.mockRejectedValueOnce(new ApiError("AGENT_TASKS_EXCEEDED", 429));
    await expect(reserveAgentTask("user_1")).rejects.toMatchObject({
      status: 429,
      message: expect.stringMatching(/free step-by-step and Do-it tasks/) as unknown,
    });
  });

  it("a refund that fails never throws over the real error", async () => {
    apiFetch.mockResolvedValueOnce({ taskId: TASK, remaining: 0 });
    const task = await reserveAgentTask("user_1");
    apiFetch.mockRejectedValueOnce(new Error("down"));
    await expect(task.refund()).resolves.toBeUndefined();
  });
});
