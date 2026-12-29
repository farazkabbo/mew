import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { test } from "node:test";
import assert from "node:assert/strict";
const html = readFileSync(new URL("../shell/mac-screen-settings.html", import.meta.url), "utf8");
const code = readFileSync(new URL("../shell/mac-settings-navigation.js", import.meta.url), "utf8");
const tick = () => new Promise((resolve) => setImmediate(resolve));
function fixture({ initial, saved, invoke = async () => {} } = {}) {
  const nodes = new Map(
    [...html.matchAll(/\bid="([^"]+)"/g)].map(([, id]) => [
      id,
      {
        listeners: {},
        attributes: {},
        hidden: false,
        addEventListener(type, listener) {
          this.listeners[type] = listener;
        },
        setAttribute(name, value) {
          this.attributes[name] = value;
        },
        focus() {
          this.focused = true;
        },
        getBoundingClientRect() {
          return { left: 200, top: 0, width: 640, height: 700 };
        },
      },
    ]),
  );
  const groups = [...html.matchAll(/data-mac-page="([^"]+)"/g)].map(([, page]) => ({
    dataset: { macPage: page },
    hidden: false,
  }));
  const calls = [],
    listeners = {},
    observers = [];
  const storage = new Map([["neb.mac.settings.page", saved]]);
  runInNewContext(code, {
    document: {
      getElementById: (id) => nodes.get(id),
      querySelectorAll: () => groups,
      body: { classList: { toggle() {} } },
    },
    window: {
      __NEB_OPEN_PAGE__: initial,
      __TAURI__: {
        core: {
          invoke: async (command, args) => {
            calls.push({ command, args });
            return invoke(args);
          },
        },
      },
      addEventListener: (name, listener) => {
        listeners[name] = listener;
      },
    },
    localStorage: {
      getItem: (key) => storage.get(key),
      setItem: (key, value) => storage.set(key, value),
    },
    ResizeObserver: class {
      constructor(callback) {
        observers.push(callback);
      }
      observe() {}
    },
  });
  return { nodes, groups, calls, listeners, observers };
}
test("local settings are grouped, restore only known pages and hide the account child", async () => {
  const f = fixture({ saved: "acc-not-a-page" });
  await tick();
  assert.equal(f.nodes.get("tab-start").attributes["aria-selected"], "true");
  assert.equal(f.calls.at(-1).command, "mac_settings_account_view");
  assert.equal(f.calls.at(-1).args.section, null);
  await f.nodes.get("tab-privacy").listeners.click();
  assert.ok(f.groups.filter((g) => g.dataset.macPage === "privacy").every((g) => !g.hidden));
  assert.ok(f.groups.filter((g) => g.dataset.macPage === "helpers").every((g) => g.hidden));
  assert.equal(f.nodes.get("local-settings").hidden, false);
});
test("account navigation sends fixed section and viewport only, without changing local settings", async () => {
  const f = fixture({ initial: "acc-voice" });
  await tick();
  const call = f.calls.at(-1);
  assert.equal(call.args.section, "voice");
  assert.equal(call.args.navigate, true);
  assert.equal(
    JSON.stringify(call.args.frame),
    JSON.stringify({ x: 200, y: 0, width: 640, height: 700 }),
  );
  assert.equal(f.nodes.get("local-settings").hidden, true);
  assert.ok(f.calls.every((c) => c.command === "mac_settings_account_view"));
  const count = f.calls.length;
  f.listeners["screen-coach:page"]({ detail: "acc-voice');alert(1)" });
  await tick();
  assert.equal(f.calls.length, count);
  f.listeners["screen-coach:page"]({ detail: "helpers" });
  await tick();
  assert.equal(f.calls.at(-1).args.section, null);
});
test("quick page changes finish by hiding the child rather than replaying an obsolete account click", async () => {
  let release;
  const f = fixture({
    invoke: (args) =>
      args.section === "voice"
        ? new Promise((resolve) => {
            release = resolve;
          })
        : Promise.resolve(),
  });
  await tick();
  const account = f.nodes.get("tab-acc-voice").listeners.click();
  await tick();
  const local = f.nodes.get("tab-start").listeners.click();
  release();
  await account;
  await local;
  assert.equal(f.calls.at(-1).args.section, null);
  assert.equal(f.nodes.get("local-settings").hidden, false);
});
test("sidebar keyboard navigation and resize preserve the selected account section", async () => {
  const f = fixture();
  await tick();
  let prevented = false;
  f.nodes.get("tab-start").listeners.keydown({
    key: "End",
    preventDefault() {
      prevented = true;
    },
  });
  await tick();
  assert.equal(prevented, true);
  assert.equal(f.nodes.get("tab-acc-about").focused, true);
  f.listeners.resize();
  await tick();
  assert.equal(f.calls.at(-1).args.section, "about");
  assert.equal(
    f.calls.at(-1).args.navigate,
    false,
    "resizing must not reload the account document",
  );
});
test("returning to an account tab explicitly navigates even if its old document is still committed", async () => {
  const f = fixture({ initial: "acc-about" });
  await tick();
  await f.nodes.get("tab-acc-devices").listeners.click();
  await f.nodes.get("tab-acc-about").listeners.click();
  assert.deepEqual(
    f.calls.map(({ args }) => [args.section, args.navigate]),
    [
      ["about", true],
      ["devices", true],
      ["about", true],
    ],
  );
});
test("content resize repositions the account child even without a window resize event", async () => {
  const f = fixture({ initial: "acc-about" });
  await tick();
  const before = f.calls.length;
  assert.equal(f.observers.length, 1);
  f.observers[0]();
  await tick();
  assert.equal(f.calls.length, before + 1);
  assert.equal(f.calls.at(-1).args.navigate, false);
  assert.equal(f.calls.at(-1).args.section, "about");
});
