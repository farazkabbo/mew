# Mac crop source attribution

Final completion record: [feasible gaps, privacy boundaries and acceptance](MAC_FINAL_FEASIBILITY.md). This supersedes older milestone counts and source-attribution limitations.

Screen capture keeps the existing privacy policy: explicit consent, visible capture, independent
window verification, private/call checks and redaction. This change reads no extra screen pixels
and does not authorize unknown windows or background Accessibility titles.

## What is saved

A window-only capture keeps its existing source behavior. For a display composition, the preview
use a generic display source. Whole-frame study requests can name one source only when every captured pixel proves that owner. After you choose the final clip crop,
Neb checks which verified window owns every pixel in that crop. Circle uses its selected focus
rectangle in the same captured-image coordinates.

- A crop wholly inside one approved native window can carry that app's label. The original
  foreground title can be included when unchanged across its acquisition and redacted at use.
  No background native document title or local file path is inferred.
- A crop wholly inside one approved browser window can carry its sanitized page title and HTTPS
  link, if that exact document was bound before capture and still passes the companion checks.
- A crop crossing windows, protected pixels, uncovered display space or a fractional black border
  keeps the generic display label. Missing or stale browser provenance never falls back to a new tab.
- The source-link setting and the save dialog's link choice still apply. Composite crops do not
  inherit another owner's time or OCR. Each exact browser owner can supply its own stable,
  capture-bound player time after fresh identity validation. Unstable or unavailable clocks
  omit time; timestamp deep links retain the existing recognized YouTube contract.

Captured dates remain the original source acquisition time, including retained saves. A mutable
browser title at the same URL is omitted unless it still matches the captured title. Invalid
capture permission or document authority refuses upload, rather than merely changing the label.

Editing an existing saved entry preserves the original image/source relationship. Choosing a new
crop is evaluated at save time; the generic preview does not claim a link before that choice.

## How the code proves the source

`display_composite::crop_owner` uses the compositor's exact integer edge rounding and native
front-to-back window order. It refuses a partly intersecting front window rather than looking
through it. `NativeFrame` owns immutable browser identities captured before pixels: account,
generation, process launch, signed connection/profile, window, tab, document and URL. They are
refreshed during capture and again for metadata use. Mutable discovery mappings cannot retarget
the captured pixels. Primary browser windows use the ordinary foreground path; background sources
use the existing narrowly scoped display path. Stored metadata never grants new capture authority.

`clip::save` checks the actual outward-rounded crop, including any ink padding. Circle maps the
monitor's full captured bounds rather than the primary window's bounds. Sanitization and sensitive
title detection apply before a source leaves the native process.

## Owner acceptance

Use two approved windows on a display, including one browser. Save each window separately, then
save a crop crossing both. Verify the separate browser crop has the correct link and the mixed
crop is generic. Move another approved window and an unapproved window across the crop; attribution
must never pass through either occluder. Repeat at fractional display scaling and with a primary
window offset from the display origin. Navigate the browser or switch account after capture:
the old capture must refuse upload when its authority is stale, never link the new document. Disable
source links and verify no URL is saved. Real installed-app acceptance and Apple signing remain
owner work; synthetic geometry/identity tests do not prove those behaviors on installed apps.

Original-source playback uses `browser_playback.rs` and `capture_provenance.rs`: Probe/Media/Probe is read-only and uses the pinned source, while acquisition observers sample only around actual pixels. Optional metadata has one bounded batch budget. Native titles use only the original foreground window and are held in wiped memory. Recipe saves retain their prior app/date-only disclosure scope.
