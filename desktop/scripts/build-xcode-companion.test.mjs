import { test } from "node:test";
import assert from "node:assert/strict";
import { validateXcodeOptions, xcodeExtensionInfo } from "./build-xcode-companion.mjs";

test("Xcode packaging requires explicit owner configuration and canonical input intent", () => {
  assert.deepEqual(validateXcodeOptions({ app: "/tmp/Neb.app" }), {
    app: "/tmp/Neb.app",
    team: undefined,
    appGroup: undefined,
  });
  for (const options of [
    { app: "Neb.app" },
    { app: "/tmp/Neb" },
    { app: "/tmp/Neb.app", team: "TEAM123456" },
    { app: "/tmp/Neb.app", appGroup: "TEAM123456.neb" },
    { app: "/tmp/Neb.app", team: "bad", appGroup: "bad.neb" },
    { app: "/tmp/Neb.app", team: "TEAM123456", appGroup: "OTHER12345.neb" },
    { app: "/tmp/Neb.app", team: "TEAM123456", appGroup: "TEAM123456.../escape" },
  ])
    assert.throws(() => validateXcodeOptions(options));
  assert.equal(
    validateXcodeOptions({ app: "/tmp/Neb.app", team: "TEAM123456", appGroup: "TEAM123456.neb" })
      .appGroup,
    "TEAM123456.neb",
  );
});

test("Xcode bundle registers only the explicit source command and preserves parent version", () => {
  const info = xcodeExtensionInfo(
    { CFBundleShortVersionString: "1.2.3", CFBundleVersion: "42" },
    "TEAM123456.neb",
  );
  assert.equal(info.CFBundleIdentifier, "app.mew.desktop.xcode");
  assert.equal(info.CFBundleVersion, "42");
  assert.equal(info.NebIDEAppGroup, "TEAM123456.neb");
  assert.equal(
    info.NSExtension.NSExtensionPointIdentifier,
    "com.apple.dt.Xcode.extension.source-editor",
  );
  assert.deepEqual(info.NSExtension.NSExtensionAttributes.XCSourceEditorCommandDefinitions, [
    {
      XCSourceEditorCommandIdentifier: "app.mew.desktop.xcode.apply",
      XCSourceEditorCommandName: "Apply Neb’s Prepared Edit",
      XCSourceEditorCommandClassName: "NebPreparedEditCommand",
    },
  ]);
  assert.equal(Object.hasOwn(xcodeExtensionInfo({}), "NebIDEAppGroup"), false);
});
