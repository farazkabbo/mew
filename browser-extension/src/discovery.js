/** Explicit media-panel discovery only. Never supplies capture or native input authority. */
const fail = (code) => {
  throw new Error(code);
};
export async function discoverMedia(api, { current, identify, read }) {
  if (typeof api.windows.getAll !== "function") fail("unsupported");
  let live = true,
    timer;
  const deadline = Date.now() + 1500;
  const valid = () => live && current() && Date.now() < deadline;
  async function inventory() {
    const all = await api.windows.getAll({ populate: true, windowTypes: ["normal"] });
    if (!Array.isArray(all) || all.length > 8) fail("ambiguous");
    if (!valid()) fail("changed");
    if (all.some((w) => w.incognito !== true && w.incognito !== false)) fail("private");
    const normal = all.filter((w) => w.incognito === false && w.state !== "minimized");
    if (
      normal.some((w) => w.type !== "normal" || !Number.isSafeInteger(w.id) || w.id < 0) ||
      new Set(normal.map((w) => w.id)).size !== normal.length
    )
      fail("changed");
    // Bound all tab metadata before injecting anything, including windows without a player.
    let totalTabs = 0;
    const tabIds = new Set();
    for (const window of normal) {
      if (!Array.isArray(window.tabs) || window.tabs.length > 32) fail("ambiguous");
      totalTabs += window.tabs.length;
      if (totalTabs > 64) fail("ambiguous");
      if (window.tabs.filter((tab) => tab.active === true).length !== 1) fail("changed");
      for (const tab of window.tabs) {
        if (tab.incognito === true) fail("private");
        if (
          !Number.isSafeInteger(tab.id) ||
          tab.id < 0 ||
          tabIds.has(tab.id) ||
          typeof tab.active !== "boolean" ||
          typeof tab.url !== "string" ||
          typeof tab.title !== "string" ||
          (tab.windowId !== undefined && tab.windowId !== window.id)
        )
          fail("changed");
        tabIds.add(tab.id);
      }
    }
    return normal
      .map((w) => ({
        id: w.id,
        left: w.left,
        top: w.top,
        width: w.width,
        height: w.height,
        focused: w.focused,
        state: typeof w.state === "string" ? w.state : null,
        tabs: w.tabs
          .map((tab) => ({
            id: tab.id,
            // Browser metadata may contain page-controlled strings. Bound them
            // before retaining or serializing a multi-tab inventory.
            url: tab.url.length <= 2000 ? tab.url : null,
            title: tab.title.slice(0, 200).replace(/[\u0000-\u001f\u007f]/g, " "),
            active: tab.active,
            discarded: typeof tab.discarded === "boolean" ? tab.discarded : null,
          }))
          .sort((a, b) => a.id - b.id),
      }))
      .sort((a, b) => a.id - b.id);
  }
  const work = async () => {
    const before = await inventory(),
      found = [];
    for (const window of before) {
      if (!valid()) fail("changed");
      const candidates = [];
      for (const tab of window.tabs) {
        if (!valid()) fail("changed");
        // Inactive tabs with unknown load state cannot establish a live player.
        if (tab.url === null || tab.discarded === true || (!tab.active && tab.discarded !== false))
          continue;
        const identity = await identify(window.id, true, tab.id);
        if (identity === null) continue;
        if ((await api.permissions.contains({ origins: [identity.origin] })) !== true) continue;
        try {
          const candidate = await read(identity, valid);
          if (candidate) candidates.push(candidate);
        } catch (error) {
          if (
            !["no_media", "permission_denied", "unsupported", "unavailable"].includes(
              error?.message,
            )
          )
            throw error;
        }
      }
      // The native wire deliberately carries one candidate per window. Prefer its
      // sole playing source; never combine players or guess among paused sources.
      const playing = candidates.filter((candidate) => candidate.media.playing);
      if (playing.length > 1 || (playing.length === 0 && candidates.length > 1)) fail("ambiguous");
      const selected = playing[0] ?? candidates[0];
      if (selected) found.push(selected);
      if (found.length > 4) fail("ambiguous");
    }
    const permissions = await Promise.all(
      found
        .flatMap((c) => c.origins)
        .map((origin) => api.permissions.contains({ origins: [origin] })),
    );
    if (permissions.some((granted) => granted !== true)) fail("permission_denied");
    const after = await inventory();
    if (!valid() || JSON.stringify(before) !== JSON.stringify(after)) fail("changed");
    return found.map(({ window, media }) => ({ window, media }));
  };
  try {
    return await Promise.race([
      work(),
      new Promise((_, reject) => {
        timer = setTimeout(() => reject(new Error("unavailable")), 1500);
      }),
    ]);
  } finally {
    live = false;
    clearTimeout(timer);
  }
}
