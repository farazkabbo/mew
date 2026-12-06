import { isolatedMedia } from "./media.js";
import { isolatedArtwork } from "./artwork.js";
import { sessionMedia } from "./media-session.js";
import { createFrameReader } from "./frames.js";
import { discoverMedia } from "./discovery.js";
export const NATIVE_HOST = "com.neb.browser_companion";
export const ERRORS = new Set([
  "unpaired",
  "invalid_request",
  "private",
  "unfocused",
  "permission_denied",
  "changed",
  "ambiguous",
  "no_media",
  "unsupported",
  "unavailable",
]);
const hex = (value, length) =>
  typeof value === "string" && new RegExp(`^[0-9a-f]{${length}}$`).test(value);
export function randomId() {
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}
const integer = (value) => Number.isSafeInteger(value) && value >= 0;
function validRequest(r) {
  if (
    !r ||
    Object.getPrototypeOf(r) !== Object.prototype ||
    Object.keys(r).some(
      (k) =>
        ![
          "type",
          "version",
          "nonce",
          "sequence",
          "profileId",
          "generation",
          "operation",
          "windowId",
          "tabId",
          "documentId",
          "mediaId",
          "action",
        ].includes(k),
    )
  )
    return false;
  if (
    r.type !== "request" ||
    !hex(r.profileId, 32) ||
    r.version !== 1 ||
    !hex(r.nonce, 32) ||
    !Number.isSafeInteger(r.sequence) ||
    r.sequence < 1 ||
    !Number.isSafeInteger(r.generation) ||
    r.generation < 1 ||
    !["probe", "media", "control", "artwork", "discover_media"].includes(r.operation)
  )
    return false;
  if (
    (r.windowId !== undefined && !integer(r.windowId)) ||
    (r.tabId !== undefined && !integer(r.tabId)) ||
    (r.documentId !== undefined && !hex(r.documentId, 32)) ||
    (r.mediaId !== undefined && !hex(r.mediaId, 32)) ||
    (r.action !== undefined && !["play", "pause", "next", "previous"].includes(r.action))
  )
    return false;
  if (r.operation === "discover_media")
    return [r.windowId, r.tabId, r.documentId, r.mediaId, r.action].every((v) => v === undefined);
  if (r.operation === "probe") return r.mediaId === undefined && r.action === undefined;
  if (!integer(r.windowId) || !integer(r.tabId) || !hex(r.documentId, 32)) return false;
  if (r.operation === "artwork") return hex(r.mediaId, 32) && r.action === undefined;
  return r.operation === "control"
    ? hex(r.mediaId, 32) && r.action !== undefined
    : r.mediaId === undefined && r.action === undefined;
}
function publicURL(value) {
  try {
    const u = new URL(value);
    return ["http:", "https:"].includes(u.protocol) &&
      !u.username &&
      !u.password &&
      u.href.length <= 2000
      ? u
      : null;
  } catch {
    return null;
  }
}
function windowIdentity(w, requireFocus, skipInternal = false, mediaTabId) {
  if (w?.incognito !== false) throw new Error("private");
  if (w.type !== "normal") throw new Error("unavailable");
  if (typeof w.focused !== "boolean") throw new Error("unavailable");
  if (requireFocus && w.focused !== true) throw new Error("unfocused");
  if (
    !integer(w.id) ||
    !["left", "top", "width", "height"].every((k) => Number.isFinite(w[k])) ||
    w.width <= 0 ||
    w.height <= 0 ||
    w.width > 32768 ||
    w.height > 32768
  )
    throw new Error("unavailable");
  const active = w.tabs?.filter((t) => t.active === true);
  if (active?.length !== 1) throw new Error("changed");
  // Capture probes always describe the visible active tab. Only media requests may
  // select an exact inactive tab, whose loaded state must be positively known.
  const selected = mediaTabId === undefined ? active : w.tabs.filter((t) => t.id === mediaTabId);
  if (selected.length !== 1) throw new Error("changed");
  const tab = selected[0];
  if (tab.incognito === true) throw new Error("private");
  if (typeof tab.active !== "boolean") throw new Error("changed");
  if (
    tab.discarded === true ||
    (tab.active !== true && tab.discarded !== false) ||
    (w.state === "minimized" && mediaTabId === undefined)
  )
    throw new Error("unavailable");
  if (tab.windowId !== undefined && tab.windowId !== w.id) throw new Error("changed");
  if (!integer(tab.id) || typeof tab.title !== "string") throw new Error("unavailable");
  if (!publicURL(tab.url)) {
    if (skipInternal && typeof tab.url === "string") {
      try {
        if (
          [
            "about:",
            "chrome:",
            "edge:",
            "brave:",
            "chrome-extension:",
            "moz-extension:",
            "file:",
          ].includes(new URL(tab.url).protocol)
        )
          return null;
      } catch {
        /* Malformed or unknown evidence stays a refusal. */
      }
    }
    throw new Error("unavailable");
  }
  return {
    window: {
      id: w.id,
      focused: w.focused,
      incognito: false,
      left: w.left,
      top: w.top,
      width: w.width,
      height: w.height,
      tab: {
        id: tab.id,
        url: tab.url,
        title: tab.title.slice(0, 200).replace(/[\u0000-\u001f\u007f]/g, " "),
      },
    },
    origin: `${publicURL(tab.url).origin}/*`,
    activeTabId: active[0].id,
    tabActive: tab.active,
    discarded: tab.discarded,
  };
}
export function createBridge(
  api,
  { profileId, randomId: makeId = randomId, onDocumentsChanged = () => {} } = {},
) {
  if (!hex(profileId, 32)) throw new Error("Invalid profile ID");
  let paired = false,
    epoch = 0,
    latestSequence = 0,
    latestGeneration = 0;
  const documents = new Map();
  const actionPlayers = new Map();
  const frameReader = createFrameReader(api, {
    profileId,
    randomId: makeId,
    mediaFunction: isolatedMedia,
    artworkFunction: isolatedArtwork,
  });
  const seen = new Set();
  const fail = (error) => {
    throw new Error(error);
  };
  const invalidate = (tabId) => {
    epoch++;
    actionPlayers.clear();
    frameReader.invalidate(tabId);
    if (tabId === undefined) documents.clear();
    else documents.delete(tabId);
    onDocumentsChanged([...documents.entries()]);
  };
  async function identity(windowId, skipInternal = false, mediaTabId) {
    const w =
      windowId === undefined
        ? await api.windows.getLastFocused({ populate: true, windowTypes: ["normal"] })
        : await api.windows.get(windowId, { populate: true });
    const result = windowIdentity(w, windowId === undefined, skipInternal, mediaTabId);
    if (result === null) return null;
    if (windowId !== undefined && result.window.id !== windowId) fail("changed");
    const frame = await api.webNavigation.getFrame({ tabId: result.window.tab.id, frameId: 0 });
    if (
      !frame ||
      frame.errorOccurred !== false ||
      frame.parentFrameId !== -1 ||
      frame.url !== result.window.tab.url ||
      (frame.documentLifecycle !== undefined && frame.documentLifecycle !== "active") ||
      (frame.frameType !== undefined && frame.frameType !== "outermost_frame")
    )
      fail("changed");
    const browserDocument = typeof frame.documentId === "string" ? frame.documentId : null;
    let stored = documents.get(result.window.tab.id);
    if (!stored || stored.url !== frame.url || stored.browserDocument !== browserDocument) {
      const id =
        browserDocument === null
          ? makeId()
          : Array.from(
              new Uint8Array(
                await crypto.subtle.digest(
                  "SHA-256",
                  new TextEncoder().encode(`${profileId}:${browserDocument}`),
                ),
              ),
              (b) => b.toString(16).padStart(2, "0"),
            )
              .join("")
              .slice(0, 32);
      stored = { url: frame.url, browserDocument, id };
      documents.set(result.window.tab.id, stored);
      onDocumentsChanged([...documents.entries()]);
    }
    result.window.tab.documentId = stored.id;
    result.browserDocument = browserDocument;
    return result;
  }
  const same = (a, b) =>
    JSON.stringify(a.window) === JSON.stringify(b.window) &&
    a.browserDocument === b.browserDocument &&
    a.activeTabId === b.activeTabId &&
    a.tabActive === b.tabActive &&
    a.discarded === b.discarded;
  async function readScoped(request, base, current, observedOrigins, deadlineUnixMs) {
    const mediaTabId = request.operation === "probe" ? undefined : request.tabId;
    const before = await identity(request.windowId, false, mediaTabId);
    if (!current()) fail("changed");
    if (
      (request.tabId !== undefined && request.tabId !== before.window.tab.id) ||
      (request.documentId !== undefined && request.documentId !== before.window.tab.documentId)
    )
      fail("changed");
    if (request.operation === "probe") {
      const after = await identity(before.window.id, false, mediaTabId);
      if (!current() || !same(before, after)) fail("changed");
      return { ...base, status: "ok", window: after.window };
    }
    if (!(await api.permissions.contains({ origins: [before.origin] }))) fail("permission_denied");
    const ready = await identity(before.window.id, false, mediaTabId);
    if (!current() || !same(before, ready)) fail("changed");
    const skip = request.operation === "control" && ["next", "previous"].includes(request.action);
    const command = {
      operation: skip ? "media" : request.operation,
      documentId: request.documentId,
      ...(request.operation === "control" &&
        Number.isSafeInteger(deadlineUnixMs) && { deadlineUnixMs }),
      ...(["control", "artwork"].includes(request.operation) && { mediaId: request.mediaId }),
      ...(request.operation === "control" && !skip && { action: request.action }),
    };
    const execution = await frameReader.read(before, command, { current });
    observedOrigins?.add(execution.frame.origin);
    if (!current()) fail("changed");
    const after = await identity(before.window.id, false, mediaTabId);
    if (!current() || !same(before, after)) fail("changed");
    if (!(await api.permissions.contains({ origins: [before.origin] })) || !current())
      fail("permission_denied");
    const value = execution.value;
    if (ERRORS.has(value?.error)) fail(value.error);
    const m = value?.media;
    if (
      value?.documentId !== request.documentId ||
      !m ||
      !hex(m.id, 32) ||
      typeof m.title !== "string" ||
      m.title.length > 200 ||
      typeof m.artist !== "string" ||
      m.artist.length > 200 ||
      typeof m.playing !== "boolean" ||
      !Number.isFinite(m.positionSec) ||
      m.positionSec < 0 ||
      m.positionSec > 86400 ||
      m.canNext !== false ||
      m.canPrevious !== false
    )
      fail("unavailable");
    let capabilities = { canNext: false, canPrevious: false };
    if (request.operation === "media" || skip) {
      if (skip && m.id !== request.mediaId) fail("changed");
      if (hex(value.sourceKey, 32)) {
        const priorAction = actionPlayers.get(m.id);
        if (
          skip &&
          (!priorAction ||
            priorAction.sourceKey !== value.sourceKey ||
            priorAction.documentId !== execution.frame.documentId ||
            priorAction.frameId !== execution.frame.frameId)
        )
          fail("changed");
        const frameBefore = await api.webNavigation.getFrame({
          tabId: request.tabId,
          frameId: execution.frame.frameId,
        });
        if (
          !current() ||
          frameBefore?.url !== execution.frame.url ||
          (execution.frame.browserDocument !== null &&
            frameBefore.documentId !== execution.frame.browserDocument) ||
          !(await api.permissions.contains({ origins: [execution.frame.origin] }))
        )
          fail("changed");
        let actionResults = null;
        try {
          actionResults = await api.scripting.executeScript({
            target: execution.target,
            world: "MAIN",
            func: sessionMedia,
            args: [
              {
                operation: skip ? "control" : "probe",
                documentId: execution.frame.documentId,
                sourceKey: value.sourceKey,
                ...(skip && {
                  action: request.action,
                  sessionId: actionPlayers.get(m.id)?.sessionId,
                  ...(Number.isSafeInteger(deadlineUnixMs) && { deadlineUnixMs }),
                }),
              },
            ],
          });
        } catch {
          // MAIN-world hooks add optional next/previous support. A browser that
          // cannot probe them can still expose the verified isolated player.
          // Never retry a failed control: its callback may already have run.
          if (skip) fail("unsupported");
        }
        const unchanged = await identity(before.window.id, false, mediaTabId);
        if (
          !current() ||
          !same(before, unchanged) ||
          !(await api.permissions.contains({ origins: [before.origin] }))
        )
          fail("changed");
        const frameAfter = await api.webNavigation.getFrame({
          tabId: request.tabId,
          frameId: execution.frame.frameId,
        });
        if (
          !current() ||
          frameAfter?.url !== execution.frame.url ||
          (execution.frame.browserDocument !== null &&
            frameAfter.documentId !== execution.frame.browserDocument) ||
          !(await api.permissions.contains({ origins: [execution.frame.origin] }))
        )
          fail("changed");
        const answer =
          Array.isArray(actionResults) &&
          actionResults.length === 1 &&
          actionResults[0].frameId === execution.frame.frameId &&
          (execution.frame.browserDocument === null ||
            actionResults[0].documentId === execution.frame.browserDocument)
            ? actionResults[0].result
            : null;
        if (skip) {
          // The page callback can start an asynchronous track transition. Never repeat it
          // or attach an acknowledgement to the previous player's source.
          if (answer?.submitted) fail("changed");
          fail(ERRORS.has(answer?.error) ? answer.error : "unsupported");
        }
        if (
          answer?.sourceKey === value.sourceKey &&
          hex(answer.sessionId, 32) &&
          typeof answer.canNext === "boolean" &&
          typeof answer.canPrevious === "boolean"
        ) {
          capabilities = answer;
          if (actionPlayers.size >= 256) actionPlayers.delete(actionPlayers.keys().next().value);
          actionPlayers.set(m.id, {
            sessionId: answer.sessionId,
            sourceKey: value.sourceKey,
            documentId: execution.frame.documentId,
            frameId: execution.frame.frameId,
          });
        }
      } else if (skip) fail("unsupported");
    }
    if (
      request.operation === "artwork" &&
      (m.id !== request.mediaId ||
        (m.artwork !== null &&
          (typeof m.artwork !== "string" ||
            m.artwork.length > 10000 ||
            !/^data:image\/jpeg;base64,[A-Za-z0-9+/]+={0,2}$/.test(m.artwork))))
    )
      fail("unavailable");
    return {
      ...base,
      status: "ok",
      window: after.window,
      media: {
        id: m.id,
        title: m.title || after.window.tab.title,
        artist: m.artist,
        playing: m.playing,
        positionSec: m.positionSec,
        canNext: capabilities.canNext,
        canPrevious: capabilities.canPrevious,
        ...(request.operation === "artwork" && { artwork: m.artwork }),
      },
    };
  }
  async function handle(request, { deadlineUnixMs = Infinity } = {}) {
    const base = {
      type: "response",
      version: 1,
      nonce: request?.nonce,
      generation: request?.generation,
      profileId,
      sequence: request?.sequence,
    };
    try {
      if (!validRequest(request)) fail("invalid_request");
      if (request.profileId !== profileId) fail("unpaired");
      if (!paired) fail("unpaired");
      if (seen.has(request.nonce)) fail("invalid_request");
      seen.add(request.nonce);
      if (seen.size > 2048) seen.delete(seen.values().next().value);
      if (request.sequence <= latestSequence || request.generation < latestGeneration)
        fail("changed");
      latestSequence = request.sequence;
      if (request.generation > latestGeneration) {
        latestGeneration = request.generation;
        epoch++;
      }
      const ticket = epoch;
      const current = () => paired && ticket === epoch && Date.now() < deadlineUnixMs;
      if (request.operation === "discover_media") {
        const discovered = await discoverMedia(api, {
          current,
          identify: identity,
          read: async (before, live) => {
            const origins = new Set([before.origin]);
            const result = await readScoped(
              {
                ...request,
                operation: "media",
                windowId: before.window.id,
                tabId: before.window.tab.id,
                documentId: before.window.tab.documentId,
              },
              base,
              live,
              origins,
            );
            return { window: result.window, media: result.media, origins: [...origins] };
          },
        });
        const response = { ...base, status: "ok", discovered };
        if (new TextEncoder().encode(JSON.stringify(response)).length > 16384) fail("unavailable");
        return response;
      }
      return await readScoped(request, base, current, undefined, deadlineUnixMs);
    } catch (error) {
      return {
        ...base,
        status: "error",
        error: ERRORS.has(error?.message) ? error.message : "unavailable",
      };
    }
  }
  return {
    handle,
    invalidate,
    reset: () => {
      invalidate();
      seen.clear();
      latestSequence = 0;
      latestGeneration = 0;
    },
    revoke: () => invalidate(),
    setPaired: (value) => {
      paired = value === true;
      invalidate();
    },
    profileId,
  };
}
