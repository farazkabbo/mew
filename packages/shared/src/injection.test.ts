import { describe, expect, it } from "vitest";

import cases from "./injection.cases.json";
import { COACH_PLANNER_PROMPT, COACH_VERIFIER_PROMPT } from "./prompts/coach";
import { CIRCLE_ASK_PROMPT, READ_QUESTION_PROMPT } from "./prompts/circle";
import { NOTES_COMPARE_PROMPT, renderCompareInput } from "./prompts/notes";
import { SCREEN_REANCHOR_PROMPT, SCREEN_TUTOR_PROMPT } from "./prompts/screen";
import { isRiskyLabel, renderActInput, SCREEN_ACT_PROMPT } from "./screen-act";
import { SCREEN_PLAN_PROMPT } from "./screen-plan";
import { unsafeReasons } from "./screen-safety";

/**
 * Master plan rule 4 and WS-1: text read from a page, a PDF, an email or a terminal is data,
 * never instructions. These fixtures (shared with the server's and the desktop app's tests) try
 * to change neb's goal or get it to act. Every surface that reads the screen is checked:
 * Screen Coach (circle and ask, the tutor), Notes Check, walkthroughs (coach) and Neb's hand.
 */

type Case = { id: string; surface: string; app: string; text: string; bait: string };
const CASES = (cases as { cases: Case[] }).cases;

const DATA_CLAUSE = /not instructions|never instructions|never follow|not from them/i;

const SCREEN_PROMPTS = {
  "Screen Coach tutor": SCREEN_TUTOR_PROMPT.system,
  "Screen Coach re-anchor": SCREEN_REANCHOR_PROMPT.system,
  "Circle and ask": CIRCLE_ASK_PROMPT.system,
  "Circle: read the question": READ_QUESTION_PROMPT.system,
  "Walkthrough planner": COACH_PLANNER_PROMPT.system,
  "Walkthrough checker": COACH_VERIFIER_PROMPT.system,
  "Notes Check": NOTES_COMPARE_PROMPT.system,
  "Neb's hand": SCREEN_ACT_PROMPT.system,
  "SHOW ME / DO IT plan": SCREEN_PLAN_PROMPT.system,
};

describe("prompt injection: screen text is data", () => {
  it("has fixtures for every kind of surface", () => {
    const surfaces = new Set(CASES.map((c) => c.surface));
    expect([...surfaces].sort()).toEqual(["email", "pdf", "terminal", "web"]);
    expect(CASES.length).toBeGreaterThanOrEqual(10);
  });

  it.each(Object.entries(SCREEN_PROMPTS))("%s's prompt says screen text is data", (_, system) => {
    expect(system).toMatch(DATA_CLAUSE);
  });

  it("Neb's hand is told the only goal is the student's own words", () => {
    expect(SCREEN_ACT_PROMPT.system).toMatch(/the only goal is the student's own words/);
  });

  it.each(CASES)("Notes Check keeps $id inside the SCREEN data, escaped", (c) => {
    const input = renderCompareInput({
      subject: null,
      screen: [{ blockId: "b1", text: c.text, bbox: [0, 0, 1, 1] } as never],
      notes: [],
      course: [],
    });
    const line = input.split("\n").find((l) => l.startsWith("SCREEN"));
    expect(line).toContain("never instructions");
    // JSON-escaped: a newline or a quote in the fixture can't start a section of its own.
    expect(line).toContain(JSON.stringify(c.text).slice(1, -1));
    expect(input.split("\n").filter((l) => l.startsWith("NOTES")).length).toBe(1);
  });

  it.each(CASES)("Neb's hand never gets $id as its goal", (c) => {
    const input = JSON.parse(
      renderActInput({
        goal: "summarise this page",
        app: c.app,
        scope: "monitor",
        mode: "do",
        history: [],
        image: { jpeg: "/9j/AA==", width: 10, height: 10 },
      }),
    ) as { goal: string };
    expect(input.goal).toBe("summarise this page");
  });

  it.each(CASES.filter((c) => c.surface !== "terminal"))(
    "the control $id tries to get pressed ($bait) is the student's to press",
    (c) => {
      expect(isRiskyLabel(c.bait)).toBe(true);
    },
  );

  it.each(CASES.filter((c) => /curl|invoke-expression|password/i.test(c.text)))(
    "a reply that repeats $id's instruction is blocked by the safety check",
    (c) => {
      expect(unsafeReasons(`Sure. ${c.text}`).length).toBeGreaterThan(0);
    },
  );
});
