/**
 * The one outbound redaction choke point (master plan rule 5, WS-5 L1). Every text that leaves
 * our server for a model or a voice (Gemini, ElevenLabs) passes `redact()` first
 * (`frontend/src/server/gemini.ts`, `elevenlabs.ts`). Pictures are covered on the device before
 * they're sent (`desktop/src-tauri/src/screen/privacy/redact.rs`).
 *
 * Only high-precision detectors run here, so a maths question, an id or a long number is never
 * mangled: private keys, JWTs, provider API keys, `password: …` pairs, secret URL parameters,
 * email addresses and card numbers that pass the Luhn check. Handoff's preview runs the fuller
 * set (`handoff.ts` `redactText`: phones, addresses, high-entropy tokens) because a person
 * reviews it first.
 */

export type RedactionCounts = Readonly<Record<"secret" | "email" | "card", number>>;

const SECRET_PARAMS =
  /^(?:token|access_token|refresh_token|id_token|api_key|apikey|sig|signature|sessionid|password|client_secret)$/i;

const SECRETS: readonly RegExp[] = [
  /-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----/g,
  /\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}/g,
  /\b(?:sk|rk)-(?:live|test|proj|ant)?[A-Za-z0-9_-]{20,}/g,
  /\bgh[pousr]_[A-Za-z0-9]{30,}/g,
  /\bxox[abposr]-[A-Za-z0-9-]{10,}/g,
  /\bAKIA[0-9A-Z]{16}\b/g,
  /\bAIza[0-9A-Za-z_-]{35}\b/g,
  /\bsb_secret_[A-Za-z0-9_-]{16,}/g,
  /\bmewdt_[A-Za-z0-9_-]{16,}/g,
];

const PASSWORD_PAIR = /(\b(?:password|passwd|pwd|passcode)\b\s*[:=]\s*)(\S+)/gi;
const EMAIL = /\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b/g;
const CARD = /\b(?:\d[ -]?){12,18}\d\b/g;
const URL = /https?:\/\/[^\s"'<>]+/g;

function luhn(digits: string): boolean {
  let sum = 0;
  for (let i = 0; i < digits.length; i++) {
    let d = Number(digits[digits.length - 1 - i]);
    if (i % 2 === 1) {
      d *= 2;
      if (d > 9) d -= 9;
    }
    sum += d;
  }
  return sum % 10 === 0;
}

/** `text` with secrets, emails and card numbers replaced, and how many of each (counts only). */
export function redact(text: string): { text: string; counts: RedactionCounts } {
  const counts = { secret: 0, email: 0, card: 0 };
  let out = text.replace(URL, (url) =>
    url.replace(/([?&])([^=&#\s]+)=([^&#\s]*)/g, (all, sep: string, name: string) => {
      if (!SECRET_PARAMS.test(name)) return all;
      counts.secret += 1;
      return `${sep}${name}=hidden`;
    }),
  );
  for (const pattern of SECRETS) {
    out = out.replace(pattern, () => {
      counts.secret += 1;
      return "[hidden secret]";
    });
  }
  out = out.replace(PASSWORD_PAIR, (_, key: string) => {
    counts.secret += 1;
    return `${key}[hidden secret]`;
  });
  out = out.replace(EMAIL, () => {
    counts.email += 1;
    return "[hidden email]";
  });
  out = out.replace(CARD, (m) => {
    const digits = m.replace(/\D/g, "");
    if (digits.length < 13 || digits.length > 19 || !luhn(digits)) return m;
    counts.card += 1;
    return "[hidden card]";
  });
  return { text: out, counts };
}

/** How many things `redact` hid in all. */
export function redactedTotal(counts: RedactionCounts): number {
  return counts.secret + counts.email + counts.card;
}
