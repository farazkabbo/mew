// Each test file owns a fresh local account and server-side rate budget. A fast suite must
// not impersonate one student making hundreds of requests in a minute. Production limits
// and browser assertions remain unchanged. Playwright itself supplies the complete inventory.
import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { resolve } from "node:path";

const require = createRequire(import.meta.url);
const cli = require.resolve("@playwright/test/cli");
const args = process.argv.slice(2);
const browser = process.env.E2E_BROWSER ?? "chromium";
if (!["chromium", "firefox", "webkit"].includes(browser)) {
  throw new Error("E2E_BROWSER must be chromium, firefox or webkit");
}
let exitCode = 0;

function interrupted(result) {
  if (result.error) throw result.error;
  if (result.signal) {
    process.kill(process.pid, result.signal);
    return 1;
  }
  // Playwright catches these signals itself and may return their conventional exit status.
  return result.status === 130 || result.status === 143 ? result.status : 0;
}

let files = [null];
// A project-only selection still needs fresh services per file. Positional file filters and
// other CLI operations retain normal Playwright behavior.
const isolateFiles =
  !args.length || args.every((arg) => /^--project=(functional|drawing-performance)$/.test(arg));
const projectScope =
  isolateFiles && args.length
    ? [...new Set(args.map((arg) => arg.slice("--project=".length)))].sort().join("-")
    : "all";
if (isolateFiles) {
  const listing = spawnSync(process.execPath, [cli, "test", ...args, "--list", "--reporter=json"], {
    stdio: ["inherit", "pipe", "inherit"],
    encoding: "utf8",
    maxBuffer: 16 * 1024 * 1024,
  });
  const stopped = interrupted(listing);
  if (stopped || listing.status !== 0) process.exit(stopped || listing.status || 1);
  const inventory = JSON.parse(listing.stdout);
  if (inventory.errors.length) throw new Error("Playwright test discovery failed");
  const discovered = new Set();
  const collect = (suites) => {
    for (const suite of suites) {
      for (const spec of suite.specs ?? []) discovered.add(spec.file);
      collect(suite.suites ?? []);
    }
  };
  collect(inventory.suites);
  files = [...discovered].map((file) => resolve(inventory.config.rootDir, file));
  if (!files.length) throw new Error("Playwright discovered no test files");
}

for (const [index, file] of files.entries()) {
  if (file) console.log(`\nE2E file ${index + 1}/${files.length}: ${file}; fresh test services`);
  // Match an entire literal file path, including when two directories share a basename.
  const filter = file ? "^" + file.replace(/[.*+?^${}()|[\]\\]/g, "\\$&") + "$" : null;
  const result = spawnSync(
    process.execPath,
    [
      cli,
      "test",
      ...args,
      ...(file
        ? [filter, `--output=test-results/${browser}/${projectScope}/file-${index + 1}`]
        : []),
    ],
    {
      stdio: "inherit",
      env: {
        ...process.env,
        ...(file
          ? {
              PLAYWRIGHT_HTML_OUTPUT_DIR: `playwright-report/${browser}/${projectScope}/file-${index + 1}`,
              PLAYWRIGHT_JUNIT_OUTPUT_FILE: `test-results/${browser}/${projectScope}/file-${index + 1}/junit.xml`,
            }
          : {}),
      },
    },
  );
  const stopped = interrupted(result);
  if (stopped) {
    exitCode = stopped;
    break;
  }
  if (result.status !== 0) exitCode = 1;
}

process.exitCode = exitCode;
