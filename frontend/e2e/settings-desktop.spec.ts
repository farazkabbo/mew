import { expect, type Page, test } from "./fixtures";

async function mockDesktop(page: Page, screenCoachExists: boolean) {
  await page.addInitScript((exists) => {
    Object.assign(window, {
      __TAURI_INTERNALS__: {},
      __TAURI__: {
        core: {
          invoke: (command: string, args?: { openSettings?: boolean }) => {
            if (command !== "screen_coach_onboarding") return Promise.resolve(null);
            if (!exists) return Promise.reject(new Error("Screen Coach is unavailable"));
            if (args?.openSettings) {
              document.documentElement.dataset.coachSettingsOpened = "1";
            }
            return Promise.resolve(false);
          },
        },
      },
    });
  }, screenCoachExists);
}

test("legacy desktop account settings keep reminders separate from native privacy controls", async ({
  page,
}) => {
  await mockDesktop(page, false);
  await page.goto("/settings");
  // Reminders are supported independently of Screen Coach in the installed Mac app.
  await expect(page.getByRole("checkbox", { name: /Tell me when checks are due/ })).toBeVisible();
  await expect(page.getByRole("checkbox", { name: /Enable Screen Coach/ })).toHaveCount(0);
});

test("legacy desktop settings open the native window even when Screen Coach is off", async ({
  page,
}) => {
  await mockDesktop(page, true);
  await page.goto("/settings");
  await page.getByRole("button", { name: "This computer's settings →" }).click();
  await expect(page.locator("html")).toHaveAttribute("data-coach-settings-opened", "1");
});

test("combined Mac settings open the requested account page in the native window", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "platform", { value: "MacIntel" });
    Object.assign(window, {
      __NEB_DESKTOP__: { combinedSettings: true },
      __TAURI_INTERNALS__: {},
      __TAURI__: {
        core: {
          invoke: (command: string, args?: { openSettings?: boolean; page?: string }) => {
            if (command === "screen_coach_onboarding" && args?.openSettings) {
              document.documentElement.dataset.accountSettingsPage = args.page;
            }
            return Promise.resolve(false);
          },
        },
      },
    });
  });
  await page.goto("/settings?section=voice");
  await expect(page.locator("html")).toHaveAttribute("data-account-settings-page", "acc-voice");
  await expect(page).toHaveURL((url) => url.pathname === "/notebook");
});
