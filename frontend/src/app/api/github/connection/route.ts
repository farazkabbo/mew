import { NextResponse } from "next/server";

import { disconnect } from "@/server/github";
import { githubCaller } from "@/server/github-routes";
import { handle } from "@/server/http";

/** Disconnects GitHub: the sealed token is deleted. */
export const DELETE = handle(async (request: Request) => {
  const userId = await githubCaller(request, true);
  await disconnect(userId);
  return new NextResponse(null, { status: 204 });
});
