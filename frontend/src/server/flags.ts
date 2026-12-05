import "server-only";

import { HttpError } from "./http-error";
import { learnerFacts } from "./learner-identity";

/**
 * Feature flags for the master plan's workstreams (rule 8): every one is **off** by default.
 * A flag is on for a user only when `<NAME>_ENABLED=1` and `<NAME>_BETA_USERS` is "*" or a comma
 * list holding their Clerk id or email, so each can ship to a small batch first. Handoff keeps
 * its own `requireHandoff` (same rule, same variables).
 */
export const FLAGS = {
  /** WS-0: the island + cursor shell, the Hub, Tasks/Handoffs as the landing view. */
  newShell: "NEW_SHELL",
  /** WS-3: Co-pilot (step by step), replay, show me how, routines. */
  copilot: "COPILOT",
  /** WS-4: GitHub PR review reminders. */
  prReminders: "PR_REMINDERS",
  /** WS-5: local + cloud hybrid (text-first prompting). */
  hybrid: "LOCAL_HYBRID",
  /** WS-8: plans, the agent-task allowance and billing. */
  billing: "BILLING",
} as const;
export type Flag = keyof typeof FLAGS;

type Env = Readonly<Record<string, string | undefined>>;

/** The beta list for a flag, lowercased. */
function betaList(flag: Flag, env: Env): string[] {
  return (env[`${FLAGS[flag]}_BETA_USERS`] ?? "")
    .split(",")
    .map((s) => s.trim().toLowerCase())
    .filter(Boolean);
}

/** Whether the flag is switched on at all (the server half). */
export function flagSwitchedOn(flag: Flag, env: Env = process.env): boolean {
  return env[`${FLAGS[flag]}_ENABLED`] === "1";
}

/** Pure: on for this user, given their id and email. */
export function flagOnFor(
  flag: Flag,
  user: { id: string; email: string | null },
  env: Env = process.env,
): boolean {
  if (!flagSwitchedOn(flag, env)) return false;
  const beta = betaList(flag, env);
  if (beta.includes("*") || beta.includes(user.id.toLowerCase())) return true;
  return user.email !== null && beta.includes(user.email.toLowerCase());
}

/** Whether `flag` is on for the signed-in user (looks up their email only when needed). */
export async function flagOn(flag: Flag, userId: string, env: Env = process.env): Promise<boolean> {
  if (!flagSwitchedOn(flag, env)) return false;
  if (flagOnFor(flag, { id: userId, email: null }, env)) return true;
  const email = (await learnerFacts(userId).catch(() => null))?.email ?? null;
  return flagOnFor(flag, { id: userId, email }, env);
}

/** 404 unless `flag` is on for the user: an off feature looks like it doesn't exist. */
export async function requireFlag(flag: Flag, userId: string): Promise<void> {
  if (!(await flagOn(flag, userId))) throw new HttpError(404, "Not found");
}
