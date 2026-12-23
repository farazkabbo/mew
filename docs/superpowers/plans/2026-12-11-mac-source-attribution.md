# Mac source attribution and app support closeout

Scope: add verified optional native app support and correctly attribute a saved crop from an approved multi-window composition. Preserve the existing privacy policy, capture consent, account binding, signed producer pins, redaction and refusal paths. No new dependencies, services or environment variables.

1. Add iA Writer by exact released identity, preserving per-window and per-event checks.
2. Prove crop ownership with the compositor's integer geometry and front-to-back occlusion. Mixed, black, empty or out-of-bounds crops stay generic.
3. Pin each browser source before capture using its prior verified native mapping. Revalidate the immutable profile/account/window/tab/document identity through capture and metadata use.
4. Attribute final clip crops and Circle focus rectangles. Keep composite previews and whole-frame study requests generic. Never borrow primary playback timestamps for secondary sources.
5. Run native regression tests, strict lint, package checks and synthetic bridge checks; perform separate code and privacy/security reviews. Update integration/manual-testing docs, commit and push the existing branch and PR.

Owner acceptance remains real installed-app behavior, permissions and Apple signing. Synthetic checks cannot establish universal third-party compatibility.
