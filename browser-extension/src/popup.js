import { embeddedOrigins } from "./frames.js";
const api = globalThis.browser ?? globalThis.chrome;
const text = (id, value) => (document.getElementById(id).textContent = value);
const message = (value) => text("message", value);
async function refresh() {
  const state = await api.runtime.sendMessage({ type: "status" });
  text("profile", state.profileId ?? "Unavailable");
  text(
    "connection",
    state.connected
      ? "Browser connection open. Neb must approve this profile."
      : state.pairRequested
        ? "Waiting for Neb."
        : "This browser profile has not requested pairing.",
  );
  const tabs = await api.tabs.query({ active: true, lastFocusedWindow: true });
  const tab = tabs.length === 1 ? tabs[0] : null;
  const window = tab ? await api.windows.get(tab.windowId) : null;
  const choices = document.getElementById("embedded");
  choices.replaceChildren();
  const button = document.getElementById("enable");
  button.disabled = true;
  if (window?.incognito !== false) {
    text("website", "Private windows are never shared.");
    return;
  }
  try {
    const url = new URL(tab.url);
    if (!["http:", "https:"].includes(url.protocol) || url.username || url.password)
      throw new Error();
    button.dataset.origin = `${url.origin}/*`;
    text("website", url.origin);
    button.disabled = false;
    const players = await embeddedOrigins(api, tab, window);
    for (const player of players) {
      const row = document.createElement("div");
      const label = document.createElement("p");
      label.textContent = `${player.label}${player.granted ? " — media enabled" : " — embedded player"}`;
      row.append(label);
      if (!player.granted) {
        const grant = document.createElement("button");
        grant.type = "button";
        grant.className = "secondary";
        grant.textContent = `Enable media on ${player.label}`;
        grant.addEventListener("click", async () => {
          try {
            // Keep the exact, visibly labelled origin request in this user gesture.
            const allowed = await api.permissions.request({ origins: [player.origin] });
            await api.runtime.sendMessage({ type: "refresh" });
            message(
              allowed
                ? "Embedded player media enabled. Reload the page to enable its registered next/previous controls."
                : "Embedded player permission was not granted.",
            );
            await refresh();
          } catch {
            message("Embedded player permission could not be requested.");
          }
        });
        row.append(grant);
      }
      choices.append(row);
    }
  } catch {
    text("website", "Open a regular HTTP or HTTPS website to enable media.");
  }
}
document.getElementById("pair").addEventListener("click", async () => {
  try {
    const result = await api.runtime.sendMessage({ type: "pair" });
    message(result.message ?? result.error ?? "Pairing requested.");
    await refresh();
  } catch {
    message("Open Neb and install its browser connection first.");
  }
});
document.getElementById("unpair").addEventListener("click", async () => {
  await api.runtime.sendMessage({ type: "unpair" });
  message("This profile is disconnected. Remove its pairing in Neb to revoke native trust.");
  await refresh();
});
document.getElementById("enable").addEventListener("click", async (event) => {
  const origin = event.currentTarget.dataset.origin;
  if (!origin) return;
  // Must be called directly from the toolbar button gesture, never from a native hotkey.
  try {
    const allowed = await api.permissions.request({ origins: [origin] });
    await api.runtime.sendMessage({ type: "refresh" });
    message(
      allowed
        ? "Website media enabled. Reload the page to enable its registered next/previous controls. You can revoke access in browser extension settings."
        : "Website media permission was not granted.",
    );
  } catch {
    message("Website media permission could not be requested.");
  }
});
void refresh().catch(() => message("The browser connection is unavailable."));
