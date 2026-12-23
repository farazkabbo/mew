function nebMarkEditSource(request) {
  "use strict";
  const refused = () => JSON.stringify({ status: "refused" });
  const key = "__nebMarkEditSourceV1";
  const hex = (value, length) =>
    typeof value === "string" && value.length === length && /^[0-9a-f]+$/.test(value);
  const keys = request && Object.keys(request).sort().join(",");
  // The fixed native bridge uses this pure local operation for document binding.
  // Nothing opens, stores, logs or returns the supplied path.
  if (
    keys === "operation,value" &&
    request.operation === "fileKey" &&
    typeof request.value === "string" &&
    request.value.length <= 4096 &&
    /^\/(?:Users|Volumes)\//.test(request.value) &&
    !/[\x00-\x1f\x7f]|(?:^|\/)\.\.(?:\/|$)/.test(request.value)
  ) {
    return JSON.stringify({ file: sha256(request.value) });
  }
  const mutation = request?.operation === "apply" || request?.operation === "replace";
  if (
    !request ||
    !hex(request.token, 32) ||
    !hex(request.file, 64) ||
    ![
      "snapshot",
      "snapshotSelection",
      "armSelection",
      "resumeSelection",
      "current",
      "apply",
      "replace",
    ].includes(request.operation) ||
    keys !== (mutation ? "file,operation,text,token" : "file,operation,token")
  )
    return refused();

  function clear() {
    const prior = globalThis[key];
    globalThis[key] = undefined;
    if (prior) {
      clearTimeout(prior.timer);
      prior.view.contentDOM.removeEventListener("blur", prior.blur);
      globalThis.removeEventListener("blur", prior.windowBlur);
      globalThis.removeEventListener("focus", prior.windowFocus);
      globalThis.removeEventListener("focusin", prior.focusIn, true);
    }
  }
  function boundary(doc, offset) {
    if (offset <= 0 || offset >= doc.length) return true;
    const pair = doc.sliceString(offset - 1, offset + 1);
    return !(
      pair.charCodeAt(0) >= 0xd800 &&
      pair.charCodeAt(0) <= 0xdbff &&
      pair.charCodeAt(1) >= 0xdc00 &&
      pair.charCodeAt(1) <= 0xdfff
    );
  }
  function context() {
    if (
      globalThis.self !== globalThis.top ||
      location.origin !== "http://localhost" ||
      typeof MarkEdit !== "object" ||
      MarkEdit.editorConfig?.readOnlyMode !== false
    )
      return null;
    const view = MarkEdit.editorView;
    const state = view?.state;
    if (
      !view ||
      !state ||
      !view.hasFocus ||
      view.composing ||
      !document.hasFocus() ||
      state.readOnly ||
      state.facet(MarkEdit.codemirror.state.EditorState.readOnly) ||
      view.dom !== document.querySelector("#editor > .cm-editor") ||
      document.querySelectorAll(".cm-editor").length !== 1 ||
      document.querySelectorAll(
        "iframe,webview,input[type=password],[role=dialog],.cm-tooltip,.cm-panel",
      ).length !== 0 ||
      !view.contentDOM.contains(document.activeElement) ||
      state.doc.length > 4000000 ||
      state.selection.ranges.length !== 1
    )
      return null;
    const { from, to } = state.selection.main;
    if (
      !Number.isInteger(from) ||
      !Number.isInteger(to) ||
      from < 0 ||
      to < from ||
      to > state.doc.length ||
      !boundary(state.doc, from) ||
      !boundary(state.doc, to)
    )
      return null;
    return { view, state, from, to };
  }
  function matches(slot, current) {
    return (
      slot &&
      current &&
      slot.token === request.token &&
      slot.file === request.file &&
      Date.now() < slot.expires &&
      current.view === slot.view &&
      current.state === slot.state &&
      current.from === slot.from &&
      current.to === slot.to
    );
  }

  try {
    const current = context();
    if (!current) {
      clear();
      return refused();
    }
    if (request.operation === "snapshot" || request.operation === "snapshotSelection") {
      clear();
      const withSelection = request.operation === "snapshotSelection";
      if (withSelection && (current.to === current.from || current.to - current.from > 2000))
        return refused();
      const slot = {
        ...current,
        token: request.token,
        file: request.file,
        expires: Date.now() + 120000,
        consent: withSelection ? "waiting" : null,
      };
      const invalidate = () => {
        if (globalThis[key] === slot) clear();
      };
      // WebKit may retain the DOM focus node when the owning app deactivates. Only one
      // window deactivation/return is permitted, with the same original DOM control.
      slot.node = document.activeElement;
      slot.phase = "original";
      slot.blur = (event) => {
        if (
          slot.consent !== "armed" ||
          slot.phase === "returned" ||
          slot.elementBlurred ||
          event?.relatedTarget != null ||
          document.hasFocus()
        )
          return invalidate();
        slot.elementBlurred = true;
      };
      slot.windowBlur = () => {
        if (slot.consent !== "armed" || slot.phase !== "original" || document.hasFocus())
          return invalidate();
        slot.phase = "away";
      };
      slot.windowFocus = () => {
        if (
          slot.consent !== "armed" ||
          slot.phase !== "away" ||
          !document.hasFocus() ||
          document.activeElement !== slot.node
        )
          return invalidate();
        slot.phase = "returned";
      };
      slot.focusIn = (event) => {
        if (event.target !== slot.node) invalidate();
      };
      slot.timer = setTimeout(invalidate, 120000);
      current.view.contentDOM.addEventListener("blur", slot.blur);
      globalThis.addEventListener("blur", slot.windowBlur);
      globalThis.addEventListener("focus", slot.windowFocus);
      globalThis.addEventListener("focusin", slot.focusIn, true);
      globalThis[key] = slot;
      // The whole source stays in its owning webview; only its digest leaves this process.
      const revision = sha256(current.state.doc.toString());
      if (!matches(slot, context())) {
        clear();
        return refused();
      }
      return JSON.stringify({
        status: "ready",
        token: slot.token,
        revision,
        start: slot.from,
        end: slot.to,
        length: slot.state.doc.length,
        ...(withSelection && { selected: slot.state.doc.sliceString(slot.from, slot.to) }),
      });
    }
    const slot = globalThis[key];
    if (!matches(slot, current)) {
      clear();
      return refused();
    }
    if (request.operation === "armSelection" && slot.consent === "waiting") {
      slot.consent = "armed";
      slot.modalExpires = Date.now() + 40000;
      return JSON.stringify({ status: "armed" });
    }
    if (
      request.operation === "resumeSelection" &&
      slot.consent === "armed" &&
      slot.phase === "returned" &&
      document.activeElement === slot.node &&
      Date.now() < slot.modalExpires
    ) {
      slot.consent = "approved";
      return JSON.stringify({ status: "current" });
    }
    if (slot.consent !== null && slot.consent !== "approved") {
      clear();
      return refused();
    }
    if (request.operation === "current") return JSON.stringify({ status: "current" });
    // Consume before attempting a mutation: uncertainty can never authorize a retry.
    clear();
    if (
      !mutation ||
      (slot.from === slot.to) !== (request.operation === "apply") ||
      typeof request.text !== "string" ||
      [...request.text].length < 1 ||
      [...request.text].length > 12000 ||
      /[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]/.test(request.text)
    )
      return refused();
    // No await, event loop turn, generic command, snippet parsing or native call separates
    // this final state comparison from CodeMirror's synchronous source transaction.
    if (!matches(slot, context())) return refused();
    const annotations = [MarkEdit.codemirror.state.Transaction.userEvent.of("input.neb")];
    const isolate = MarkEdit.codemirror.commands.isolateHistory;
    if (!isolate || typeof isolate.of !== "function") return refused();
    annotations.push(isolate.of("full"));
    const transaction = slot.state.update({
      changes: { from: slot.from, to: slot.to, insert: request.text },
      annotations,
    });
    try {
      slot.view.dispatch(transaction);
      return JSON.stringify({
        status: slot.view.state.doc.eq(transaction.newDoc) ? "applied" : "uncertain",
      });
    } catch (_) {
      return JSON.stringify({ status: "uncertain" });
    }
  } catch (_) {
    clear();
    return refused();
  }

  // Fixed SHA-256, shared algorithm with the native media adapter. No runtime crypto,
  // network, source serialization or dependency is required in the owning webview.
  function sha256(value) {
    const utf8 = unescape(encodeURIComponent(value)),
      words = [];
    for (let i = 0; i < utf8.length; i++)
      words[i >> 2] = (words[i >> 2] || 0) | (utf8.charCodeAt(i) << (24 - (i % 4) * 8));
    words[utf8.length >> 2] =
      (words[utf8.length >> 2] || 0) | (0x80 << (24 - (utf8.length % 4) * 8));
    words[(((utf8.length + 8) >> 6) + 1) * 16 - 1] = utf8.length * 8;
    const h = [
      0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
      0x5be0cd19,
    ];
    const k = [
      0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
      0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
      0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
      0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
      0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
      0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
      0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
      0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
      0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
      0xc67178f2,
    ];
    const rotate = (v, n) => (v >>> n) | (v << (32 - n));
    for (let i = 0; i < words.length; i += 16) {
      const w = [];
      let [a, b, c, d, e, f, g, hh] = h;
      for (let j = 0; j < 64; j++) {
        if (j < 16) w[j] = words[i + j] | 0;
        else {
          const x = w[j - 15],
            y = w[j - 2];
          w[j] =
            ((rotate(x, 7) ^ rotate(x, 18) ^ (x >>> 3)) +
              w[j - 16] +
              (rotate(y, 17) ^ rotate(y, 19) ^ (y >>> 10)) +
              w[j - 7]) |
            0;
        }
        const t1 =
          (hh +
            (rotate(e, 6) ^ rotate(e, 11) ^ rotate(e, 25)) +
            ((e & f) ^ (~e & g)) +
            k[j] +
            w[j]) |
          0;
        const t2 =
          ((rotate(a, 2) ^ rotate(a, 13) ^ rotate(a, 22)) + ((a & b) ^ (a & c) ^ (b & c))) | 0;
        hh = g;
        g = f;
        f = e;
        e = (d + t1) | 0;
        d = c;
        c = b;
        b = a;
        a = (t1 + t2) | 0;
      }
      [a, b, c, d, e, f, g, hh].forEach((v, j) => {
        h[j] = (h[j] + v) | 0;
      });
    }
    return h.map((v) => ("00000000" + (v >>> 0).toString(16)).slice(-8)).join("");
  }
}
