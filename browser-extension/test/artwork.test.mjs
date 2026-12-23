import test from "node:test";
import assert from "node:assert/strict";
import vm from "node:vm";
import { webcrypto } from "node:crypto";
import { isolatedMedia } from "../src/media.js";
import { isolatedArtwork } from "../src/artwork.js";
const documentId = "a".repeat(32);
function png(width = 64, height = 64) {
  const bytes = new Uint8Array(24);
  bytes.set([137, 80, 78, 71, 13, 10, 26, 10]);
  bytes.set([73, 72, 68, 82], 12);
  new DataView(bytes.buffer).setUint32(16, width);
  new DataView(bytes.buffer).setUint32(20, height);
  return bytes;
}
function fixture() {
  class Media {}
  const element = Object.assign(new Media(), {
    isConnected: true,
    readyState: 4,
    ended: false,
    paused: false,
    currentTime: 4,
    currentSrc: "https://example.com/movie",
    srcObject: null,
  });
  let fetched = 0,
    decoded = 0,
    bytes = png(),
    fail = false;
  const context = {
    document: { querySelectorAll: () => [element] },
    HTMLMediaElement: Media,
    navigator: {
      mediaSession: {
        metadata: { title: "Lesson", artwork: [{ src: "https://example.com/art.png" }] },
      },
    },
    location: { href: "https://example.com/watch" },
    crypto: webcrypto,
    setTimeout,
    clearTimeout,
    AbortController,
    URL,
    Blob,
    btoa,
    Uint8Array,
    DataView,
    fetch: async (_url, options) => {
      fetched++;
      assert.equal(options.credentials, "omit");
      assert.equal(options.redirect, "error");
      assert.equal(options.referrerPolicy, "no-referrer");
      if (fail) throw new Error("network");
      let used = false;
      return {
        ok: true,
        headers: { get: (key) => (key === "content-type" ? "image/png" : null) },
        body: {
          getReader: () => ({
            read: async () =>
              used ? { done: true } : ((used = true), { done: false, value: bytes }),
            cancel: async () => {},
          }),
        },
      };
    },
    createImageBitmap: async () => {
      decoded++;
      return { close() {} };
    },
    OffscreenCanvas: class {
      getContext() {
        return { drawImage() {} };
      }
      async convertToBlob() {
        return new Blob(
          [new Uint8Array([255, 216, 255, 192, 0, 11, 8, 0, 64, 0, 64, 1, 1, 17, 0, 255, 217])],
          { type: "image/jpeg" },
        );
      }
    },
  };
  context.top = context;
  context.self = context;
  vm.createContext(context);
  const call = (fn, args) =>
    vm.runInContext(`(${fn.toString()})(${JSON.stringify(args)})`, context);
  return {
    context,
    element,
    call,
    get fetched() {
      return fetched;
    },
    get decoded() {
      return decoded;
    },
    set bytes(v) {
      bytes = v;
    },
    set fail(v) {
      fail = v;
    },
  };
}
async function media(f) {
  return (await f.call(isolatedMedia, { operation: "media", documentId })).media.id;
}
test("artwork is opt-in to an exact observed player and uses credentialless bounded thumbnail data", async () => {
  const f = fixture(),
    mediaId = await media(f);
  const request = { documentId, mediaId };
  const result = await f.call(isolatedArtwork, request);
  assert.match(result.media.artwork, /^data:image\/jpeg;base64,/);
  assert.equal(f.fetched, 1);
  assert.equal(f.decoded, 1);
  await f.call(isolatedArtwork, request);
  assert.equal(f.fetched, 1);
  f.context.navigator.mediaSession.metadata.artwork = [{ src: "https://example.com/new.png" }];
  assert.equal((await f.call(isolatedArtwork, request)).error, "changed");
  const freshId = await media(f);
  await f.call(isolatedArtwork, { documentId, mediaId: freshId });
  assert.equal(f.fetched, 2);
});
test("no artwork and failed fetch are cached without affecting playback", async () => {
  const f = fixture(),
    mediaId = await media(f);
  f.fail = true;
  assert.equal((await f.call(isolatedArtwork, { documentId, mediaId })).media.artwork, null);
  await f.call(isolatedArtwork, { documentId, mediaId });
  assert.equal(f.fetched, 1);
  assert.equal(
    (await f.call(isolatedMedia, { operation: "media", documentId })).media.playing,
    true,
  );
});
test("image dimensions are checked before decoding and disallowed schemes never fetch", async () => {
  const f = fixture(),
    mediaId = await media(f);
  f.bytes = png(65535, 65535);
  assert.equal((await f.call(isolatedArtwork, { documentId, mediaId })).media.artwork, null);
  assert.equal(f.decoded, 0);
  f.context.navigator.mediaSession.metadata.artwork = [{ src: "file:///private/file" }];
  assert.equal((await f.call(isolatedArtwork, { documentId, mediaId })).error, "changed");
  const freshId = await media(f);
  assert.equal(
    (await f.call(isolatedArtwork, { documentId, mediaId: freshId })).media.artwork,
    null,
  );
  assert.equal(f.fetched, 1);
});
test("source replacement during deferred image work discards the result", async () => {
  const f = fixture(),
    mediaId = await media(f);
  let release;
  f.context.createImageBitmap = () =>
    new Promise((resolve) => {
      release = resolve;
    });
  const pending = f.call(isolatedArtwork, { documentId, mediaId });
  while (!release) await new Promise(setImmediate);
  f.element.currentSrc = "https://example.com/replacement";
  release({ close() {} });
  assert.equal((await pending).error, "changed");
});
test("unobserved identities and unrelated frames cannot request artwork", async () => {
  const f = fixture();
  assert.equal(
    (await f.call(isolatedArtwork, { documentId, mediaId: "b".repeat(32) })).error,
    "changed",
  );
  assert.equal(f.fetched, 0);
});
