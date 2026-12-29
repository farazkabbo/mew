/* Only fixed settings page IDs and viewport geometry cross this local UI boundary. */
"use strict";
const MAC_LOCAL_PAGES = ["start", "talk", "helpers", "privacy", "more"];
const MAC_ACCOUNT_SECTIONS = [
  "tutor",
  "voice",
  "appearance",
  "handwriting",
  "shortcuts",
  "improve",
  "devices",
  "about",
];
const MAC_SETTINGS_PAGES = [...MAC_LOCAL_PAGES, ...MAC_ACCOUNT_SECTIONS.map((id) => `acc-${id}`)];
const MAC_PAGE_LABELS = {
  start: "Start",
  talk: "Talking & keys",
  helpers: "Helpers",
  privacy: "Privacy",
  more: "More",
};
const MAC_PAGE_KEY = "neb.mac.settings.page";
const settingsElement = (id) => document.getElementById(id);
let currentSettingsPage = "start";
let accountPlacement = Promise.resolve();
function settingsFrame() {
  const box = settingsElement("settings-content").getBoundingClientRect();
  return { x: box.left, y: box.top, width: box.width, height: box.height };
}
function placeSettingsAccount(navigate = false) {
  // Serialize requests in click order. A queued request rechecks the current page before
  // reading geometry; a slow account load cannot replay an obsolete click over a local page.
  accountPlacement = accountPlacement
    .catch(() => undefined)
    .then(async () => {
      const page = currentSettingsPage;
      const account = page.startsWith("acc-");
      try {
        await window.__TAURI__.core.invoke("mac_settings_account_view", {
          section: account ? page.slice(4) : null,
          frame: account ? settingsFrame() : null,
          navigate,
        });
      } catch {
        if (currentSettingsPage === page && account)
          settingsElement("account-loading").textContent =
            "Couldn't open account settings. Open your notebook to sign in, then try again.";
      }
    });
  return accountPlacement;
}
function showSettingsPage(requested, focus = false) {
  const page = MAC_SETTINGS_PAGES.includes(requested) ? requested : "start";
  currentSettingsPage = page;
  const account = page.startsWith("acc-");
  settingsElement("local-settings").hidden = account;
  settingsElement("account-panel").hidden = !account;
  document.body.classList.toggle("account-mode", account);
  for (const id of MAC_SETTINGS_PAGES) {
    const tab = settingsElement(`tab-${id}`);
    tab.setAttribute("aria-selected", String(page === id));
    tab.tabIndex = page === id ? 0 : -1;
  }
  for (const group of document.querySelectorAll("[data-mac-page]"))
    group.hidden = group.dataset.macPage !== page;
  if (!account) settingsElement("settings-page-title").textContent = MAC_PAGE_LABELS[page];
  else settingsElement("account-loading").textContent = "Opening your account settings…";
  settingsElement("settings-content").scrollTop = 0;
  if (focus) settingsElement(`tab-${page}`).focus();
  try {
    localStorage.setItem(MAC_PAGE_KEY, page);
  } catch {
    /* Navigation works without storage. */
  }
  return placeSettingsAccount(true);
}
for (const page of MAC_SETTINGS_PAGES) {
  const tab = settingsElement(`tab-${page}`);
  tab.addEventListener("click", () => showSettingsPage(page));
  tab.addEventListener("keydown", (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step && !["Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const index =
      event.key === "Home"
        ? 0
        : event.key === "End"
          ? MAC_SETTINGS_PAGES.length - 1
          : (MAC_SETTINGS_PAGES.indexOf(page) + step + MAC_SETTINGS_PAGES.length) %
            MAC_SETTINGS_PAGES.length;
    void showSettingsPage(MAC_SETTINGS_PAGES[index], true);
  });
}
let storedSettingsPage = null;
try {
  storedSettingsPage = localStorage.getItem(MAC_PAGE_KEY);
} catch {
  /* Start is the fallback. */
}
void showSettingsPage(window.__NEB_OPEN_PAGE__ || storedSettingsPage || "start");
window.addEventListener("screen-coach:page", (event) => {
  if (MAC_SETTINGS_PAGES.includes(event.detail)) void showSettingsPage(event.detail);
});
window.addEventListener("resize", () => {
  if (currentSettingsPage.startsWith("acc-")) void placeSettingsAccount();
});
// WKWebView can update this layout without delivering a window resize event while
// another native child is active. Observe the content box after layout as well.
new ResizeObserver(() => {
  if (currentSettingsPage.startsWith("acc-")) void placeSettingsAccount();
}).observe(settingsElement("settings-content"));
