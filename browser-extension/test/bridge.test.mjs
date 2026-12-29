import test from "node:test";
import assert from "node:assert/strict";
import { createBridge } from "../src/bridge.js";
const id = "a".repeat(32);
let requestCounter = 0;
const request = (operation = "probe", extra = {}) => ({
  type: "request",
  version: 1,
  profileId: id,
  sequence: requestCounter + 1,
  nonce: (++requestCounter).toString(16).padStart(32, "0"),
  generation: 1,
  operation,
  ...extra,
});
function fixture() {
  let window = {
    id: 7,
    type: "normal",
    focused: true,
    incognito: false,
    left: -1200,
    top: 0,
    width: 1000,
    height: 800,
    tabs: [{ id: 9, active: true, url: "https://example.com/watch", title: "Lecture" }],
  };
  let allowed = true,
    document = "native-document-1",
    executeCount = 0,
    controlCount = 0;
  const api = {
    runtime: { id: "extension", getURL: (p) => `chrome-extension://extension/${p}` },
    windows: {
      getLastFocused: async () => structuredClone(window),
      get: async () => structuredClone(window),
    },
    webNavigation: {
      getFrame: async () => ({
        url: window.tabs[0].url,
        documentId: document,
        parentFrameId: -1,
        errorOccurred: false,
      }),
    },
    permissions: { contains: async () => allowed },
    scripting: {
      executeScript: async ({ args }) => {
        executeCount++;
        if (args[0].operation === "control") controlCount++;
        return [
          {
            frameId: 0,
            documentId: document,
            result: {
              documentId: args[0].documentId,
              media: {
                id,
                title: "Lecture",
                artist: "",
                playing: true,
                positionSec: 4,
                canNext: false,
                canPrevious: false,
              },
            },
          },
        ];
      },
    },
  };
  let identityCounter = 0;
  const bridge = createBridge(api, {
    profileId: id,
    randomId: () => (++identityCounter).toString(16).padStart(32, "0"),
  });
  return {
    bridge,
    api,
    get window() {
      return window;
    },
    set window(w) {
      window = w;
    },
    set allowed(v) {
      allowed = v;
    },
    set document(v) {
      document = v;
    },
    get executes() {
      return executeCount;
    },
    get controls() {
      return controlCount;
    },
  };
}
test("unpaired bridge never queries or runs webpage code", async () => {
  const f = fixture();
  const r = await f.bridge.handle(request());
  assert.equal(r.error, "unpaired");
  assert.equal(f.executes, 0);
});
test("probe requires explicit normal focused finite browser window", async () => {
  for (const patch of [
    { incognito: true },
    { incognito: undefined },
    { focused: false },
    { width: NaN },
    { left: Infinity },
  ]) {
    const f = fixture();
    f.bridge.setPaired(true);
    Object.assign(f.window, patch);
    const r = await f.bridge.handle(request());
    assert.ok(r.error);
    assert.equal(f.executes, 0);
  }
});
test("normal probe needs no host permission or script execution", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  f.allowed = false;
  const r = await f.bridge.handle(request());
  assert.equal(r.window.incognito, false);
  assert.equal(r.window.left, -1200);
  assert.equal(r.window.tab.documentId.length, 32);
  assert.equal(f.executes, 0);
});
test("media refuses missing website grant; control requires exact identity", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  const p = await f.bridge.handle(request());
  f.allowed = false;
  const r = await f.bridge.handle(
    request("media", { windowId: 7, tabId: 9, documentId: p.window.tab.documentId }),
  );
  assert.equal(r.error, "permission_denied");
  const bad = await f.bridge.handle(
    request("control", { windowId: 7, tabId: 9, documentId: id, mediaId: id, action: "play" }),
  );
  assert.ok(bad.error);
  assert.equal(f.controls, 0);
});
test("navigation during deferred permission check refuses injection", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  const p = await f.bridge.handle(request());
  let resolve;
  f.api.permissions.contains = () => new Promise((r) => (resolve = r));
  const pending = f.bridge.handle(
    request("media", { windowId: 7, tabId: 9, documentId: p.window.tab.documentId }),
  );
  await new Promise(setImmediate);
  f.document = "native-document-2";
  f.bridge.invalidate(9);
  resolve(true);
  assert.equal((await pending).error, "changed");
  assert.equal(f.executes, 0);
});
test("revocation and replacement after script result discard metadata", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  const p = await f.bridge.handle(request());
  f.api.scripting.executeScript = async ({ args }) => {
    f.allowed = false;
    f.bridge.revoke();
    return [
      { frameId: 0, documentId: "native-document-1", result: { documentId: args[0].documentId } },
    ];
  };
  const result = await f.bridge.handle(
    request("media", { windowId: 7, tabId: 9, documentId: p.window.tab.documentId }),
  );
  assert.ok(result.error);
  assert.equal(result.media, undefined);
});
test("strict request shape prevents arbitrary actions and payloads", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  for (const extra of [
    { operation: "eval" },
    { script: "alert(1)" },
    { nonce: "x" },
    { generation: 0 },
    { action: "delete" },
  ]) {
    assert.equal((await f.bridge.handle({ ...request(), ...extra })).error, "invalid_request");
  }
  assert.equal(f.executes, 0);
});
test("foreign profile and stale native sequence/generation cannot use this profile", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  const first = request();
  await f.bridge.handle(first);
  assert.equal(
    (await f.bridge.handle({ ...request(), profileId: "c".repeat(32) })).error,
    "unpaired",
  );
  assert.equal(
    (await f.bridge.handle({ ...request(), sequence: first.sequence })).error,
    "changed",
  );
  assert.equal((await f.bridge.handle({ ...request(), generation: 0 })).error, "invalid_request");
  f.bridge.reset();
  assert.equal((await f.bridge.handle({ ...request(), sequence: 1 })).status, "ok");
});
test("top-frame browser-document injection target and returned frame identity must agree", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  const p = await f.bridge.handle(request());
  f.api.scripting.executeScript = async (injection) => {
    assert.deepEqual(injection.target, { tabId: 9, documentIds: ["native-document-1"] });
    return [
      {
        frameId: 4,
        documentId: "native-document-1",
        result: { documentId: p.window.tab.documentId },
      },
    ];
  };
  assert.equal(
    (
      await f.bridge.handle(
        request("media", { windowId: 7, tabId: 9, documentId: p.window.tab.documentId }),
      )
    ).error,
    "changed",
  );
});
test("missing Firefox document IDs use navigation-scoped identities and never guess a replacement", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  let n = 0;
  f.api.runtime.getBrowserInfo = async () => ({ name: "Firefox" });
  f.api.webNavigation.getFrame = async () => ({
    url: f.window.tabs[0].url,
    parentFrameId: -1,
    errorOccurred: false,
  });
  const p = await f.bridge.handle(request());
  f.api.scripting.executeScript = async ({ target, args }) => {
    assert.deepEqual(target, { tabId: 9, frameIds: [0] });
    n++;
    return [
      {
        frameId: 0,
        result: {
          documentId: args[0].documentId,
          media: {
            id,
            title: "Lecture",
            artist: "",
            playing: true,
            positionSec: 4,
            canNext: false,
            canPrevious: false,
          },
        },
      },
    ];
  };
  const good = await f.bridge.handle(
    request("media", { windowId: 7, tabId: 9, documentId: p.window.tab.documentId }),
  );
  assert.equal(good.status, "ok");
  f.bridge.invalidate(9);
  const stale = await f.bridge.handle(
    request("media", { windowId: 7, tabId: 9, documentId: p.window.tab.documentId }),
  );
  assert.equal(stale.error, "changed");
  assert.equal(n, 1);
});

test("explicit native-mapped window can remain unfocused; discovery cannot", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  f.window.focused = false;
  assert.equal((await f.bridge.handle(request())).error, "unfocused");
  const p = await f.bridge.handle(request("probe", { windowId: 7 }));
  assert.equal(p.status, "ok");
  assert.equal(p.window.focused, false);
  const m = await f.bridge.handle(
    request("media", { windowId: 7, tabId: 9, documentId: p.window.tab.documentId }),
  );
  assert.equal(m.status, "ok");
});

test("artwork stays exact-player scoped and cannot add image payloads to ordinary media", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  const original = f.api.scripting.executeScript;
  let artworkCalls = 0;
  f.api.scripting.executeScript = async (args) => {
    const result = await original(args);
    if (args.args[0].operation === "artwork") {
      artworkCalls++;
      result[0].result.media.artwork = "data:image/jpeg;base64,/9j/2Q==";
    }
    return result;
  };
  const p = await f.bridge.handle(request());
  const scope = { windowId: 7, tabId: 9, documentId: p.window.tab.documentId };
  const m = await f.bridge.handle(request("media", scope));
  assert.equal(m.media.artwork, undefined);
  const a = await f.bridge.handle(request("artwork", { ...scope, mediaId: m.media.id }));
  assert.equal(a.status, "ok");
  assert.match(a.media.artwork, /^data:image\/jpeg/);
  assert.equal(
    (await f.bridge.handle(request("artwork", { ...scope, mediaId: "e".repeat(32) }))).error,
    "changed",
  );
  assert.equal(artworkCalls, 1);
});
test("MediaSession skip capabilities execute once and return changed for refresh rather than replay", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  const original = f.api.scripting.executeScript;
  let submitted = 0;
  f.api.scripting.executeScript = async (args) => {
    if (args.world === "MAIN") {
      const command = args.args[0];
      if (command.operation === "control") submitted++;
      return [
        {
          frameId: 0,
          documentId: "native-document-1",
          result:
            command.operation === "probe"
              ? {
                  sourceKey: "b".repeat(32),
                  sessionId: "c".repeat(32),
                  canNext: true,
                  canPrevious: false,
                }
              : { submitted: true },
        },
      ];
    }
    const result = await original(args);
    result[0].result.sourceKey = "b".repeat(32);
    return result;
  };
  const p = await f.bridge.handle(request());
  const scope = { windowId: 7, tabId: 9, documentId: p.window.tab.documentId };
  const m = await f.bridge.handle(request("media", scope));
  assert.equal(m.media.canNext, true);
  const result = await f.bridge.handle(
    request("control", { ...scope, mediaId: m.media.id, action: "next" }),
  );
  assert.equal(result.error, "changed");
  assert.equal(submitted, 1);
  f.allowed = false;
  assert.equal(
    (await f.bridge.handle(request("control", { ...scope, mediaId: m.media.id, action: "next" })))
      .error,
    "permission_denied",
  );
  assert.equal(submitted, 1);
});

test("an unavailable optional MAIN probe preserves isolated playback and never submits skip", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  const isolated = f.api.scripting.executeScript;
  let skipped = 0;
  f.api.scripting.executeScript = async (args) => {
    if (args.world === "MAIN") {
      if (args.args[0].operation === "control") skipped++;
      throw new Error("Optional MAIN execution is unavailable");
    }
    const result = await isolated(args);
    result[0].result.sourceKey = "b".repeat(32);
    return result;
  };
  const proof = await f.bridge.handle(request());
  const scope = { windowId: 7, tabId: 9, documentId: proof.window.tab.documentId };
  const media = await f.bridge.handle(request("media", scope));
  assert.equal(media.status, "ok");
  assert.equal(media.media.canNext, false);
  assert.equal(media.media.canPrevious, false);
  const control = await f.bridge.handle(
    request("control", { ...scope, mediaId: media.media.id, action: "next" }),
  );
  assert.ok(["unsupported", "changed"].includes(control.error));
  assert.equal(skipped, 0);
});

test("a rejected MAIN control is never retried after a verified capability probe", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  const isolated = f.api.scripting.executeScript;
  let submitted = 0;
  f.api.scripting.executeScript = async (args) => {
    if (args.world === "MAIN") {
      if (args.args[0].operation === "control") {
        submitted++;
        throw new Error("Callback may already have executed");
      }
      return [
        {
          frameId: 0,
          documentId: "native-document-1",
          result: {
            sourceKey: "b".repeat(32),
            sessionId: "c".repeat(32),
            canNext: true,
            canPrevious: false,
          },
        },
      ];
    }
    const result = await isolated(args);
    result[0].result.sourceKey = "b".repeat(32);
    return result;
  };
  const proof = await f.bridge.handle(request());
  const scope = { windowId: 7, tabId: 9, documentId: proof.window.tab.documentId };
  const media = await f.bridge.handle(request("media", scope));
  assert.equal(media.media.canNext, true);
  const control = await f.bridge.handle(
    request("control", { ...scope, mediaId: media.media.id, action: "next" }),
  );
  assert.equal(control.error, "unsupported");
  assert.equal(submitted, 1);
});

test("optional MAIN probe fallback still rejects a permission revoked during injection", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  const isolated = f.api.scripting.executeScript;
  f.api.scripting.executeScript = async (args) => {
    if (args.world === "MAIN") {
      f.allowed = false;
      throw new Error("Optional probe unavailable");
    }
    const result = await isolated(args);
    result[0].result.sourceKey = "b".repeat(32);
    return result;
  };
  const proof = await f.bridge.handle(request());
  const media = await f.bridge.handle(
    request("media", { windowId: 7, tabId: 9, documentId: proof.window.tab.documentId }),
  );
  assert.equal(media.status, "error");
  assert.equal(media.error, "changed");
});

test("a native deadline expiring during a browser API prevents late control injection", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  const proof = await f.bridge.handle(request());
  const scope = { windowId: 7, tabId: 9, documentId: proof.window.tab.documentId };
  const media = await f.bridge.handle(request("media", scope));
  let release;
  f.api.windows.get = () =>
    new Promise((resolve) => {
      release = resolve;
    });
  const pending = f.bridge.handle(
    request("control", { ...scope, mediaId: media.media.id, action: "pause" }),
    { deadlineUnixMs: Date.now() + 20 },
  );
  await new Promise((resolve) => setTimeout(resolve, 30));
  release(structuredClone(f.window));
  const result = await pending;
  assert.equal(result.error, "changed");
  assert.equal(f.controls, 0);
});

test("a live native control deadline is carried into the exact serialized mutation", async () => {
  const f = fixture();
  f.bridge.setPaired(true);
  const proof = await f.bridge.handle(request());
  const scope = { windowId: 7, tabId: 9, documentId: proof.window.tab.documentId };
  const media = await f.bridge.handle(request("media", scope));
  const original = f.api.scripting.executeScript;
  let forwarded;
  f.api.scripting.executeScript = async (args) => {
    if (args.args[0].operation === "control") forwarded = args.args[0].deadlineUnixMs;
    return original(args);
  };
  const deadlineUnixMs = Date.now() + 1000;
  const result = await f.bridge.handle(
    request("control", { ...scope, mediaId: media.media.id, action: "pause" }),
    { deadlineUnixMs },
  );
  assert.equal(result.status, "ok");
  assert.equal(forwarded, deadlineUnixMs);
});
