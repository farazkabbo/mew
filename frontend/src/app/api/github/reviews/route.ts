import { NextResponse } from "next/server";

import { reviewRequests } from "@/server/github";
import { githubCaller } from "@/server/github-routes";
import { handle } from "@/server/http";
import { enforceRateLimit, RATE_RULES } from "@/server/rate-limit";

/**
 * The PRs waiting on the user's review (WS-4), for the island's reminder. No model call, so it
 * costs no question. `connected: false` when GitHub isn't connected.
 */
export const GET = handle(async (request: Request) => {
  const userId = await githubCaller(request, false);
  enforceRateLimit(userId, { githubReviews: RATE_RULES.githubReviews });
  const items = await reviewRequests(userId);
  return NextResponse.json(
    items === null ? { connected: false, items: [] } : { connected: true, items },
    { headers: { "Cache-Control": "no-store" } },
  );
});
