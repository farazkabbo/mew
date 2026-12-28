import assert from "node:assert/strict";
import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";

/** Measure the real WKWebView form without saving preferences. */
export async function verifySettingsLayout(browser, artifacts) {
  const directory = path.join(artifacts, "settings-layout");
  await mkdir(directory, { recursive: true });
  const checks = await browser.execute(() =>
    [...document.querySelectorAll('input[type="checkbox"]')].map((input) => ({
      id: input.id,
      checked: input.checked,
    })),
  );
  const results = [];
  const failures = [];
  try {
    for (const width of [1040, 640]) {
      await browser.setWindowSize(width, width === 1040 ? 780 : 520);
      for (const page of ["start", "talk", "helpers", "privacy", "more"]) {
        await browser.$(`#tab-${page}`).click();
        await browser.waitUntil(
          async () => (await browser.$(`#tab-${page}`).getAttribute("aria-selected")) === "true",
        );
        await browser.executeAsync((done) => document.fonts.ready.then(() => done(true)));
        for (const checked of [false, true]) {
          // DOM state only: no input/change events, Save click or permission grant.
          await browser.execute((value) => {
            for (const input of document.querySelectorAll('input[type="checkbox"]'))
              input.checked = value;
          }, checked);
          const view = await browser.execute(() => {
            const visible = (element) => element.getClientRects().length > 0;
            const textRects = (label) => {
              const fragments = [...label.childNodes]
                .filter((node) => node.nodeType === Node.TEXT_NODE && node.textContent.trim())
                .flatMap((node) => {
                  const range = document.createRange();
                  range.selectNodeContents(node);
                  return [...range.getClientRects()].filter((rect) => rect.width > 1);
                });
              // WebKit can split one visual line into several selection rectangles.
              const lines = [];
              for (const rect of fragments) {
                const line = lines.find((candidate) => Math.abs(candidate.y - rect.y) < 1);
                if (line) line.x = Math.min(line.x, rect.x);
                else lines.push({ x: rect.x, y: rect.y, height: rect.height, bottom: rect.bottom });
              }
              return lines;
            };
            const checkboxes = [...document.querySelectorAll('input[type="checkbox"]')]
              .filter(visible)
              .map((input) => {
                const lines = textRects(input.closest("label"));
                const box = input.getBoundingClientRect();
                const first = lines[0];
                return {
                  id: input.id,
                  centreOffset: first
                    ? Math.abs(box.y + box.height / 2 - first.y - first.height / 2)
                    : null,
                  wrapIndent: lines.map((line) => Math.abs(line.x - first.x)),
                };
              });
            const fields = [
              ...document.querySelectorAll(
                'label > select, label > textarea, label > input[type="text"]',
              ),
            ]
              .filter(visible)
              .map((input) => {
                const lines = textRects(input.parentElement);
                const box = input.getBoundingClientRect();
                return {
                  id: input.id,
                  gap: lines.length
                    ? box.top - Math.max(...lines.map((line) => line.bottom))
                    : null,
                };
              });
            const main = document.querySelector("main");
            return {
              width: innerWidth,
              overflow:
                main.scrollWidth > main.clientWidth ||
                document.documentElement.scrollWidth > innerWidth,
              checkboxes,
              fields,
            };
          });
          const context = `${width}/${page}/${checked ? "checked" : "unchecked"}`;
          assert.equal(view.width, width, "Both actual native window widths must be exercised");
          assert.ok(view.checkboxes.length > 0, `${context}: expected visible real controls`);
          for (const row of view.checkboxes) {
            if (row.centreOffset === null || row.centreOffset > 1)
              failures.push({
                context,
                id: row.id,
                kind: "checkbox alignment",
                value: row.centreOffset,
              });
            if (row.wrapIndent.some((indent) => indent > 1))
              failures.push({
                context,
                id: row.id,
                kind: "wrapped text indentation",
                value: row.wrapIndent,
              });
          }
          for (const field of view.fields) {
            if (field.gap === null || field.gap < 4)
              failures.push({
                context,
                id: field.id,
                kind: "field below its label",
                value: field.gap,
              });
          }
          if (view.overflow) failures.push({ context, kind: "horizontal overflow" });
          const screenshot = path.join(
            directory,
            `${width}-${page}-${checked ? "checked" : "unchecked"}.png`,
          );
          await browser.saveScreenshot(screenshot);
          results.push({ page, checked, screenshot, ...view });
        }
      }
    }
    await writeFile(
      path.join(directory, "results.json"),
      JSON.stringify({ results, failures }, null, 2),
    );
    const kinds = [...new Set(failures.map((failure) => failure.kind))];
    assert.equal(
      failures.length,
      0,
      `Native Settings layout failures: ${kinds.join(", ")}. See ${directory}/results.json`,
    );
  } finally {
    await browser.execute((original) => {
      for (const { id, checked } of original) document.getElementById(id).checked = checked;
    }, checks);
    await browser.setWindowSize(1040, 780);
    await browser.$("#tab-start").click();
  }
}
