// Source/protocol policy only. Source text stays in the extension's memory.
function requireValue(value) {
  if (!value) throw new Error("Neb source edit refused");
}

function unicode(value) {
  requireValue(typeof value === "string");
  for (let i = 0; i < value.length; i++) {
    const c = value.charCodeAt(i);
    if (c >= 0xd800 && c <= 0xdbff) {
      const next = value.charCodeAt(++i);
      requireValue(next >= 0xdc00 && next <= 0xdfff);
    } else requireValue(c < 0xdc00 || c > 0xdfff);
  }
}

function boundary(source, index) {
  return (
    index === 0 ||
    index === source.length ||
    !(
      source.charCodeAt(index - 1) >= 0xd800 &&
      source.charCodeAt(index - 1) <= 0xdbff &&
      source.charCodeAt(index) >= 0xdc00 &&
      source.charCodeAt(index) <= 0xdfff
    )
  );
}

// SHA-256 over UTF-8. Nova exposes randomUUID but no public digest API.
function digest(source) {
  unicode(source);
  const bytes = new TextEncoder().encode(source);
  const data = new Uint8Array(Math.ceil((bytes.length + 9) / 64) * 64);
  data.set(bytes);
  data[bytes.length] = 0x80;
  const view = new DataView(data.buffer);
  view.setUint32(data.length - 4, bytes.length * 8, false);
  const k = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
  ];
  const h = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
  ];
  const w = new Uint32Array(64);
  const r = (x, n) => (x >>> n) | (x << (32 - n));
  try {
    for (let offset = 0; offset < data.length; offset += 64) {
      for (let i = 0; i < 16; i++) w[i] = view.getUint32(offset + i * 4, false);
      for (let i = 16; i < 64; i++) {
        const a = w[i - 15],
          b = w[i - 2];
        w[i] =
          (w[i - 16] +
            (r(a, 7) ^ r(a, 18) ^ (a >>> 3)) +
            w[i - 7] +
            (r(b, 17) ^ r(b, 19) ^ (b >>> 10))) >>>
          0;
      }
      let [a, b, c, d, e, f, g, j] = h;
      for (let i = 0; i < 64; i++) {
        const t1 = (j + (r(e, 6) ^ r(e, 11) ^ r(e, 25)) + ((e & f) ^ (~e & g)) + k[i] + w[i]) >>> 0;
        const t2 = ((r(a, 2) ^ r(a, 13) ^ r(a, 22)) + ((a & b) ^ (a & c) ^ (b & c))) >>> 0;
        j = g;
        g = f;
        f = e;
        e = (d + t1) >>> 0;
        d = c;
        c = b;
        b = a;
        a = (t1 + t2) >>> 0;
      }
      [a, b, c, d, e, f, g, j].forEach((v, i) => {
        h[i] = (h[i] + v) >>> 0;
      });
    }
    return h.map((v) => v.toString(16).padStart(8, "0")).join("");
  } finally {
    bytes.fill(0);
    data.fill(0);
    w.fill(0);
  }
}

function snapshot(source, start, end, stamp) {
  unicode(source);
  requireValue(
    source.length <= 4000000 &&
      Number.isSafeInteger(start) &&
      Number.isSafeInteger(end) &&
      start >= 0 &&
      start <= end &&
      end <= source.length &&
      boundary(source, start) &&
      boundary(source, end),
  );
  return { source, start, end, stamp, revision: digest(source), length: source.length };
}

function equal(a, b) {
  return (
    a.source === b.source &&
    a.start === b.start &&
    a.end === b.end &&
    a.stamp === b.stamp &&
    a.document === b.document
  );
}

function exact(value, fields) {
  requireValue(
    value !== null &&
      typeof value === "object" &&
      !Array.isArray(value) &&
      Object.keys(value).length === fields.length &&
      fields.every((k) => Object.hasOwnProperty.call(value, k)),
  );
}

function uuid(value) {
  requireValue(
    typeof value === "string" &&
      /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(value),
  );
}

function text(value) {
  unicode(value);
  requireValue(
    [...value].length >= 1 &&
      [...value].length <= 12000 &&
      !/[\x00-\x08\x0b\x0c\x0e-\x1f]/.test(value),
  );
}

function host(value) {
  exact(value, ["type", "version", "idePid"]);
  requireValue(
    value.type === "host" &&
      value.version === 1 &&
      Number.isSafeInteger(value.idePid) &&
      value.idePid > 0 &&
      value.idePid <= 2147483647,
  );
  return value.idePid;
}

function context(s, clock) {
  const session = clock.uuid(),
    document = s.document || clock.uuid();
  uuid(session);
  uuid(document);
  return {
    version: 1,
    session,
    document,
    revision: s.revision,
    start: s.start,
    end: s.end,
    length: s.length,
  };
}

function checkClock(target, clock, started) {
  let last = started;
  return (expiry) => {
    const now = clock.now();
    requireValue(now >= last && now < expiry && target.current());
    last = now;
  };
}

async function transact(io, s, pid, target, clock) {
  const started = clock.now();
  const current = checkClock(target, clock, started);
  const echo = context(s, clock);
  current(started + 5000);
  await io.write({ type: "hello", ...echo, ide: "nova", idePid: pid });
  const offer = await io.read();
  return complete(io, target, clock, current, started + 5000, echo, offer);
}

async function rewrite(io, s, pid, target, clock) {
  const started = clock.now();
  const current = checkClock(target, clock, started);
  const echo = context(s, clock);
  const selected = s.source.slice(s.start, s.end);
  requireValue(
    selected.trim().length > 0 &&
      selected.length <= 2000 &&
      !/(?![\n\t])[\p{Cc}\p{Cf}]/u.test(selected),
  );
  current(started + 5000);
  await io.write({ type: "rewrite", ...echo, ide: "nova", idePid: pid });
  const requested = await io.read();
  exact(requested, ["type", "version", "request"]);
  requireValue(requested.type === "selectionRequest" && requested.version === 1);
  uuid(requested.request);
  current(started + 5000);
  await io.write({
    type: "selection",
    version: 1,
    request: requested.request,
    selection: selected,
  });
  const arm = await io.read();
  exact(arm, ["type", "version", "request", "selection"]);
  requireValue(
    arm.type === "arm" &&
      arm.version === 1 &&
      arm.request === requested.request &&
      arm.selection === selected,
  );
  current(started + 10000);
  const consentDeadline = clock.now() + 30000;
  await io.write({ type: "armed", version: 1, request: arm.request });
  // Neb presents its own exact-text confirmation and restores the original focused control.
  const resume = await io.read();
  exact(resume, ["type", "version", "request", "challenge"]);
  uuid(resume.challenge);
  requireValue(
    resume.type === "resume" &&
      resume.version === 1 &&
      resume.request === arm.request &&
      resume.challenge !== arm.request,
  );
  current(consentDeadline);
  await io.write({ type: "current", version: 1, request: resume.challenge });
  // HTTP preparation may outlive that check. A fresh challenge at the actual send boundary
  // must still match this original Source instance and its immutable revision/selection.
  const checks = [];
  for (let index = 0; index < 2; index++) {
    const verify = await io.read();
    exact(verify, ["type", "version", "request", "challenge"]);
    uuid(verify.challenge);
    requireValue(
      verify.type === "verify" &&
        verify.version === 1 &&
        verify.request === arm.request &&
        verify.challenge !== arm.request &&
        verify.challenge !== resume.challenge &&
        !checks.includes(verify.challenge),
    );
    current(started + 130000);
    checks.push(verify.challenge);
    await io.write({ type: "current", version: 1, request: verify.challenge });
  }
  const offer = await io.read();
  requireValue(
    offer.request !== arm.request &&
      offer.request !== resume.challenge &&
      !checks.includes(offer.request),
  );
  current(started + 130000);
  return complete(io, target, clock, current, clock.now() + 5000, echo, offer);
}

async function complete(io, target, clock, current, deadline, echo, offer) {
  exact(offer, ["type", ...Object.keys(echo), "request", "text", "expiresAtUnixMs"]);
  requireValue(offer.type === "offer");
  for (const key of Object.keys(echo)) requireValue(offer[key] === echo[key]);
  uuid(offer.request);
  text(offer.text);
  const expiry = offer.expiresAtUnixMs;
  requireValue(Number.isSafeInteger(expiry) && expiry <= clock.now() + 120000);
  current(Math.min(expiry, deadline));
  const ready = { type: "ready", ...echo, request: offer.request };
  await io.write(ready);
  const commit = await io.read();
  exact(commit, ["type", ...Object.keys(echo), "request", "expiresAtUnixMs"]);
  requireValue(
    commit.type === "commit" &&
      commit.request === offer.request &&
      commit.expiresAtUnixMs === expiry,
  );
  for (const key of Object.keys(echo)) requireValue(commit[key] === echo[key]);
  current(Math.min(expiry, deadline));
  // A lost result is never retried. The target returns unknown after an uncertain queued edit.
  const applied = await target.apply(offer.text, expiry, deadline);
  const status = applied === true ? "applied" : applied === false ? "refused" : "unknown";
  offer.text = "";
  await io.write({
    type: "result",
    version: 1,
    request: offer.request,
    session: echo.session,
    document: echo.document,
    status,
  });
  return applied;
}

module.exports = {
  requireValue,
  unicode,
  snapshot,
  equal,
  exact,
  uuid,
  text,
  digest,
  host,
  rewrite,
  transact,
};
