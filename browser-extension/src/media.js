/** Serialized into the top frame's ISOLATED world. Keep every helper inside this function. */
export async function isolatedMedia(command) {
  "use strict";
  const token = (value) => typeof value === "string" && /^[0-9a-f]{32}$/.test(value);
  if (!command || !["media", "control"].includes(command.operation) || !token(command.documentId))
    return { error: "invalid_request" };
  if (globalThis.top !== globalThis.self && command.allowEmbedded !== true)
    return { error: "unfocused" };
  const key = "__neb_private_media_state_v1__";
  let state = globalThis[key];
  if (!state || (command.operation === "media" && state.documentId !== command.documentId)) {
    if (command.operation === "control") return { error: "changed" };
    state = { documentId: command.documentId, ids: new WeakMap() };
    Object.defineProperty(globalThis, key, { value: state, writable: true, configurable: true });
  }
  if (state.documentId !== command.documentId) return { error: "changed" };
  const elements = Array.from(document.querySelectorAll("audio, video"));
  if (elements.length > 64) return { error: "ambiguous" };
  const media = elements.filter(
    (element) =>
      element instanceof HTMLMediaElement &&
      element.isConnected &&
      element.readyState > 0 &&
      !element.ended,
  );
  const playing = media.filter((element) => !element.paused && !element.ended);
  const candidates = playing.length ? playing : media;
  if (candidates.length !== 1) return { error: candidates.length ? "ambiguous" : "no_media" };
  const element = candidates[0];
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
  let identity = state.ids.get(element);
  const source = String(element.currentSrc || element.src || "");
  const sourceObject = element.srcObject ?? null;
  if (source.length > 8192) return { error: "unavailable" };
  let mediaId =
    identity?.source === source &&
    identity?.sourceObject === sourceObject &&
    identity?.metadataKey === metadataKey
      ? identity.id
      : null;
  if (!mediaId) {
    const bytes = new Uint8Array(16);
    crypto.getRandomValues(bytes);
    mediaId = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
    state.ids.set(element, { source, sourceObject, metadataKey, id: mediaId });
  }
  if (command.operation === "control") {
    // Safari's native broker deadline survives delayed background-script injection.
    if (
      command.deadlineUnixMs !== undefined &&
      (!Number.isSafeInteger(command.deadlineUnixMs) || Date.now() >= command.deadlineUnixMs)
    )
      return { error: "changed" };
    if (!token(command.mediaId) || command.mediaId !== mediaId) return { error: "changed" };
    if (!["play", "pause"].includes(command.action)) return { error: "unsupported" };
    if (command.action === "play") {
      let timer;
      try {
        await Promise.race([
          HTMLMediaElement.prototype.play.call(element),
          new Promise((_, reject) => {
            timer = setTimeout(() => reject(new Error("Playback did not settle.")), 2500);
          }),
        ]);
      } catch {
        return { error: "unavailable" };
      } finally {
        clearTimeout(timer);
      }
    } else HTMLMediaElement.prototype.pause.call(element);
    if (
      !element.isConnected ||
      state !== globalThis[key] ||
      state.documentId !== command.documentId ||
      String(element.currentSrc || element.src || "") !== source ||
      (element.srcObject ?? null) !== sourceObject ||
      metadataFingerprint() !== metadataKey ||
      state.ids.get(element)?.id !== mediaId
    )
      return { error: "changed" };
  }
  const metadata = navigator.mediaSession?.metadata;
  const position = Number(element.currentTime);
  if (!Number.isFinite(position) || position < 0 || position > 86400)
    return { error: "unavailable" };
  let sourceKey = null;
  if (source && !sourceObject && crypto.subtle) {
    try {
      const digest = new Uint8Array(
        await crypto.subtle.digest(
          "SHA-256",
          new TextEncoder().encode(`${command.documentId}:${source}:${metadataKey}`),
        ),
      );
      sourceKey = Array.from(digest, (b) => b.toString(16).padStart(2, "0"))
        .join("")
        .slice(0, 32);
    } catch {
      /* Media playback can work where optional action introspection cannot. */
    }
  }
  if (
    !element.isConnected ||
    state !== globalThis[key] ||
    state.documentId !== command.documentId ||
    String(element.currentSrc || element.src || "") !== source ||
    (element.srcObject ?? null) !== sourceObject ||
    metadataFingerprint() !== metadataKey ||
    state.ids.get(element)?.id !== mediaId
  )
    return { error: "changed" };
  return {
    documentId: state.documentId,
    sourceKey,
    media: {
      id: mediaId,
      title: clean(metadata?.title),
      artist: clean(metadata?.artist),
      playing: !element.paused && !element.ended,
      positionSec: position,
      canNext: false,
      canPrevious: false,
    },
  };
}
