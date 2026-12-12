/* Bundled settings only: explicit, device-local native app approvals. */
(() => {
  "use strict";
  const element = (id) => document.getElementById(id);
  const list = element("native-apps-list");
  const select = element("native-apps-candidate");
  const control = element("native-apps-control");
  const approve = element("native-apps-approve");
  const saved = element("native-apps-grants");
  const state = element("native-apps-state");
  let candidates = [];
  let grants = [];
  let busy = false;
  const text = (value) =>
    typeof value === "string" && value.trim().length > 0 && value.length <= 1024;
  const candidateValid = (item) =>
    item &&
    Number.isSafeInteger(item.pid) &&
    item.pid > 0 &&
    [item.launch, item.bundleId, item.codeHash, item.name, item.publisher].every(text);
  const grantValid = (item) =>
    item &&
    [item.id, item.name, item.publisher, item.bundleId].every(text) &&
    typeof item.control === "boolean";
  const selected = () => candidates.find((_, index) => String(index) === select.value);

  function controls() {
    list.disabled = busy;
    select.disabled = busy || candidates.length === 0;
    control.disabled = busy || selected()?.controlSupported !== true;
    approve.disabled = busy || !selected();
    for (const row of saved.children) row.children[1].disabled = busy;
  }
  function clearCandidates() {
    candidates = [];
    control.checked = false;
    select.replaceChildren();
    const option = document.createElement("option");
    option.value = "";
    option.textContent = "Choose a running app";
    select.append(option);
    select.value = "";
  }
  function renderGrants() {
    saved.replaceChildren();
    for (const grant of grants) {
      const row = document.createElement("p");
      const label = document.createElement("span");
      label.textContent = `${grant.name} · ${grant.publisher} · ${grant.control ? "Screen questions and editing" : "Screen questions only"}. `;
      const remove = document.createElement("button");
      remove.type = "button";
      remove.textContent = "Remove";
      remove.setAttribute("aria-label", `Remove ${grant.name} approval`);
      remove.addEventListener("click", () => {
        if (!busy && grants.includes(grant)) return request({ action: "remove", id: grant.id });
      });
      row.append(label, remove);
      saved.append(row);
    }
  }
  async function request(action) {
    if (busy) return;
    busy = true;
    clearCandidates();
    controls();
    state.textContent =
      action.action === "approve"
        ? "Waiting for confirmation on this Mac…"
        : "Checking local app approvals…";
    try {
      const view = await window.__TAURI__.core.invoke("mac_native_apps", { request: action });
      if (
        !view ||
        !Array.isArray(view.grants) ||
        !view.grants.every(grantValid) ||
        new Set(view.grants.map((grant) => grant.id)).size !== view.grants.length ||
        (action.action === "list" &&
          (!Array.isArray(view.candidates) || !view.candidates.every(candidateValid)))
      ) {
        throw new Error("Invalid native app response");
      }
      grants = view.grants;
      renderGrants();
      if (action.action === "list") {
        candidates = view.candidates;
        candidates.forEach((candidate, index) => {
          const option = document.createElement("option");
          option.value = String(index);
          option.textContent = `${candidate.name} · ${candidate.publisher}`;
          select.append(option);
        });
      }
      state.textContent = `${grants.length} saved app approvals.${action.action === "list" ? ` ${candidates.length} eligible running apps. Choose one to review.` : " List running apps to add an approval."}${view.reset === true ? " Saved approvals were reset; review them again." : ""}`;
    } catch {
      clearCandidates();
      state.textContent =
        "Other native apps are unavailable. Try List running apps again or update Neb. Your other settings remain available.";
    } finally {
      busy = false;
      controls();
    }
  }
  select.addEventListener("change", () => {
    control.checked = false;
    controls();
  });
  list.addEventListener("click", () => request({ action: "list" }));
  approve.addEventListener("click", () => {
    const candidate = selected();
    if (busy || !candidate) return;
    const { pid, launch, bundleId, codeHash } = candidate;
    return request({
      action: "approve",
      candidate: { pid, launch, bundleId, codeHash },
      control: candidate.controlSupported === true && control.checked === true,
    });
  });
  clearCandidates();
  void request({ action: "status" });
})();
