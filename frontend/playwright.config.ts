import { defineConfig, devices } from "@playwright/test";

import { localApiPort, localApiSecret, localApiURL } from "./e2e/local-api";

const baseURL = process.env.E2E_BASE_URL ?? "http://localhost:3000";
const ci = Boolean(process.env.CI);
const browserName = process.env.E2E_BROWSER ?? "chromium";
if (!["chromium", "firefox", "webkit"].includes(browserName)) {
  throw new Error("E2E_BROWSER must be chromium, firefox or webkit");
}
const device =
  browserName === "webkit"
    ? devices["Desktop Safari"]
    : browserName === "firefox"
      ? devices["Desktop Firefox"]
      : devices["Desktop Edge"];
/** The test server listens on the base URL's port (set E2E_BASE_URL to avoid a dev server on :3000). */
const port = new URL(baseURL).port || "3000";
/**
 * End-to-end tests against the running web app. Uses an installed browser channel
 * (`E2E_CHANNEL`, default Microsoft Edge) so no browser download is needed locally.
 */
export default defineConfig({
  testDir: "e2e",
  outputDir: `test-results/${browserName}/port-${port}`,
  // These six tests use Chromium's synthetic microphone; other engines would use real audio.
  // The complete Chromium run retains them. Supplemental engine runs never request a live mic.
  testIgnore: browserName === "chromium" ? [] : ["**/voice.spec.ts"],
  // Keep the checked-in, OS-specific visual baselines independent of project labels.
  snapshotPathTemplate: "{testDir}/{testFilePath}-snapshots/{arg}-{platform}{ext}",
  updateSnapshots: "none",
  fullyParallel: false,
  // One at a time: the tests depend on real timing (pen pauses, recognition, checks) against a
  // single dev server, and parallel workers starve it into flaky timeouts.
  workers: 1,
  forbidOnly: ci,
  retries: 0,
  // CI runners compile the dev server cold on small VMs: allow more time there only.
  timeout: ci ? 90_000 : 30_000,
  expect: { timeout: ci ? 15_000 : 5_000 },
  // On CI, "github" also turns each failure into an annotation on the run (readable without the logs).
  reporter: [
    ["list"],
    ...(ci ? ([["github"]] as const) : []),
    ["html", { open: "never" }],
    [
      "junit",
      {
        outputFile:
          process.env.PLAYWRIGHT_JUNIT_OUTPUT_FILE ??
          `test-results/${browserName}/port-${port}/junit.xml`,
      },
    ],
  ],
  // Performance gets a fresh worker/browser after functional tests. Tracing records every
  // automation action and DOM snapshot, so keep it out of the measured rendering workload.
  // The benchmark's refresh-relative p95/drop budgets remain unchanged.
  projects: [
    {
      name: "functional",
      grepInvert: /drawing on a page with 1,500 strokes keeps up with the display/,
    },
    {
      name: "drawing-performance",
      grep: /drawing on a page with 1,500 strokes keeps up with the display/,
      use: { trace: "off" },
    },
  ],
  use: {
    ...device,
    channel: browserName === "chromium" ? (process.env.E2E_CHANNEL ?? "msedge") : undefined,
    baseURL,
    viewport: { width: 1280, height: 800 },
    trace: "retain-on-failure",
  },
  webServer: [
    {
      // The real API service, so maths checks run through SymPy end to end.
      command: `uv run --frozen uvicorn --factory mew_api.main:create_app --host 127.0.0.1 --port ${localApiPort}`,
      cwd: "../backend",
      // No model or database keys: courses use the local store and the model-free fallbacks.
      env: {
        INTERNAL_API_SECRET: localApiSecret,
        APP_ENV: "development",
        ALLOWED_HOSTS: "127.0.0.1,localhost",
        GEMINI_API_KEY: "",
        CLERK_ISSUER: "",
        NEXT_PUBLIC_SUPABASE_URL: "",
        NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY: "",
        SUPABASE_SECRET_KEY: "",
      },
      url: `${localApiURL}/health`,
      reuseExistingServer: false,
      timeout: 120_000,
    },
    {
      // Avoid the observed Webpack development route-manifest race during a fast suite.
      command: `node scripts/copy-pyodide.mjs && node scripts/copy-transformers.mjs && pnpm exec next dev --port ${port} --turbopack`,
      // Like CI: local mode (no sign-in) and no model or speech keys, even when .env.local has
      // them (an empty variable in the environment wins over the file). Tests mock what they
      // need, so runs are deterministic and spend no credits. Its own build folder lets it run
      // next to a `next dev` you already have open.
      env: {
        NEXT_PUBLIC_CLERK_PUBLISHABLE_KEY: "",
        CLERK_SECRET_KEY: "",
        GEMINI_API_KEY: "",
        ELEVENLABS_API_KEY: "",
        UPSTASH_REDIS_REST_URL: "",
        UPSTASH_REDIS_REST_TOKEN: "",
        NEXT_PUBLIC_SUPABASE_URL: "",
        SUPABASE_SECRET_KEY: "",
        APP_ORIGIN: new URL(baseURL).origin,
        API_BASE_URL: localApiURL,
        INTERNAL_API_SECRET: localApiSecret,
        NEXT_DIST_DIR: `.next-e2e/${browserName}-${port}`,
      },
      // Waiting on the notebook route (not just "/") makes the first test start on a compiled page.
      url: `${baseURL}/notebook`,
      // The browser must use the same throwaway account and backend as the setup fixtures.
      reuseExistingServer: false,
      timeout: 180_000,
    },
  ],
});
