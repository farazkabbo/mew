#!/usr/bin/env node
// Produces an unsigned copy. Apple Team signing and activation are owner operations.
import { execFileSync } from "node:child_process";
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  writeFileSync,
  lstatSync,
  realpathSync,
  existsSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const run = (bin, args) =>
  execFileSync(bin, args, { encoding: "utf8", stdio: ["pipe", "pipe", "pipe"] });
const readPlist = (file) =>
  JSON.parse(run("/usr/bin/plutil", ["-convert", "json", "-o", "-", file]));
const savePlist = (file, object) => {
  writeFileSync(file, JSON.stringify(object));
  run("/usr/bin/plutil", ["-convert", "xml1", file]);
};
export function validateXcodeOptions({ app, team, appGroup }) {
  if (typeof app !== "string" || !path.isAbsolute(app) || path.extname(app) !== ".app")
    throw new Error("Provide an absolute Neb.app path with --app.");
  if ((team === undefined) !== (appGroup === undefined))
    throw new Error("Configure both --team and --app-group, or neither.");
  if (
    team !== undefined &&
    (!/^[A-Z0-9]{10}$/.test(team) ||
      typeof appGroup !== "string" ||
      !/^[A-Za-z0-9][A-Za-z0-9.-]{2,95}$/.test(appGroup) ||
      !appGroup.startsWith(`${team}.`))
  )
    throw new Error("Use the owner Team ID and Team-prefixed App Group.");
  return { app, team, appGroup };
}
export function xcodeExtensionInfo(parent, appGroup) {
  return {
    CFBundleIdentifier: "app.mew.desktop.xcode",
    CFBundleExecutable: "NebXcodeExtension",
    CFBundlePackageType: "XPC!",
    CFBundleName: "Neb Xcode companion",
    CFBundleDisplayName: "Neb Xcode companion",
    CFBundleShortVersionString: parent.CFBundleShortVersionString ?? "0.1.0",
    CFBundleVersion: parent.CFBundleVersion ?? "1",
    LSMinimumSystemVersion: "14.0",
    ...(appGroup ? { NebIDEAppGroup: appGroup } : {}),
    NSExtension: {
      NSExtensionPointIdentifier: "com.apple.dt.Xcode.extension.source-editor",
      NSExtensionPrincipalClass: "NebSourceEditorExtension",
      NSExtensionAttributes: {
        XCSourceEditorCommandDefinitions: [
          {
            XCSourceEditorCommandIdentifier: "app.mew.desktop.xcode.apply",
            XCSourceEditorCommandName: "Apply Neb’s Prepared Edit",
            XCSourceEditorCommandClassName: "NebPreparedEditCommand",
          },
        ],
      },
    },
  };
}
export function buildXcodeCompanion(input) {
  const { app, team, appGroup } = validateXcodeOptions(input);
  if (process.platform !== "darwin") throw new Error("Requires macOS and the installed Xcode SDK.");
  if (!lstatSync(app).isDirectory() || realpathSync(app) !== app)
    throw new Error("Use a canonical app bundle.");
  for (const relative of [
    "Contents",
    "Contents/Info.plist",
    "Contents/MacOS",
    "Contents/MacOS/mew-desktop",
  ])
    if (lstatSync(path.join(app, relative)).isSymbolicLink())
      throw new Error("Refusing a symlinked bundle path.");
  const parent = readPlist(path.join(app, "Contents/Info.plist"));
  if (
    parent.CFBundleIdentifier !== "app.mew.desktop" ||
    parent.CFBundleExecutable !== "mew-desktop"
  )
    throw new Error("The input must be Neb desktop.");
  const output = mkdtempSync(path.join(tmpdir(), "neb-xcode-package-")),
    copy = path.join(output, "Neb.app");
  cpSync(app, copy, { recursive: true, verbatimSymlinks: true });
  const plugins = path.join(copy, "Contents/PlugIns");
  if (existsSync(plugins) && lstatSync(plugins).isSymbolicLink())
    throw new Error("Refusing a symlinked PlugIns directory.");
  const extension = path.join(plugins, "NebXcodeExtension.appex"),
    contents = path.join(extension, "Contents");
  if (existsSync(extension))
    throw new Error("The input already contains an Xcode companion; use the clean built Neb.app.");
  mkdirSync(path.join(contents, "MacOS"), { recursive: true, verbatimSymlinks: true });
  savePlist(path.join(contents, "Info.plist"), xcodeExtensionInfo(parent, appGroup));
  const developer = run("/usr/bin/xcode-select", ["-p"]).trim(),
    frameworks = path.join(developer, "Library/Frameworks");
  const architectures = run("/usr/bin/lipo", [
    "-archs",
    path.join(app, "Contents/MacOS/mew-desktop"),
  ])
    .trim()
    .split(/\s+/);
  if (!architectures.length || architectures.some((arch) => !["arm64", "x86_64"].includes(arch)))
    throw new Error("Unsupported app architecture.");
  const sources = [
    "SourcePolicy.swift",
    "Protocol.swift",
    "SocketClient.swift",
    "PeerIdentity.swift",
    "SourceEditorCommand.swift",
  ].map((file) => path.join(repo, "ide-companion/xcode", file));
  const binaries = architectures.map((arch) => {
    const binary = path.join(output, `extension-${arch}`);
    run("/usr/bin/xcrun", [
      "swiftc",
      "-parse-as-library",
      "-application-extension",
      "-emit-executable",
      "-module-name",
      "NebXcodeExtension",
      "-target",
      `${arch}-apple-macosx14.0`,
      "-O",
      "-F",
      frameworks,
      "-framework",
      "XcodeKit",
      "-Xlinker",
      "-rpath",
      "-Xlinker",
      "@executable_path/../Frameworks",
      "-module-cache-path",
      path.join(output, "modules"),
      "-Xlinker",
      "-e",
      "-Xlinker",
      "_NSExtensionMain",
      ...sources,
      "-o",
      binary,
    ]);
    return binary;
  });
  const executable = path.join(contents, "MacOS/NebXcodeExtension");
  if (binaries.length === 1) cpSync(binaries[0], executable);
  else run("/usr/bin/lipo", ["-create", ...binaries, "-output", executable]);
  mkdirSync(path.join(contents, "Frameworks"), { recursive: true, verbatimSymlinks: true });
  cpSync(
    path.join(frameworks, "XcodeKit.framework"),
    path.join(contents, "Frameworks/XcodeKit.framework"),
    { recursive: true, verbatimSymlinks: true },
  );
  const extensionEntitlements = {
    "com.apple.security.app-sandbox": true,
    ...(appGroup ? { "com.apple.security.application-groups": [appGroup] } : {}),
  };
  savePlist(path.join(output, "extension.entitlements"), extensionEntitlements);
  // Preserve existing parent entitlements as a separate owner-signing input.
  const existing = run("/usr/bin/codesign", [
    "--display",
    "--entitlements",
    ":-",
    "--xml",
    app,
  ]).trim();
  let parentEntitlements = {};
  if (existing) {
    const temporary = path.join(output, "existing.entitlements");
    writeFileSync(temporary, existing);
    parentEntitlements = readPlist(temporary);
  }
  if (appGroup) {
    const groups = parentEntitlements["com.apple.security.application-groups"] ?? [];
    if (!Array.isArray(groups) || groups.some((group) => typeof group !== "string"))
      throw new Error("Invalid parent groups.");
    parentEntitlements["com.apple.security.application-groups"] = [
      ...new Set([...groups, appGroup]),
    ];
    parent.NebIDEAppGroup = appGroup;
  } else delete parent.NebIDEAppGroup;
  savePlist(path.join(copy, "Contents/Info.plist"), parent);
  savePlist(path.join(output, "app.entitlements"), parentEntitlements);
  return {
    output,
    app: copy,
    extension,
    configured: Boolean(team && appGroup),
    signed: false,
    activated: false,
  };
}
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const options = {},
      args = process.argv.slice(2);
    for (let i = 0; i < args.length; i++) {
      const key = { "--app": "app", "--team": "team", "--app-group": "appGroup" }[args[i]];
      if (!key || !args[i + 1])
        throw new Error(
          "Usage: --app /absolute/Neb.app [--team OWNERTEAM1 --app-group OWNERTEAM1.group]",
        );
      options[key] = args[++i];
    }
    console.log(JSON.stringify(buildXcodeCompanion(options)));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
