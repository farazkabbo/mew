import { cookies } from "next/headers";
import { NextResponse } from "next/server";

import { appEnv } from "@/server/env";
import { requireFlag } from "@/server/flags";
import { checkState, finishSignIn, STATE_COOKIE } from "@/server/github";
import { handle, HttpError, requireUserId } from "@/server/http";

/** GitHub sends the user back here: the state must match, then the token is sealed and kept. */
export const GET = handle(async (request: Request) => {
  const userId = await requireUserId();
  await requireFlag("prReminders", userId);
  const url = new URL(request.url);
  const jar = await cookies();
  const verifier = checkState(jar.get(STATE_COOKIE)?.value, url.searchParams.get("state"));
  jar.delete({ name: STATE_COOKIE, path: "/api/github" });
  const code = url.searchParams.get("code");
  if (!verifier || !code || code.length > 200) {
    throw new HttpError(400, "That GitHub sign-in didn't match. Try connecting again.");
  }
  const origin = appEnv().APP_ORIGIN;
  await finishSignIn(userId, code, verifier, `${origin}/api/github/callback`);
  return NextResponse.redirect(`${origin}/hub?tab=reminders`, 303);
});
