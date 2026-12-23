/** Fixed document-start hook. It remembers only successful public MediaSession registrations. */
export function installMediaActions() {
  "use strict";
  const key = "__neb_media_actions_v1__";
  if (globalThis[key]) return;
  const proto = globalThis.MediaSession?.prototype;
  const descriptor = proto && Object.getOwnPropertyDescriptor(proto, "setActionHandler");
  if (!descriptor || typeof descriptor.value !== "function" || !descriptor.configurable) return;
  const original = descriptor.value,
    handlers = new WeakMap();
  function setActionHandler(action, handler) {
    const result = Reflect.apply(original, this, [action, handler]);
    if (["nexttrack", "previoustrack"].includes(action)) {
      let own = handlers.get(this);
      if (!own) {
        own = new Map();
        handlers.set(this, own);
      }
      if (handler === null) own.delete(action);
      else if (typeof handler === "function") own.set(action, handler);
    }
    return result;
  }
  Object.defineProperty(proto, "setActionHandler", { ...descriptor, value: setActionHandler });
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  const sessionId = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  Object.defineProperty(globalThis, key, {
    configurable: true,
    value: {
      sessionId,
      query(action) {
        // A site replacing our wrapper makes the captured table stale; never guess its state.
        if (proto.setActionHandler !== setActionHandler) return null;
        const own = handlers.get(navigator.mediaSession);
        return own?.get(action) ?? null;
      },
    },
  });
}
/** Serialized into MAIN only after the independent isolated player/document check. */
export async function sessionMedia(command) {
  "use strict";
  if (
    !command ||
    !["probe", "control"].includes(command.operation) ||
    !/^[0-9a-f]{32}$/.test(command.documentId ?? "") ||
    !/^[0-9a-f]{32}$/.test(command.sourceKey ?? "")
  )
    return { error: "unsupported" };
  const bridge = globalThis.__neb_media_actions_v1__;
  if (!bridge || typeof bridge.query !== "function" || !crypto.subtle)
    return { error: "unsupported" };
  if (command.operation === "control" && command.sessionId !== bridge.sessionId)
    return { error: "changed" };
  const all = Array.from(document.querySelectorAll("audio, video"));
  if (all.length > 64) return { error: "ambiguous" };
  const live = all.filter(
    (e) => e instanceof HTMLMediaElement && e.isConnected && e.readyState > 0 && !e.ended,
  );
  const playing = live.filter((e) => !e.paused);
  const chosen = playing.length ? playing : live;
  if (chosen.length !== 1) return { error: "ambiguous" };
  // Repeated inside each serialized function: it must not close over module imports.
  const clean = (value) =>
    typeof value === "string" ? value.replace(/[\u0000-\u001f\u007f]/g, " ").slice(0, 200) : "";
  const metadataFingerprint = () => {
    const value = navigator.mediaSession?.metadata;
    const art = value?.artwork?.[0]?.src;
    return JSON.stringify([
      clean(value?.title),
      clean(value?.artist),
      clean(value?.album),
      typeof art === "string" ? art.slice(0, 2000) : "",
    ]);
  };
  const metadataKey = metadataFingerprint();
  const element = chosen[0],
    source = String(element.currentSrc || element.src || "");
  if (!source || source.length > 8192 || element.srcObject) return { error: "unsupported" };
  const bytes = new Uint8Array(
    await crypto.subtle.digest(
      "SHA-256",
      new TextEncoder().encode(`${command.documentId}:${source}:${metadataKey}`),
    ),
  );
  const sourceKey = Array.from(bytes, (b) => b.toString(16).padStart(2, "0"))
    .join("")
    .slice(0, 32);
  if (
    sourceKey !== command.sourceKey ||
    metadataFingerprint() !== metadataKey ||
    !element.isConnected ||
    String(element.currentSrc || element.src || "") !== source ||
    element.srcObject
  )
    return { error: "changed" };
  if (command.operation === "probe")
    return {
      sourceKey,
      sessionId: bridge.sessionId,
      canNext: typeof bridge.query("nexttrack") === "function",
      canPrevious: typeof bridge.query("previoustrack") === "function",
    };
  if (
    command.deadlineUnixMs !== undefined &&
    (!Number.isSafeInteger(command.deadlineUnixMs) || Date.now() >= command.deadlineUnixMs)
  )
    return { error: "changed" };
  const action =
    command.action === "next"
      ? "nexttrack"
      : command.action === "previous"
        ? "previoustrack"
        : null;
  const callback = action && bridge.query(action);
  if (typeof callback !== "function") return { error: "unsupported" };
  try {
    callback({ action });
    return { submitted: true };
  } catch {
    return { submitted: true, error: "unavailable" };
  }
}
