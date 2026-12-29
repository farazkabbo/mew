import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { createWriteStream } from "node:fs";
import { chmod, copyFile, mkdir, mkdtemp, readFile, realpath, rm } from "node:fs/promises";
import net from "node:net";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { remote } from "webdriverio";

import { verifySettingsLayout } from "./settings-layout.mjs";
import { startAccountFixture, verifyAccountNavigation } from "./account-navigation.mjs";

const binary = fileURLToPath(new URL("../src-tauri/target/debug/neb-native-e2e", import.meta.url));
const CONTROL = "native-e2e-control";
const SETTINGS = "mac-screen-settings";
const DENIED = "native-e2e-denied";
const artifacts = fileURLToPath(new URL("../test-results/native/", import.meta.url));
const ownedChildren = new Set();

function terminateOwnedChildren() {
  for (const child of ownedChildren) {
    if (child.exitCode === null && child.signalCode === null) child.kill("SIGKILL");
  }
}
process.once("exit", terminateOwnedChildren);
for (const [signal, code] of [
  ["SIGINT", 130],
  ["SIGTERM", 143],
]) {
  process.once(signal, () => {
    terminateOwnedChildren();
    process.exit(code);
  });
}

async function freePort() {
  const server = net.createServer();
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const port = server.address().port;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function waitForController(browser) {
  // Handles exist before the first document commits. The driver's execute wrapper keeps its
  // reply in that document, so an early navigation can discard it. Title reads use the native
  // one-shot path; wait for our actual page before probing or invoking its IPC bridge.
  await browser.waitUntil(async () => (await browser.getTitle()) === "Neb");
  await browser.waitUntil(() => browser.execute(() => Boolean(window.__TAURI__?.core?.invoke)));
}

test("native automation refuses missing or unisolated profiles before window setup", async () => {
  const profile = await realpath(await mkdtemp(path.join(tmpdir(), "neb-native-e2e-")));
  const base = { PATH: process.env.PATH, TMPDIR: process.env.TMPDIR, LANG: process.env.LANG };
  const refused = (extra) => {
    const child = spawnSync(binary, [], {
      env: { ...base, ...extra },
      encoding: "utf8",
      timeout: 10_000,
    });
    assert.equal(child.error, undefined);
    assert.equal(child.status, 2);
    assert.match(child.stderr, /Native tests (require|refuse)/);
  };
  try {
    refused({});
    await chmod(profile, 0o755);
    refused({ NEB_NATIVE_E2E_DIR: profile, TAURI_WEBDRIVER_PORT: "12345" });
    await chmod(profile, 0o700);
    refused({ NEB_NATIVE_E2E_DIR: profile });
    refused({ NEB_NATIVE_E2E_DIR: profile, TAURI_WEBDRIVER_PORT: "0" });
    for (const value of [undefined, "0", "-1", "65536", "not-a-port"]) {
      refused({
        NEB_NATIVE_E2E_DIR: profile,
        TAURI_WEBDRIVER_PORT: "12345",
        NEB_NATIVE_E2E_ACCOUNT_PORT: value,
      });
    }
  } finally {
    await rm(profile, { recursive: true, force: true });
  }
});

async function launch(profile, suffix, accountPort) {
  const port = await freePort();
  const output = createWriteStream(path.join(profile, `app-${suffix}.log`));
  const child = spawn(binary, [], {
    // Deliberately do not pass API/DB credentials or the owner's configured app origin.
    env: {
      PATH: process.env.PATH,
      TMPDIR: process.env.TMPDIR,
      LANG: process.env.LANG,
      NEB_NATIVE_E2E_DIR: profile,
      TAURI_WEBDRIVER_PORT: String(port),
      NEB_NATIVE_E2E_ACCOUNT_PORT: String(accountPort),
    },
    stdio: ["ignore", "pipe", "pipe"],
  });
  const closed = once(child, "close");
  ownedChildren.add(child);
  child.once("close", () => ownedChildren.delete(child));
  child.stdout.pipe(output, { end: false });
  child.stderr.pipe(output, { end: false });
  let browser;
  try {
    for (let attempt = 0; attempt < 300; attempt++) {
      if (child.exitCode !== null || child.signalCode !== null)
        throw new Error(`Native test application exited ${child.exitCode}`);
      try {
        const response = await fetch(`http://127.0.0.1:${port}/status`, {
          signal: AbortSignal.timeout(1000),
        });
        if (response.ok) break;
      } catch {
        /* The owned child is still starting its loopback server. */
      }
      if (attempt === 299) throw new Error("Native test driver did not start");
      await delay(100);
    }
    browser = await remote({
      hostname: "127.0.0.1",
      port,
      logLevel: "error",
      capabilities: { browserName: "tauri", "wdio:enforceWebDriverClassic": true },
      connectionRetryCount: 0,
      connectionRetryTimeout: 30_000,
      waitforTimeout: 10_000,
    });
    await browser.setTimeout({ script: 15_000 });
    await browser.waitUntil(async () => {
      const handles = await browser.getWindowHandles();
      return [CONTROL, SETTINGS, DENIED].every((label) => handles.includes(label));
    });
    await browser.switchToWindow(CONTROL);
    try {
      await waitForController(browser);
    } catch (error) {
      const state = await browser
        .execute(() => ({
          url: location.href,
          ready: document.readyState,
          internal: Boolean(window.__TAURI_INTERNALS__),
          global: Boolean(window.__TAURI__),
          title: document.title,
        }))
        .catch(() => ({ unavailable: true }));
      throw new Error(`Native IPC bridge unavailable: ${JSON.stringify(state)}`, { cause: error });
    }
    const identity = await invoke(browser, "native_e2e_control", { action: "inspect" });
    assert.equal(identity.profile, profile);
    assert.equal(identity.identifier, "app.mew.desktop.e2e");
    assert.equal(identity.accountServiceAbsent, true);
  } catch (error) {
    if (browser) await browser.deleteSession().catch(() => {});
    child.kill("SIGKILL");
    await closed.catch(() => {});
    output.end();
    throw error;
  }
  return {
    browser,
    async stop() {
      await browser.deleteSession().catch(() => {});
      if (child.exitCode === null && child.signalCode === null) {
        child.kill("SIGTERM");
        const timer = setTimeout(() => child.kill("SIGKILL"), 5000);
        await closed;
        clearTimeout(timer);
      }
      output.end();
    },
  };
}

async function invokeResult(browser, command, args = {}) {
  return browser.executeAsync(
    (command, args, done) => {
      window.__TAURI__.core.invoke(command, args).then(
        (value) => done({ ok: true, value }),
        (error) => done({ ok: false, failure: String(error) }),
      );
    },
    command,
    args,
  );
}
async function invoke(browser, command, args) {
  const result = await invokeResult(browser, command, args);
  assert.equal(result.ok, true, result.failure);
  return result.value;
}

test("actual isolated Mac windows and Rust IPC", { timeout: 120_000 }, async (t) => {
  const profile = await realpath(await mkdtemp(path.join(tmpdir(), "neb-native-e2e-")));
  await chmod(profile, 0o700);
  await mkdir(artifacts, { recursive: true });
  const accountFixture = await startAccountFixture();
  let app;
  try {
    app = await launch(profile, "first", accountFixture.port);
    const browser = app.browser;
    let initial;
    await t.test(
      "starts without account services, persistent owner data or background capture",
      async () => {
        initial = await invoke(browser, "native_e2e_control", { action: "inspect" });
        assert.equal(initial.settingsOpen, true);
        assert.deepEqual(
          new Set(await browser.getWindowHandles()),
          new Set([CONTROL, SETTINGS, DENIED]),
        );
        await browser.switchToWindow(SETTINGS);
        const status = await invoke(browser, "mac_settings_status");
        assert.equal(status.config.enabled, false);
        assert.equal(status.config.privacy.showInCaptures, false);
        assert.equal(status.config.privacy.letNebClick, false);
        assert.equal(status.accountConnected, null);
        await browser.$("#fields").waitForEnabled();
      },
    );
    await t.test(
      "native Settings aligns multiline checkbox labels and stacks its fields",
      async () => {
        await browser.switchToWindow(SETTINGS);
        const before = await invoke(browser, "mac_settings_status");
        await verifySettingsLayout(browser, artifacts);
        assert.deepEqual((await invoke(browser, "mac_settings_status")).config, before.config);
      },
    );
    await t.test("controller reload settles before its IPC is used", async () => {
      await browser.switchToWindow(CONTROL);
      for (let attempt = 0; attempt < 20; attempt++) {
        await browser.execute(() => {
          document.title = "Reloading native controller";
        });
        await browser.refresh();
        await waitForController(browser);
        assert.equal(await browser.getTitle(), "Neb");
        const identity = await invoke(browser, "native_e2e_control", { action: "inspect" });
        assert.equal(identity.profile, profile);
        assert.equal(identity.accountServiceAbsent, true);
      }
    });
    await t.test("rapid account tab changes show the last requested real document", async () => {
      await browser.switchToWindow(SETTINGS);
      const before = await invoke(browser, "mac_settings_status");
      await verifyAccountNavigation(browser, accountFixture, artifacts);
      assert.deepEqual((await invoke(browser, "mac_settings_status")).config, before.config);
      await browser.switchToWindow(CONTROL);
      assert.equal(
        (
          await invokeResult(browser, "native_e2e_control", {
            action: { select_settings: { page: "acc-about');alert(1)" } },
          })
        ).ok,
        false,
      );
    });
    await t.test(
      "real ACL refuses a different native webview loading the same Settings HTML",
      async () => {
        await browser.switchToWindow(DENIED);
        for (const command of [
          "mac_settings_status",
          "mac_settings_update",
          "mac_settings_account_view",
        ]) {
          const denied = await invokeResult(browser, command, { patch: { help: "quiet" } });
          assert.equal(denied.ok, false);
        }
        const control = await invokeResult(browser, "native_e2e_control", { action: "cancel" });
        assert.equal(control.ok, false);
        await browser.switchToWindow(CONTROL);
        assert.equal(
          (await invoke(browser, "native_e2e_control", { action: "inspect" })).generation,
          initial.generation,
        );
      },
    );
    await t.test(
      "the production handler refuses missing consent and unknown patch fields",
      async () => {
        await browser.switchToWindow(SETTINGS);
        for (const patch of [{ enabled: true }, { unknownField: true }]) {
          assert.equal((await invokeResult(browser, "mac_settings_update", { patch })).ok, false);
        }
        assert.equal((await invoke(browser, "mac_settings_status")).config.enabled, false);
      },
    );
    await t.test(
      "actual Settings controls save through real Rust IPC to only the test profile",
      async () => {
        await browser.$("#tab-talk").click();
        // The embedded driver's OPTION click does not implement native select behavior.
        // Use the standard DOM form interface, retaining the real Save click and Rust IPC.
        await browser.execute(
          (select, value) => {
            if (
              !(select instanceof HTMLSelectElement) ||
              !Array.from(select.options).some((option) => option.value === value)
            ) {
              throw new Error("Expected the actual Help level control");
            }
            select.value = value;
            select.dispatchEvent(new Event("input", { bubbles: true }));
            select.dispatchEvent(new Event("change", { bubbles: true }));
          },
          await browser.$("#help"),
          "coach",
        );
        assert.equal(await browser.$("#help").getValue(), "coach");
        await browser.$('button[type="submit"]').click();
        await browser.waitUntil(async () =>
          (await browser.$("#message").getText()).includes("Preferences saved on this Mac."),
        );
        assert.equal((await invoke(browser, "mac_settings_status")).config.help, "coach");
        const saved = JSON.parse(await readFile(path.join(profile, "screen-coach.json"), "utf8"));
        assert.equal(saved.help, "coach");
        assert.equal(saved.enabled, false);
        await browser.saveScreenshot(path.join(artifacts, "settings.png"));
      },
    );
    await t.test(
      "cancellation invalidates the generation and Settings reopens through its actual constructor",
      async () => {
        await browser.switchToWindow(CONTROL);
        const before = await invoke(browser, "native_e2e_control", { action: "inspect" });
        const cancelled = await invoke(browser, "native_e2e_control", { action: "cancel" });
        assert.ok(cancelled.generation > before.generation);
        await invoke(browser, "native_e2e_control", { action: "close_settings" });
        await browser.waitUntil(async () => !(await browser.getWindowHandles()).includes(SETTINGS));
        assert.equal(
          (await invoke(browser, "native_e2e_control", { action: "inspect" })).settingsOpen,
          false,
        );
        assert.equal(
          (await invoke(browser, "native_e2e_control", { action: "open_settings" })).settingsOpen,
          true,
        );
        await browser.switchToWindow(SETTINGS);
        await browser.waitUntil(() =>
          browser.execute(() => Boolean(window.__TAURI__?.core?.invoke)),
        );
        assert.equal((await invoke(browser, "mac_settings_status")).config.help, "coach");
      },
    );
    await t.test(
      "actual WKWebView permits native image schemes under the real Mac CSP",
      async () => {
        await browser.switchToWindow(CONTROL);
        for (const uri of [
          "mewclip://localhost/synthetic-fixture/pixel.png",
          "mewhandoff://localhost/synthetic-fixture/pixel.png?v=123",
        ]) {
          const image = await browser.executeAsync((uri, done) => {
            const img = new Image();
            img.onload = () => done({ width: img.naturalWidth, height: img.naturalHeight });
            img.onerror = () => done({ error: true });
            img.src = uri;
          }, uri);
          assert.deepEqual(image, { width: 1, height: 1 }, uri);
        }
        const blocked = await browser.executeAsync((done) => {
          const img = new Image();
          img.onload = () => done(false);
          img.onerror = () => done(true);
          img.src = "mewclip://untrusted.invalid/synthetic-fixture/pixel.png";
        });
        assert.equal(blocked, true);
      },
    );
    await app.stop();
    app = await launch(profile, "restarted", accountFixture.port);
    await t.test(
      "an actual process restart reloads persisted settings without enabling services",
      async () => {
        await app.browser.switchToWindow(SETTINGS);
        const loaded = await invoke(app.browser, "mac_settings_status");
        assert.equal(loaded.config.help, "coach");
        assert.equal(loaded.config.enabled, false);
        assert.equal(loaded.config.privacy.showInCaptures, false);
        assert.equal(loaded.accountConnected, null);
      },
    );
  } finally {
    if (app) await app.stop();
    await accountFixture.close();
    await mkdir(artifacts, { recursive: true });
    for (const name of ["app-first.log", "app-restarted.log"]) {
      await copyFile(path.join(profile, name), path.join(artifacts, name)).catch(() => {});
    }
    t.diagnostic(`Native application logs: ${artifacts}`);
    await rm(profile, { recursive: true, force: true });
  }
});
