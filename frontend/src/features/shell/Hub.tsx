import Link from "next/link";

import { ScreenCoachShortcutHelp } from "../shortcuts/SummonShortcutHelp";

/**
 * The Hub (NEB_AGENT_UI.md §9, U6): the only full window. Left: the sections; right: the
 * section. The study product isn't changed, only moved under "Notes & learning". What isn't
 * shipped says "being built" (master plan rule 6).
 */

export const HUB_TABS = [
  { id: "tasks", label: "Tasks" },
  { id: "handoffs", label: "Handoffs" },
  { id: "reminders", label: "Reminders" },
  { id: "notes", label: "Notes & learning" },
  { id: "log", label: "What neb did" },
  { id: "settings", label: "Settings" },
] as const;
export type HubTab = (typeof HUB_TABS)[number]["id"];

export function hubTab(value: string | string[] | undefined): HubTab {
  const v = Array.isArray(value) ? value[0] : value;
  return HUB_TABS.some((t) => t.id === v) ? (v as HubTab) : "tasks";
}

function BeingBuilt({ children }: { children: React.ReactNode }) {
  return (
    <p className="mt-2 text-sm">
      <span className="mr-2 rounded-full border px-2 py-0.5 text-xs">Being built</span>
      {children}
    </p>
  );
}

export function Hub({
  tab,
  handoffs,
  prReminders = false,
}: {
  tab: HubTab;
  handoffs: boolean;
  prReminders?: boolean;
}) {
  return (
    <div className="mx-auto flex min-h-screen max-w-6xl gap-8 p-6 text-ink">
      <nav aria-label="Hub" className="w-52 shrink-0">
        <p className="mb-4 text-lg font-semibold">neb</p>
        <ul className="space-y-1">
          {HUB_TABS.map((t) => (
            <li key={t.id}>
              <Link
                href={
                  t.id === "notes"
                    ? "/desk?view=notes"
                    : t.id === "settings"
                      ? "/settings"
                      : `/hub?tab=${t.id}`
                }
                aria-current={tab === t.id ? "page" : undefined}
                className="block rounded-md px-3 py-1.5 text-sm aria-[current=page]:bg-black/5 dark:aria-[current=page]:bg-white/10"
              >
                {t.label}
              </Link>
            </li>
          ))}
        </ul>
      </nav>
      <main className="flex-1">
        {tab === "tasks" ? (
          <section aria-labelledby="hub-tasks">
            <h1 id="hub-tasks" className="text-2xl font-semibold">
              Tasks
            </h1>
            <p className="mt-2 text-sm opacity-80">
              What you ask neb to do on your computer runs there, through the island.{" "}
              <ScreenCoachShortcutHelp />
            </p>
            <BeingBuilt>
              Routines (&ldquo;do weekly report&rdquo;) and step-by-step Co-pilot runs will be
              listed here.
            </BeingBuilt>
          </section>
        ) : null}
        {tab === "handoffs" ? (
          <section aria-labelledby="hub-handoffs">
            <h1 id="hub-handoffs" className="text-2xl font-semibold">
              Handoffs
            </h1>
            {handoffs ? (
              <p className="mt-2 text-sm">
                <Link href="/handoffs" className="underline">
                  Open your handoffs inbox
                </Link>
              </p>
            ) : (
              <BeingBuilt>Hand your work to a teammate from the exact moment.</BeingBuilt>
            )}
          </section>
        ) : null}
        {tab === "reminders" ? (
          <section aria-labelledby="hub-reminders">
            <h1 id="hub-reminders" className="text-2xl font-semibold">
              Reminders
            </h1>
            {prReminders ? (
              <div className="mt-2 text-sm">
                <p>
                  neb reminds you about pull requests waiting on your review, at natural breaks, at
                  most 3 a day. It only reads them: it never approves, comments or merges.
                </p>
                <a
                  href="/api/github/connect"
                  className="mt-3 inline-block rounded-md border px-3 py-1.5"
                >
                  Connect GitHub
                </a>
              </div>
            ) : (
              <BeingBuilt>
                Pull requests waiting on your review, at natural breaks, at most 3 a day.
              </BeingBuilt>
            )}
          </section>
        ) : null}
        {tab === "log" ? (
          <section aria-labelledby="hub-log">
            <h1 id="hub-log" className="text-2xl font-semibold">
              What neb did
            </h1>
            <p className="mt-2 text-sm opacity-80">
              Every action neb takes is logged on your computer only, and never uploaded. Open it
              from the island&rsquo;s menu on the desktop app.
            </p>
          </section>
        ) : null}
      </main>
    </div>
  );
}
