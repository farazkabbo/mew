"use client";

import {
  AUTONOMY_LABEL,
  type Autonomy,
  contextChips,
  CURSOR,
  cursorView,
  drivePoint,
  driveDuration,
  followTarget,
  initialShell,
  islandView,
  nextAutonomy,
  type Shell,
  type ShellEvent,
  SHELL_STATES,
  STATE_CODE,
  springStep,
  TINT_HEX,
  transition,
  type Vec,
} from "@mew/shared";
import {
  useCallback,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";

/**
 * U1: the `/dev/island` prototype (NEB_AGENT_UI.md §4, §5, §13). Every island state S0–S18 with
 * scripted data, and neb's cursor following, driving, pointing and catching, all from the shared
 * state machine (`@mew/shared` agent-shell) the desktop overlay will use. Development only.
 *
 * Try it: move the mouse in the stage (the cursor follows); "Play the tour" walks every state;
 * during "Doing it" press Esc or move the mouse (it pauses); Enter confirms or goes to the next
 * step; Tab cycles the autonomy switch.
 */

type Scripted = { label: string; events: ShellEvent[] };

/** One scripted way into each state, from idle. */
const SCRIPT: Record<(typeof SHELL_STATES)[number], Scripted> = {
  idle: { label: "Idle", events: [] },
  listening: {
    label: "Listening",
    events: [{ type: "HOLD_START" }, { type: "TRANSCRIPT", text: "why does sales dip here" }],
  },
  looking: { label: "Looking", events: [{ type: "HOLD_START" }, { type: "HOLD_END" }] },
  thinking: {
    label: "Thinking",
    events: [{ type: "HOLD_START" }, { type: "HOLD_END" }, { type: "LOOKED" }],
  },
  answer: {
    label: "Answer",
    events: [
      { type: "HOLD_START" },
      { type: "HOLD_END" },
      { type: "LOOKED" },
      {
        type: "ANSWER",
        text: "Sales dipped in March because the spring promotion ended a week early. April recovers once the new range launches.",
      },
    ],
  },
  showMe: {
    label: "Show me",
    events: [{ type: "SHOW", line: "Click the glowing button", total: 3 }],
  },
  stepByStep: {
    label: "Step by step",
    events: [{ type: "STEP", next: "click Export → PDF", done: 1, total: 4 }],
  },
  doing: {
    label: "Doing it",
    events: [{ type: "DOING", line: "Renaming photos by date…", done: 3, total: 5 }],
  },
  confirm: {
    label: "Confirm",
    events: [
      { type: "DOING", line: "Writing the email…", done: 4, total: 5 },
      {
        type: "NEEDS_CONFIRM",
        question: "Send this email to 43 people?",
        preview: "To: Sales team · Re: Q3 numbers",
      },
    ],
  },
  yourTurn: {
    label: "Your turn",
    events: [
      { type: "DOING", line: "Signing in to the portal…", done: 2, total: 6 },
      { type: "HAND_BACK", reason: "This needs your password" },
    ],
  },
  paused: {
    label: "Paused",
    events: [
      { type: "DOING", line: "Renaming photos by date…", done: 3, total: 5 },
      { type: "MOUSE_MOVED" },
    ],
  },
  done: {
    label: "Done",
    events: [
      { type: "DOING", line: "Renaming photos by date…", done: 5, total: 5 },
      { type: "FINISHED", line: "Done · renamed 40 files", undo: true },
    ],
  },
  catch: { label: "Catch", events: [{ type: "CATCH", line: "That's Reply all, 43 people." }] },
  reminder: {
    label: "Reminder",
    events: [{ type: "NOTICE", notice: { kind: "reminder", line: "2 PRs need your review" } }],
  },
  handoffIn: {
    label: "Handoff in",
    events: [
      {
        type: "NOTICE",
        notice: { kind: "handoffIn", line: "Faraz handed you “dup emails”", from: "Faraz" },
      },
    ],
  },
  background: {
    label: "Background",
    events: [{ type: "BACKGROUND", line: "Weekly report", done: 3, total: 8 }],
  },
  private: { label: "Private", events: [{ type: "PRIVATE", reason: "neb is off for this app" }] },
  offline: { label: "Offline", events: [{ type: "OFFLINE" }] },
  error: { label: "Error", events: [{ type: "ERROR", line: "Couldn't finish · step 3 failed" }] },
};

function subscribeMotion(onChange: () => void): () => void {
  const media = window.matchMedia("(prefers-reduced-motion: reduce)");
  media.addEventListener("change", onChange);
  return () => media.removeEventListener("change", onChange);
}

function prefersReducedMotion(): boolean {
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

type Action = { type: "event"; event: ShellEvent; now: number } | { type: "reset"; to: Shell };

function reducer(shell: Shell, action: Action): Shell {
  return action.type === "reset" ? action.to : transition(shell, action.event, action.now);
}

function scripted(id: (typeof SHELL_STATES)[number], now: number): Shell {
  return SCRIPT[id].events.reduce((s, e) => transition(s, e, now), initialShell(now));
}

/** Where neb's cursor drives to in the stage (the fake "Export" button). */
const TARGET: Vec = { x: 520, y: 300 };

export function IslandPrototype() {
  const [shell, dispatch] = useReducer(reducer, undefined, () => initialShell(0));
  const [now, setNow] = useState(0);
  const [autonomy, setAutonomy] = useState<Autonomy>("step");
  const [app, setApp] = useState("excel.exe");
  const [touring, setTouring] = useState(false);
  const reduced = useSyncExternalStore(subscribeMotion, prefersReducedMotion, () => false);
  const stage = useRef<HTMLDivElement>(null);
  const cursorEl = useRef<HTMLDivElement>(null);
  const pointer = useRef<Vec>({ x: 200, y: 200 });
  const lastMove = useRef(0);
  const pos = useRef<Vec>({ x: 220, y: 214 });
  const vel = useRef<Vec>({ x: 0, y: 0 });
  const drive = useRef<{ from: Vec; at: number; ms: number } | null>(null);
  const shellRef = useRef(shell);
  /** Where the pointer was when neb began acting: moving away from it pauses neb. */
  const home = useRef<Vec | null>(null);

  const send = useCallback((event: ShellEvent) => {
    dispatch({ type: "event", event, now: performance.now() });
  }, []);

  useEffect(() => {
    shellRef.current = shell;
    if (shell.state === "doing" || shell.state === "stepByStep") {
      home.current ??= { ...pointer.current };
      drive.current = {
        from: { ...pos.current },
        at: performance.now(),
        ms: driveDuration(pos.current, TARGET),
      };
    } else {
      drive.current = null;
      home.current = null;
    }
  }, [shell]);

  // Timers (thinking, confirm timeout, answer shrink) run off TICK.
  useEffect(() => {
    const id = window.setInterval(() => {
      const t = performance.now();
      setNow(t);
      dispatch({ type: "event", event: { type: "TICK" }, now: t });
    }, 250);
    return () => window.clearInterval(id);
  }, []);

  // The companion: spring-follows the pointer, or drives to the target while neb acts.
  useEffect(() => {
    let frame = 0;
    let last = performance.now();
    const loop = (t: number) => {
      const dt = (t - last) / 1000;
      last = t;
      const s = shellRef.current;
      if (drive.current && !reduced) {
        const p = Math.min(1, (t - drive.current.at) / drive.current.ms);
        pos.current = drivePoint(drive.current.from, TARGET, p);
      } else if (drive.current) {
        pos.current = TARGET;
      } else if (reduced) {
        pos.current = followTarget(pointer.current);
      } else {
        const next = springStep(pos.current, vel.current, followTarget(pointer.current), dt);
        pos.current = next.pos;
        vel.current = next.vel;
      }
      const view = cursorView(s, t - lastMove.current, false);
      const el = cursorEl.current;
      if (el) {
        el.style.transform = `translate(${pos.current.x}px, ${pos.current.y}px)`;
        el.style.opacity = String(view.opacity);
        el.dataset.mode = view.mode;
      }
      frame = requestAnimationFrame(loop);
    };
    frame = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(frame);
  }, [reduced]);

  // The tour: every state in order.
  useEffect(() => {
    if (!touring) return;
    let i = 0;
    const id = window.setInterval(() => {
      const state = SHELL_STATES[i % SHELL_STATES.length]!;
      dispatch({ type: "reset", to: scripted(state, performance.now()) });
      i += 1;
      if (i > SHELL_STATES.length) setTouring(false);
    }, 2200);
    return () => window.clearInterval(id);
  }, [touring]);

  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      send({ type: "ESC" });
    } else if (e.key === "Enter") {
      e.preventDefault();
      send(shell.state === "confirm" ? { type: "CONFIRM" } : { type: "NEXT" });
    } else if (e.key === "Tab" && e.target === stage.current) {
      e.preventDefault();
      setAutonomy((a) => nextAutonomy(a, false));
    }
  };

  const onMove = (e: React.PointerEvent) => {
    const box = stage.current?.getBoundingClientRect();
    if (!box) return;
    const p = { x: e.clientX - box.left, y: e.clientY - box.top };
    pointer.current = p;
    lastMove.current = performance.now();
    const from = home.current;
    if (from && Math.hypot(p.x - from.x, p.y - from.y) > 6) send({ type: "MOUSE_MOVED" });
  };

  const view = islandView(shell, now || shell.since);
  const cursor = cursorView(shell, 0, false);
  const tint = TINT_HEX[view.tint];
  const chips = useMemo(() => contextChips(app), [app]);

  const act = (id: string) => {
    const map: Record<string, ShellEvent> = {
      stop: { type: "STOP" },
      next: { type: "NEXT" },
      skip: { type: "NEXT" },
      confirm: { type: "CONFIRM" },
      cancel: { type: "CANCEL" },
      userDone: { type: "USER_DONE" },
      resume: { type: "RESUME" },
      open: { type: "DISMISS" },
      later: { type: "DISMISS" },
      retry: { type: "DISMISS" },
      showInstead: { type: "SHOW", line: "Click the glowing button", total: 3 },
    };
    send(map[id] ?? { type: "DISMISS" });
  };

  return (
    <main className="mx-auto max-w-6xl p-6 text-ink">
      <h1 className="text-2xl font-semibold">neb: the island and the cursor</h1>
      <p className="mt-1 text-sm opacity-70">
        Prototype U1 (NEB_AGENT_UI.md). Move the mouse in the stage; Esc or moving the mouse pauses
        neb while it acts; Enter confirms; Tab cycles the autonomy switch.
      </p>

      <div className="mt-4 flex flex-wrap gap-2" role="toolbar" aria-label="Jump to a state">
        <button
          type="button"
          className="rounded-md border px-2 py-1 text-sm"
          onClick={() => setTouring(true)}
        >
          Play the tour
        </button>
        {SHELL_STATES.map((id) => (
          <button
            key={id}
            type="button"
            className="rounded-md border px-2 py-1 text-sm"
            aria-pressed={shell.state === id}
            onClick={() => dispatch({ type: "reset", to: scripted(id, performance.now()) })}
          >
            {STATE_CODE[id]} {SCRIPT[id].label}
          </button>
        ))}
      </div>

      <div
        ref={stage}
        tabIndex={0}
        onKeyDown={onKey}
        onPointerMove={onMove}
        aria-label="Stage: a pretend desktop"
        className="relative mt-4 h-[560px] overflow-hidden rounded-xl outline-none"
        style={{
          background: "linear-gradient(135deg,#1f2937 0%,#334155 60%,#475569 100%)",
          cursor: "default",
          boxShadow: view.frame ? `inset 0 0 0 2px ${tint}` : "none",
          transition: reduced ? "none" : "box-shadow 200ms",
        }}
      >
        {/* A pretend window with the "Export" button neb drives to. */}
        <div
          className="absolute rounded-lg bg-white/90 p-4 text-slate-800"
          style={{ left: 380, top: 220, width: 300 }}
        >
          <div className="text-sm font-medium">Quarterly report.xlsx</div>
          <button
            type="button"
            className="mt-6 rounded-md px-3 py-1 text-sm text-white"
            style={{
              background: "#475569",
              boxShadow:
                shell.state === "showMe" || shell.state === "stepByStep"
                  ? `0 0 0 4px ${tint}`
                  : "none",
            }}
          >
            Export
          </button>
        </div>

        {/* The island. */}
        <div
          role="status"
          aria-live="polite"
          aria-label={view.announce}
          className="absolute left-1/2 text-white"
          style={{
            top: 10,
            transform: "translateX(-50%)",
            minWidth:
              view.form === "pill" || view.form === "split"
                ? 132
                : view.form === "compact"
                  ? 360
                  : 440,
            maxWidth: 440,
            minHeight: view.form === "compact" ? 44 : 36,
            padding: view.form === "card" ? "14px 16px" : "8px 14px",
            borderRadius: view.form === "card" ? 22 : 999,
            background: "rgba(14,15,20,0.82)",
            backdropFilter: "blur(24px)",
            border: "1px solid rgba(255,255,255,0.08)",
            boxShadow: "0 12px 40px rgba(0,0,0,0.35)",
            transition: reduced ? "opacity 100ms" : "all 280ms cubic-bezier(.2,.8,.2,1)",
          }}
        >
          <div className="flex items-center gap-2 text-sm">
            <span
              aria-hidden
              className="inline-block h-3 w-3 rotate-45 rounded-sm"
              style={{ background: tint }}
            />
            <span className="flex-1 truncate" title={view.line}>
              {view.state === "answer" || view.state === "confirm" ? view.code : view.line}
            </span>
            {view.accessory === "progress" && shell.data.total ? (
              <span className="text-xs opacity-80">
                {shell.data.done}/{shell.data.total}
              </span>
            ) : null}
            {view.accessory === "timer" && view.elapsed !== undefined ? (
              <span className="text-xs opacity-70">{view.elapsed}s</span>
            ) : null}
            {view.accessory === "waveform" ? (
              <span aria-hidden className="text-xs">
                ▁▃▅▃▁
              </span>
            ) : null}
            {view.accessory === "dots" ? (
              <span aria-hidden className="text-xs">
                •••
              </span>
            ) : null}
            {view.accessory === "lock" ? <span aria-hidden>🔒</span> : null}
            {view.stop ? (
              <button
                type="button"
                aria-label="Stop"
                className="ml-1 rounded px-1"
                onClick={() => send({ type: "STOP" })}
              >
                ✕
              </button>
            ) : null}
          </div>
          {view.state === "answer" ? (
            <p className="mt-2 line-clamp-4 text-sm">{shell.data.answer}</p>
          ) : null}
          {view.state === "confirm" ? (
            <div className="mt-2 text-sm">
              <p className="font-medium">{shell.data.question}</p>
              <p className="opacity-70">{shell.data.preview}</p>
              <p className="mt-1 text-xs opacity-60">Cancels by itself in {view.elapsed}s</p>
            </div>
          ) : null}
          {view.state === "stepByStep" || view.form === "card" ? (
            <div className="mt-2 flex gap-1" role="radiogroup" aria-label="How neb helps">
              {(["show", "step", "do", "background"] as const).map((a) => (
                <button
                  key={a}
                  type="button"
                  role="radio"
                  aria-checked={autonomy === a}
                  disabled={a === "background"}
                  title={a === "background" ? "Being built" : undefined}
                  onClick={() => setAutonomy(a)}
                  className="rounded-full px-2 py-0.5 text-xs"
                  style={{
                    background: autonomy === a ? tint : "rgba(255,255,255,0.08)",
                    color: autonomy === a ? "#0e0f14" : undefined,
                  }}
                >
                  {AUTONOMY_LABEL[a]}
                  {a === "background" ? " · being built" : ""}
                </button>
              ))}
            </div>
          ) : null}
          {view.actions.length > 0 ? (
            <div className="mt-2 flex flex-wrap gap-2">
              {view.actions.map((a) => (
                <button
                  key={a.id}
                  type="button"
                  onClick={() => act(a.id)}
                  className="rounded-md px-2 py-0.5 text-xs"
                  style={{
                    background: a.primary ? tint : "rgba(255,255,255,0.1)",
                    color: a.primary ? "#0e0f14" : undefined,
                  }}
                >
                  {a.label}
                  {a.key ? <span className="ml-1 opacity-60">{a.key}</span> : null}
                </button>
              ))}
            </div>
          ) : null}
        </div>

        {/* The catch card sits next to the target, not at the top. */}
        {shell.state === "catch" ? (
          <div
            role="alertdialog"
            aria-label="neb caught a risky click"
            className="absolute rounded-xl p-3 text-sm text-white"
            style={{
              left: 560,
              top: 330,
              background: "rgba(14,15,20,0.9)",
              border: `1px solid ${TINT_HEX.coral}`,
            }}
          >
            <p>● {shell.data.line}</p>
            <div className="mt-2 flex gap-2">
              <button
                type="button"
                className="rounded bg-white/10 px-2 py-0.5 text-xs"
                onClick={() => send({ type: "CATCH_RESOLVED" })}
              >
                Reply to sender
              </button>
              <button
                type="button"
                className="rounded bg-white/10 px-2 py-0.5 text-xs"
                onClick={() => send({ type: "CATCH_RESOLVED" })}
              >
                Continue
              </button>
            </div>
          </div>
        ) : null}

        {/* neb's cursor. */}
        <div
          ref={cursorEl}
          aria-hidden
          className="pointer-events-none absolute left-0 top-0"
          style={{ willChange: "transform" }}
        >
          <svg
            width={cursor.size}
            height={cursor.size}
            viewBox="0 0 22 22"
            style={{ filter: "drop-shadow(0 4px 14px rgba(124,92,240,0.45))" }}
          >
            <defs>
              <linearGradient id="neb-g" x1="0" y1="0" x2="1" y2="1">
                <stop offset="0" stopColor="#7C5CF0" />
                <stop offset="0.5" stopColor="#C25BE8" />
                <stop offset="1" stopColor="#F06BA8" />
              </linearGradient>
            </defs>
            <path
              d="M3 2 L18 11 L11 12.5 L8 19 Z"
              fill={
                cursor.mode === "parked"
                  ? "#9CA3AF"
                  : cursor.mode === "catch"
                    ? TINT_HEX.coral
                    : "url(#neb-g)"
              }
              stroke="white"
              strokeWidth={1.5}
              strokeLinejoin="round"
            />
          </svg>
          {cursor.tag ? (
            <span className="absolute left-5 top-5 whitespace-nowrap rounded-full bg-black/70 px-2 py-0.5 text-[12px] text-white">
              {cursor.tag}
            </span>
          ) : null}
        </div>
      </div>

      <div className="mt-4 grid gap-4 text-sm md:grid-cols-2">
        <section aria-label="Command bar chips">
          <h2 className="font-medium">Context chips</h2>
          <select
            value={app}
            onChange={(e) => setApp(e.target.value)}
            className="mt-1 rounded border px-2 py-1"
          >
            {["excel.exe", "msedge.exe", "code.exe", "notepad.exe"].map((a) => (
              <option key={a}>{a}</option>
            ))}
          </select>
          <ul className="mt-2 flex gap-2">
            {chips.map((c) => (
              <li key={c} className="rounded-full border px-2 py-0.5">
                {c}
              </li>
            ))}
          </ul>
        </section>
        <section aria-label="State details">
          <h2 className="font-medium">Now</h2>
          <p>
            {view.code} · {view.state} · {view.form} · frame {view.frame ? "on" : "off"} · cursor{" "}
            {cursor.mode}
            {reduced ? " · reduced motion" : ""} · tick {Math.floor(CURSOR.restAfterMs / 1000)}s
            fade
          </p>
        </section>
      </div>
    </main>
  );
}
