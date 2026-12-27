# Local + cloud hybrid (WS-5): L1–L2

The spec `LOCAL_AI_HYBRID.md` wasn't in the repo or the upload, so this follows the master
plan's WS-5 text. Flag: `LOCAL_HYBRID` (off).

Reviewed on `feature/macbook`, 2026-12-26: this is partial infrastructure, not the full offline
product. Windows and Mac both have native OCR; the optional in-browser Mew gate falls back to
the server when unavailable or uncertain. whisper.cpp, a local semantic index across notes/cards/
Handoffs, Foundry Local, the proposed tier router, offline work queue and L7 egress acceptance
workflow are not implemented. The full L1–L7 spec remains absent; the direction export does not
define every intermediate acceptance criterion. See [the direction audit](PRODUCT_DIRECTION_REVIEW.md).

## L1: one redaction choke point (built)

- `packages/shared/src/redact.ts` `redact()`: private keys, JWTs, provider API keys (GitHub,
  AWS, Google, `sk-…`, Supabase secrets, neb device tokens), `password: …` pairs, secret URL
  parameters, email addresses and Luhn-valid card numbers. High-precision only, so maths, ids,
  dates and ordinary numbers are never changed (fixtures in `redact.test.ts`, 20 cases).
- Frontend Gemini generation text passes it (`frontend/src/server/gemini.ts` `outbound`, inside
  `params`), and frontend ElevenLabs speech text does too (`elevenlabs.ts`). Redaction logs
  contain counts (`[redact] purpose: …`).
- **Scope gap:** FastAPI's `courses/embeddings.py` calls `client.models.embed_content` with its
  own text inputs. It does not pass through that TypeScript gateway. This existing retrieval
  contract is not changed here, but L1 must not be described as a verified app-wide gateway for
  every provider integration. Audit/consolidate the other transports before claiming the L7 guarantee.
- Pictures are covered on the computer before they leave (`desktop/…/privacy/redact.rs`,
  unchanged). Handoff's preview keeps its fuller redactor (phones, addresses, entropy), because a
  person reviews it.

## L2: native OCR and text-first prompting (decision built, not wired)

- Windows OCR already runs on the computer (`win/ocr.rs`).
- Mac OCR runs locally through Apple Vision (`desktop/src-tauri/native/macos/ScreenCapture.swift`).
- `desktop/…/screen/text_first.rs` `choose()` decides per question whether the words OCR read are
  enough (≥ 6 words, confident, ≥ 35 % of the area is text, and the question isn't about how
  something looks: chart, diagram, colour, where…). Tests: 3.
- **Not wired yet:** sending text instead of the picture needs the circle-ask route to accept a
  text-only body and the device pipeline to branch on `choose()`. That's the next step, behind
  `LOCAL_HYBRID`.

## Cloud calls per question: before / after

Not measured in this run: it needs real usage (or a scripted desktop session) with the
`onUsage` listener in `gemini.ts` counting calls per question id. Expected effect of L2 is on
**tokens per call** (a picture is 560–1120 input tokens), not on the number of calls; local
answers (L3+) are what reduce calls. Fill the table after a measured session:

| Flow                  | Calls per question before | After                         |
| --------------------- | ------------------------- | ----------------------------- |
| Circle & ask          | to measure                | to measure                    |
| Notes Check           | to measure                | to measure                    |
| Neb's hand (per step) | 1 look = 1 call           | unchanged (needs the picture) |
