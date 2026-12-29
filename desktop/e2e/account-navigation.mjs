import assert from "node:assert/strict";
import { createServer } from "node:http";
import { once } from "node:events";
import { writeFile } from "node:fs/promises";
import path from "node:path";

const SETTINGS = "mac-screen-settings";
const CONTROL = "native-e2e-control";
const SECTIONS = new Set([
  "tutor",
  "voice",
  "appearance",
  "handwriting",
  "shortcuts",
  "improve",
  "devices",
  "about",
]);

/** Original HTML only; no account, credentials, provider or persistent browser data. */
export async function startAccountFixture() {
  const requests = [];
  let holdDevices = false;
  const pending = [];
  const server = createServer((request, response) => {
    const url = new URL(request.url, "http://127.0.0.1");
    const section = url.searchParams.get("section");
    if (request.method !== "GET" || url.pathname !== "/settings" || !SECTIONS.has(section)) {
      response.writeHead(404).end();
      return;
    }
    const load = requests.push(section);
    const send = () => {
      if (response.destroyed) return;
      response.writeHead(200, {
        "Content-Type": "text/html; charset=utf-8",
        "Cache-Control": "no-store",
        "Content-Security-Policy": "default-src 'none'",
      });
      response.end(
        `<!doctype html><title>Account fixture: ${section} #${load}</title><h1 id="section">${section}</h1>`,
      );
    };
    // A test-controlled barrier avoids relying on the speed of the Mac/CI runner.
    if (section === "devices" && holdDevices) pending.push(send);
    else send();
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  return {
    port: server.address().port,
    requests,
    holdDevices() {
      holdDevices = true;
    },
    releaseDevices() {
      holdDevices = false;
      for (const send of pending.splice(0)) send();
    },
    async waitForRequest(section, after) {
      const deadline = Date.now() + 5000;
      while (!requests.slice(after).includes(section)) {
        assert.ok(Date.now() < deadline, `Expected the real ${section} HTTP navigation`);
        await new Promise((resolve) => setTimeout(resolve, 10));
      }
    },
    close: () =>
      new Promise((resolve) => {
        server.close(resolve);
        server.closeAllConnections();
      }),
  };
}

async function select(browser, page) {
  return control(browser, { select_settings: { page } });
}

async function control(browser, action = "inspect") {
  await browser.switchToWindow(CONTROL);
  const result = await browser.executeAsync((action, done) => {
    window.__TAURI__.core.invoke("native_e2e_control", { action }).then(
      (value) => done({ ok: true, value }),
      (error) => done({ ok: false, error: String(error) }),
    );
  }, action);
  assert.equal(result.ok, true, result.error);
  return result.value;
}

async function expectSection(browser, section, after = 0) {
  let load;
  await browser.waitUntil(async () => {
    const state = await control(browser);
    const match = state.account?.title.match(new RegExp(`^Account fixture: ${section} #(\\d+)$`));
    load = match ? Number(match[1]) : 0;
    return load > after && state.account.hidden === false;
  });
  return load;
}

async function reopenSettings(browser) {
  await control(browser, "close_settings");
  await browser.waitUntil(async () => !(await control(browser)).settingsOpen);
  await control(browser, "open_settings");
  await browser.waitUntil(async () => (await browser.getWindowHandles()).includes(SETTINGS));
  await browser.switchToWindow(SETTINGS);
  await browser.waitUntil(async () => (await browser.getTitle()) === "Neb settings");
  await browser.waitUntil(() => browser.execute(() => Boolean(window.__TAURI__?.core?.invoke)));
}

export async function verifyAccountNavigation(browser, fixture, artifacts) {
  const observations = [];
  try {
    await select(browser, "acc-about");
    let load = await expectSection(browser, "about");
    for (let round = 0; round < 12; round++) {
      fixture.holdDevices();
      const before = fixture.requests.length;
      await select(browser, "acc-devices");
      await fixture.waitForRequest("devices", before);
      assert.equal(
        (await control(browser)).account.hidden,
        true,
        "The previous account pane must stay hidden while the selected tab loads",
      );
      await select(browser, "acc-about");
      load = await expectSection(browser, "about", load);
      fixture.releaseDevices();
      observations.push({ round, ...(await control(browser)) });
    }
    // Every account section must commit the selected real document.
    for (const section of SECTIONS) {
      await select(browser, `acc-${section}`);
      load = await expectSection(browser, section, load);
      observations.push({ section, ...(await control(browser)) });
    }
    const beforeResize = await control(browser);
    const requestsBeforeResize = fixture.requests.length;
    await control(browser, { resize_settings: { compact: true } });
    await browser.waitUntil(
      async () => (await control(browser)).account.width < beforeResize.account.width,
    );
    assert.equal((await control(browser)).account.title, beforeResize.account.title);
    assert.equal(
      fixture.requests.length,
      requestsBeforeResize,
      "Resize must not reload the document",
    );
    await control(browser, { resize_settings: { compact: false } });
    await browser.waitUntil(
      async () => (await control(browser)).account.width === beforeResize.account.width,
    );
    assert.equal(fixture.requests.length, requestsBeforeResize);

    // A document that completes after selecting a local page must remain hidden.
    const beforeLocal = fixture.requests.length;
    fixture.holdDevices();
    await select(browser, "acc-devices");
    await fixture.waitForRequest("devices", beforeLocal);
    await select(browser, "start");
    await browser.waitUntil(async () => (await control(browser)).account.hidden);
    fixture.releaseDevices();
    await browser.waitUntil(async () =>
      (await control(browser)).account.title.startsWith("Account fixture: devices #"),
    );
    assert.equal(
      (await control(browser)).account.hidden,
      true,
      "A late document must not cover a local pane",
    );
    observations.push({ lateLocalCompletion: await control(browser) });

    // Closing with a request in flight must not carry its state into a reopened window.
    const beforeClose = fixture.requests.length;
    fixture.holdDevices();
    await select(browser, "acc-devices");
    await fixture.waitForRequest("devices", beforeClose);
    await select(browser, "start");
    await browser.waitUntil(async () => (await control(browser)).account.hidden);
    await reopenSettings(browser);
    await select(browser, "acc-about");
    await expectSection(browser, "about", load);
    fixture.releaseDevices();
    observations.push({ reopenedAfterPendingLoad: await control(browser) });
    assert.equal((await control(browser)).account.localSettingsDenied, true);
  } catch (error) {
    observations.push({ failure: String(error), state: await control(browser) });
    throw error;
  } finally {
    fixture.releaseDevices();
    await writeFile(
      path.join(artifacts, "account-navigation.json"),
      JSON.stringify(
        {
          observations,
          requests: fixture.requests,
        },
        null,
        2,
      ),
    );
    await select(browser, "start");
    if ((await control(browser)).account) {
      await browser.waitUntil(async () => (await control(browser)).account?.hidden === true);
    }
    // The embedded driver only addresses standalone webview windows. Recreate the
    // production Settings window after testing its actual multi-webview version.
    await reopenSettings(browser);
  }
}
