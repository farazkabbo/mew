import { clerkMiddleware, createRouteMatcher } from "@clerk/nextjs/server";
import { type NextFetchEvent, type NextRequest, NextResponse } from "next/server";

import { isClerkConfigured } from "@/lib/auth-mode";
import { cspDirectives, standaloneCsp } from "@/server/csp";
import { appEnv } from "@/server/env";

const isPublicRoute = createRouteMatcher([
  "/",
  "/sign-in(.*)",
  "/sign-up(.*)",
  // Where the desktop window turns its ticket into a session, so it has none yet.
  "/desktop/finish",
  // The desktop app's Sign in: the page itself sends someone signed out to sign-up (not sign-in,
  // which is what protecting it here would do) and shows nothing without a session.
  "/desktop/authorize",
  // Installed desktop apps checking for a new version: a redirect to the release files.
  "/desktop/latest.json",
  // A handoff's link: signed out, the page shows only whose it is ("A handoff from Faraz").
  "/h/(.*)",
]);
/**
 * Called by the desktop app, which has no browser session: these authenticate with a device
 * token (or, to get one, a one-time link code and its verifier) inside the route.
 */
const isDeviceRoute = createRouteMatcher([
  "/api/devices/exchange",
  "/api/devices/sign-in",
  "/api/devices/poll",
  "/api/devices/revoke-self",
  "/api/screen/(.*)",
  // Handoff: the desktop app's routes (device token), the signed-out teaser and the daily purge
  // (cron secret). Every route checks who's asking itself: member routes need a session.
  "/api/handoff(.*)",
  "/api/handoffs/purge",
  // PR reminders (WS-4): the desktop app (device token) or a session, checked in the route.
  "/api/github/reviews",
  "/api/github/walkthrough",
  "/api/github/connection",
  // Clerk's own webhooks: signed with Svix, checked inside the route.
  "/api/webhooks/clerk",
]);
const production = process.env.NODE_ENV === "production";
const supabaseUrl = process.env.NEXT_PUBLIC_SUPABASE_URL;

const withClerk = clerkMiddleware(
  async (auth, request) => {
    if (!isPublicRoute(request) && !isDeviceRoute(request)) await auth.protect();
  },
  () => ({
    // Only accept session tokens minted for our own origin (CSRF / token-reuse protection).
    authorizedParties: [appEnv().APP_ORIGIN],
    contentSecurityPolicy: {
      strict: true,
      directives: cspDirectives({ supabaseUrl, production }),
    },
  }),
);

export default function proxy(request: NextRequest, event: NextFetchEvent) {
  if (isClerkConfigured) return withClerk(request, event);
  if (production) {
    // Fail closed: never serve an unauthenticated production app.
    return new NextResponse("Authentication is not configured.", { status: 503 });
  }
  return localMode(request);
}

/** Development without Clerk: no auth, same nonce-based CSP. */
function localMode(request: NextRequest): NextResponse {
  const nonce = Buffer.from(crypto.getRandomValues(new Uint8Array(16))).toString("base64");
  const csp = standaloneCsp(nonce, { supabaseUrl, production });

  const requestHeaders = new Headers(request.headers);
  requestHeaders.set("x-nonce", nonce);
  requestHeaders.set("Content-Security-Policy", csp);

  const response = NextResponse.next({ request: { headers: requestHeaders } });
  response.headers.set("Content-Security-Policy", csp);
  return response;
}

// /api/health is deliberately outside the proxy: it is public, sessionless JSON, and must keep
// answering even when the auth provider is misconfigured or down.
export const config = {
  matcher: [
    // Skip Next.js internals and static files, unless found in search params. The code-runner
    // worker and the Python runtime it loads get their own CSP from next.config.ts.
    "/((?!_next|api/health$|pyodide/|workers/|[^?]*\\.(?:html?|css|js(?!on)|jpe?g|webp|png|gif|svg|ttf|woff2?|ico|csv|docx?|xlsx?|zip|webmanifest)).*)",
    "/(api(?!/health$)|trpc)(.*)",
    "/__clerk/(.*)",
  ],
};
