import "fake-indexeddb/auto";

import { segmentLines } from "@mew/ink";
import { DEFAULT_SETTINGS } from "@mew/shared";
import { expect, it, vi } from "vitest";

import { NotebookDb } from "../notebook/db";
import { PageEngine } from "../notebook/engine";
import { NotebookRepository } from "../notebook/repository";
import { useSettings } from "../settings/store";
import { RecognitionService } from "../tutor/recognition";
import { createNoteIndexing } from "./note-indexing";
import { recognised, writtenLine } from "./test-helpers";

it("syncs already-recognized notes when their notebook first reaches the server", async () => {
  const db = new NotebookDb(`note-tree-ready-${crypto.randomUUID()}`);
  const repo = new NotebookRepository(db);
  const oldSettings = useSettings.getState();
  const sent = vi.fn(async () => new Response(null, { status: 204 }));
  vi.stubGlobal("fetch", sent);
  useSettings.setState({ loaded: true, settings: DEFAULT_SETTINGS });
  let engine: PageEngine | undefined;
  let stop: (() => void) | undefined;
  try {
    const notebook = await repo.openLatestNotebook();
    const page = await repo.addPage(notebook.id);
    const ink = writtenLine(100, 1000).map((s) => ({ ...s, pageId: page.id }));
    await repo.putStrokes(ink);
    engine = await PageEngine.open(repo, page.id, (error) => {
      throw error;
    });
    const recognition = new RecognitionService();
    for (const line of segmentLines(ink))
      recognition.remember(engine.doc, line, recognised("energy is conserved"));
    const treeReady = vi.spyOn(repo.tree, "isSynced");
    stop = createNoteIndexing(db, repo, recognition).follow(engine);
    await expect.poll(() => db.noteLines.count()).toBe(1);
    await expect.poll(async () => treeReady.mock.results[0]?.value).toBe(false);
    expect(sent).not.toHaveBeenCalled();

    const pending = await repo.tree.pending();
    await repo.tree.applyResults(pending, {
      results: pending.nodes.map((node) => ({ id: node.id, status: "saved", node })),
    });

    await expect.poll(() => sent.mock.calls.length).toBe(1);
    const [, options] = sent.mock.calls[0] as unknown as [string, RequestInit];
    expect(JSON.parse(options.body as string)).toMatchObject({
      notebook: { id: notebook.id },
      upsert: [{ text: "energy is conserved" }],
    });
  } finally {
    stop?.();
    engine?.dispose();
    useSettings.setState(oldSettings);
    vi.unstubAllGlobals();
    await db.delete();
  }
});
