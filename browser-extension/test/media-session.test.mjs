import test from "node:test";
import assert from "node:assert/strict";
import vm from "node:vm";
import { webcrypto } from "node:crypto";
import { installMediaActions, sessionMedia } from "../src/media-session.js";
import { syncMediaActionHooks } from "../src/media-session-grants.js";
const documentId = "a".repeat(32);
async function sourceKey(source) {
  return Buffer.from(
    await webcrypto.subtle.digest(
      "SHA-256",
      new TextEncoder().encode(`${documentId}:${source}:${JSON.stringify(["", "", "", ""])}`),
    ),
  )
    .toString("hex")
    .slice(0, 32);
}
function frame() {
  class Session {
    setActionHandler(action, handler) {
      if (!(this instanceof Session) || (handler !== null && typeof handler !== "function"))
        throw new TypeError();
      this.calls = (this.calls ?? 0) + 1;
    }
  }
  class Media {}
  const element = Object.assign(new Media(), {
    currentSrc: "https://example.com/one",
    srcObject: null,
    isConnected: true,
    readyState: 4,
    ended: false,
    paused: false,
  });
  const session = new Session();
  const context = {
    MediaSession: Session,
    HTMLMediaElement: Media,
    navigator: { mediaSession: session },
    document: { querySelectorAll: () => [element] },
    crypto: webcrypto,
    TextEncoder,
    Uint8Array,
  };
  vm.createContext(context);
  const call = (fn, args) =>
    vm.runInContext(`(${fn.toString()})(${JSON.stringify(args)})`, context);
  call(installMediaActions);
  return { context, element, session, Session, call };
}
test("fixed action recorder observes successful active-session handlers and preserves removal", async () => {
  const f = frame();
  let next = 0;
  f.session.setActionHandler("nexttrack", ({ action }) => {
    assert.equal(action, "nexttrack");
    next++;
  });
  const key = await sourceKey(f.element.currentSrc);
  const probe = await f.call(sessionMedia, { operation: "probe", documentId, sourceKey: key });
  assert.equal(probe.canNext, true);
  assert.equal(probe.canPrevious, false);
  assert.equal(f.session.calls, 1);
  assert.equal(
    (
      await f.call(sessionMedia, {
        operation: "control",
        documentId,
        sourceKey: key,
        sessionId: probe.sessionId,
        action: "next",
      })
    ).submitted,
    true,
  );
  assert.equal(next, 1);
  f.session.setActionHandler("nexttrack", null);
  assert.equal(
    (await f.call(sessionMedia, { operation: "probe", documentId, sourceKey: key })).canNext,
    false,
  );
  assert.equal(
    (
      await f.call(sessionMedia, {
        operation: "control",
        documentId,
        sourceKey: key,
        sessionId: probe.sessionId,
        action: "next",
      })
    ).error,
    "unsupported",
  );
  assert.equal(next, 1);
});
test("unrelated sessions, failed native registration and replaced hooks cannot invent capabilities", async () => {
  const f = frame();
  const other = new f.Session();
  other.setActionHandler("nexttrack", () => {});
  assert.throws(() => f.session.setActionHandler("nexttrack", 3));
  const key = await sourceKey(f.element.currentSrc);
  assert.equal(
    (await f.call(sessionMedia, { operation: "probe", documentId, sourceKey: key })).canNext,
    false,
  );
  f.session.setActionHandler("nexttrack", () => {});
  f.Session.prototype.setActionHandler = function () {};
  assert.equal(
    (await f.call(sessionMedia, { operation: "probe", documentId, sourceKey: key })).canNext,
    false,
  );
});
test("changed player source and replaced document action sessions refuse old controls", async () => {
  const f = frame();
  let calls = 0;
  f.session.setActionHandler("nexttrack", () => calls++);
  const key = await sourceKey(f.element.currentSrc);
  const probe = await f.call(sessionMedia, { operation: "probe", documentId, sourceKey: key });
  f.element.currentSrc = "https://example.com/two";
  assert.equal(
    (
      await f.call(sessionMedia, {
        operation: "control",
        documentId,
        sourceKey: key,
        sessionId: probe.sessionId,
        action: "next",
      })
    ).error,
    "changed",
  );
  f.element.currentSrc = "https://example.com/one";
  assert.equal(
    (
      await f.call(sessionMedia, {
        operation: "control",
        documentId,
        sourceKey: key,
        sessionId: "f".repeat(32),
        action: "next",
      })
    ).error,
    "changed",
  );
  assert.equal(calls, 0);
});
test("action hooks install only on explicitly granted exact origins and revoke without touching other scripts", async () => {
  let origins = ["https://example.com/*", "https://*.bad.example/*", "<all_urls>"];
  let registered = [{ id: "another-feature", matches: ["https://other.example/*"] }];
  const removed = [],
    added = [];
  const api = {
    permissions: { getAll: async () => ({ origins }) },
    scripting: {
      getRegisteredContentScripts: async () => registered,
      unregisterContentScripts: async ({ ids }) => {
        removed.push(ids);
        registered = registered.filter((s) => !ids.includes(s.id));
      },
      registerContentScripts: async (scripts) => {
        added.push(scripts);
        registered.push(...scripts);
      },
    },
  };
  assert.equal(await syncMediaActionHooks(api), true);
  assert.equal(added.length, 1);
  assert.deepEqual(added[0][0].matches, ["https://example.com/*"]);
  assert.equal(added[0][0].world, "MAIN");
  assert.equal(added[0][0].runAt, "document_start");
  await syncMediaActionHooks(api);
  assert.equal(added.length, 1);
  origins = [];
  await syncMediaActionHooks(api);
  assert.equal(removed.length, 1);
  assert.equal(registered[0].id, "another-feature");
  assert.equal(await syncMediaActionHooks({ permissions: {}, scripting: {} }), false);
});

test("overlapping hook refreshes finish with the latest permission snapshot", async () => {
  let origins = ["https://first.example/*"],
    releaseFirst,
    calls = 0;
  let registered = [];
  const api = {
    permissions: {
      getAll: () => {
        calls++;
        if (calls === 1)
          return new Promise((resolve) => {
            releaseFirst = () => resolve({ origins: ["https://first.example/*"] });
          });
        return Promise.resolve({ origins: [...origins] });
      },
    },
    scripting: {
      getRegisteredContentScripts: async () => structuredClone(registered),
      unregisterContentScripts: async ({ ids }) => {
        registered = registered.filter((script) => !ids.includes(script.id));
      },
      registerContentScripts: async (scripts) => {
        registered.push(...structuredClone(scripts));
      },
    },
  };
  const first = syncMediaActionHooks(api);
  while (!releaseFirst) await new Promise(setImmediate);
  origins = ["https://first.example/*", "https://second.example/*"];
  const second = syncMediaActionHooks(api);
  await new Promise(setImmediate);
  releaseFirst();
  assert.deepEqual(await Promise.all([first, second]), [true, true]);
  assert.deepEqual(registered.flatMap((script) => script.matches).sort(), origins.sort());
});

test("an expired native control deadline cannot invoke a registered MAIN action", async () => {
  const f = frame();
  let next = 0;
  f.session.setActionHandler("nexttrack", () => next++);
  const key = await sourceKey(f.element.currentSrc);
  const probe = await f.call(sessionMedia, { operation: "probe", documentId, sourceKey: key });
  const result = await f.call(sessionMedia, {
    operation: "control",
    documentId,
    sourceKey: key,
    sessionId: probe.sessionId,
    action: "next",
    deadlineUnixMs: Date.now() - 1,
  });
  assert.equal(result.error, "changed");
  assert.equal(next, 0);
});
