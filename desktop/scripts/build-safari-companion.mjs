#!/usr/bin/env node
/** Embed the real Safari native handler into an already built Neb.app.
 * Does not install, launch, register, or modify any Safari preference/profile.
 */
import { execFileSync } from "node:child_process";
import {
  writeFileSync,
  mkdirSync,
  mkdtempSync,
  cpSync,
  rmSync,
  lstatSync,
  realpathSync,
  existsSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const extensionId = "app.mew.desktop.safari";
export function validateSafariOptions(options) {
  const { app, appGroup, identity, team, development = false } = options;
  if (typeof app !== "string" || !path.isAbsolute(app) || path.extname(app) !== ".app")
    throw new Error("Provide an absolute Neb.app path with --app.");
  if (typeof appGroup !== "string" || !/^[A-Za-z0-9][A-Za-z0-9.-]{2,95}$/.test(appGroup))
    throw new Error("Provide the owner's app group with --app-group.");
  if (
    typeof identity !== "string" ||
    !identity ||
    identity.length > 200 ||
    (identity.startsWith("-") && identity !== "-") ||
    /[\x00-\x1f\x7f]/.test(identity)
  )
    throw new Error("Provide a code-signing identity with --identity.");
  if (
    !development &&
    (identity === "-" || !/^[A-Z0-9]{10}$/.test(team ?? "") || !appGroup.startsWith(`${team}.`))
  )
    throw new Error(
      "Release packaging requires a real Team ID, signing identity, and Team-prefixed app group.",
    );
  if (development && (!appGroup.startsWith("group.app.mew.desktop.") || team !== undefined))
    throw new Error(
      "Ad-hoc development requires a group.app.mew.desktop.* group and no claimed Team ID.",
    );
  if (development && identity !== "-")
    throw new Error(
      "Use ad-hoc identity '-' for this development-only build, or omit --development for release.",
    );
  return { app, appGroup, identity, team, development };
}
function run(binary, args, options = {}) {
  return execFileSync(binary, args, {
    encoding: "utf8",
    stdio: ["pipe", "pipe", "pipe"],
    ...options,
  });
}
function plist(file) {
  return JSON.parse(run("/usr/bin/plutil", ["-convert", "json", "-o", "-", file]));
}
function savePlist(file, value) {
  writeFileSync(file, JSON.stringify(value));
  run("/usr/bin/plutil", ["-convert", "xml1", file]);
}
export function safariExtensionInfo(parent, group) {
  return {
    CFBundleIdentifier: extensionId,
    CFBundleExecutable: "NebSafariExtension",
    CFBundlePackageType: "XPC!",
    CFBundleName: "Neb Safari companion",
    CFBundleDisplayName: "Neb Safari companion",
    CFBundleShortVersionString: parent.CFBundleShortVersionString ?? "0.1.0",
    CFBundleVersion: parent.CFBundleVersion ?? "1",
    LSMinimumSystemVersion: "14.0",
    NebSafariAppGroup: group,
    NSExtension: {
      NSExtensionPointIdentifier: "com.apple.Safari.web-extension",
      NSExtensionPrincipalClass: "SafariWebExtensionHandler",
    },
  };
}
export function safariSigningTargets(app, extension) {
  return [
    {
      path: path.join(app, "Contents/MacOS/neb-browser-host"),
      identifier: "app.mew.desktop.browser-host",
    },
    { path: extension, identifier: extensionId },
    { path: app, identifier: "app.mew.desktop" },
  ];
}
export function embedSafariCompanion(input) {
  const options = validateSafariOptions(input);
  const { app, appGroup, identity, development } = options;
  if (process.platform !== "darwin") throw new Error("Safari packaging requires macOS and Xcode.");
  if (!lstatSync(app).isDirectory() || lstatSync(app).isSymbolicLink() || realpathSync(app) !== app)
    throw new Error("The app must be a real, canonical bundle directory.");
  for (const relative of [
    "Contents",
    "Contents/Info.plist",
    "Contents/MacOS",
    "Contents/MacOS/mew-desktop",
    "Contents/MacOS/neb-browser-host",
  ]) {
    if (lstatSync(path.join(app, relative)).isSymbolicLink())
      throw new Error("Refusing a symlinked bundle path.");
  }
  for (const relative of ["Contents/PlugIns", "Contents/Resources"]) {
    const candidate = path.join(app, relative);
    if (
      existsSync(candidate) &&
      (!lstatSync(candidate).isDirectory() || lstatSync(candidate).isSymbolicLink())
    )
      throw new Error("Refusing a symlinked bundle directory.");
  }
  const helper = path.join(app, "Contents/MacOS/neb-browser-host");
  const helperMetadata = lstatSync(helper);
  if (
    !helperMetadata.isFile() ||
    (helperMetadata.mode & 0o111) === 0 ||
    realpathSync(helper) !== helper
  )
    throw new Error("Neb's browser helper must be a real executable inside this app.");
  const parentInfoPath = path.join(app, "Contents/Info.plist"),
    parent = plist(parentInfoPath);
  if (
    parent.CFBundleIdentifier !== "app.mew.desktop" ||
    parent.CFBundleExecutable !== "mew-desktop"
  )
    throw new Error("The target is not the Neb desktop app.");
  const web = path.join(repo, "browser-extension/dist/safari");
  if (!existsSync(path.join(web, "manifest.json")))
    throw new Error("Build the browser companion first: node browser-extension/build.mjs");
  const temporary = mkdtempSync(path.join(tmpdir(), "neb-safari-package-"));
  const stage = path.join(temporary, "NebSafariExtension.appex"),
    contents = path.join(stage, "Contents");
  const target = path.join(app, "Contents/PlugIns/NebSafariExtension.appex");
  try {
    mkdirSync(path.join(contents, "MacOS"), { recursive: true });
    cpSync(web, path.join(contents, "Resources"), { recursive: true });
    savePlist(path.join(contents, "Info.plist"), safariExtensionInfo(parent, appGroup));
    const executable = path.join(app, "Contents/MacOS/mew-desktop");
    const architectures = run("/usr/bin/lipo", ["-archs", executable]).trim().split(/\s+/);
    if (!architectures.length || architectures.some((arch) => !["arm64", "x86_64"].includes(arch)))
      throw new Error("Unsupported Mac architecture.");
    const sources = [
      "NativeSession.swift",
      "PeerIdentity.swift",
      "SafariSessions.swift",
      "SafariWebExtensionHandler.swift",
    ].map((file) => path.join(repo, "browser-extension/safari", file));
    const binaries = [];
    for (const architecture of architectures) {
      const output = path.join(temporary, `extension-${architecture}`);
      run("/usr/bin/xcrun", [
        "swiftc",
        "-parse-as-library",
        "-application-extension",
        "-emit-executable",
        "-module-name",
        "NebSafariExtension",
        "-target",
        `${architecture}-apple-macosx14.0`,
        "-O",
        ...(development ? ["-DNEB_SAFARI_DEVELOPMENT"] : []),
        "-module-cache-path",
        path.join(temporary, "modules"),
        "-Xlinker",
        "-e",
        "-Xlinker",
        "_NSExtensionMain",
        ...sources,
        "-o",
        output,
      ]);
      binaries.push(output);
    }
    const binary = path.join(contents, "MacOS/NebSafariExtension");
    if (binaries.length === 1) cpSync(binaries[0], binary);
    else run("/usr/bin/lipo", ["-create", ...binaries, "-output", binary]);
    const extensionEntitlements = path.join(temporary, "extension.entitlements");
    savePlist(extensionEntitlements, {
      "com.apple.security.app-sandbox": true,
      "com.apple.security.application-groups": [appGroup],
    });
    // Preserve all existing Neb entitlements, adding only this configured group.
    const existing = run("/usr/bin/codesign", ["--display", "--entitlements", ":-", "--xml", app]);
    const entitlements = existing.trim()
      ? JSON.parse(
          run("/usr/bin/plutil", ["-convert", "json", "-o", "-", "-"], { input: existing }),
        )
      : {};
    const groups = entitlements["com.apple.security.application-groups"] ?? [];
    if (!Array.isArray(groups) || groups.some((group) => typeof group !== "string"))
      throw new Error("Invalid app-group entitlement.");
    entitlements["com.apple.security.application-groups"] = [...new Set([...groups, appGroup])];
    const parentEntitlements = path.join(temporary, "app.entitlements");
    savePlist(parentEntitlements, entitlements);
    const signing = [
      "--force",
      "--sign",
      identity,
      ...(development ? ["--timestamp=none"] : ["--timestamp", "--options", "runtime"]),
    ];
    const [helperRole, extensionRole, appRole] = safariSigningTargets(app, stage);
    // Resign the fixed sibling relay too. Keeping an ad-hoc/old-team helper would
    // pass deep bundle validation but fail the classic relay's mutual publisher check.
    run("/usr/bin/codesign", [...signing, "--identifier", helperRole.identifier, helperRole.path]);
    const helperRequirement =
      `identifier "${helperRole.identifier}"` +
      (!development
        ? ` and anchor apple generic and certificate leaf[subject.OU] = "${options.team}"`
        : "");
    run("/usr/bin/codesign", ["--verify", "--strict", `-R=${helperRequirement}`, helperRole.path]);
    run("/usr/bin/codesign", [
      ...signing,
      "--identifier",
      extensionRole.identifier,
      "--entitlements",
      extensionEntitlements,
      stage,
    ]);
    run("/usr/bin/codesign", ["--verify", "--strict", stage]);
    if (!development)
      run("/usr/bin/codesign", [
        "--verify",
        "--strict",
        `-R=identifier "${extensionId}" and anchor apple generic and certificate leaf[subject.OU] = "${options.team}"`,
        stage,
      ]);
    if (existsSync(target) && lstatSync(target).isSymbolicLink())
      throw new Error("Refusing a symlinked extension path.");
    if (
      existsSync(target) &&
      plist(path.join(target, "Contents/Info.plist")).CFBundleIdentifier !== extensionId
    )
      throw new Error("An unrelated extension occupies Neb's Safari path.");
    mkdirSync(path.dirname(target), { recursive: true });
    rmSync(target, { recursive: true, force: true });
    cpSync(stage, target, { recursive: true });
    parent.NebSafariAppGroup = appGroup;
    savePlist(parentInfoPath, parent);
    run("/usr/bin/codesign", [
      ...signing,
      "--identifier",
      appRole.identifier,
      "--entitlements",
      parentEntitlements,
      app,
    ]);
    run("/usr/bin/codesign", ["--verify", "--deep", "--strict", app]);
    if (!development)
      run("/usr/bin/codesign", [
        "--verify",
        "--strict",
        `-R=identifier "app.mew.desktop" and anchor apple generic and certificate leaf[subject.OU] = "${options.team}"`,
        app,
      ]);
    return { app, extension: target, appGroup, development };
  } finally {
    rmSync(temporary, { recursive: true, force: true });
  }
}
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const args = process.argv.slice(2),
      options = {};
    for (let index = 0; index < args.length; index++) {
      const key = args[index];
      if (key === "--development") options.development = true;
      else if (["--app", "--app-group", "--identity", "--team"].includes(key) && args[index + 1]) {
        options[
          { "--app": "app", "--app-group": "appGroup", "--identity": "identity", "--team": "team" }[
            key
          ]
        ] = args[++index];
      } else throw new Error(`Unknown or missing option: ${key}`);
    }
    console.log(JSON.stringify(embedSafariCompanion(options)));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
