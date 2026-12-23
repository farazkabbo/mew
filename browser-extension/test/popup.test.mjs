import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { embeddedOrigins } from "../src/frames.js";
const code = readFileSync(new URL("../src/popup.js", import.meta.url), "utf8").replace(
  /^import[^\n]+\n/,
  "",
);
const tick = () => new Promise((resolve) => setImmediate(resolve));
function fixture(privateWindow = false) {
  const node = () => ({
    dataset: {},
    children: [],
    listeners: {},
    addEventListener(name, fn) {
      this.listeners[name] = fn;
    },
    append(...children) {
      this.children.push(...children);
    },
    replaceChildren() {
      this.children = [];
    },
  });
  const ids = [
    "profile",
    "message",
    "connection",
    "website",
    "enable",
    "pair",
    "unpair",
    "embedded",
  ];
  const elements = new Map(ids.map((id) => [id, node()]));
  const requests = [],
    calls = [];
  const grants = new Set(["https://course.example/*"]);
  const tab = { id: 8, windowId: 3, url: "https://course.example/lesson" };
  const api = {
    runtime: {
      sendMessage: async (m) => {
        calls.push(m);
        return { profileId: "1".repeat(32), connected: true };
      },
    },
    tabs: { query: async () => [tab] },
    windows: { get: async () => ({ id: 3, incognito: privateWindow }) },
    webNavigation: {
      getAllFrames: async () => [
        { frameId: 0, url: tab.url, errorOccurred: false },
        { frameId: 7, url: "https://player.example/video?secret=not-shown", errorOccurred: false },
      ],
    },
    permissions: {
      contains: async ({ origins }) => grants.has(origins[0]),
      request: async (r) => {
        requests.push(r);
        grants.add(r.origins[0]);
        return true;
      },
    },
  };
  runInNewContext(code, {
    document: { getElementById: (id) => elements.get(id), createElement: node },
    globalThis: { browser: api },
    URL,
    embeddedOrigins,
  });
  return { elements, requests, calls, api, tab };
}
test("popup offers an explicit exact-origin embedded grant and reload instruction", async () => {
  const f = fixture();
  for (let i = 0; i < 8 && !f.elements.get("embedded").children.length; i++) await tick();
  const [row] = f.elements.get("embedded").children;
  assert.match(row.children[0].textContent, /^https:\/\/player.example/);
  assert.ok(!row.children[0].textContent.includes("secret"));
  assert.equal(f.requests.length, 0);
  await row.children[1].listeners.click();
  assert.deepEqual(Array.from(f.requests[0].origins), ["https://player.example/*"]);
  assert.ok(f.calls.some((call) => call.type === "refresh"));
  assert.match(f.elements.get("message").textContent, /Reload/);
});
test("private popup neither lists frames nor offers website grants", async () => {
  const f = fixture(true);
  await tick();
  await tick();
  assert.equal(f.elements.get("embedded").children.length, 0);
  assert.equal(f.elements.get("enable").disabled, true);
  assert.equal(f.requests.length, 0);
});
test("embedded permission choices deduplicate origins and exclude non-web or failed frames", async () => {
  const f = fixture();
  f.api.webNavigation.getAllFrames = async () => [
    { frameId: 7, url: "https://player.example/one", errorOccurred: false },
    { frameId: 8, url: "https://player.example/two", errorOccurred: false },
    { frameId: 9, url: "about:blank", errorOccurred: false },
    { frameId: 10, url: "https://failed.example", errorOccurred: true },
  ];
  const choices = await embeddedOrigins(f.api, f.tab, { id: 3, incognito: false });
  assert.equal(choices.length, 1);
  assert.equal(choices[0].origin, "https://player.example/*");
});
