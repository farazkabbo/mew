import test from "node:test";
import assert from "node:assert/strict";
import {
  validateSafariOptions,
  safariExtensionInfo,
  safariSigningTargets,
} from "../../desktop/scripts/build-safari-companion.mjs";
test("Safari packaging separates explicitly ad-hoc development from configured release", () => {
  const development = {
    app: "/tmp/Neb.app",
    appGroup: "group.app.mew.desktop.local",
    identity: "-",
    development: true,
  };
  assert.ok(validateSafariOptions(development).development);
  for (const change of [
    { development: false },
    { app: "../Neb.app" },
    { appGroup: "../../socket" },
    { identity: "Developer ID" },
    { appGroup: "group.other.local" },
    { appGroup: "group.app.mew.desktop." + "x".repeat(90) },
    { team: "ABCDEFGHIJ" },
  ])
    assert.throws(() => validateSafariOptions({ ...development, ...change }));
  assert.ok(
    !validateSafariOptions({
      app: "/tmp/Neb.app",
      appGroup: "ABCDEFGHIJ.app.mew.desktop.shared",
      identity: "Developer ID Application: Owner (ABCDEFGHIJ)",
      team: "ABCDEFGHIJ",
    }).development,
  );
  assert.throws(() =>
    validateSafariOptions({
      app: "/tmp/Neb.app",
      appGroup: "OTHERTEAM.app.mew.desktop",
      identity: "Developer ID",
      team: "ABCDEFGHIJ",
    }),
  );
});
test("Safari native bundle has the fixed authenticated identity and actual extension point", () => {
  const info = safariExtensionInfo(
    { CFBundleVersion: "9", CFBundleShortVersionString: "1.2.3" },
    "ABCDEFGHIJ.app.mew.desktop.shared",
  );
  assert.equal(info.CFBundleIdentifier, "app.mew.desktop.safari");
  assert.equal(info.CFBundleExecutable, "NebSafariExtension");
  assert.equal(info.NSExtension.NSExtensionPointIdentifier, "com.apple.Safari.web-extension");
  assert.equal(info.CFBundleVersion, "9");
  assert.equal(info.NebSafariAppGroup, "ABCDEFGHIJ.app.mew.desktop.shared");
});

test("Safari packaging signs the fixed classic helper and extension before the containing app", () => {
  const roles = safariSigningTargets(
    "/private/tmp/Neb.app",
    "/private/tmp/stage/NebSafariExtension.appex",
  );
  assert.deepEqual(roles, [
    {
      path: "/private/tmp/Neb.app/Contents/MacOS/neb-browser-host",
      identifier: "app.mew.desktop.browser-host",
    },
    { path: "/private/tmp/stage/NebSafariExtension.appex", identifier: "app.mew.desktop.safari" },
    { path: "/private/tmp/Neb.app", identifier: "app.mew.desktop" },
  ]);
});
