import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { test } from "node:test";
import assert from "node:assert/strict";

const html = readFileSync(new URL("../shell/mac-screen-settings.html", import.meta.url), "utf8");
const code = readFileSync(new URL("../shell/mac-native-apps.js", import.meta.url), "utf8");
const tick = () => new Promise((resolve) => setImmediate(resolve));
const candidate = {
  controlSupported: true,
  pid: 42,
  launch: "100.25",
  bundleId: "com.example.editor",
  codeHash: "abcd",
  name: "<img src=x onerror=alert(1)>",
  publisher: "<script>publisher</script>",
};
const grant = {
  id: "opaque-grant",
  name: candidate.name,
  publisher: candidate.publisher,
  bundleId: candidate.bundleId,
  control: false,
};
const wire = (value) => JSON.parse(JSON.stringify(value));
function fixture(handler = async () => ({ grants: [] })) {
  function node(tag = "div") {
    return {
      tag,
      listeners: {},
      children: [],
      value: "",
      checked: false,
      disabled: false,
      set innerHTML(_) {
        throw new Error("HTML interpolation is forbidden");
      },
      addEventListener(name, fn) {
        this.listeners[name] = fn;
      },
      setAttribute(name, value) {
        this[name] = value;
      },
      append(...children) {
        this.children.push(...children);
      },
      replaceChildren() {
        this.children = [];
      },
    };
  }
  const elements = new Map([...html.matchAll(/\bid="([^"]+)"/g)].map(([, id]) => [id, node()]));
  const calls = [];
  runInNewContext(`const invoke = "existing settings global";\n${code}`, {
    document: { getElementById: (id) => elements.get(id), createElement: node },
    window: {
      __TAURI__: {
        core: {
          invoke: async (command, args) => {
            calls.push([command, wire(args)]);
            return handler(wire(args.request));
          },
        },
      },
    },
  });
  return {
    elements,
    calls,
    get: (suffix) => elements.get(`native-apps-${suffix}`),
    click: (suffix) => elements.get(`native-apps-${suffix}`).listeners.click(),
    choose(value) {
      const select = elements.get("native-apps-candidate");
      select.value = value;
      select.listeners.change();
    },
  };
}

test("startup loads only saved grants, displays safe text and defaults to no editing", async () => {
  const f = fixture(async () => ({ grants: [grant], candidates: [candidate] }));
  await tick();
  assert.deepEqual(f.calls, [["mac_native_apps", { request: { action: "status" } }]]);
  assert.equal(f.get("candidate").children.length, 1);
  assert.equal(f.get("approve").disabled, true);
  assert.equal(f.get("control").checked, false);
  const label = f.get("grants").children[0].children[0];
  assert.ok(label.textContent.includes(candidate.name));
  assert.ok(label.textContent.includes(candidate.publisher));
  assert.match(label.textContent, /Screen questions only/);
  assert.equal(label.children.length, 0);
  assert.match(html, /script src="mac-native-apps.js" defer/);
});

test("explicit list and approval send only selected native identity; selection clears editing", async () => {
  const f = fixture(async (request) => ({
    grants: request.action === "approve" ? [grant] : [],
    candidates: [candidate, { ...candidate, pid: 43 }],
  }));
  await tick();
  await f.click("list");
  assert.equal(
    f.get("candidate").children[1].textContent,
    `${candidate.name} · ${candidate.publisher}`,
  );
  f.choose("0");
  f.get("control").checked = true;
  f.choose("1");
  assert.equal(f.get("control").checked, false);
  f.choose("0");
  await f.click("approve");
  assert.deepEqual(f.calls.at(-1), [
    "mac_native_apps",
    {
      request: {
        action: "approve",
        candidate: { pid: 42, launch: "100.25", bundleId: candidate.bundleId, codeHash: "abcd" },
        control: false,
      },
    },
  ]);
  assert.equal(f.get("approve").disabled, true);
  await f.click("list");
  f.choose("0");
  f.get("control").checked = true;
  await f.click("approve");
  assert.equal(f.calls.at(-1)[1].request.control, true);
  assert.equal(f.get("control").checked, false);
});

test("Remove uses opaque saved identity and retired row callbacks cannot revoke again", async () => {
  const f = fixture(async (request) => ({
    grants: request.action === "remove" ? [] : [{ ...grant, control: true }],
  }));
  await tick();
  const row = f.get("grants").children[0];
  assert.match(row.children[0].textContent, /Screen questions and editing/);
  await row.children[1].listeners.click();
  assert.deepEqual(f.calls.at(-1)[1], { request: { action: "remove", id: grant.id } });
  assert.equal(f.get("grants").children.length, 0);
  await row.children[1].listeners.click();
  assert.equal(f.calls.length, 2);
});

test("old hosts and missing native bridge fail locally with retry", async () => {
  const f = fixture(async () => {
    throw new Error("unknown command");
  });
  await tick();
  assert.match(f.get("state").textContent, /other settings remain available/);
  assert.equal(f.get("list").disabled, false);
  assert.equal(f.get("approve").disabled, true);
  await f.click("list");
  assert.equal(f.calls.length, 2);
});

test("invalid response shapes never make approval available", async () => {
  for (const invalid of [
    null,
    {},
    { grants: [null] },
    { grants: [grant, grant] },
    { grants: [], candidates: null },
    { grants: [], candidates: [{ ...candidate, pid: "42" }] },
    { grants: [], candidates: [{ ...candidate, launch: 100 }] },
    { grants: [], candidates: [{ ...candidate, codeHash: "" }] },
    { grants: [], candidates: [{ ...candidate, publisher: null }] },
  ]) {
    const f = fixture(async (request) => (request.action === "status" ? { grants: [] } : invalid));
    await tick();
    await f.click("list");
    f.choose("0");
    await f.click("approve");
    assert.equal(f.get("approve").disabled, true);
    assert.equal(f.calls.length, 2);
    assert.match(f.get("state").textContent, /unavailable/);
  }
});

test("requests serialize and stale selection cannot restore a removed candidate", async () => {
  let finish;
  const f = fixture(async (request) => {
    if (request.action === "approve")
      return new Promise((resolve) => {
        finish = resolve;
      });
    return { grants: [], candidates: [candidate] };
  });
  await tick();
  await f.click("list");
  f.choose("0");
  const pending = f.click("approve");
  assert.equal(f.get("list").disabled, true);
  f.choose("0");
  await f.click("approve");
  await f.click("list");
  assert.equal(f.calls.length, 3);
  finish({ grants: [grant], candidates: [candidate] });
  await pending;
  assert.equal(f.get("candidate").children.length, 1);
  assert.equal(f.get("approve").disabled, true);
  await f.click("approve");
  assert.equal(f.calls.length, 3);
});

test("unknown producer cannot enable editing even if the checkbox is manipulated", async () => {
  const f = fixture(async (request) =>
    request.action === "list"
      ? { grants: [], candidates: [{ ...candidate, controlSupported: false }] }
      : { grants: [] },
  );
  await tick();
  await f.get("list").listeners.click();
  f.choose("0");
  assert.equal(f.get("control").disabled, true);
  f.get("control").checked = true;
  await f.get("approve").listeners.click();
  assert.equal(f.calls.at(-1)[1].request.control, false);
});
