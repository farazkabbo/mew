import { describe, expect, it } from "vitest";

import {
  appKind,
  autonomyFor,
  catchAllowed,
  contextChips,
  cursorView,
  driveDuration,
  drivePoint,
  easeOut,
  followOpacity,
  followTarget,
  helpForRepeat,
  initialShell,
  islandView,
  nextAutonomy,
  SHELL_STATES,
  SHELL_TIMING,
  type Shell,
  type ShellEvent,
  springStep,
  STATE_CODE,
  transition,
} from "./agent-shell";

const run = (events: ShellEvent[], start: Shell = initialShell(0), at = 0): Shell =>
  events.reduce((shell, event, i) => transition(shell, event, at + i), start);

const doingShell = () =>
  run([
    { type: "HOLD_START" },
    { type: "HOLD_END" },
    { type: "LOOKED" },
    { type: "DOING", line: "Renaming photos by date…", done: 3, total: 5 },
  ]);

describe("the island's states", () => {
  it("numbers S0–S18 in the spec's order", () => {
    expect(SHELL_STATES).toHaveLength(19);
    expect(STATE_CODE.idle).toBe("S0");
    expect(STATE_CODE.confirm).toBe("S8");
    expect(STATE_CODE.error).toBe("S18");
  });

  it("goes listening → looking → thinking → answer, with the frame glowing while it sees", () => {
    let s = transition(initialShell(0), { type: "HOLD_START" }, 0);
    expect(s.state).toBe("listening");
    expect(islandView(s, 0).frame).toBe(true);
    s = transition(
      s,
      { type: "TRANSCRIPT", text: "what does this dip mean in the chart over here" },
      1,
    );
    expect(islandView(s, 1).line).toHaveLength(40);
    s = run(
      [{ type: "HOLD_END" }, { type: "LOOKED" }, { type: "ANSWER", text: "Sales fell in March." }],
      s,
      2,
    );
    expect(s.state).toBe("answer");
    expect(islandView(s, 5).frame).toBe(false);
  });

  it("says 'still working' after 8 s of thinking", () => {
    const s = run([{ type: "HOLD_START" }, { type: "HOLD_END" }, { type: "LOOKED" }]);
    expect(islandView(s, 1000).accessory).toBe("dots");
    expect(islandView(s, 4000).accessory).toBe("timer");
    const later = transition(s, { type: "TICK" }, SHELL_TIMING.stillWorking + 10);
    expect(islandView(later, SHELL_TIMING.stillWorking + 10).line).toBe(
      "Still working, Esc to cancel",
    );
  });

  it("shrinks an answer 6 s after the voice ends, not before", () => {
    let s = run([
      { type: "HOLD_START" },
      { type: "HOLD_END" },
      { type: "LOOKED" },
      { type: "ANSWER", text: "x" },
    ]);
    s = transition(s, { type: "TICK" }, 60_000);
    expect(s.state).toBe("answer");
    s = transition(s, { type: "VOICE_ENDED" }, 60_000);
    expect(transition(s, { type: "TICK" }, 65_000).state).toBe("answer");
    expect(transition(s, { type: "TICK" }, 66_000).state).toBe("idle");
  });

  it("shows progress and a Stop button while doing", () => {
    const view = islandView(doingShell(), 10);
    expect(view.state).toBe("doing");
    expect(view.stop).toBe(true);
    expect(view.announce).toBe("neb is Renaming photos by date… 3/5");
  });
});

describe("stopping", () => {
  it.each(["ESC", "MOUSE_MOVED"] as const)(
    "%s pauses neb while it acts, and Resume carries on",
    (type) => {
      let s = transition(doingShell(), { type }, 100);
      expect(s.state).toBe("paused");
      expect(islandView(s, 100).line).toMatch(type === "ESC" ? /Esc/ : /moved the mouse/);
      s = transition(s, { type: "RESUME" }, 200);
      expect(s.state).toBe("doing");
      expect(s.data.done).toBe(3);
    },
  );

  it("pauses step by step too", () => {
    const s = run([
      { type: "STEP", next: "click Export → PDF", done: 0, total: 3 },
      { type: "MOUSE_MOVED" },
    ]);
    expect(s.state).toBe("paused");
  });

  it("Stop from paused goes idle", () => {
    expect(run([{ type: "ESC" }, { type: "STOP" }], doingShell(), 50).state).toBe("idle");
  });

  it("moving the mouse while neb only listens doesn't pause anything", () => {
    const s = run([{ type: "HOLD_START" }, { type: "MOUSE_MOVED" }]);
    expect(s.state).toBe("listening");
  });
});

describe("confirmations", () => {
  const confirming = () =>
    transition(
      doingShell(),
      {
        type: "NEEDS_CONFIRM",
        question: "Send this email to 43 people?",
        preview: "Re: Q3 numbers",
      },
      1000,
    );

  it("comes back to where it was after Confirm", () => {
    const s = transition(confirming(), { type: "CONFIRM" }, 1500);
    expect(s.state).toBe("doing");
  });

  it.each([
    ["Cancel", { type: "CANCEL" }],
    ["Esc", { type: "ESC" }],
  ] as const)("%s cancels, and nothing is sent", (_, event) => {
    const s = transition(confirming(), event, 1500);
    expect(s.state).toBe("done");
    expect(s.data.line).toMatch(/nothing was sent/);
  });

  it("never confirms itself: it times out to Cancel after 30 s", () => {
    let s = confirming();
    s = transition(s, { type: "TICK" }, 1000 + SHELL_TIMING.confirmTimeout - 1);
    expect(s.state).toBe("confirm");
    s = transition(s, { type: "TICK" }, 1000 + SHELL_TIMING.confirmTimeout);
    expect(s.state).toBe("done");
    for (const event of [
      { type: "NEXT" },
      { type: "DOING", line: "x", done: 1, total: 1 },
      { type: "FINISHED", line: "x", undo: false },
    ] as ShellEvent[]) {
      expect(transition(confirming(), event, 1200).state).toBe("confirm");
    }
  });

  it("isn't covered by a catch, and the mouse doesn't pause it", () => {
    expect(transition(confirming(), { type: "CATCH", line: "Reply all" }, 1200).state).toBe(
      "confirm",
    );
    expect(transition(confirming(), { type: "MOUSE_MOVED" }, 1200).state).toBe("confirm");
  });

  it("shows the seconds left", () => {
    expect(islandView(confirming(), 11_000).elapsed).toBe(20);
  });
});

describe("hand-back, catch, queueing", () => {
  it("hands control back for a password and resumes after Done", () => {
    let s = transition(doingShell(), { type: "HAND_BACK", reason: "This needs your password" }, 10);
    expect(s.state).toBe("yourTurn");
    expect(cursorView(s, 0, false).mode).toBe("parked");
    s = transition(s, { type: "USER_DONE" }, 20);
    expect(s.state).toBe("doing");
  });

  it("a catch wins over anything but a confirmation, and goes back after", () => {
    let s = transition(doingShell(), { type: "CATCH", line: "That's Reply all, 43 people." }, 10);
    expect(s.state).toBe("catch");
    expect(cursorView(s, 0, false).mode).toBe("catch");
    s = transition(s, { type: "CATCH_RESOLVED" }, 20);
    expect(s.state).toBe("doing");
  });

  it("reminders wait until idle, then show in order", () => {
    let s = doingShell();
    s = transition(
      s,
      { type: "NOTICE", notice: { kind: "reminder", line: "2 PRs need your review" } },
      10,
    );
    s = transition(
      s,
      {
        type: "NOTICE",
        notice: { kind: "handoffIn", line: "Faraz handed you dup emails", from: "Faraz" },
      },
      11,
    );
    expect(s.state).toBe("doing");
    s = transition(s, { type: "FINISHED", line: "Done · renamed 40 files", undo: true }, 12);
    expect(islandView(s, 12).actions.map((a) => a.id)).toEqual(["replay", "showHow", "undo"]);
    s = transition(s, { type: "DISMISS" }, 13);
    expect(s.state).toBe("reminder");
    s = transition(s, { type: "DISMISS" }, 14);
    expect(s.state).toBe("handoffIn");
    s = transition(s, { type: "DISMISS" }, 15);
    expect(s.state).toBe("idle");
  });

  it("a notice shows at once when idle", () => {
    const s = transition(
      initialShell(0),
      { type: "NOTICE", notice: { kind: "reminder", line: "x" } },
      1,
    );
    expect(s.state).toBe("reminder");
  });

  it("private mode stops everything, hides the cursor, and the frame never glows", () => {
    let s = transition(doingShell(), { type: "PRIVATE", reason: "neb is off for this app" }, 10);
    expect(s.state).toBe("private");
    expect(islandView(s, 10).frame).toBe(false);
    expect(cursorView(s, 0, false).mode).toBe("hidden");
    s = transition(s, { type: "HOLD_START" }, 11);
    expect(s.state).toBe("private");
    expect(transition(s, { type: "UNPRIVATE" }, 12).state).toBe("idle");
  });

  it("offline waits for a running action to finish, and errors offer Show me", () => {
    expect(transition(doingShell(), { type: "OFFLINE" }, 10).state).toBe("doing");
    expect(transition(initialShell(0), { type: "OFFLINE" }, 1).state).toBe("offline");
    const e = transition(
      doingShell(),
      { type: "ERROR", line: "Couldn't finish · step 3 failed" },
      10,
    );
    expect(islandView(e, 10).actions.map((a) => a.id)).toEqual(["retry", "showInstead"]);
  });

  it("every state has a view with an accessible announcement", () => {
    const seen = new Set<string>();
    const shells: Shell[] = [
      initialShell(0),
      doingShell(),
      run([{ type: "HOLD_START" }]),
      run([{ type: "HOLD_START" }, { type: "HOLD_END" }]),
      run([{ type: "HOLD_START" }, { type: "HOLD_END" }, { type: "LOOKED" }]),
      run([
        { type: "HOLD_START" },
        { type: "HOLD_END" },
        { type: "LOOKED" },
        { type: "ANSWER", text: "a" },
      ]),
      run([{ type: "SHOW", line: "Click the glowing button", total: 3 }]),
      run([{ type: "STEP", next: "x", done: 0, total: 2 }]),
      transition(doingShell(), { type: "NEEDS_CONFIRM", question: "q", preview: "p" }, 9),
      transition(doingShell(), { type: "HAND_BACK", reason: "r" }, 9),
      transition(doingShell(), { type: "ESC" }, 9),
      transition(doingShell(), { type: "FINISHED", line: "Done", undo: false }, 9),
      transition(doingShell(), { type: "CATCH", line: "c" }, 9),
      transition(initialShell(0), { type: "NOTICE", notice: { kind: "reminder", line: "r" } }, 1),
      transition(
        initialShell(0),
        { type: "NOTICE", notice: { kind: "handoffIn", line: "h", from: "F" } },
        1,
      ),
      transition(
        initialShell(0),
        { type: "BACKGROUND", line: "Weekly report", done: 3, total: 8 },
        1,
      ),
      transition(initialShell(0), { type: "PRIVATE", reason: "p" }, 1),
      transition(initialShell(0), { type: "OFFLINE" }, 1),
      transition(initialShell(0), { type: "ERROR", line: "e" }, 1),
    ];
    for (const s of shells) {
      const view = islandView(s, 10);
      expect(view.announce.length).toBeGreaterThan(0);
      seen.add(s.state);
    }
    expect([...seen].sort()).toEqual([...SHELL_STATES].sort());
  });
});

describe("autonomy and context", () => {
  it("Tab cycles the switch, skipping background until it ships", () => {
    expect(nextAutonomy("show", false)).toBe("step");
    expect(nextAutonomy("do", false)).toBe("show");
    expect(nextAutonomy("do", true)).toBe("background");
  });

  it("remembers the choice per app", () => {
    expect(autonomyFor("EXCEL.EXE", { "excel.exe": "do" }, "step")).toBe("do");
    expect(autonomyFor("word.exe", { "excel.exe": "do" }, "step")).toBe("step");
  });

  it("offers at most three chips for the app in front", () => {
    expect(appKind("msedge.exe")).toBe("browser");
    expect(contextChips("EXCEL.EXE")).toEqual([
      "Explain this formula",
      "Clean this column",
      "Make a chart",
    ]);
    expect(contextChips("Code.exe")[2]).toBe("Review my PRs");
    for (const exe of ["notepad.exe", "chrome.exe"])
      expect(contextChips(exe).length).toBeLessThanOrEqual(3);
  });
});

describe("neb's cursor", () => {
  it("sits 18 px right and 14 px below the pointer, and the spring settles there", () => {
    const target = followTarget({ x: 100, y: 200 });
    expect(target).toEqual({ x: 118, y: 214 });
    let pos = { x: 0, y: 0 };
    let vel = { x: 0, y: 0 };
    for (let i = 0; i < 240; i++) ({ pos, vel } = springStep(pos, vel, target, 1 / 120));
    expect(Math.abs(pos.x - 118)).toBeLessThan(0.5);
    expect(Math.abs(pos.y - 214)).toBeLessThan(0.5);
  });

  it("fades after 4 s idle and hides while typing", () => {
    expect(followOpacity(0, false, false)).toBe(0.55);
    expect(followOpacity(4000, false, false)).toBe(0.25);
    expect(followOpacity(0, true, false)).toBe(0);
    expect(followOpacity(0, false, true)).toBe(0);
  });

  it("drives in 350–700 ms on an eased arc that ends on the target", () => {
    expect(driveDuration({ x: 0, y: 0 }, { x: 10, y: 0 })).toBe(354);
    expect(driveDuration({ x: 0, y: 0 }, { x: 4000, y: 0 })).toBe(700);
    expect(easeOut(0)).toBeCloseTo(0);
    expect(easeOut(1)).toBeCloseTo(1);
    expect(easeOut(0.5)).toBeGreaterThan(0.5);
    const end = drivePoint({ x: 0, y: 0 }, { x: 300, y: 100 }, 1);
    expect(end.x).toBeCloseTo(300);
    expect(end.y).toBeCloseTo(100);
  });

  it("is in the driver's seat only while doing", () => {
    expect(cursorView(doingShell(), 0, false)).toMatchObject({
      mode: "drive",
      size: 28,
      opacity: 1,
    });
    expect(cursorView(initialShell(0), 0, false).mode).toBe("follow");
  });
});

describe("catch and fading help", () => {
  it("fires once per rule per 2 minutes, never when muted", () => {
    expect(catchAllowed("reply_all", 0, {}, new Set())).toBe(true);
    expect(catchAllowed("reply_all", 60_000, { reply_all: 0 }, new Set())).toBe(false);
    expect(catchAllowed("reply_all", 120_000, { reply_all: 0 }, new Set())).toBe(true);
    expect(catchAllowed("reply_all", 0, {}, new Set(["reply_all"]))).toBe(false);
  });

  it("help fades over repeats", () => {
    expect([0, 1, 2, 3, 4].map(helpForRepeat)).toEqual([
      "fullPath",
      "targetGlow",
      "correctionsOnly",
      "correctionsOnly",
      "silent",
    ]);
  });
});
