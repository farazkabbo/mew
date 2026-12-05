import { NextResponse } from "next/server";

import { appEnv } from "@/server/env";
import { requireFlag } from "@/server/flags";
import { githubEnv, STATE_COOKIE, startSignIn } from "@/server/github";
import { assertNotCrossSite, handle, requireUserId } from "@/server/http";

/** Starts connecting GitHub (WS-4): to GitHub's sign-in, with a state and PKCE in a cookie. */
export const GET = handle(async (request: Request) => {
  assertNotCrossSite(request);
  const userId = await requireUserId();
  await requireFlag("prReminders", userId);
  const { GITHUB_APP_CLIENT_ID } = githubEnv();
  const { url, cookie } = startSignIn(
    GITHUB_APP_CLIENT_ID,
    `${appEnv().APP_ORIGIN}/api/github/callback`,
  );
  const response = NextResponse.redirect(url, 303);
  response.cookies.set(STATE_COOKIE, cookie, {
    httpOnly: true,
    secure: process.env.NODE_ENV === "production",
    sameSite: "lax",
    path: "/api/github",
    maxAge: 600,
  });
  return response;
});
