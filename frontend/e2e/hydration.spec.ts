import { expect, test } from "./fixtures";

// The browser's real locale differs from the test server's default English date pattern.
test.use({ locale: "en-GB" });

test("localized exam dates preserve hydration and the saved prepaint theme", async ({ page }) => {
  const hydrationErrors: string[] = [];
  page.on("console", (message) => {
    // Firefox also exposes React's successful console.timeStamp("Hydrated") marker.
    // Keep actual hydration warnings/errors, not instrumentation timestamps.
    if (
      ["error", "warning"].includes(message.type()) &&
      /hydrat|server rendered.*match/i.test(message.text())
    )
      hydrationErrors.push(message.text());
  });
  page.on("pageerror", (error) => {
    if (/hydrat|server rendered.*match/i.test(error.message)) hydrationErrors.push(error.message);
  });
  await page.addInitScript(() => {
    localStorage.setItem("neb:appearance", "night");
  });
  await page.goto("/dev/ui");
  await expect(page.getByTestId("ui-preview")).toBeVisible();
  const plan = page.getByTestId("ui-home-study");
  await expect(plan.getByTestId("plan-day").nth(1).locator("span").first()).toHaveText("Thu 5");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "night");
  await expect(page.locator("body")).toHaveCSS("background-color", "rgb(27, 31, 35)");
  const tabs = page.getByTestId("ui-review").getByRole("tab");
  await tabs.nth(1).click();
  await expect(tabs.nth(1)).toHaveAttribute("aria-selected", "true");
  expect(hydrationErrors).toEqual([]);
});

test("browser extension attributes on the body preserve hydration and interaction", async ({
  page,
}) => {
  const hydrationErrors: string[] = [];
  page.on("console", (message) => {
    if (
      ["error", "warning"].includes(message.type()) &&
      /hydrat|server rendered.*match/i.test(message.text())
    ) {
      hydrationErrors.push(message.text());
    }
  });
  page.on("pageerror", (error) => {
    if (/hydrat|server rendered.*match/i.test(error.message)) {
      hydrationErrors.push(error.message);
    }
  });

  // Browser extensions can change body attributes before React hydrates the page.
  await page.addInitScript(() => {
    const inject = () => {
      if (!document.body) return false;
      document.body.setAttribute("data-new-gr-c-s-check-loaded", "14.1349.0");
      document.body.setAttribute("data-gr-ext-installed", "");
      return true;
    };
    if (inject()) return;
    const observer = new MutationObserver(() => {
      if (inject()) observer.disconnect();
    });
    observer.observe(document, { childList: true, subtree: true });
  });

  await page.goto("/desk");
  await expect(page.locator("body")).toHaveAttribute("data-gr-ext-installed", "");
  await expect(page.getByTestId("desk")).toBeVisible();
  await page.getByTestId("desk-new-notebook").click();
  await expect(page.getByRole("dialog", { name: "New notebook" })).toBeVisible();
  expect(hydrationErrors).toEqual([]);
});
