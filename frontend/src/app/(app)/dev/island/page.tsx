import type { Metadata } from "next";
import { notFound } from "next/navigation";

import { IslandPrototype } from "@/features/shell/IslandPrototype";
import { devPagesEnabled } from "@/lib/dev-pages";

export const metadata: Metadata = { title: "Island · Neb" };

/** U1 (NEB_AGENT_UI.md §13): every island state and neb's cursor, scripted. Development only. */
export default function IslandPage() {
  if (!devPagesEnabled) notFound();
  return <IslandPrototype />;
}
