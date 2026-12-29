import { CourseList, DEFAULT_SETTINGS, NotebookTreeView, TREE_LIMITS } from "@mew/shared";
import { test as base } from "@playwright/test";

import { localFixtureRequest } from "./local-api";

export * from "@playwright/test";

/**
 * Every test starts from the default settings with the first-run introduction already seen.
 * Settings live in the API service's (local mode) profile, which all tests in a run share, so
 * this also stops one test's settings from leaking into the next. Tests of the introduction
 * reset `onboarded` themselves (and "Shortcuts got simpler", K2, is marked read).
 */
export const test = base.extend<{
  freshAccount: void;
  contentsOpen: void;
}>({
  /**
   * The Contents drawer (the K1 tree, NEB_APP_UI §4.10) kept open, as a student who pins it:
   * the tree's tests reach it without opening it first. And the debug panel switched on.
   */
  contentsOpen: [
    async ({ page }, use) => {
      await page.addInitScript(() => {
        try {
          if (localStorage.getItem("neb:contents") === null)
            localStorage.setItem("neb:contents", "1");
          // The developer's panel (its simulated speech drives many tests): off for students.
          localStorage.setItem("neb:debug", "1");
        } catch {
          // No storage: the drawer starts closed.
        }
      });
      await use();
    },
    { auto: true },
  ],
  freshAccount: [
    async ({}, use) => {
      const response = await localFixtureRequest("/v1/me/settings", "PATCH", {
        ...DEFAULT_SETTINGS,
        onboarded: true,
        shortcuts_notice_seen: true,
      });
      if (!response.ok) throw new Error(`resetting settings failed: ${response.status}`);
      await response.arrayBuffer();

      // Review loads detail and progress for every course; past tests' courses must not
      // remain in a fresh account or spend later tests' browser request budgets.
      const courses = await localFixtureRequest("/v1/courses", "GET");
      if (!courses.ok) throw new Error(`reading courses failed: ${courses.status}`);
      for (const course of CourseList.parse(await courses.json())) {
        const removed = await localFixtureRequest(`/v1/courses/${course.id}`, "DELETE");
        if (!removed.ok) throw new Error(`removing a course failed: ${removed.status}`);
        await removed.arrayBuffer();
      }

      // A fresh browser takes the account's notebooks when it has none (K1).
      const tree = await localFixtureRequest("/v1/notebooks/tree", "GET");
      if (!tree.ok) throw new Error(`reading the notebook tree failed: ${tree.status}`);
      const { nodes } = NotebookTreeView.parse(await tree.json());
      const batch = TREE_LIMITS.removedPerSync;
      for (let at = 0; at < nodes.length; at += batch) {
        const removed = nodes.slice(at, at + batch).map((n) => n.id);
        const purge = await localFixtureRequest("/v1/notebooks/tree", "PUT", {
          nodes: [],
          removed,
        });
        if (!purge.ok) throw new Error(`emptying the notebook tree failed: ${purge.status}`);
        await purge.arrayBuffer();
      }
      await use();
    },
    { auto: true },
  ],
});
