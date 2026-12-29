// Fixed JXA entry point. Source and replacement arrive through private stdin, never argv.
// Native Rust supplies the embedded audited producer program; no UI/model/config can choose code.
ObjC.import("AppKit");
ObjC.import("Foundation");
function run() {
  function refuse() {
    return JSON.stringify({ status: "refused" });
  }
  try {
    var inputData = $.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile;
    if (Number(inputData.length) > 131072) return refuse();
    var input = JSON.parse(
      ObjC.unwrap($.NSString.alloc.initWithDataEncoding(inputData, $.NSUTF8StringEncoding)),
    );
    if (
      !input ||
      typeof input.source !== "string" ||
      input.source.length > 24000 ||
      !input.target ||
      input.target.bundle !== "app.cyan.markedit" ||
      !Number.isInteger(input.target.pid) ||
      input.target.pid <= 0 ||
      !Number.isFinite(input.target.launch) ||
      !Number.isInteger(input.target.window) ||
      input.target.window <= 0 ||
      ![
        "snapshot",
        "snapshotSelection",
        "armSelection",
        "resumeSelection",
        "current",
        "apply",
        "replace",
      ].includes(input.request?.operation)
    )
      return refuse();
    function identity() {
      var process = $.NSRunningApplication.runningApplicationWithProcessIdentifier(
        input.target.pid,
      );
      if (
        !process ||
        process.isTerminated ||
        !process.isActive ||
        ObjC.unwrap(process.bundleIdentifier) !== input.target.bundle ||
        Math.abs(Number(process.launchDate.timeIntervalSince1970) - input.target.launch) > 0.001
      )
        return false;
      var running = $.NSRunningApplication.runningApplicationsWithBundleIdentifier(
        input.target.bundle,
      );
      return Number(running.count) === 1;
    }
    if (!identity()) return refuse();
    // Application(pid), unlike bundle targeting, cannot launch a missing application.
    var app = Application(input.target.pid);
    function document() {
      if (!identity()) return null;
      var windows = app.windows();
      var documents = app.documents();
      if (
        windows.length !== 1 ||
        documents.length !== 1 ||
        windows[0].visible() !== true ||
        windows[0].miniaturized() !== false
      )
        return null;
      var bounds = windows[0].bounds();
      if (Array.isArray(bounds) && bounds.length === 4)
        bounds = {
          x: bounds[0],
          y: bounds[1],
          width: bounds[2] - bounds[0],
          height: bounds[3] - bounds[1],
        };
      var expected = input.target.bounds;
      if (
        !bounds ||
        !expected ||
        ["x", "y", "width", "height"].some(function (key) {
          return (
            !Number.isFinite(bounds[key]) ||
            !Number.isFinite(expected[key]) ||
            Math.abs(bounds[key] - expected[key]) > 1
          );
        })
      )
        return null;
      var path = String(documents[0].file());
      if (path.indexOf("file:///") === 0) path = decodeURIComponent(path.slice(7));
      // Path remains in this local scripting process and becomes an opaque SHA identity.
      if (
        !/^\/(?:Users|Volumes)\//.test(path) ||
        /[\x00-\x1f\x7f]|(?:^|\/)\.\.(?:\/|$)/.test(path) ||
        path.length > 4096
      )
        return null;
      return { value: documents[0], path: path, window: windows[0].id() };
    }
    var target = document();
    if (!target || !identity()) return refuse();
    // The source module's local hash operation returns no path or source text.
    var fileKey = target.value.evaluate({
      javaScript:
        "(" + input.source + ")({operation:'fileKey', value:" + JSON.stringify(target.path) + "})",
    });
    var file = JSON.parse(String(fileKey));
    if (!file || typeof file.file !== "string" || !/^[a-f0-9]{64}$/.test(file.file))
      return refuse();
    var again = document();
    if (!again || again.path !== target.path || again.window !== target.window || !identity())
      return refuse();
    var request = input.request;
    if (request.file !== undefined && request.file !== file.file) return refuse();
    request.file = file.file;
    var result = target.value.evaluate({
      javaScript: "(" + input.source + ")(" + JSON.stringify(request) + ")",
    });
    // Native Rust verifies exact reply shape and current authority again. Never print errors.
    const excerpt = request.operation === "snapshotSelection";
    if (typeof result !== "string" || result.length > (excerpt ? 13000 : 1024)) return refuse();
    var reply = JSON.parse(result);
    if ((request.operation === "snapshot" || excerpt) && reply.status === "ready")
      reply.file = file.file;
    return JSON.stringify(reply);
  } catch (_) {
    return refuse();
  }
}
