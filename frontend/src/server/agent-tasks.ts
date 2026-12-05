import "server-only";

import { z } from "zod";

import { ApiError, apiFetch } from "./api-client";
import { HttpError } from "./http-error";
import { LIMITS } from "./limits";

/**
 * The agent-task allowance (WS-8, with BILLING on): a multi-step Co-pilot / Do it run reserves
 * one task when it starts (its first step), refunded if that first step fails. Separate from the
 * questions; the count lives in Postgres (`reserve_agent_task`, atomic).
 */

const Reserved = z.object({ taskId: z.uuid(), remaining: z.number().int() });
const Done = z.object({ changed: z.boolean() });
export const AgentTaskAllowance = z.object({
  used: z.number().int(),
  limit: z.number().int(),
  unlimited: z.boolean(),
  remaining: z.number().int(),
});

export type AgentTask = {
  id: string;
  remaining: number;
  refund: () => Promise<void>;
  finish: () => Promise<void>;
};

export async function reserveAgentTask(userId: string): Promise<AgentTask> {
  let reserved: z.infer<typeof Reserved>;
  try {
    reserved = await apiFetch("/v1/agent-tasks/reserve", Reserved, {
      method: "POST",
      body: { userId, limit: LIMITS.freeAgentTasks() },
    });
  } catch (error) {
    if (error instanceof ApiError && error.status === 429) {
      throw new HttpError(
        429,
        `You've used your ${LIMITS.freeAgentTasks()} free step-by-step and Do-it tasks. Questions still work.`,
      );
    }
    if (error instanceof ApiError && error.status === null) {
      throw new HttpError(503, "The service is unavailable right now");
    }
    throw error;
  }
  const user = encodeURIComponent(userId);
  const call = (what: "refund" | "finish") =>
    apiFetch(`/v1/agent-tasks/${reserved.taskId}/${what}?user=${user}`, Done, {
      method: "POST",
    }).then(
      () => undefined,
      () => undefined,
    );
  return {
    id: reserved.taskId,
    remaining: reserved.remaining,
    refund: () => call("refund"),
    finish: () => call("finish"),
  };
}

export async function agentTaskAllowance(userId: string) {
  return apiFetch(
    `/v1/agent-tasks/allowance?user=${encodeURIComponent(userId)}&limit=${LIMITS.freeAgentTasks()}`,
    AgentTaskAllowance,
  );
}
