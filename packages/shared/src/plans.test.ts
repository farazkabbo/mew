import { describe, expect, it } from "vitest";

import { beingBuilt, FEATURES, plans, purchasable, usageLine } from "./plans";

const config = { proPriceCents: 1900, freeQuestions: 8, freeTasks: 3 };

describe("plans (WS-8)", () => {
  it("keeps 8 free questions and a separate agent-task allowance", () => {
    const [free] = plans(config);
    expect(free).toMatchObject({ questions: 8, agentTasks: 3, priceCents: null });
  });

  it("never offers to sell unshipped features (rule 6)", () => {
    const pro = plans(config).find((p) => p.id === "pro");
    if (!pro) throw new Error("no pro plan");
    expect(purchasable(pro, true)).toBe(false);
    expect(beingBuilt(pro)).toEqual([
      "handoff",
      "backgroundTasks",
      "sharedNotebooks",
      "prReminders",
    ]);
    for (const plan of plans({ ...config, proPriceCents: null })) {
      expect(purchasable(plan, true)).toBe(false);
    }
  });

  it("nothing is purchasable with billing off", () => {
    for (const plan of plans(config)) expect(purchasable(plan, false)).toBe(false);
  });

  it("only questions and agent tasks are shipped", () => {
    const shipped = Object.entries(FEATURES)
      .filter(([, f]) => f.shipped)
      .map(([k]) => k);
    expect(shipped).toEqual(["questions", "agentTasks"]);
  });

  it("says usage plainly", () => {
    expect(
      usageLine({
        questions: { used: 3, limit: 8, remaining: 5 },
        agentTasks: { used: 1, limit: 3, remaining: 2 },
      }),
    ).toBe("5 of 8 questions left · 2 of 3 tasks left");
  });
});
