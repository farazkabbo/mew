import { auth } from "@clerk/nextjs/server";
import type { Metadata } from "next";
import { redirect } from "next/navigation";

import { Hub, hubTab } from "@/features/shell/Hub";
import { isClerkConfigured, LOCAL_USER_ID } from "@/lib/auth-mode";
import { flagOn } from "@/server/flags";

export const metadata: Metadata = { title: "Hub · Neb" };

/** The Hub (NEB_AGENT_UI.md §9), behind NEW_SHELL. Off, it's the desk as before. */
export default async function HubPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const userId = isClerkConfigured ? (await auth.protect()).userId : LOCAL_USER_ID;
  if (!(await flagOn("newShell", userId))) redirect("/desk");
  const params = await searchParams;
  const handoffs = process.env.HANDOFF_ENABLED === "1" && (await flagOnHandoff(userId));
  const prReminders = await flagOn("prReminders", userId);
  return <Hub tab={hubTab(params.tab)} handoffs={handoffs} prReminders={prReminders} />;
}

async function flagOnHandoff(userId: string): Promise<boolean> {
  const { requireHandoff } = await import("@/server/handoff");
  return requireHandoff(userId).then(
    () => true,
    () => false,
  );
}
