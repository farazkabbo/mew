// Refreshes can arrive together from startup, permission events, and the popup.
// Serialize them and read permissions only when a refresh starts, so an older
// snapshot cannot overwrite a newer grant.
const pendingRefreshes = new WeakMap();

export function syncMediaActionHooks(api) {
  const previous = pendingRefreshes.get(api) ?? Promise.resolve();
  const next = previous.catch(() => false).then(() => syncCurrentMediaActionHooks(api));
  pendingRefreshes.set(api, next);
  return next;
}

/** Only exact website origins explicitly granted by the user receive future document hooks. */
async function syncCurrentMediaActionHooks(api) {
  if (
    !api.permissions.getAll ||
    !api.scripting.getRegisteredContentScripts ||
    !api.scripting.registerContentScripts ||
    !api.scripting.unregisterContentScripts
  )
    return false;
  try {
    const granted = await api.permissions.getAll();
    const origins = [
      ...new Set(
        (granted.origins ?? []).filter((value) => {
          try {
            const u = new URL(value);
            return (
              ["https:", "http:"].includes(u.protocol) &&
              !u.username &&
              !u.password &&
              !u.hostname.includes("*") &&
              value === `${u.origin}/*`
            );
          } catch {
            return false;
          }
        }),
      ),
    ]
      .sort()
      .slice(0, 64);
    const scripts = await api.scripting.getRegisteredContentScripts();
    const owned = scripts.filter((s) => s.id.startsWith("neb-media-actions-"));
    const wanted = await Promise.all(
      origins.map(async (origin) => {
        const bytes = new Uint8Array(
          await crypto.subtle.digest("SHA-256", new TextEncoder().encode(origin)),
        );
        const id = Array.from(bytes, (b) => b.toString(16).padStart(2, "0"))
          .join("")
          .slice(0, 24);
        return {
          id: `neb-media-actions-${id}`,
          matches: [origin],
          js: ["media-session-hook.js"],
          allFrames: true,
          runAt: "document_start",
          world: "MAIN",
          persistAcrossSessions: true,
        };
      }),
    );
    if (
      JSON.stringify(owned.map((s) => [s.id, s.matches]).sort()) ===
      JSON.stringify(wanted.map((s) => [s.id, s.matches]).sort())
    )
      return true;
    if (owned.length) await api.scripting.unregisterContentScripts({ ids: owned.map((s) => s.id) });
    if (wanted.length) await api.scripting.registerContentScripts(wanted);
    return true;
  } catch {
    return false;
  }
}
