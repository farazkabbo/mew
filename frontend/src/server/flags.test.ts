import { describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
vi.mock("./learner-identity", () => ({
  learnerFacts: (id: string) =>
    Promise.resolve({ email: id === "user_e" ? "ada@example.com" : null }),
}));

import { FLAGS, flagOn, flagOnFor, flagSwitchedOn } from "./flags";

describe("feature flags (master plan rule 8)", () => {
  const user = { id: "user_1", email: "ada@example.com" };

  it.each(Object.keys(FLAGS) as (keyof typeof FLAGS)[])("%s is off by default", (flag) => {
    expect(flagSwitchedOn(flag, {})).toBe(false);
    expect(flagOnFor(flag, user, {})).toBe(false);
  });

  it("needs both the switch and the beta list", () => {
    expect(flagOnFor("newShell", user, { NEW_SHELL_ENABLED: "1" })).toBe(false);
    expect(flagOnFor("newShell", user, { NEW_SHELL_BETA_USERS: "*" })).toBe(false);
    expect(flagOnFor("newShell", user, { NEW_SHELL_ENABLED: "1", NEW_SHELL_BETA_USERS: "*" })).toBe(
      true,
    );
    expect(
      flagOnFor("newShell", user, { NEW_SHELL_ENABLED: "true", NEW_SHELL_BETA_USERS: "*" }),
    ).toBe(false);
  });

  it("matches the beta list by id or email, any case", () => {
    const env = { COPILOT_ENABLED: "1", COPILOT_BETA_USERS: " USER_1 , bob@example.com" };
    expect(flagOnFor("copilot", user, env)).toBe(true);
    expect(flagOnFor("copilot", { id: "user_2", email: "Bob@Example.com" }, env)).toBe(true);
    expect(flagOnFor("copilot", { id: "user_3", email: null }, env)).toBe(false);
  });

  it("looks the email up only when the id isn't listed", async () => {
    const env = { BILLING_ENABLED: "1", BILLING_BETA_USERS: "ada@example.com" };
    await expect(flagOn("billing", "user_e", env)).resolves.toBe(true);
    await expect(flagOn("billing", "user_x", env)).resolves.toBe(false);
  });
});
