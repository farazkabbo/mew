import "server-only";

import { requireDevice } from "./device-auth";
import { requireFlag } from "./flags";
import { assertNotCrossSite, assertSameOrigin, requireUserId } from "./http";

/**
 * Who's asking a GitHub route (WS-4): the desktop app with its device token, or the signed-in
 * web app (same-origin only). Either way the PR_REMINDERS flag must be on for them.
 */
export async function githubCaller(request: Request, write: boolean): Promise<string> {
  let userId: string;
  if (request.headers.get("authorization")?.startsWith("Bearer ")) {
    userId = (await requireDevice(request)).userId;
  } else {
    if (write) assertSameOrigin(request);
    else assertNotCrossSite(request);
    userId = await requireUserId();
  }
  await requireFlag("prReminders", userId);
  return userId;
}
