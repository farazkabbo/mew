import { PrWalkthroughRequest } from "@mew/shared";
import { NextResponse } from "next/server";

import { geminiEnv } from "@/server/env";
import { walkthrough } from "@/server/github";
import { githubCaller } from "@/server/github-routes";
import { handle, readJson } from "@/server/http";
import { askerOf, remainingHeaders, startQuestion } from "@/server/question-gate";
import { enforceRateLimit, RATE_RULES } from "@/server/rate-limit";

/**
 * "Open it" (WS-4): a 2–4 line walkthrough of a PR. One model call, so one question, through the
 * question gate (kill switch, daily cap, limits, quota); refunded if it fails.
 */
export const POST = handle(async (request: Request) => {
  const userId = await githubCaller(request, true);
  enforceRateLimit(userId, {
    githubWalkthrough: RATE_RULES.githubWalkthrough,
    githubWalkthroughDaily: RATE_RULES.githubWalkthroughDaily,
  });
  const body = await readJson(request, PrWalkthroughRequest, 1_000);
  geminiEnv();
  const question = await startQuestion(askerOf(request, userId));
  try {
    const reply = await question.run(() =>
      walkthrough(userId, body.repo, body.number, request.signal),
    );
    await question.finish();
    return NextResponse.json(reply, {
      headers: { "Cache-Control": "no-store", ...remainingHeaders(question) },
    });
  } catch (error) {
    await question.refund();
    throw error;
  }
});
