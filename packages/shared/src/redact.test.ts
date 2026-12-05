import { describe, expect, it } from "vitest";

import { redact, redactedTotal } from "./redact";

/** Redaction fixtures for the outbound choke point (master plan WS-1/WS-5; never skipped). */
describe("redact(): the outbound choke point", () => {
  it.each([
    ["an email", "mail ada.lovelace@example.co.uk now", "mail [hidden email] now"],
    ["a card (Luhn)", "card 4111 1111 1111 1111 exp", "card [hidden card] exp"],
    ["a GitHub token", "ghp_abcdefghijklmnopqrstuvwxyz0123456789", "[hidden secret]"],
    ["an AWS key", "AKIAIOSFODNN7EXAMPLE", "[hidden secret]"],
    ["a Google key", "AIzaSyA1234567890abcdefghijklmnopqrstuv", "[hidden secret]"],
    ["an OpenAI-style key", "sk-proj-abcdefghijklmnopqrstuvwx", "[hidden secret]"],
    ["a Supabase secret", "sb_secret_abcdefghijklmnop1234", "[hidden secret]"],
    ["a neb device token", "Bearer mewdt_abcdefghijklmnop1234", "Bearer [hidden secret]"],
    ["a password pair", "password: hunter2!", "password: [hidden secret]"],
    [
      "a JWT",
      "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ1c2VyXzEyMyJ9.c2lnbmF0dXJlLXZhbHVl",
      "[hidden secret]",
    ],
    [
      "a secret URL parameter",
      "https://x.example/cb?state=ok&access_token=abc123&page=2",
      "https://x.example/cb?state=ok&access_token=hidden&page=2",
    ],
    [
      "a private key",
      "-----BEGIN RSA PRIVATE KEY-----\nMIIabc\n-----END RSA PRIVATE KEY-----",
      "[hidden secret]",
    ],
  ])("hides %s", (_, input, output) => {
    const out = redact(input);
    expect(out.text).toBe(output);
    expect(redactedTotal(out.counts)).toBeGreaterThan(0);
  });

  it.each([
    "Solve 2x + 3 = 7 for x.",
    "The answer is 1234567890123 (not a card: fails Luhn).",
    "lineId 33333333-3333-4333-8333-333333333333, blockId b12",
    '{"goal":"open the insert tab","doneSoFar":["Clicked Home."]}',
    "F = ma, MAX = 5, E = mc^2",
    "Call 555 123 4567 tomorrow at 10:30.",
    "https://en.wikipedia.org/wiki/Water_cycle?page=2",
    "6.02 × 10^23 particles in 2026-12-05",
  ])("leaves ordinary text alone: %s", (input) => {
    expect(redact(input).text).toBe(input);
  });
});
