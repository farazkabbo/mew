import { NextResponse } from "next/server";

import { agentTaskAllowance } from "@/server/agent-tasks";
import { requireFlag } from "@/server/flags";
import { assertNotCrossSite, handle, requireUserId } from "@/server/http";
import { allowanceOf } from "@/server/question-gate";

/** Usage, honestly (WS-8, BILLING on): questions left and agent tasks left. */
export const GET = handle(async (request: Request) => {
  assertNotCrossSite(request);
  const userId = await requireUserId();
  await requireFlag("billing", userId);
  const [questions, agentTasks] = await Promise.all([
    allowanceOf(userId),
    agentTaskAllowance(userId),
  ]);
  return NextResponse.json({ questions, agentTasks }, { headers: { "Cache-Control": "no-store" } });
});
