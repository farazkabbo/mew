import { SCRIBE_REALTIME_URL } from "@mew/shared";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { MicrophoneHandle } from "../voice/microphone";
import type { ScribeHandlers } from "../voice/scribe-client";

const voice = vi.hoisted(() => ({
  microphone: vi.fn(),
  clients: [] as {
    handlers: ScribeHandlers;
    sendAudio: ReturnType<typeof vi.fn>;
    close: ReturnType<typeof vi.fn>;
    commit: ReturnType<typeof vi.fn>;
  }[],
}));
vi.mock("../voice/microphone", () => ({ startMicrophone: voice.microphone }));
vi.mock("../settings/store", () => ({
  useSettings: { getState: () => ({ settings: { language: "en" } }) },
}));
vi.mock("../voice/scribe-client", () => ({
  scribeLanguage: () => ({ languageCode: "en" }),
  ScribeClient: class {
    sendAudio = vi.fn();
    close = vi.fn();
    commit = vi.fn();
    constructor(
      _session: unknown,
      readonly handlers: ScribeHandlers,
    ) {
      voice.clients.push(this);
    }
  },
}));

import { HoldToTalk } from "./hold-to-talk";

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}
const flush = () => new Promise<void>((done) => setImmediate(done));
const session = () =>
  Response.json({ token: "synthetic", modelId: "synthetic", url: SCRIBE_REALTIME_URL });

describe("Screen Coach microphone cancellation", () => {
  beforeEach(() => {
    voice.clients.length = 0;
    voice.microphone.mockReset().mockResolvedValue({ stop: vi.fn() });
    vi.stubGlobal("fetch", vi.fn().mockImplementation(session));
    vi.stubGlobal("window", globalThis);
  });
  afterEach(() => vi.unstubAllGlobals());

  it("does not start a microphone after a cancelled token request completes", async () => {
    const pending = deferred<Response>();
    vi.stubGlobal("fetch", vi.fn().mockReturnValue(pending.promise));
    const hold = new HoldToTalk();
    hold.start();
    hold.cancel();
    pending.resolve(session());
    await flush();
    expect(voice.microphone).not.toHaveBeenCalled();
    expect(voice.clients).toHaveLength(0);
  });

  it("stops a microphone that finishes starting after cancellation", async () => {
    const pending = deferred<MicrophoneHandle>();
    const stop = vi.fn();
    voice.microphone.mockReturnValueOnce(pending.promise);
    const hold = new HoldToTalk();
    hold.start();
    await flush();
    hold.cancel();
    pending.resolve({ stop });
    await flush();
    expect(stop).toHaveBeenCalledOnce();
  });

  it("never routes old PCM or socket errors into a replacement session", async () => {
    const pending = deferred<MicrophoneHandle>();
    const oldStop = vi.fn();
    const newStop = vi.fn();
    const chunks: ((pcm: Int16Array) => void)[] = [];
    voice.microphone.mockImplementation((onChunk) => {
      chunks.push(onChunk);
      return chunks.length === 1 ? pending.promise : Promise.resolve({ stop: newStop });
    });
    const hold = new HoldToTalk();
    hold.start();
    await flush();
    hold.cancel();
    hold.start();
    await flush();
    pending.resolve({ stop: oldStop });
    await flush();
    chunks[0]!(new Int16Array([1]));
    voice.clients[0]!.handlers.onError("old failure");
    expect(voice.clients[1]!.sendAudio).not.toHaveBeenCalled();
    expect(newStop).not.toHaveBeenCalled();
    expect(oldStop).toHaveBeenCalledOnce();
    hold.cancel();
  });

  it("returns the committed transcript and closes the current session", async () => {
    const stop = vi.fn();
    voice.microphone.mockResolvedValue({ stop });
    const hold = new HoldToTalk();
    hold.start();
    await flush();
    const finished = hold.finish();
    await flush();
    voice.clients[0]!.handlers.onCommitted(" four ");
    await expect(finished).resolves.toBe("four");
    expect(stop).toHaveBeenCalledOnce();
    expect(voice.clients[0]!.close).toHaveBeenCalledOnce();
  });

  it("does not return old words when cancellation interrupts a commit", async () => {
    const hold = new HoldToTalk();
    hold.start();
    await flush();
    voice.clients[0]!.handlers.onPartial("old words");
    const finished = hold.finish(40);
    await flush();
    hold.cancel();
    await expect(finished).resolves.toBe("");
  });

  it.each(["starting", "committing"])(
    "starts a new gesture while the previous one is still %s",
    async (phase) => {
      const pending = deferred<MicrophoneHandle>();
      const oldStop = vi.fn();
      if (phase === "starting") voice.microphone.mockReturnValueOnce(pending.promise);
      const hold = new HoldToTalk();
      hold.start();
      await flush();
      const oldFinished = hold.finish();
      if (phase === "committing") await flush();
      hold.start();
      await flush();
      pending.resolve({ stop: oldStop });
      await flush();
      expect(voice.clients).toHaveLength(2);
      await expect(oldFinished).resolves.toBe("");
      if (phase === "starting") expect(oldStop).toHaveBeenCalledOnce();
      const current = hold.finish();
      await flush();
      voice.clients[1]!.handlers.onCommitted("new question");
      await expect(current).resolves.toBe("new question");
    },
  );
});
