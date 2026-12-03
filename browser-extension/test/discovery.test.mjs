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

test("minimized windows do not hide a visible permitted player, and state changes invalidate discovery", async () => {
  const f = fixture();
  f.windows[0].state = "minimized";
  f.windows[1].state = "normal";
  const result = await f.bridge.handle(request());
  assert.equal(result.status, "ok");
  assert.deepEqual(
    result.discovered.map((c) => c.window.id),
    [8],
  );
  assert.equal(f.count, 1);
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
