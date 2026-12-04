/** Per-frame media routing inside an already verified normal browser window.
 * This module cannot establish native-window identity or authorize screen/input access.
 */
const ID = /^[0-9a-f]{32}$/;
const MAX_FRAMES = 32;
const failure = (code) => {
  throw new Error(code);
};
const integer = (value) => Number.isSafeInteger(value) && value >= 0;
function publicURL(value) {
  try {
    const url = new URL(value);
    return ["http:", "https:"].includes(url.protocol) &&
      !url.username &&
      !url.password &&
      url.href.length <= 2000
      ? url
      : null;
  } catch {
    return null;
  }
}
function describe(frame, frameId) {
  if (
    !frame ||
    (frame.frameId !== undefined && frame.frameId !== frameId) ||
    frame.errorOccurred !== false ||
    (frame.documentLifecycle !== undefined && frame.documentLifecycle !== "active") ||
    (frame.frameType !== undefined &&
      !["outermost_frame", "sub_frame"].includes(frame.frameType)) ||
    !publicURL(frame.url)
  )
    return null;
  const browserDocument =
    typeof frame.documentId === "string" &&
    frame.documentId.length > 0 &&
    frame.documentId.length <= 256
      ? frame.documentId
      : null;
  return { frameId, url: frame.url, browserDocument, origin: `${publicURL(frame.url).origin}/*` };
}
const same = (a, b) =>
  a.frameId === b.frameId && a.url === b.url && a.browserDocument === b.browserDocument;
export function createFrameReader(
  api,
  { profileId, randomId, mediaFunction, artworkFunction } = {},
) {
  if (
    !ID.test(profileId ?? "") ||
    typeof randomId !== "function" ||
    typeof mediaFunction !== "function"
  )
    throw new Error("Invalid frame reader configuration");
  let epoch = 0;
  const documents = new Map();
  const players = new Map();
  const invalidate = (tabId) => {
    epoch++;
    for (const [key, value] of documents)
      if (tabId === undefined || value.tabId === tabId) documents.delete(key);
    for (const [key, value] of players)
      if (tabId === undefined || value.tabId === tabId) players.delete(key);
  };
  async function inventory(tabId) {
    // Older adapters can still use the top frame, without manufacturing embedded coverage.
    const raw =
      typeof api.webNavigation.getAllFrames === "function"
        ? await api.webNavigation.getAllFrames({ tabId })
        : [{ ...(await api.webNavigation.getFrame({ tabId, frameId: 0 })), frameId: 0 }];
    if (
      !Array.isArray(raw) ||
      raw.length < 1 ||
      raw.length > MAX_FRAMES ||
      raw.some((f) => !integer(f?.frameId))
    )
      failure("unavailable");
    if (
      new Set(raw.map((f) => f.frameId)).size !== raw.length ||
      !raw.some((f) => f.frameId === 0 && f.parentFrameId === -1)
    )
      failure("changed");
    return raw
      .map((f) => ({
        frameId: f.frameId,
        parentFrameId: f.parentFrameId,
        url: f.url,
        documentId: f.documentId ?? null,
        errorOccurred: f.errorOccurred,
        documentLifecycle: f.documentLifecycle ?? null,
        frameType: f.frameType ?? null,
      }))
      .sort((a, b) => a.frameId - b.frameId);
  }
  async function snapshot(tabId, frameId) {
    return describe(await api.webNavigation.getFrame({ tabId, frameId }), frameId);
  }
  async function token(tabId, frame, topDocument) {
    const key = `${tabId}:${frame.frameId}`;
    const prior = documents.get(key);
    if (prior && same(prior, frame) && prior.topDocument === topDocument) return prior.documentId;
    const documentId =
      frame.browserDocument === null
        ? randomId()
        : Array.from(
            new Uint8Array(
              await crypto.subtle.digest(
                "SHA-256",
                new TextEncoder().encode(
                  `${profileId}:${topDocument}:${frame.frameId}:${frame.browserDocument}`,
                ),
              ),
            ),
            (b) => b.toString(16).padStart(2, "0"),
          )
            .join("")
            .slice(0, 32);
    if (!ID.test(documentId)) failure("unavailable");
    if (documents.size >= 512) documents.delete(documents.keys().next().value);
    documents.set(key, { ...frame, tabId, topDocument, documentId });
    return documentId;
  }
  const targetFor = (tabId, frame) => ({
    tabId,
    ...(frame.browserDocument !== null && !api.runtime.getBrowserInfo
      ? { documentIds: [frame.browserDocument] }
      : { frameIds: [frame.frameId] }),
  });
  async function allowed(frame) {
    return (await api.permissions.contains({ origins: [frame.origin] })) === true;
  }
  async function execute(tabId, frame, command, current) {
    if (!current() || !(await allowed(frame))) failure("permission_denied");
    const before = await snapshot(tabId, frame.frameId);
    if (!before || !same(before, frame) || !current()) failure("changed");
    const func = command.operation === "artwork" ? artworkFunction : mediaFunction;
    if (typeof func !== "function") failure("unsupported");
    const results = await api.scripting.executeScript({
      target: targetFor(tabId, frame),
      world: "ISOLATED",
      func,
      args: [{ ...command, documentId: frame.documentId, allowEmbedded: frame.frameId !== 0 }],
    });
    if (!current()) failure("changed");
    const after = await snapshot(tabId, frame.frameId);
    if (!after || !same(before, after)) failure("changed");
    if (!(await allowed(frame)) || !current()) failure("permission_denied");
    if (
      !Array.isArray(results) ||
      results.length !== 1 ||
      results[0].frameId !== frame.frameId ||
      (frame.browserDocument !== null && results[0].documentId !== frame.browserDocument)
    )
      failure("changed");
    const value = results[0].result;
    if (value?.error) {
      if (
        ![
          "no_media",
          "unsupported",
          "unavailable",
          "ambiguous",
          "changed",
          "permission_denied",
        ].includes(value.error)
      )
        failure("unavailable");
      return value;
    }
    if (value?.documentId !== frame.documentId || !ID.test(value?.media?.id ?? ""))
      failure("changed");
    return value;
  }
  async function read(before, command, { current: ownerCurrent = () => true } = {}) {
    const window = before?.window;
    const tab = window?.tab;
    if (
      window?.incognito !== false ||
      !integer(window.id) ||
      !integer(tab?.id) ||
      !ID.test(tab?.documentId ?? "") ||
      !publicURL(tab.url)
    )
      failure("private");
    if (
      !command ||
      !["media", "control", "artwork"].includes(command.operation) ||
      command.documentId !== tab.documentId
    )
      failure("invalid_request");
    const ticket = epoch;
    const current = () => ticket === epoch && ownerCurrent();
    if (!current()) failure("changed");
    const original = await inventory(tab.id);
    const top = original.find((f) => f.frameId === 0);
    if (
      top.url !== tab.url ||
      top.errorOccurred !== false ||
      (before.browserDocument !== undefined &&
        before.browserDocument !== null &&
        top.documentId !== null &&
        top.documentId !== before.browserDocument)
    )
      failure("changed");
    const permissions = [];
    const candidates = [];
    for (const listed of original) {
      if (!publicURL(listed.url) || listed.errorOccurred !== false) continue;
      const frame = await snapshot(tab.id, listed.frameId);
      if (
        !frame ||
        frame.url !== listed.url ||
        (listed.documentId !== null && frame.browserDocument !== listed.documentId)
      )
        failure("changed");
      const permitted = await allowed(frame);
      permissions.push({ frame, permitted });
      if (!permitted) continue;
      frame.documentId = await token(tab.id, frame, tab.documentId);
      const value = await execute(tab.id, frame, { operation: "media" }, current);
      if (value.error === "ambiguous") failure("ambiguous");
      if (["changed", "permission_denied"].includes(value.error)) failure(value.error);
      if (!value.error) candidates.push({ value, frame });
    }
    if (!current() || JSON.stringify(await inventory(tab.id)) !== JSON.stringify(original))
      failure("changed");
    for (const { frame, permitted } of permissions)
      if ((await allowed(frame)) !== permitted || !current()) failure("permission_denied");
    if (candidates.length !== 1) failure(candidates.length ? "ambiguous" : "no_media");
    const selected = candidates[0];
    const key = `${tab.id}:${tab.documentId}:${selected.value.media.id}`;
    if (command.operation !== "media") {
      if (!ID.test(command.mediaId ?? "")) failure("invalid_request");
      const prior = players.get(`${tab.id}:${tab.documentId}:${command.mediaId}`);
      if (
        !prior ||
        prior.windowId !== window.id ||
        command.mediaId !== selected.value.media.id ||
        !same(prior.frame, selected.frame) ||
        prior.frame.documentId !== selected.frame.documentId
      )
        failure("changed");
      const value = await execute(tab.id, selected.frame, command, current);
      if (value.error) failure(value.error);
      if (value.media.id !== command.mediaId) failure("changed");
      selected.value = value;
    }
    if (!current() || JSON.stringify(await inventory(tab.id)) !== JSON.stringify(original))
      failure("changed");
    if (players.size >= 256) players.delete(players.keys().next().value);
    players.set(key, {
      tabId: tab.id,
      topDocument: tab.documentId,
      windowId: window.id,
      frame: selected.frame,
    });
    return {
      value: { ...selected.value, documentId: tab.documentId },
      frame: selected.frame,
      target: targetFor(tab.id, selected.frame),
    };
  }
  return { read, invalidate, reset: () => invalidate() };
}

/** Fixed browser-metadata-only permission choices for the extension's own popup. */
export async function embeddedOrigins(api, tab, window) {
  if (
    window?.incognito !== false ||
    !integer(tab?.id) ||
    tab.windowId !== window.id ||
    !publicURL(tab.url)
  )
    return [];
  if (typeof api.webNavigation.getAllFrames !== "function") return [];
  const frames = await api.webNavigation.getAllFrames({ tabId: tab.id });
  if (!Array.isArray(frames) || frames.length > MAX_FRAMES) return [];
  const topOrigin = publicURL(tab.url).origin;
  const choices = new Map();
  for (const frame of frames) {
    const url = publicURL(frame?.url);
    if (!url || frame.frameId === 0 || frame.errorOccurred !== false || url.origin === topOrigin)
      continue;
    const origin = `${url.origin}/*`;
    if (!choices.has(origin))
      choices.set(origin, {
        origin,
        label: url.origin,
        granted: (await api.permissions.contains({ origins: [origin] })) === true,
      });
  }
  return [...choices.values()];
}
