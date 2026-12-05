/**
 * The desktop shell's one state machine (NEB_AGENT_UI.md §4 and §12): the island's states S0–S18
 * and neb's cursor beside it, shared by the `/dev/island` prototype and the desktop overlay.
 * Pure: every transition, the queue, the interrupts (Esc, the mouse) and the timers are here and
 * unit-tested; the windows only draw what `islandView` and `cursorView` say.
 *
 * Rules it keeps (master plan §3): a stop (Esc or the mouse) always wins while neb acts; Confirm
 * and Catch always win over everything else; a confirmation never confirms itself (it times out
 * to Cancel); reminders and handoffs wait until neb is idle.
 */

export const SHELL_STATES = [
  "idle",
  "listening",
  "looking",
  "thinking",
  "answer",
  "showMe",
  "stepByStep",
  "doing",
  "confirm",
  "yourTurn",
  "paused",
  "done",
  "catch",
  "reminder",
  "handoffIn",
  "background",
  "private",
  "offline",
  "error",
] as const;
export type ShellStateId = (typeof SHELL_STATES)[number];

/** The spec's numbering, S0–S18. */
export const STATE_CODE: Record<ShellStateId, string> = Object.fromEntries(
  SHELL_STATES.map((id, i) => [id, `S${i}`]),
) as Record<ShellStateId, string>;

export type Form = "pill" | "compact" | "card" | "split";
export type Tint = "white" | "cyan" | "violet" | "mint" | "amber" | "coral" | "teal" | "grey";

export const TINT_HEX: Record<Tint, string> = {
  white: "rgba(255,255,255,0.6)",
  cyan: "#22D3EE",
  violet: "#A78BFA",
  mint: "#34D399",
  amber: "#FBBF24",
  coral: "#FB7185",
  teal: "#2DD4BF",
  grey: "#9CA3AF",
};

type StateSpec = { tint: Tint; form: Form; frame: boolean; acting: boolean };

/** Per state: its mark colour, its size, whether the privacy frame glows, whether neb acts. */
export const STATE_SPEC: Record<ShellStateId, StateSpec> = {
  idle: { tint: "white", form: "pill", frame: false, acting: false },
  listening: { tint: "cyan", form: "compact", frame: true, acting: false },
  looking: { tint: "cyan", form: "compact", frame: true, acting: false },
  thinking: { tint: "violet", form: "compact", frame: true, acting: false },
  answer: { tint: "violet", form: "card", frame: false, acting: false },
  showMe: { tint: "violet", form: "compact", frame: true, acting: false },
  stepByStep: { tint: "mint", form: "card", frame: true, acting: true },
  doing: { tint: "mint", form: "compact", frame: true, acting: true },
  confirm: { tint: "amber", form: "card", frame: true, acting: false },
  yourTurn: { tint: "amber", form: "compact", frame: false, acting: false },
  paused: { tint: "white", form: "compact", frame: false, acting: false },
  done: { tint: "mint", form: "compact", frame: false, acting: false },
  catch: { tint: "coral", form: "pill", frame: false, acting: false },
  reminder: { tint: "violet", form: "compact", frame: false, acting: false },
  handoffIn: { tint: "teal", form: "compact", frame: false, acting: false },
  background: { tint: "mint", form: "split", frame: false, acting: false },
  private: { tint: "grey", form: "compact", frame: false, acting: false },
  offline: { tint: "grey", form: "compact", frame: false, acting: false },
  error: { tint: "coral", form: "compact", frame: false, acting: false },
};

/** How long things last (ms). */
export const SHELL_TIMING = {
  confirmTimeout: 30_000,
  stillWorking: 8_000,
  showTimer: 3_000,
  answerLinger: 6_000,
  doneLinger: 8_000,
  breatheFor: 10 * 60_000,
} as const;

export type Autonomy = "show" | "step" | "do" | "background";
export const AUTONOMY_ORDER: readonly Autonomy[] = ["show", "step", "do", "background"];
export const AUTONOMY_LABEL: Record<Autonomy, string> = {
  show: "Show me",
  step: "Step by step",
  do: "Do it",
  background: "In background",
};

/** A notice that waits for idle (S13, S14). */
export type Notice =
  { kind: "reminder"; line: string } | { kind: "handoffIn"; line: string; from: string };

/** What a state shows. Only the fields a state uses are set. */
export type ShellData = {
  line?: string;
  transcript?: string;
  answer?: string;
  done?: number;
  total?: number;
  next?: string;
  question?: string;
  preview?: string;
  undo?: boolean;
  from?: string;
  reason?: string;
};

export type Shell = {
  state: ShellStateId;
  data: ShellData;
  /** When the state began (ms). */
  since: number;
  /** Where to go back to after a confirm, a hand-back, a pause or a catch. */
  resume: { state: ShellStateId; data: ShellData } | null;
  queue: Notice[];
  /** The voice for the answer has ended (S4 then shrinks after `answerLinger`). */
  voiceEnded: number | null;
};

export type ShellEvent =
  | { type: "HOLD_START" }
  | { type: "TRANSCRIPT"; text: string }
  | { type: "HOLD_END" }
  | { type: "LOOKED" }
  | { type: "ANSWER"; text: string }
  | { type: "VOICE_ENDED" }
  | { type: "SHOW"; line: string; total: number }
  | { type: "STEP"; next: string; done: number; total: number }
  | { type: "NEXT" }
  | { type: "DOING"; line: string; done: number; total: number }
  | { type: "NEEDS_CONFIRM"; question: string; preview: string }
  | { type: "CONFIRM" }
  | { type: "CANCEL" }
  | { type: "HAND_BACK"; reason: string }
  | { type: "USER_DONE" }
  | { type: "ESC" }
  | { type: "MOUSE_MOVED" }
  | { type: "RESUME" }
  | { type: "STOP" }
  | { type: "FINISHED"; line: string; undo: boolean }
  | { type: "CATCH"; line: string }
  | { type: "CATCH_RESOLVED" }
  | { type: "NOTICE"; notice: Notice }
  | { type: "BACKGROUND"; line: string; done: number; total: number }
  | { type: "PRIVATE"; reason: string }
  | { type: "UNPRIVATE" }
  | { type: "OFFLINE" }
  | { type: "ONLINE" }
  | { type: "ERROR"; line: string }
  | { type: "DISMISS" }
  | { type: "TICK" };

export function initialShell(now: number): Shell {
  return { state: "idle", data: {}, since: now, resume: null, queue: [], voiceEnded: null };
}

/** States a reminder or a handoff waits behind (S1–S11 and S12). */
const BUSY: ReadonlySet<ShellStateId> = new Set([
  "listening",
  "looking",
  "thinking",
  "answer",
  "showMe",
  "stepByStep",
  "doing",
  "confirm",
  "yourTurn",
  "paused",
  "done",
  "catch",
]);

function enter(shell: Shell, state: ShellStateId, data: ShellData, now: number): Shell {
  return { ...shell, state, data, since: now, voiceEnded: null };
}

/** Back to idle, or to the first waiting notice. */
function settle(shell: Shell, now: number): Shell {
  const [first, ...rest] = shell.queue;
  const base = { ...shell, resume: null, queue: rest };
  if (!first) return enter({ ...base, queue: [] }, "idle", {}, now);
  return first.kind === "reminder"
    ? enter(base, "reminder", { line: first.line }, now)
    : enter(base, "handoffIn", { line: first.line, from: first.from }, now);
}

const clipLine = (text: string, max = 40) =>
  text.length <= max ? text : `${text.slice(0, max - 1).trimEnd()}…`;

/** The next shell after `event` at `now`. Unknown pairs leave it as it was. */
export function transition(shell: Shell, event: ShellEvent, now: number): Shell {
  const s = shell.state;

  // Interrupts first: they win whatever else is going on.
  if (event.type === "CATCH") {
    if (s === "confirm" || s === "catch") return shell; // a confirmation is never covered
    return {
      ...enter(shell, "catch", { line: event.line }, now),
      resume: { state: s, data: shell.data },
    };
  }
  if (event.type === "NEEDS_CONFIRM") {
    const back = s === "catch" && shell.resume ? shell.resume : { state: s, data: shell.data };
    return {
      ...enter(shell, "confirm", { question: event.question, preview: event.preview }, now),
      resume: back,
    };
  }
  if ((event.type === "ESC" || event.type === "MOUSE_MOVED") && STATE_SPEC[s].acting) {
    return {
      ...enter(
        shell,
        "paused",
        { line: event.type === "ESC" ? "Paused, you pressed Esc" : "Paused, you moved the mouse" },
        now,
      ),
      resume: { state: s, data: shell.data },
    };
  }
  if (event.type === "PRIVATE") {
    return enter({ ...shell, resume: null }, "private", { line: clipLine(event.reason) }, now);
  }
  if (event.type === "OFFLINE" && !STATE_SPEC[s].acting && s !== "confirm") {
    return enter(shell, "offline", { line: "Offline · local features only" }, now);
  }
  if (event.type === "NOTICE") {
    if (BUSY.has(s) || s === "private") return { ...shell, queue: [...shell.queue, event.notice] };
    return settle({ ...shell, queue: [event.notice, ...shell.queue] }, now);
  }

  switch (s) {
    case "idle":
    case "reminder":
    case "handoffIn":
    case "background":
    case "error":
      if (event.type === "HOLD_START") return enter(shell, "listening", { transcript: "" }, now);
      if (event.type === "BACKGROUND") {
        return enter(
          shell,
          "background",
          { line: event.line, done: event.done, total: event.total },
          now,
        );
      }
      if (event.type === "ERROR") return enter(shell, "error", { line: clipLine(event.line) }, now);
      if (event.type === "DISMISS" || (event.type === "ESC" && s !== "idle"))
        return settle(shell, now);
      if (event.type === "DOING") return doing(shell, event, now);
      if (event.type === "STEP") return step(shell, event, now);
      if (event.type === "SHOW")
        return enter(shell, "showMe", { line: event.line, total: event.total, done: 0 }, now);
      return shell;
    case "listening":
      if (event.type === "TRANSCRIPT")
        return { ...shell, data: { transcript: event.text.slice(-40) } };
      if (event.type === "HOLD_END")
        return enter(shell, "looking", { line: "Looking at what you circled" }, now);
      if (event.type === "ESC") return settle(shell, now);
      return shell;
    case "looking":
      if (event.type === "LOOKED") return enter(shell, "thinking", { line: "Thinking…" }, now);
      if (event.type === "ESC") return settle(shell, now);
      return answered(shell, event, now);
    case "thinking":
      if (event.type === "TICK" && now - shell.since >= SHELL_TIMING.stillWorking) {
        return { ...shell, data: { line: "Still working, Esc to cancel" } };
      }
      if (event.type === "ESC") return settle(shell, now);
      return answered(shell, event, now);
    case "answer":
      if (event.type === "VOICE_ENDED") return { ...shell, voiceEnded: now };
      if (
        event.type === "TICK" &&
        shell.voiceEnded !== null &&
        now - shell.voiceEnded >= SHELL_TIMING.answerLinger
      ) {
        return settle(shell, now);
      }
      if (event.type === "ESC" || event.type === "DISMISS") return settle(shell, now);
      if (event.type === "HOLD_START") return enter(shell, "listening", { transcript: "" }, now);
      return shell;
    case "showMe":
      if (event.type === "SHOW") return { ...shell, data: { ...shell.data, line: event.line } };
      if (event.type === "FINISHED")
        return enter(shell, "done", { line: clipLine(event.line), undo: false }, now);
      if (event.type === "ESC" || event.type === "STOP" || event.type === "DISMISS")
        return settle(shell, now);
      return shell;
    case "stepByStep":
      if (event.type === "NEXT")
        return { ...shell, data: { ...shell.data, line: `Doing: ${shell.data.next ?? ""}` } };
      if (event.type === "STEP") return step(shell, event, now);
      if (event.type === "STOP") return settle(shell, now);
      return acted(shell, event, now);
    case "doing":
      if (event.type === "DOING") return doing(shell, event, now);
      if (event.type === "STOP") return settle(shell, now);
      return acted(shell, event, now);
    case "confirm":
      if (event.type === "CONFIRM") {
        const back = shell.resume;
        return back
          ? { ...enter(shell, back.state, back.data, now), resume: null }
          : settle(shell, now);
      }
      if (
        event.type === "CANCEL" ||
        event.type === "ESC" ||
        (event.type === "TICK" && now - shell.since >= SHELL_TIMING.confirmTimeout)
      ) {
        return enter(
          { ...shell, resume: null },
          "done",
          { line: "Cancelled, nothing was sent", undo: false },
          now,
        );
      }
      return shell; // never confirms itself
    case "yourTurn":
      if (event.type === "USER_DONE") {
        const back = shell.resume;
        return back
          ? { ...enter(shell, back.state, back.data, now), resume: null }
          : settle(shell, now);
      }
      if (event.type === "STOP" || event.type === "ESC") return settle(shell, now);
      return shell;
    case "paused":
      if (event.type === "RESUME") {
        const back = shell.resume;
        return back
          ? { ...enter(shell, back.state, back.data, now), resume: null }
          : settle(shell, now);
      }
      if (event.type === "STOP" || event.type === "ESC" || event.type === "DISMISS")
        return settle(shell, now);
      return shell;
    case "done":
      if (event.type === "TICK" && now - shell.since >= SHELL_TIMING.doneLinger)
        return settle(shell, now);
      if (event.type === "DISMISS" || event.type === "ESC") return settle(shell, now);
      if (event.type === "HOLD_START") return enter(shell, "listening", { transcript: "" }, now);
      return shell;
    case "catch":
      if (event.type === "CATCH_RESOLVED" || event.type === "ESC" || event.type === "DISMISS") {
        const back = shell.resume;
        return back
          ? { ...enter(shell, back.state, back.data, now), resume: null }
          : settle(shell, now);
      }
      return shell;
    case "private":
      if (event.type === "UNPRIVATE") return settle(shell, now);
      return shell; // nothing runs, and the frame never glows
    case "offline":
      if (event.type === "ONLINE") return settle(shell, now);
      if (event.type === "HOLD_START") return shell;
      return shell;
  }
}

function answered(shell: Shell, event: ShellEvent, now: number): Shell {
  switch (event.type) {
    case "ANSWER":
      return enter(shell, "answer", { answer: event.text }, now);
    case "SHOW":
      return enter(shell, "showMe", { line: event.line, total: event.total, done: 0 }, now);
    case "STEP":
      return step(shell, event, now);
    case "DOING":
      return doing(shell, event, now);
    case "ERROR":
      return enter(shell, "error", { line: clipLine(event.line) }, now);
    default:
      return shell;
  }
}

function acted(shell: Shell, event: ShellEvent, now: number): Shell {
  switch (event.type) {
    case "HAND_BACK":
      return {
        ...enter(shell, "yourTurn", { line: clipLine(event.reason) }, now),
        resume: { state: shell.state, data: shell.data },
      };
    case "FINISHED":
      return enter(shell, "done", { line: clipLine(event.line), undo: event.undo }, now);
    case "ERROR":
      return enter(shell, "error", { line: clipLine(event.line) }, now);
    default:
      return shell;
  }
}

function step(shell: Shell, event: Extract<ShellEvent, { type: "STEP" }>, now: number): Shell {
  return enter(
    shell,
    "stepByStep",
    { next: event.next, done: event.done, total: event.total, line: `Next: ${event.next}` },
    now,
  );
}

function doing(shell: Shell, event: Extract<ShellEvent, { type: "DOING" }>, now: number): Shell {
  const data = { line: clipLine(event.line), done: event.done, total: event.total };
  return shell.state === "doing" ? { ...shell, data } : enter(shell, "doing", data, now);
}

// ─── The island's view ─────────────────────────────────────────────────────────────────────

export type IslandAction = { id: string; label: string; key?: string; primary?: boolean };

export type IslandView = {
  code: string;
  state: ShellStateId;
  form: Form;
  tint: Tint;
  line: string;
  accessory: "none" | "waveform" | "dots" | "timer" | "progress" | "steps" | "lock" | "chip";
  actions: IslandAction[];
  frame: boolean;
  /** The live-region text for screen readers (NEB_AGENT_UI §11). */
  announce: string;
  /** Shown only while neb acts: the Stop button. */
  stop: boolean;
  /** Seconds since the state began, when the timer shows. */
  elapsed?: number;
};

export function islandView(shell: Shell, now: number): IslandView {
  const { state, data } = shell;
  const spec = STATE_SPEC[state];
  const progress = data.total ? ` ${data.done ?? 0}/${data.total}` : "";
  const base = {
    code: STATE_CODE[state],
    state,
    form: spec.form,
    tint: spec.tint,
    frame: spec.frame,
    stop: spec.acting,
  };
  const elapsed = Math.floor((now - shell.since) / 1000);
  switch (state) {
    case "idle":
      return { ...base, line: "neb", accessory: "none", actions: [], announce: "neb is idle" };
    case "listening":
      return {
        ...base,
        line: data.transcript || "Listening…",
        accessory: "waveform",
        actions: [],
        announce: "neb is listening",
      };
    case "looking":
      return {
        ...base,
        line: data.line ?? "",
        accessory: "dots",
        actions: [],
        announce: "neb is looking",
      };
    case "thinking":
      return {
        ...base,
        line: data.line ?? "Thinking…",
        accessory: now - shell.since >= SHELL_TIMING.showTimer ? "timer" : "dots",
        actions: [],
        announce: "neb is thinking",
        elapsed,
      };
    case "answer":
      return {
        ...base,
        line: data.answer ?? "",
        accessory: "none",
        actions: [
          { id: "replayVoice", label: "Replay voice" },
          { id: "save", label: "Save" },
          { id: "showHow", label: "Show me how" },
        ],
        announce: `neb answered: ${data.answer ?? ""}`,
      };
    case "showMe":
      return {
        ...base,
        line: data.line ?? "Click the glowing button",
        accessory: "steps",
        actions: [{ id: "stop", label: "Stop", key: "Esc" }],
        announce: `neb is showing you: ${data.line ?? ""}`,
      };
    case "stepByStep":
      return {
        ...base,
        line: `Next: ${data.next ?? ""}`,
        accessory: "steps",
        actions: [
          { id: "next", label: "Next", key: "⏎", primary: true },
          { id: "skip", label: "Skip" },
          { id: "stop", label: "Stop", key: "Esc" },
        ],
        announce: `Step ${(data.done ?? 0) + 1} of ${data.total ?? 0}: ${data.next ?? ""}. Press Enter for next.`,
      };
    case "doing":
      return {
        ...base,
        line: data.line ?? "",
        accessory: "progress",
        actions: [{ id: "stop", label: "Stop", key: "Esc" }],
        announce: `neb is ${data.line ?? "working"}${progress}`,
      };
    case "confirm":
      return {
        ...base,
        line: data.question ?? "",
        accessory: "none",
        actions: [
          { id: "confirm", label: "Confirm", key: "⏎", primary: true },
          { id: "cancel", label: "Cancel", key: "Esc" },
        ],
        announce: `neb needs your OK: ${data.question ?? ""}. ${data.preview ?? ""}`,
        elapsed: Math.max(0, Math.ceil((SHELL_TIMING.confirmTimeout - (now - shell.since)) / 1000)),
      };
    case "yourTurn":
      return {
        ...base,
        line: data.line ?? "This needs your password",
        accessory: "none",
        actions: [{ id: "userDone", label: "Done", primary: true }],
        announce: `Your turn: ${data.line ?? ""}`,
      };
    case "paused":
      return {
        ...base,
        line: data.line ?? "Paused",
        accessory: "none",
        actions: [
          { id: "resume", label: "Resume", primary: true },
          { id: "stop", label: "Stop" },
        ],
        announce: data.line ?? "neb paused",
      };
    case "done":
      return {
        ...base,
        line: data.line ?? "Done",
        accessory: "none",
        actions: [
          { id: "replay", label: "Replay" },
          { id: "showHow", label: "Show me how" },
          ...(data.undo ? [{ id: "undo", label: "Undo" }] : []),
        ],
        announce: data.line ?? "Done",
      };
    case "catch":
      return {
        ...base,
        line: data.line ?? "",
        accessory: "none",
        actions: [],
        announce: `Careful: ${data.line ?? ""}`,
      };
    case "reminder":
    case "handoffIn":
      return {
        ...base,
        line: data.line ?? "",
        accessory: "none",
        actions: [
          { id: "open", label: "Open", primary: true },
          { id: "later", label: "Later" },
        ],
        announce: data.line ?? "",
      };
    case "background":
      return {
        ...base,
        line: `${data.line ?? ""}${progress}`,
        accessory: "chip",
        actions: [{ id: "openLive", label: "Live view" }],
        announce: `neb is working in the background: ${data.line ?? ""}${progress}`,
      };
    case "private":
      return {
        ...base,
        line: data.line ?? "neb is off for this app",
        accessory: "lock",
        actions: [],
        announce: data.line ?? "neb is off",
      };
    case "offline":
      return {
        ...base,
        line: data.line ?? "Offline",
        accessory: "none",
        actions: [],
        announce: "neb is offline",
      };
    case "error":
      return {
        ...base,
        line: data.line ?? "Couldn't finish",
        accessory: "none",
        actions: [
          { id: "retry", label: "Try again" },
          { id: "showInstead", label: "Show me" },
        ],
        announce: `neb couldn't finish: ${data.line ?? ""}`,
      };
  }
}

/** The island's size in CSS pixels for a form (§3.1). Card height is content-driven. */
export function islandSize(form: Form, textScale = 1): { width: number; height: number } {
  const k = Math.min(Math.max(textScale, 1), 2.25);
  switch (form) {
    case "pill":
      return { width: 132 * k, height: 36 * k };
    case "compact":
      return { width: 360 * k, height: 44 * k };
    case "card":
      return { width: 440 * k, height: 0 };
    case "split":
      return { width: 132 * k, height: 36 * k };
  }
}

// ─── Autonomy and context ─────────────────────────────────────────────────────────────────

/** Tab cycles the autonomy switch; `background` only when that's shipped. */
export function nextAutonomy(current: Autonomy, backgroundShipped: boolean): Autonomy {
  const order = backgroundShipped
    ? AUTONOMY_ORDER
    : AUTONOMY_ORDER.filter((a) => a !== "background");
  const i = order.indexOf(current);
  return order[(i + 1) % order.length] ?? "step";
}

/** The remembered choice for an app, or the onboarding default. */
export function autonomyFor(
  app: string,
  remembered: Readonly<Record<string, Autonomy>>,
  fallback: Autonomy,
): Autonomy {
  return remembered[app.toLowerCase()] ?? fallback;
}

export type AppKind = "spreadsheet" | "browser" | "code" | "other";

export function appKind(exe: string): AppKind {
  const e = exe.toLowerCase();
  if (/^(excel|scalc|numbers)\.exe$/.test(e)) return "spreadsheet";
  if (/^(chrome|msedge|firefox|brave|opera|arc|vivaldi)\.exe$/.test(e)) return "browser";
  if (
    /^(code|code - insiders|cursor|devenv|idea64|pycharm64|webstorm64|sublime_text)\.exe$/.test(e)
  ) {
    return "code";
  }
  return "other";
}

/** Up to three context chips under the command bar (§3.3). */
export function contextChips(exe: string): string[] {
  switch (appKind(exe)) {
    case "spreadsheet":
      return ["Explain this formula", "Clean this column", "Make a chart"];
    case "browser":
      return ["Summarize this page", "Save this recipe", "Find the cheapest"];
    case "code":
      return ["What's this error?", "Hand this off", "Review my PRs"];
    case "other":
      return ["Explain this", "Show me how", "Hand this off"];
  }
}

// ─── neb's cursor (§5) ────────────────────────────────────────────────────────────────────

export type CursorMode = "follow" | "drive" | "point" | "catch" | "parked" | "hidden";

export const CURSOR = {
  offset: { x: 18, y: 14 },
  size: 22,
  driveSize: 28,
  stiffness: 260,
  damping: 26,
  followOpacity: 0.55,
  restOpacity: 0.25,
  restAfterMs: 4000,
  minDriveMs: 350,
  maxDriveMs: 700,
  pulseMs: 400,
  minTypeCps: 30,
} as const;

export type Vec = { x: number; y: number };

/** Where the companion wants to be: just below-right of the user's pointer. */
export function followTarget(pointer: Vec): Vec {
  return { x: pointer.x + CURSOR.offset.x, y: pointer.y + CURSOR.offset.y };
}

/** One spring step (semi-implicit Euler), `dt` in seconds. */
export function springStep(
  pos: Vec,
  vel: Vec,
  target: Vec,
  dt: number,
  stiffness: number = CURSOR.stiffness,
  damping: number = CURSOR.damping,
): { pos: Vec; vel: Vec } {
  const step = Math.min(Math.max(dt, 0), 0.05);
  const ax = stiffness * (target.x - pos.x) - damping * vel.x;
  const ay = stiffness * (target.y - pos.y) - damping * vel.y;
  const v = { x: vel.x + ax * step, y: vel.y + ay * step };
  return { pos: { x: pos.x + v.x * step, y: pos.y + v.y * step }, vel: v };
}

/** The companion's opacity while following. */
export function followOpacity(idleMs: number, typing: boolean, onlyWhenActing: boolean): number {
  if (typing || onlyWhenActing) return 0;
  return idleMs >= CURSOR.restAfterMs ? CURSOR.restOpacity : CURSOR.followOpacity;
}

/** How long a drive to a target takes: longer for further, within 350–700 ms. */
export function driveDuration(from: Vec, to: Vec): number {
  const d = Math.hypot(to.x - from.x, to.y - from.y);
  return Math.round(
    Math.min(CURSOR.maxDriveMs, Math.max(CURSOR.minDriveMs, CURSOR.minDriveMs + d * 0.35)),
  );
}

/** `cubic-bezier(.2,.8,.2,1)` at progress `t` (0–1). */
export function easeOut(t: number): number {
  const x1 = 0.2;
  const y1 = 0.8;
  const x2 = 0.2;
  const y2 = 1;
  const p = Math.min(Math.max(t, 0), 1);
  const bez = (a: number, b: number, u: number) =>
    3 * a * u * (1 - u) ** 2 + 3 * b * u ** 2 * (1 - u) + u ** 3;
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 24; i++) {
    const mid = (lo + hi) / 2;
    if (bez(x1, x2, mid) < p) lo = mid;
    else hi = mid;
  }
  return bez(y1, y2, (lo + hi) / 2);
}

/** A point on the drive's curve: a gentle arc (control point lifted off the straight line). */
export function drivePoint(from: Vec, to: Vec, t: number): Vec {
  const e = easeOut(t);
  const mid = { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 };
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const lift = Math.min(80, Math.hypot(dx, dy) * 0.15);
  const len = Math.hypot(dx, dy) || 1;
  const ctrl = { x: mid.x - (dy / len) * lift, y: mid.y + (dx / len) * lift };
  const u = 1 - e;
  return {
    x: u * u * from.x + 2 * u * e * ctrl.x + e * e * to.x,
    y: u * u * from.y + 2 * u * e * ctrl.y + e * e * to.y,
  };
}

export type CursorView = {
  mode: CursorMode;
  tint: Tint;
  size: number;
  opacity: number;
  tag?: string | undefined;
};

/** What neb's cursor looks like in a shell state. */
export function cursorView(
  shell: Shell,
  idleMs: number,
  typing: boolean,
  onlyWhenActing = false,
): CursorView {
  const { state, data } = shell;
  const tint = STATE_SPEC[state].tint === "white" ? "violet" : STATE_SPEC[state].tint;
  switch (state) {
    case "stepByStep":
      return { mode: "point", tint, size: CURSOR.driveSize, opacity: 1, tag: data.next };
    case "doing":
      return { mode: "drive", tint, size: CURSOR.driveSize, opacity: 1, tag: data.line };
    case "showMe":
      return { mode: "point", tint, size: CURSOR.size, opacity: 1 };
    case "catch":
      return { mode: "catch", tint: "coral", size: CURSOR.size, opacity: 1, tag: data.line };
    case "yourTurn":
    case "paused":
      return {
        mode: "parked",
        tint: "grey",
        size: CURSOR.size,
        opacity: 0.5,
        tag: state === "paused" ? "you've got it" : undefined,
      };
    case "confirm":
      return { mode: "parked", tint: "amber", size: CURSOR.size, opacity: 0.8 };
    case "private":
      return { mode: "hidden", tint: "grey", size: CURSOR.size, opacity: 0 };
    default:
      return {
        mode: "follow",
        tint,
        size: CURSOR.size,
        opacity: followOpacity(idleMs, typing, onlyWhenActing),
      };
  }
}

// ─── Catch and Show-me fading ──────────────────────────────────────────────────────────────

export const CATCH_COOLDOWN_MS = 2 * 60_000;

/** Whether a catch rule may fire now: once per rule per 2 minutes, and never when muted. */
export function catchAllowed(
  rule: string,
  now: number,
  lastFired: Readonly<Record<string, number>>,
  muted: ReadonlySet<string>,
): boolean {
  if (muted.has(rule)) return false;
  const last = lastFired[rule];
  return last === undefined || now - last >= CATCH_COOLDOWN_MS;
}

export type RouteHelp = "fullPath" | "targetGlow" | "correctionsOnly" | "silent";

/** Help fades with repeats of the same route (§5.5, master plan WS-3). */
export function helpForRepeat(timesDone: number): RouteHelp {
  if (timesDone <= 0) return "fullPath";
  if (timesDone === 1) return "targetGlow";
  if (timesDone <= 3) return "correctionsOnly";
  return "silent";
}
