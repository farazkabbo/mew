import test from "node:test";
import assert from "node:assert/strict";
import { createFrameReader } from "../src/frames.js";
const TOP = "a".repeat(32),
  MEDIA = "b".repeat(32),
  OTHER = "c".repeat(32);
function fixture() {
  let frames = [
    {
      frameId: 0,
      parentFrameId: -1,
      url: "https://course.example/lesson",
      documentId: "top-native",
      errorOccurred: false,
    },
    {
      frameId: 7,
      parentFrameId: 0,
      url: "https://player.example/video",
      documentId: "player-native",
      errorOccurred: false,
    },
  ];
  const grants = new Set(["https://course.example/*", "https://player.example/*"]);
  const media = new Map([[7, MEDIA]]);
  const scripts = [];
  let onExecute = () => {},
    token = 0;
  const api = {
    runtime: {},
    webNavigation: {
      getAllFrames: async () => structuredClone(frames),
      getFrame: async ({ frameId }) => structuredClone(frames.find((f) => f.frameId === frameId)),
    },
    permissions: { contains: async ({ origins }) => grants.has(origins[0]) },
    scripting: {
      executeScript: async ({ target, args }) => {
        const frame = target.documentIds
          ? frames.find((f) => f.documentId === target.documentIds[0])
          : frames.find((f) => f.frameId === target.frameIds[0]);
        assert.ok(frame);
        const command = args[0];
        scripts.push({ frame: frame.frameId, command });
        await onExecute(frame, command);
        return [
          {
            frameId: frame.frameId,
            ...(frame.documentId && { documentId: frame.documentId }),
            result: media.has(frame.frameId)
              ? {
                  documentId: command.documentId,
                  media: {
                    id: media.get(frame.frameId),
                    title: "Synthetic lesson",
                    playing: true,
                    artist: "",
                    positionSec: 12,
                    canNext: false,
                    canPrevious: false,
                    ...(command.operation === "artwork" && { artwork: null }),
                  },
                }
              : { error: "no_media" },
          },
        ];
      },
    },
  };
  const reader = createFrameReader(api, {
    profileId: "1".repeat(32),
    randomId: () => (++token).toString(16).padStart(32, "0"),
    mediaFunction() {},
    artworkFunction() {},
  });
  const before = {
    window: {
      id: 3,
      incognito: false,
      focused: true,
      tab: { id: 8, documentId: TOP, url: frames[0].url },
    },
    browserDocument: "top-native",
  };
  const call = (operation = "media", extra = {}) =>
    reader.read(before, { operation, documentId: TOP, ...extra });
  return {
    api,
    reader,
    before,
    call,
    scripts,
    grants,
    media,
    get frames() {
      return frames;
    },
    set frames(value) {
      frames = value;
    },
    set onExecute(value) {
      onExecute = value;
    },
  };
}
test("one permitted embedded player is mapped to its exact frame document while the wire keeps the top document", async () => {
  const f = fixture();
  const result = await f.call();
  assert.equal(result.value.documentId, TOP);
  assert.equal(result.value.media.id, MEDIA);
  assert.equal(result.frame.frameId, 7);
  assert.deepEqual(result.target.documentIds, ["player-native"]);
  const injected = f.scripts.find((s) => s.frame === 7).command;
  assert.equal(injected.allowEmbedded, true);
  assert.notEqual(injected.documentId, TOP);
  await f.call("control", { mediaId: MEDIA, action: "pause" });
  assert.equal(f.scripts.filter((s) => s.command.operation === "control").length, 1);
  assert.equal(f.scripts.at(-1).frame, 7);
  const art = await f.call("artwork", { mediaId: MEDIA });
  assert.equal(art.value.media.artwork, null);
  assert.equal(f.scripts.at(-1).frame, 7);
});
test("an ungranted embedded origin is never injected or implicitly requested", async () => {
  const f = fixture();
  f.grants.delete("https://player.example/*");
  await assert.rejects(f.call(), /no_media/);
  assert.ok(f.scripts.every((s) => s.frame === 0));
  assert.equal(f.api.permissions.request, undefined);
});
test("multiple permitted players are ambiguous and no control is submitted", async () => {
  const f = fixture();
  await f.call();
  f.media.set(0, OTHER);
  await assert.rejects(f.call("control", { mediaId: MEDIA, action: "pause" }), /ambiguous/);
  assert.ok(f.scripts.every((s) => s.command.operation === "media"));
});
test("control needs a prior exact frame mapping and rejects replaced frame documents", async () => {
  const f = fixture();
  await assert.rejects(f.call("control", { mediaId: MEDIA, action: "pause" }), /changed/);
  await f.call();
  f.frames[1].documentId = "replacement-native";
  await assert.rejects(f.call("control", { mediaId: MEDIA, action: "pause" }), /changed/);
  assert.ok(f.scripts.every((s) => s.command.operation === "media"));
});
test("permissions and subframe navigation are checked after asynchronous execution", async () => {
  const f = fixture();
  f.onExecute = async (frame) => {
    if (frame.frameId === 7) f.grants.delete("https://player.example/*");
  };
  await assert.rejects(f.call(), /permission_denied/);
  const changed = fixture();
  changed.onExecute = async (frame) => {
    if (frame.frameId === 7) changed.frames[1].url = "https://player.example/other";
  };
  await assert.rejects(changed.call(), /changed/);
});
test("Firefox frame targeting and fallback document tokens require explicit navigation invalidation", async () => {
  const f = fixture();
  f.api.runtime.getBrowserInfo = () => ({});
  delete f.frames[1].documentId;
  const first = await f.call();
  assert.deepEqual(first.target.frameIds, [7]);
  f.reader.invalidate(8);
  const next = await f.call();
  assert.notEqual(first.frame.documentId, next.frame.documentId);
  f.reader.invalidate(8);
  await assert.rejects(f.call("control", { mediaId: MEDIA, action: "pause" }), /changed/);
});
test("a new frame or newly granted candidate cannot join an in-flight selection unnoticed", async () => {
  const f = fixture();
  f.onExecute = async (frame) => {
    if (frame.frameId === 7)
      f.frames.push({
        frameId: 9,
        parentFrameId: 0,
        url: "https://player.example/new",
        documentId: "new",
        errorOccurred: false,
      });
  };
  await assert.rejects(f.call(), /changed/);
  const grant = fixture();
  grant.grants.delete("https://course.example/*");
  grant.onExecute = async () => grant.grants.add("https://course.example/*");
  await assert.rejects(grant.call(), /permission_denied/);
});
test("bounds and private-window context are rejected before page code", async () => {
  const f = fixture();
  f.before.window.incognito = true;
  await assert.rejects(f.call(), /private/);
  assert.equal(f.scripts.length, 0);
  const large = fixture();
  large.frames = Array.from({ length: 33 }, (_, frameId) => ({
    frameId,
    parentFrameId: frameId ? 0 : -1,
    url: `https://course.example/${frameId}`,
    documentId: `d-${frameId}`,
    errorOccurred: false,
  }));
  await assert.rejects(large.call(), /unavailable/);
  assert.equal(large.scripts.length, 0);
});
