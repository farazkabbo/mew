/* Fixed native-only DO IT adapter. No shell, eval, dynamic scripts or model-selected URLs. */
ObjC.import("Foundation");
ObjC.import("AppKit");
ObjC.import("ImageIO");
function run(argv) {
  const op = argv[0];
  const app = Application.currentApplication();
  app.includeStandardAdditions = true;
  if (op === "theme") {
    if (argv[1] !== "true" && argv[1] !== "false") throw Error("invalid theme");
    const wanted = argv[1] === "true";
    const preferences = Application("com.apple.systemevents").appearancePreferences;
    const before = preferences.darkMode();
    if (typeof before !== "boolean") throw Error("unknown theme state");
    if (before !== wanted) preferences.darkMode = wanted;
    const after = preferences.darkMode();
    return JSON.stringify({
      ok: after === wanted,
      dark: after,
      changed: after === wanted && before !== after,
    });
  }
  if (op === "items") {
    if (argv[1] !== "selected" && argv[1] !== "named") throw Error("invalid Finder mode");
    const finder = Application("com.apple.finder");
    if (!finder.running() || !finder.frontmost()) throw Error("Finder must be in front");
    const filePath = (item) => {
      const raw = item.url();
      if (typeof raw !== "string" || raw.length > 4096 || !raw.startsWith("file://"))
        throw Error("invalid file URL");
      const url = $.NSURL.URLWithString(raw);
      if (
        !url ||
        ObjC.unwrap(url.scheme) !== "file" ||
        ![null, "", "localhost"].includes(ObjC.unwrap(url.host))
      )
        throw Error("invalid file URL");
      const value = ObjC.unwrap(url.path);
      if (typeof value !== "string" || value.length > 4096 || /[\u0000-\u001f\u007f]/.test(value))
        throw Error("invalid file path");
      return value;
    };
    const selected = finder.selection();
    if (selected.length > 500) throw Error("Select at most 500 items");
    const selectedPaths = selected.map(filePath);
    let container = null,
      containerPath = null;
    if (argv[1] === "named") {
      // Finder's documented insertion location follows the desktop too, even with windows open.
      container = finder.insertionLocation();
      containerPath = filePath(container);
    }
    const items = argv[1] === "named" ? container.items() : selected;
    if (items.length > 500)
      throw Error("Select the item directly in folders containing over 500 items");
    const result = items.map((item) => {
      const path = filePath(item);
      return { path, selected: selectedPaths.includes(path) };
    });
    if (
      !finder.frontmost() ||
      JSON.stringify(finder.selection().map(filePath)) !== JSON.stringify(selectedPaths) ||
      (containerPath !== null && filePath(finder.insertionLocation()) !== containerPath)
    )
      throw Error("Finder changed");
    return JSON.stringify({ items: result });
  }
  if (op === "choose") {
    const items = JSON.parse(argv[2]);
    if (
      !Array.isArray(items) ||
      items.length > 10 ||
      items.some((x) => typeof x !== "string" || x.length > 2048)
    )
      throw Error("invalid choices");
    const choice = app.chooseFromList(items, {
      withTitle: argv[1],
      withPrompt: "Choose the file you meant.",
      multipleSelectionsAllowed: false,
      emptySelectionAllowed: false,
    });
    return JSON.stringify({ index: choice === false ? null : items.indexOf(choice[0]) });
  }
  if (op === "hand_confirm") {
    if (
      argv.length !== 7 ||
      !["Next", "Press Enter", "Find", "Save", "New Document", "New Tab", "Open Menu"].includes(
        argv[3],
      ) ||
      !/^[1-9][0-9]*$/.test(argv[4]) ||
      Number(argv[4]) > 2147483647 ||
      typeof argv[5] !== "string" ||
      !argv[5] ||
      argv[5].length > 256 ||
      /[\u0000-\u001f\u007f]/.test(argv[5]) ||
      !/^[0-9]+(?:\.[0-9]+)?$/.test(argv[6]) ||
      !Number.isFinite(Number(argv[6])) ||
      Number(argv[6]) <= 0
    )
      throw Error("invalid Hand confirmation");
    const result = app.displayDialog(argv[2], {
      withTitle: argv[1],
      buttons: ["Cancel", argv[3]],
      defaultButton: "Cancel",
      cancelButton: "Cancel",
      givingUpAfter: 120,
    });
    const confirmed = result.buttonReturned === argv[3] && result.gaveUp !== true;
    const original = $.NSRunningApplication.runningApplicationWithProcessIdentifier(
      Number(argv[4]),
    );
    return JSON.stringify({
      confirmed:
        confirmed &&
        Boolean(original) &&
        original.isTerminated === false &&
        ObjC.unwrap(original.bundleIdentifier) === argv[5] &&
        Number(original.launchDate.timeIntervalSinceReferenceDate) === Number(argv[6]) &&
        Boolean(original.activateWithOptions(2)),
    });
  }
  if (op === "confirm") {
    const result = app.displayDialog(argv[1], {
      withTitle: "Neb · Rename items",
      buttons: ["Cancel", "Rename"],
      defaultButton: "Cancel",
      cancelButton: "Cancel",
    });
    return JSON.stringify({ confirmed: result.buttonReturned === "Rename" });
  }
  if (op === "dialog") {
    const result = app.displayDialog(argv[2], {
      withTitle: argv[1],
      buttons: ["Cancel", argv[3]],
      defaultButton: argv[3],
      cancelButton: "Cancel",
    });
    return JSON.stringify({ confirmed: result.buttonReturned === argv[3] });
  }
  if (op === "copy") {
    const board = $.NSPasteboard.generalPasteboard;
    board.clearContents;
    return JSON.stringify({
      ok: Boolean(board.setStringForType(argv[1], $.NSPasteboardTypeString)),
    });
  }
  if (op === "open_url") {
    if (!argv[1].startsWith("https://")) throw Error("invalid URL");
    return JSON.stringify({
      ok: Boolean($.NSWorkspace.sharedWorkspace.openURL($.NSURL.URLWithString(argv[1]))),
    });
  }
  if (op === "photos") {
    const finder = Application("com.apple.finder");
    if (!finder.running() || !finder.frontmost()) throw Error("Finder must be in front");
    const selection = finder.selection();
    if (selection.length > 500) throw Error("Select at most 500 photos");
    const photos = [];
    for (const item of selection) {
      const url = $.NSURL.URLWithString(item.url());
      const path = ObjC.unwrap(url.path);
      if (!/\.(jpe?g|png|heic|tiff?|webp|gif|bmp)$/i.test(path)) continue;
      let taken = null;
      try {
        const image = $.CGImageSourceCreateWithURL(url, null);
        if (image) {
          const raw = $.CGImageSourceCopyPropertiesAtIndex(image, 0, null);
          const properties = raw ? ObjC.deepUnwrap(raw) : {};
          const exif = properties["{Exif}"] || {};
          const tiff = properties["{TIFF}"] || {};
          const date = exif.DateTimeOriginal || exif.DateTimeDigitized || tiff.DateTime;
          if (typeof date === "string" && /^\d{4}:\d{2}:\d{2} \d{2}:\d{2}:\d{2}/.test(date))
            taken = date.slice(0, 10).replace(/:/g, "-") + "T" + date.slice(11, 19);
        }
      } catch (_) {
        /* Modification time is the documented fallback. */
      }
      photos.push({ path, taken });
    }
    return JSON.stringify({ photos });
  }
  if (op === "open") {
    const url = $.NSURL.fileURLWithPath(argv[1]);
    const ok =
      argv[2] === "reveal"
        ? ($.NSWorkspace.sharedWorkspace.activateFileViewerSelectingURLs([url]), true)
        : Boolean($.NSWorkspace.sharedWorkspace.openURL(url));
    return JSON.stringify({ ok });
  }
  if (op === "settings") {
    if (!argv[1].startsWith("x-apple.systempreferences:")) throw Error("invalid settings URI");
    return JSON.stringify({
      ok: Boolean($.NSWorkspace.sharedWorkspace.openURL($.NSURL.URLWithString(argv[1]))),
    });
  }
  throw Error("unknown native chore");
}
