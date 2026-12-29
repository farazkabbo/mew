import { expect, type Page } from "../fixtures";

/**
 * Builds a course from a PDF the way the notebook's "Add course material" does (the same
 * `/api/courses` call, made from the app's own page so its origin checks pass), then opens it:
 * a course link lands on its notebook's Study tab (docs/NEB_APP_UI.md decision U26).
 */
export async function createCourse(page: Page, pdf: Buffer, title: string): Promise<string> {
  await page.goto("/desk");
  // Give the browser an actual selected file. WebKit's intercepted requests can lose the
  // body of a File constructed inside evaluate(); the real PDF picker is covered separately.
  await page.evaluate(() => {
    const input = document.createElement("input");
    input.type = "file";
    input.hidden = true;
    input.id = "course-fixture-upload";
    document.body.append(input);
  });
  await page.locator("#course-fixture-upload").setInputFiles({
    name: "chapter-3.pdf",
    mimeType: "application/pdf",
    buffer: pdf,
  });
  const id = await page.evaluate(async (title) => {
    const input = document.querySelector<HTMLInputElement>("#course-fixture-upload");
    const file = input?.files?.[0];
    if (!file) throw new Error("The course fixture PDF was not selected");
    const form = new FormData();
    form.set("file", file);
    form.set("title", title);
    const response = await fetch("/api/courses", { method: "POST", body: form });
    input.remove();
    if (!response.ok) throw new Error(`Couldn't create the course (${response.status})`);
    return ((await response.json()) as { id: string }).id;
  }, title);
  await page.goto(`/courses/${id}`);
  // The address becomes the notebook's home once it's open (U29).
  await expect(page).toHaveURL(/\/notebook\?/);
  await expect(page.getByRole("tab", { name: "Study" })).toHaveAttribute("aria-selected", "true");
  return id;
}
