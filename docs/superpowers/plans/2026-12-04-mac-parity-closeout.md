# Mac parity closeout implementation plan

> **For agentic workers:** Use superpowers:subagent-driven-development or superpowers:executing-plans. Continue the user-approved Mac parity work; do not restart design approval.

**Goal:** Close the actionable gaps in the Windows/Mac comparison and establish the remaining platform constraints with evidence.

**Architecture:** Keep one shared Tauri app. Extend the existing native adapters and browser companion; preserve explicit permissions, source identity, cancellation and privacy checks. Never broaden capture by treating unknown/private state as safe.

**Tech Stack:** Rust/Tauri, AppKit and public macOS APIs, JavaScript browser extension, React/TypeScript, existing Swift bridges.

**Spec:** The user's request to finish the gaps reported in the preceding Windows/Mac review; `docs/MAC_PARITY.md` records the existing contracts.

## Global constraints

- Work on `feature/macbook`; preserve Windows behavior and existing data.
- macOS 14 minimum; Cargo's declared minimum Rust version remains authoritative.
- No private Apple APIs, personal screen capture, real desktop input or paid provider calls in automated checks.
- No developer-team credentials are available. Buildable source is separate from signed distribution and OS acceptance.
- User already authorized agents, review, testing, committing, pushing and updating PR #40. Do not merge.

## Review focus

- A failed player read must not authorize a stale control or retry an uncertain mutation.
- App discovery must reject ambiguous names, unsafe executables and paths outside approved install roots.
- New browser/window support must retain exact process/window/document ownership and private-state refusal.
- Safari native messages must not bypass the existing authenticated peer and pairing boundary.
- Frontend shortcut instructions must match actual native bindings and retain Windows instructions.

## Tasks

- [x] **Media:** Add regression tests for native permission/timeout failure alongside healthy browser playback. Isolate read-only provider failures; never replay failed controls. Improve native control capability evidence where public player contracts support it. Investigate broader browser discovery without weakening target identity. Run native/JXA/extension tests and independent review.
- [x] **App discovery:** Extract bounded installed-app discovery into a focused Mac module. Add synthetic filesystem tests for user/nested Applications, display names, ambiguity, symlinks and blocked tools. Match only validated installed bundles, revalidate before opening, and preserve cancellation. Run native tests and review.
- [x] **Shortcut UI:** Add Mac Screen Coach instructions to the shared Shortcuts page using the registered native bindings. Extend browser acceptance tests; retain Windows help and registration-failure guidance. Run lint/types and affected E2Es.
- [ ] **Safari:** Inspect official Safari native-messaging requirements and the existing authenticated relay. Implement and build a compatible containing extension if the current toolchain permits a complete safe path. Otherwise record the exact missing signing/runtime prerequisite and source changes still required; do not claim a manifest is a finished integration.
- [ ] **Capture/platform feasibility:** Trace application-focus contracts, background window limits, external recording exclusion and system media APIs. Extend only positively verified public contracts with regression tests. Record unsupported cases explicitly rather than bypassing privacy checks.
- [ ] **Closeout:** Independent correctness/security reviews; workspace check; full native tests and strict Clippy; synthetic bridge checks; Mac app build/signature verification; relevant/full browser CI. Update parity and manual-testing documents, commit/push, update PR and verify final-head checks.

## Execution record

- Starting head: `0d72ffc`; fresh `origin/main`: `07bcb37`, already included. Working tree clean.
- Xcode is installed. Apple Developer team/signing material remains unavailable.
- Ruling: continue the accepted implementation approach without another approval round; the user explicitly asked to finish the reviewed gaps.

- Media verification: regression-first provider policy (1/4 before, 4/4 after); inactive-tab extension suite 66/66; review fixed same-video tab substitution and unbounded inventory strings.
- App discovery: first positive synthetic case failed before implementation; canonical-root escape and cancellation checks added; independent review drove cheap local-only scan cancellation with full authorization before launch.
- Capture: both positive background-browser regressions failed before implementation; account/profile/process/window/document refusal cases added. Independent source review found no bypass in the final capture path.
- Local final checks: workspace formatting/lint/types/tests passed; 613 native app + 10 helper tests passed (two opt-in native tests ignored); strict all-target Clippy passed; full browser suite 128 passed, two platform-specific skips; production audit and secret scan clear. Mac debug app rebuilt and development signatures verified.
- Historical checkpoint (superseded by `2026-12-04-safari-native.md`): Safari was **not complete**. The unsigned Xcode containing-app/extension template builds. Public SFSafariApplication.getHostApplication can supply actual host identity; a dedicated authenticated app-group transport/profile adapter is still needed. No placeholder or relaxed identity allowlist was added. The follow-up review agents reached their usage limit during this investigation; do not report that missing implementation as a tested feature.
