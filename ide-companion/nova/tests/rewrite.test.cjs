const test = require("node:test");
const assert = require("node:assert/strict");
const core = require("../Neb.novaextension/Scripts/core");

test("rewrite sends one excerpt only after requesting it, requires positive consent and applies once", async () => {
  const id = "00000000-0000-4000-8000-000000000001";
  const previewId = "00000000-0000-4000-8000-000000000002";
  const challenge = "00000000-0000-4000-8000-000000000003";
  const sendChallenge = "00000000-0000-4000-8000-000000000004";
  const bodyChallenge = "00000000-0000-4000-8000-000000000005";
  const s = core.snapshot("pre 😀word post", 4, 10, 1);
  for (const fault of [
    "",
    "wrongNonce",
    "wrongSelection",
    "cancel",
    "changed",
    "late",
    "changedBeforeSend",
    "duplicateVerify",
    "changedBeforeBody",
  ]) {
    let typed = 0;
    let live = true;
    let now = 1000;
    const sent = [];
    const wire = {
      async write(message) {
        sent.push({ ...message });
      },
      async read() {
        const { ide, idePid, ...echo } = sent[0];
        if (sent.length === 1) {
          assert.equal(sent[0].type, "rewrite");
          assert.equal(Object.hasOwn(sent[0], "selection"), false);
          assert.equal(Object.hasOwn(sent[0], "source"), false);
          return { type: "selectionRequest", version: 1, request: previewId };
        }
        if (sent.length === 2) {
          assert.equal(sent[1].selection, "😀word");
          return {
            type: "arm",
            version: 1,
            request: fault === "wrongNonce" ? id : previewId,
            selection: fault === "wrongSelection" ? "other" : "😀word",
          };
        }
        if (sent.length === 3) {
          assert.deepEqual(sent[2], { type: "armed", version: 1, request: previewId });
          if (fault === "changed") live = false;
          if (fault === "late") now = 32000;
          if (fault === "cancel") return { type: "reject", version: 1, code: "changed" };
          return { type: "resume", version: 1, request: previewId, challenge };
        }
        if (sent.length === 4) {
          assert.deepEqual(sent[3], { type: "current", version: 1, request: challenge });
          if (fault === "changedBeforeSend") live = false;
          return { type: "verify", version: 1, request: previewId, challenge: sendChallenge };
        }
        if (sent.length === 5) {
          assert.deepEqual(sent[4], { type: "current", version: 1, request: sendChallenge });
          if (fault === "duplicateVerify")
            return { type: "verify", version: 1, request: previewId, challenge: sendChallenge };
          if (fault === "changedBeforeBody") live = false;
          return { type: "verify", version: 1, request: previewId, challenge: bodyChallenge };
        }
        if (sent.length === 6) {
          assert.deepEqual(sent[5], { type: "current", version: 1, request: bodyChallenge });
          return { ...echo, type: "offer", request: id, text: "clear", expiresAtUnixMs: 5000 };
        }
        return { ...sent[6], type: "commit", expiresAtUnixMs: 5000 };
      },
    };
    const rewrite = () =>
      core.rewrite(
        wire,
        s,
        42,
        {
          current: () => live,
          apply: async (text) => {
            assert.equal(text, "clear");
            typed++;
            return true;
          },
        },
        { uuid: () => id, now: () => now },
      );
    if (fault) await assert.rejects(rewrite);
    else assert.equal(await rewrite(), true);
    assert.equal(typed, fault ? 0 : 1);
    if (fault && !["changedBeforeSend", "duplicateVerify", "changedBeforeBody"].includes(fault))
      assert.equal(
        sent.some((m) => m.type === "current"),
        false,
      );
    if (fault === "changedBeforeSend")
      assert.equal(
        sent.some((m) => m.request === sendChallenge),
        false,
      );
    if (fault === "changedBeforeBody")
      assert.equal(
        sent.some((m) => m.request === bodyChallenge),
        false,
      );
  }
});
