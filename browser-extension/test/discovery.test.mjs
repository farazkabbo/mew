import test from "node:test";
import assert from "node:assert/strict";
import { createBridge } from "../src/bridge.js";
const profile = "a".repeat(32);
const request = (sequence = 1, operation = "discover_media", scope = {}) => ({
  type: "request",
  version: 1,
  nonce: sequence.toString(16).padStart(32, "0"),
  profileId: profile,
  sequence,
  generation: 1,
  operation,
  ...scope,
});
function fixture() {
  let windows = [window(7, 9), window(8, 10)],
    allowed = true,
    changed = false,
    count = 0;
  function window(id, tab) {
    return {
      id,
      type: "normal",
      focused: false,
      incognito: false,
      left: id * 100,
      top: 0,
      width: 90,
      height: 80,
      tabs: [{ id: tab, active: true, url: `https://site${tab}.test/watch`, title: "Lesson" }],
    };
  }
  const api = {
    runtime: { id: "extension" },
    windows: {
      getAll: async () => structuredClone(windows),
      get: async (id) => structuredClone(windows.find((w) => w.id === id)),
      getLastFocused: async () => structuredClone(windows[0]),
    },
    webNavigation: {
      getFrame: async ({ tabId }) => ({
        url: `https://site${tabId}.test/watch`,
        documentId: `doc-${tabId}`,
        parentFrameId: -1,
        errorOccurred: false,
      }),
    },
    permissions: { contains: async () => allowed },
    scripting: {
      executeScript: async ({ target, args }) => {
        count++;
        if (changed) windows[0].left++;
        return [
          {
            frameId: 0,
            documentId: `doc-${target.tabId}`,
            result: {
              documentId: args[0].documentId,
              media: {
                id: target.tabId.toString(16).padStart(32, "0"),
                title: "Lesson",
                artist: "",
                playing: target.tabId === 10,
                positionSec: 2,
                canNext: false,
                canPrevious: false,
              },
            },
          },
        ];
      },
    },
  };
  const bridge = createBridge(api, { profileId: profile });
  bridge.setPaired(true);
  return {
    api,
    bridge,
    get windows() {
      return windows;
    },
    set windows(v) {
      windows = v;
    },
    set allowed(v) {
      allowed = v;
    },
    set changed(v) {
      changed = v;
    },
    get count() {
      return count;
    },
  };
}
test("media-only discovery finds permitted active-tab players in unfocused windows without relaxing probe", async () => {
  const f = fixture();
  const r = await f.bridge.handle(request());
  assert.equal(r.status, "ok");
  assert.equal(r.discovered.length, 2);
  assert.ok(r.discovered.every((x) => x.window.focused === false));
  assert.equal(r.discovered[1].media.playing, true);
  assert.equal((await f.bridge.handle(request(2, "probe"))).error, "unfocused");
});
test("discovery never queries private or ungranted windows and rejects unknown/overflow states", async () => {
  const f = fixture();
  f.windows[0].incognito = true;
  const r = await f.bridge.handle(request());
  assert.equal(r.discovered.length, 1);
  assert.equal(f.count, 1);
  const denied = fixture();
  denied.allowed = false;
  const d = await denied.bridge.handle(request());
  assert.deepEqual(d.discovered, []);
  assert.equal(denied.count, 0);
  const unknown = fixture();
  delete unknown.windows[0].incognito;
  assert.equal((await unknown.bridge.handle(request())).error, "private");
  const overflow = fixture();
  overflow.windows = Array.from({ length: 9 }, (_, i) => ({ ...overflow.windows[0], id: i }));
  assert.equal((await overflow.bridge.handle(request())).error, "ambiguous");
  assert.equal(overflow.count, 0);
});
test("discovery refuses changed inventory and cannot accept mutation scope", async () => {
  const f = fixture();
  f.changed = true;
  assert.equal((await f.bridge.handle(request())).error, "changed");
  const scoped = fixture();
  assert.equal(
    (await scoped.bridge.handle(request(1, "discover_media", { windowId: 7 }))).error,
    "invalid_request",
  );
  assert.equal(scoped.count, 0);
});

test("discovery bounds candidate count and remains inert before pairing", async () => {
  const many = fixture();
  many.windows = Array.from({ length: 5 }, (_, i) => ({
    ...structuredClone(many.windows[0]),
    id: 20 + i,
    tabs: [{ id: 30 + i, active: true, url: `https://site${30 + i}.test/watch`, title: "Lesson" }],
  }));
  assert.equal((await many.bridge.handle(request())).error, "ambiguous");
  const unpaired = fixture();
  unpaired.bridge.setPaired(false);
  assert.equal((await unpaired.bridge.handle(request())).error, "unpaired");
  assert.equal(unpaired.count, 0);
});
test("revocation after another window is read cannot return the first window's metadata", async () => {
  const f = fixture();
  const grants = new Set(["https://site9.test/*", "https://site10.test/*"]);
  f.api.permissions.contains = async ({ origins }) => origins.every((origin) => grants.has(origin));
  const execute = f.api.scripting.executeScript;
  f.api.scripting.executeScript = async (args) => {
    const result = await execute(args);
    if (args.target.tabId === 10) grants.delete("https://site9.test/*");
    return result;
  };
  const result = await f.bridge.handle(request());
  assert.equal(result.error, "permission_denied");
  assert.equal(result.discovered, undefined);
});
test("an unsupported or hung discovery API returns no candidates within its deadline", async () => {
  const old = fixture();
  delete old.api.windows.getAll;
  assert.equal((await old.bridge.handle(request())).error, "unsupported");
  const hung = fixture();
  hung.api.windows.getAll = () => new Promise(() => {});
  const started = Date.now();
  const result = await hung.bridge.handle(request());
  assert.equal(result.error, "unavailable");
  assert.equal(result.discovered, undefined);
  assert.ok(Date.now() - started < 2500);
  assert.equal(hung.count, 0);
});

test("internal and local-file active tabs are skipped without blocking a permitted player", async () => {
  for (const url of ["chrome://newtab/", "about:newtab", "file:///tmp/synthetic.html"]) {
    const f = fixture();
    f.windows[0].tabs[0].url = url;
    const result = await f.bridge.handle(request());
    assert.equal(result.status, "ok");
    assert.equal(result.discovered.length, 1);
    assert.equal(result.discovered[0].window.id, 8);
    assert.equal(f.count, 1);
  }
});

test("minimized and visible permitted players are discovered, and state changes invalidate discovery", async () => {
  const f = fixture();
  f.windows[0].state = "minimized";
  f.windows[1].state = "normal";
  const result = await f.bridge.handle(request());
  assert.equal(result.status, "ok");
  assert.deepEqual(
    result.discovered.map((c) => c.window.id),
    [7, 8],
  );
  assert.equal(f.count, 2);
  const changing = fixture();
  changing.windows[0].state = "normal";
  const execute = changing.api.scripting.executeScript;
  changing.api.scripting.executeScript = async (args) => {
    const result = await execute(args);
    changing.windows[0].state = "minimized";
    return result;
  };
  assert.equal((await changing.bridge.handle(request())).error, "changed");
});

function addInactivePlayer(f, { discarded = false } = {}) {
  f.windows = [f.windows[0]];
  f.windows[0].tabs.push({
    id: 10,
    active: false,
    discarded,
    url: "https://site10.test/watch",
    title: "Background lesson",
  });
}

test("inactive-tab media is discoverable and controllable while capture probes stay active-only", async () => {
  const f = fixture();
  addInactivePlayer(f);
  const discovered = await f.bridge.handle(request());
  assert.equal(discovered.status, "ok");
  assert.equal(discovered.discovered.length, 1);
  const candidate = discovered.discovered[0];
  assert.equal(candidate.window.tab.id, 10);
  const scope = { windowId: 7, tabId: 10, documentId: candidate.window.tab.documentId };
  assert.equal((await f.bridge.handle(request(2, "probe", scope))).error, "changed");
  const media = await f.bridge.handle(request(3, "media", scope));
  assert.equal(media.status, "ok");
  assert.equal(media.window.tab.id, 10);
  const control = await f.bridge.handle(
    request(4, "control", { ...scope, mediaId: media.media.id, action: "pause" }),
  );
  assert.equal(control.status, "ok");
  assert.equal(control.window.tab.id, 10);
});

test("inactive discarded, unknown-discarded, private and ungranted tabs are never injected", async () => {
  for (const mode of ["discarded", "unknown", "private", "ungranted"]) {
    const f = fixture();
    addInactivePlayer(f);
    if (mode === "discarded") f.windows[0].tabs[1].discarded = true;
    if (mode === "unknown") delete f.windows[0].tabs[1].discarded;
    if (mode === "private") f.windows[0].tabs[1].incognito = true;
    if (mode === "ungranted")
      f.api.permissions.contains = async ({ origins }) => origins[0] !== "https://site10.test/*";
    const injected = [];
    const execute = f.api.scripting.executeScript;
    f.api.scripting.executeScript = async (args) => {
      injected.push(args.target.tabId);
      return execute(args);
    };
    const result = await f.bridge.handle(request());
    assert.ok(!injected.includes(10));
    if (mode !== "private") {
      assert.equal(result.status, "ok");
      assert.deepEqual(
        result.discovered.map((c) => c.window.tab.id),
        [9],
      );
    } else assert.equal(result.status, "error");
  }
});

test("two playing tabs or multiple paused tabs in one window refuse ambiguous discovery", async () => {
  for (const playing of [true, false]) {
    const f = fixture();
    addInactivePlayer(f);
    const execute = f.api.scripting.executeScript;
    f.api.scripting.executeScript = async (args) => {
      const result = await execute(args);
      result[0].result.media.playing = playing;
      return result;
    };
    const result = await f.bridge.handle(request());
    assert.equal(result.error, "ambiguous");
    assert.equal(result.discovered, undefined);
  }
});

test("inactive tab removal and document navigation invalidate retained media without mutating another tab", async () => {
  const f = fixture();
  addInactivePlayer(f);
  const candidate = (await f.bridge.handle(request())).discovered[0];
  assert.equal(candidate.window.tab.id, 10);
  const scope = {
    windowId: 7,
    tabId: 10,
    documentId: candidate.window.tab.documentId,
    mediaId: candidate.media.id,
    action: "pause",
  };
  f.windows[0].tabs.pop();
  const before = f.count;
  assert.equal((await f.bridge.handle(request(2, "control", scope))).error, "changed");
  assert.equal(f.count, before);

  const navigated = fixture();
  addInactivePlayer(navigated);
  const selected = (await navigated.bridge.handle(request())).discovered[0];
  const getFrame = navigated.api.webNavigation.getFrame;
  navigated.api.webNavigation.getFrame = async (args) => ({
    ...(await getFrame(args)),
    documentId: "replacement-document",
  });
  const result = await navigated.bridge.handle(
    request(2, "control", {
      windowId: 7,
      tabId: 10,
      documentId: selected.window.tab.documentId,
      mediaId: selected.media.id,
      action: "pause",
    }),
  );
  assert.equal(result.error, "changed");
});

test("discovery revalidates inactive tab inventory and enforces tab bounds before injection", async () => {
  const changing = fixture();
  addInactivePlayer(changing);
  const execute = changing.api.scripting.executeScript;
  changing.api.scripting.executeScript = async (args) => {
    const result = await execute(args);
    if (args.target.tabId === 9) changing.windows[0].tabs.pop();
    return result;
  };
  assert.equal((await changing.bridge.handle(request())).error, "changed");
  const overflow = fixture();
  overflow.windows = [overflow.windows[0]];
  overflow.windows[0].tabs = Array.from({ length: 33 }, (_, i) => ({
    id: i + 100,
    active: i === 0,
    discarded: false,
    url: `https://site${i + 100}.test/watch`,
    title: "Synthetic",
  }));
  assert.equal((await overflow.bridge.handle(request())).error, "ambiguous");
  assert.equal(overflow.count, 0);
});

test("permission results must be explicitly true before discovering any tab", async () => {
  const f = fixture();
  f.api.permissions.contains = async () => "unknown";
  const result = await f.bridge.handle(request());
  assert.deepEqual(result.discovered, []);
  assert.equal(f.count, 0);
});

test("large inactive-tab metadata is bounded and overlong URLs are never injected", async () => {
  const f = fixture();
  addInactivePlayer(f);
  f.windows[0].tabs[0].title = "x".repeat(1_000_000);
  const execute = f.api.scripting.executeScript;
  f.api.scripting.executeScript = async (args) => {
    const result = await execute(args);
    // Changes outside the bounded title prefix are irrelevant to source identity.
    f.windows[0].tabs[0].title += "y";
    return result;
  };
  const result = await f.bridge.handle(request());
  assert.equal(result.status, "ok");
  assert.equal(result.discovered[0].window.tab.id, 10);
  const longURL = fixture();
  addInactivePlayer(longURL);
  longURL.windows[0].tabs[1].url = "https://site10.test/" + "x".repeat(1_000_000);
  const injected = [];
  const original = longURL.api.scripting.executeScript;
  longURL.api.scripting.executeScript = async (args) => {
    injected.push(args.target.tabId);
    return original(args);
  };
  const bounded = await longURL.bridge.handle(request());
  assert.equal(bounded.status, "ok");
  assert.ok(!injected.includes(10));
  assert.deepEqual(
    bounded.discovered.map((candidate) => candidate.window.tab.id),
    [9],
  );
});

test("minimized media stays scoped and never becomes a capture probe", async () => {
  const f = fixture();
  f.windows[0].state = "minimized";
  const found = await f.bridge.handle(request());
  assert.equal(found.status, "ok");
  assert.equal(found.discovered.length, 2);
  const selected = found.discovered.find((c) => c.window.id === 7);
  assert.ok(selected);
  const media = await f.bridge.handle(
    request(2, "media", {
      windowId: 7,
      tabId: selected.window.tab.id,
      documentId: selected.window.tab.documentId,
    }),
  );
  assert.equal(media.status, "ok");
  const controlled = await f.bridge.handle(
    request(3, "control", {
      windowId: 7,
      tabId: selected.window.tab.id,
      documentId: selected.window.tab.documentId,
      mediaId: media.media.id,
      action: "pause",
    }),
  );
  assert.equal(controlled.status, "ok");
  const probe = await f.bridge.handle(request(4, "probe", { windowId: 7 }));
  assert.equal(probe.error, "unavailable");
  f.windows[0].incognito = true;
  assert.equal(
    (
      await f.bridge.handle(
        request(5, "media", {
          windowId: 7,
          tabId: selected.window.tab.id,
          documentId: selected.window.tab.documentId,
        }),
      )
    ).error,
    "private",
  );
});
