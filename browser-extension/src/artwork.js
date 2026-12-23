/** Serialized into the permitted top frame's isolated world. All helpers stay inside. */
export async function isolatedArtwork(command) {
  "use strict";
  const token = (v) => typeof v === "string" && /^[0-9a-f]{32}$/.test(v);
  if (!command || !token(command.documentId) || !token(command.mediaId))
    return { error: "invalid_request" };
  const state = globalThis.__neb_private_media_state_v1__;
  if (
    !state ||
    state.documentId !== command.documentId ||
    (globalThis.top !== globalThis.self && command.allowEmbedded !== true)
  )
    return { error: "changed" };
  const candidates = Array.from(document.querySelectorAll("audio, video"));
  if (candidates.length > 64) return { error: "ambiguous" };
  const live = candidates.filter(
    (e) => e instanceof HTMLMediaElement && e.isConnected && e.readyState > 0 && !e.ended,
  );
  const playing = live.filter((e) => !e.paused);
  const selected = playing.length ? playing : live;
  if (selected.length !== 1) return { error: "ambiguous" };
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
  const element = selected[0],
    identity = state.ids.get(element);
  const source = String(element.currentSrc || element.src || ""),
    sourceObject = element.srcObject ?? null;
  const current = () =>
    globalThis.__neb_private_media_state_v1__ === state &&
    state.documentId === command.documentId &&
    element.isConnected &&
    state.ids.get(element) === identity &&
    identity?.id === command.mediaId &&
    identity.source === source &&
    identity.sourceObject === sourceObject &&
    identity.metadataKey === metadataKey &&
    metadataFingerprint() === metadataKey &&
    String(element.currentSrc || element.src || "") === source &&
    (element.srcObject ?? null) === sourceObject;
  if (!current()) return { error: "changed" };
  const metadata = navigator.mediaSession?.metadata;
  const descriptors = metadata?.artwork;
  let sourceURL = null;
  if (Array.isArray(descriptors) && descriptors.length <= 16) {
    for (const descriptor of descriptors) {
      try {
        const u = new URL(descriptor.src, globalThis.location?.href);
        if (
          ["https:", "http:"].includes(u.protocol) &&
          !u.username &&
          !u.password &&
          u.href.length <= 2000
        ) {
          sourceURL = u.href;
          break;
        }
      } catch {
        /* An invalid artwork entry is not permission to fetch another scheme. */
      }
    }
  }
  const artKey = sourceURL ?? "none";
  const sameArtwork = () => {
    const entries = navigator.mediaSession?.metadata?.artwork;
    return (
      entries === descriptors &&
      (sourceURL === null ||
        entries.some((entry) => {
          try {
            return new URL(entry.src, globalThis.location?.href).href === sourceURL;
          } catch {
            return false;
          }
        }))
    );
  };
  function dimensions(bytes) {
    if (
      bytes.length >= 24 &&
      bytes[0] === 137 &&
      bytes[1] === 80 &&
      bytes[2] === 78 &&
      bytes[3] === 71 &&
      bytes[4] === 13 &&
      bytes[5] === 10 &&
      bytes[6] === 26 &&
      bytes[7] === 10 &&
      bytes[12] === 73 &&
      bytes[13] === 72 &&
      bytes[14] === 68 &&
      bytes[15] === 82
    ) {
      const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
      return [view.getUint32(16), view.getUint32(20)];
    }
    if (bytes[0] !== 255 || bytes[1] !== 216) return null;
    let at = 2;
    while (at + 4 <= bytes.length) {
      if (bytes[at++] !== 255) return null;
      while (at < bytes.length && bytes[at] === 255) at++;
      const marker = bytes[at++];
      if (marker === 218 || marker === 217 || marker === undefined) return null;
      if (marker === 1 || (marker >= 208 && marker <= 215)) continue;
      const length = bytes[at] * 256 + bytes[at + 1];
      if (length < 2 || at + length > bytes.length) return null;
      if ([192, 193, 194].includes(marker)) {
        if (length < 8 || bytes[at + 2] !== 8) return null;
        return [bytes[at + 5] * 256 + bytes[at + 6], bytes[at + 3] * 256 + bytes[at + 4]];
      }
      at += length;
    }
    return null;
  }
  async function thumbnail() {
    if (
      !sourceURL ||
      typeof fetch !== "function" ||
      typeof createImageBitmap !== "function" ||
      typeof OffscreenCanvas !== "function"
    )
      return null;
    const abort = new AbortController();
    const deadline = Date.now() + 1200;
    let expire;
    const expired = new Promise((resolve) => {
      expire = resolve;
    });
    const timer = setTimeout(() => {
      abort.abort();
      expire(null);
    }, 1200);
    let reader = null,
      bitmap = null;
    const work = (async () => {
      try {
        // Content-script fetch retains browser CORS checks. No cookies, bearer credentials,
        // referrer, redirects, native HTTP client or additional host permission is used.
        const response = await fetch(sourceURL, {
          credentials: "omit",
          referrerPolicy: "no-referrer",
          redirect: "error",
          mode: "cors",
          signal: abort.signal,
        });
        if (
          !response.ok ||
          !response.body ||
          !["image/png", "image/jpeg"].includes(
            (response.headers.get("content-type") ?? "").split(";")[0].trim().toLowerCase(),
          )
        )
          return null;
        const declared = response.headers.get("content-length");
        if (declared !== null && (!/^\d+$/.test(declared) || Number(declared) > 131072))
          return null;
        reader = response.body.getReader();
        const chunks = [];
        let size = 0;
        while (true) {
          const part = await reader.read();
          if (part.done) break;
          size += part.value.byteLength;
          if (size > 131072 || Date.now() >= deadline) return null;
          chunks.push(part.value);
        }
        const bytes = new Uint8Array(size);
        let offset = 0;
        for (const chunk of chunks) {
          bytes.set(chunk, offset);
          offset += chunk.byteLength;
        }
        const extent = dimensions(bytes);
        if (
          !extent ||
          extent.some((n) => n < 1 || n > 4096) ||
          extent[0] * extent[1] > 4194304 ||
          !current() ||
          !sameArtwork()
        )
          return null;
        bitmap = await createImageBitmap(new Blob([bytes]), { resizeWidth: 64, resizeHeight: 64 });
        if (!current() || !sameArtwork() || Date.now() >= deadline) return null;
        const canvas = new OffscreenCanvas(64, 64),
          context = canvas.getContext("2d");
        if (!context) return null;
        context.drawImage(bitmap, 0, 0, 64, 64);
        const encoded = await canvas.convertToBlob({ type: "image/jpeg", quality: 0.75 });
        if (encoded.type !== "image/jpeg" || encoded.size > 7000) return null;
        const jpeg = new Uint8Array(await encoded.arrayBuffer());
        let binary = "";
        for (const byte of jpeg) binary += String.fromCharCode(byte);
        return current() && sameArtwork() && Date.now() < deadline
          ? `data:image/jpeg;base64,${btoa(binary)}`
          : null;
      } catch {
        return null;
      } finally {
        abort.abort();
        clearTimeout(timer);
        if (reader) void reader.cancel().catch(() => undefined);
        if (bitmap) bitmap.close();
      }
    })();
    return Promise.race([work, expired]);
  }
  if (identity.artKey !== artKey) {
    identity.artKey = artKey;
    identity.artPromise = thumbnail();
  }
  const artwork = await identity.artPromise;
  if (!current() || !sameArtwork()) return { error: "changed" };
  const position = Number(element.currentTime);
  if (!Number.isFinite(position) || position < 0 || position > 86400)
    return { error: "unavailable" };
  return {
    documentId: state.documentId,
    media: {
      id: identity.id,
      title: clean(metadata?.title),
      artist: clean(metadata?.artist),
      playing: !element.paused && !element.ended,
      positionSec: position,
      canNext: false,
      canPrevious: false,
      artwork: artwork ?? null,
    },
  };
}
