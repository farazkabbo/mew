const test = require("node:test");
const assert = require("node:assert/strict");
const crypto = require("node:crypto");
const core = require("../Neb.novaextension/Scripts/core.js");

test("revision matches UTF-8 SHA256, including Unicode and multiple blocks", () => {
  for (const text of ["", "abc", 'let 😀 = "é";\r\n', "x".repeat(1000)]) {
    assert.equal(core.digest(text), crypto.createHash("sha256").update(text).digest("hex"));
  }
});

test("source snapshots refuse invalid indices, Unicode splits and oversized documents", () => {
  assert.doesNotThrow(() => core.snapshot("a😀b", 1, 3, 0));
  for (const range of [
    [-1, 1],
    [2, 3],
    [1, 2],
    [4, 5],
    [3, 1],
  ]) {
    assert.throws(() => core.snapshot("a😀b", ...range, 0));
  }
  assert.throws(() => core.snapshot("\ud800", 0, 0, 0));
  assert.throws(() => core.snapshot("x".repeat(4000001), 0, 0, 0));
});

test("transaction requires complete exact offer/commit and performs one atomic mutation", async () => {
  const s = core.snapshot("a😀b\r\n", 1, 3, 7);
  const sent = [];
  let applied = 0;
  const ids = ["00000000-0000-4000-8000-000000000001", "00000000-0000-4000-8000-000000000002"];
  const request = "00000000-0000-4000-8000-000000000003";
  let now = 1000;
  const io = {
    write: async (m) => sent.push(m),
    read: async () => {
      const hello = sent[0];
      const { ide, idePid, ...echo } = hello;
      if (sent.length === 1)
        return { ...echo, type: "offer", request, text: "new 😀", expiresAtUnixMs: 5000 };
      return { ...sent[1], type: "commit", expiresAtUnixMs: 5000 };
    },
  };
  assert.equal(
    await core.transact(
      io,
      s,
      123,
      {
        current: () => true,
        apply: async (text) => {
          assert.equal(text, "new 😀");
          applied++;
          return true;
        },
      },
      { uuid: () => ids.shift(), now: () => now },
    ),
    true,
  );
  assert.equal(applied, 1);
  assert.deepEqual(
    sent.map((m) => m.type),
    ["hello", "ready", "result"],
  );
  assert.equal(sent[0].ide, "nova");
  assert.equal(sent[2].status, "applied");
  assert.equal(Object.hasOwn(sent[0], "source"), false);
  assert.equal(Object.hasOwn(sent[0], "path"), false);
});

test("malformed, expired, stale, cancelled and changed requests never mutate", async () => {
  for (const fault of [
    "extra",
    "revision",
    "range",
    "request",
    "expiry",
    "unicode",
    "control",
    "cancel",
    "clock",
    "wrongCommit",
    "lateCommit",
  ]) {
    const sent = [];
    let changes = 0,
      time = 1000,
      live = true;
    const s = core.snapshot("abc", 1, 2, 1);
    const id = "00000000-0000-4000-8000-000000000001";
    const io = {
      write: async (m) => sent.push(m),
      read: async () => {
        const { ide, idePid, ...echo } = sent[0];
        const offer = { ...echo, type: "offer", request: id, text: "safe", expiresAtUnixMs: 5000 };
        if (sent.length === 1) {
          if (fault === "extra") offer.extra = "no";
          if (fault === "revision") offer.revision = "b".repeat(64);
          if (fault === "range") offer.end = 3;
          if (fault === "request") offer.request = "bad";
          if (fault === "expiry") offer.expiresAtUnixMs = 1000;
          if (fault === "unicode") offer.text = "\ud800";
          if (fault === "control") offer.text = "\u001b";
          if (fault === "cancel") live = false;
          if (fault === "clock") time = 999;
          return offer;
        }
        if (fault === "lateCommit") time = 6000;
        return {
          ...sent[1],
          type: fault === "wrongCommit" ? "offer" : "commit",
          expiresAtUnixMs: 5000,
        };
      },
    };
    await assert.rejects(
      core.transact(
        io,
        s,
        123,
        {
          current: () => live,
          apply: async () => {
            changes++;
            return true;
          },
        },
        { uuid: () => id, now: () => time },
      ),
    );
    assert.equal(changes, 0, fault);
  }
});

test("host prelude is narrow and contains a positive native-derived pid", () => {
  assert.equal(core.host({ type: "host", version: 1, idePid: 123 }), 123);
  for (const value of [
    { type: "host", version: 1, idePid: 0 },
    { type: "host", version: 1, idePid: 1, path: "/" },
    { type: "host", version: 2, idePid: 1 },
  ])
    assert.throws(() => core.host(value));
});
