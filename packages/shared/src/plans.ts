/**
 * Plans and usage (master plan WS-8, behind `BILLING`). Prices come from the server's config,
 * never from here. Rule 6: nothing that isn't shipped can be bought, and the app shows "being
 * built" beside it instead of a purchase button.
 */

export const FEATURES = {
  questions: { label: "Questions about your screen", shipped: true },
  agentTasks: { label: "Step-by-step and Do-it tasks", shipped: true },
  handoff: { label: "Handoff to a teammate", shipped: false },
  backgroundTasks: { label: "Background tasks on a cloud computer", shipped: false },
  sharedNotebooks: { label: "Shared notebooks", shipped: false },
  prReminders: { label: "PR review reminders", shipped: false },
} as const;
export type Feature = keyof typeof FEATURES;

export type Plan = {
  id: "free" | "pro";
  name: string;
  /** Monthly price in cents, from config (null: free). */
  priceCents: number | null;
  questions: number;
  agentTasks: number;
  features: readonly Feature[];
};

export function plans(config: {
  proPriceCents: number | null;
  freeQuestions: number;
  freeTasks: number;
}): Plan[] {
  return [
    {
      id: "free",
      name: "Free",
      priceCents: null,
      questions: config.freeQuestions,
      agentTasks: config.freeTasks,
      features: ["questions", "agentTasks"],
    },
    {
      id: "pro",
      name: "Pro",
      priceCents: config.proPriceCents,
      questions: 1000,
      agentTasks: 100,
      features: [
        "questions",
        "agentTasks",
        "handoff",
        "backgroundTasks",
        "sharedNotebooks",
        "prReminders",
      ],
    },
  ];
}

/** Whether a plan may show a purchase button: priced, billing on, and only shipped features sold. */
export function purchasable(plan: Plan, billingOn: boolean): boolean {
  return billingOn && plan.priceCents !== null && plan.features.every((f) => FEATURES[f].shipped);
}

/** The features on a plan that must say "being built". */
export function beingBuilt(plan: Plan): Feature[] {
  return plan.features.filter((f) => !FEATURES[f].shipped);
}

export type Usage = {
  questions: { used: number; limit: number; remaining: number };
  agentTasks: { used: number; limit: number; remaining: number };
};

/** "5 of 8 questions left · 2 of 3 tasks left". */
export function usageLine(u: Usage): string {
  return `${u.questions.remaining} of ${u.questions.limit} questions left · ${u.agentTasks.remaining} of ${u.agentTasks.limit} tasks left`;
}
