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
    const all = await api.windows.getAll({ populate: false, windowTypes: ["normal"] });
    if (!Array.isArray(all) || all.length > 8) fail("ambiguous");
    if (!valid()) fail("changed");
    if (all.some((w) => w.incognito !== true && w.incognito !== false)) fail("private");
    const normal = all.filter((w) => w.incognito === false && w.state !== "minimized");
    if (
      normal.some((w) => w.type !== "normal" || !Number.isSafeInteger(w.id) || w.id < 0) ||
      new Set(normal.map((w) => w.id)).size !== normal.length
    )
      fail("changed");
    return normal
      .map((w) => ({
        id: w.id,
        left: w.left,
        top: w.top,
        width: w.width,
        height: w.height,
        focused: w.focused,
        state: typeof w.state === "string" ? w.state : null,
      }))
      .sort((a, b) => a.id - b.id);
  }
  const work = async () => {
    const before = await inventory(),
      found = [];
    for (const window of before) {
      if (!valid()) fail("changed");
      const identity = await identify(window.id, true);
      if (identity === null) continue;
      if (!(await api.permissions.contains({ origins: [identity.origin] }))) continue;
      try {
        const candidate = await read(identity, valid);
        if (candidate) found.push(candidate);
      } catch (error) {
        if (
          !["no_media", "permission_denied", "unsupported", "unavailable"].includes(error?.message)
        )
          throw error;
      }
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
