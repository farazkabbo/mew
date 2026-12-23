// Package reviewed producer files before Tauri copies/signs resources into Neb.app.
// No external archiver, package download, producer launch or code signing is needed.
import { createHash, randomUUID } from "node:crypto";
import {
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const outputDirectory = path.join(root, "desktop/src-tauri/resources/source-companions");
const packages = [
  {
    name: "neb-nova-source.zip",
    directory: "ide-companion/nova",
    prefix: "",
    files: [
      "README.md",
      "Neb.novaextension/extension.json",
      ...["confirmation", "core", "main", "source", "trust", "wire"].map(
        (name) => `Neb.novaextension/Scripts/${name}.js`,
      ),
    ],
  },
  {
    name: "neb-macvim-source.zip",
    directory: "ide-companion/macvim",
    prefix: "neb-source/",
    files: [
      "README.md",
      "plugin/neb.vim",
      "autoload/neb.vim",
      ...["automatic", "rewrite", "source", "transaction", "wire"].map(
        (name) => `autoload/neb/${name}.vim`,
      ),
    ],
  },
  {
    name: "neb-media-setup.zip",
    directory: "media-companion",
    prefix: "media-companion/",
    files: ["README.md", "setup.mjs"],
  },
];

const guide = `# Neb optional Mac companions

These optional files ship inside Neb.app at Contents/Resources/source-companions.
In Finder, right-click Neb.app, choose Show Package Contents, then open that folder.
Copy the desired ZIP to a writable folder outside the app and double-click to extract it.
No repository checkout, Apple developer account or build tool is required to obtain these files.
Installing or running a companion remains your explicit choice; Neb does not install it for you.

## Nova: neb-nova-source.zip

Install the extracted Neb.novaextension using Nova's extension install/development workflow.
Read its adjacent README.md. Use Nova 10 or later. Approve the signed running Nova app in
Neb's native-app Privacy settings, enable Screen Coach and click/type permission, keep one
source window, then choose Trust Neb Companion Build in Nova and inspect the exact app/helper
hashes. Ask Neb to prepare new text, leave an empty caret in a saved local source file, and
invoke Apply Neb's Prepared Edit. Confirm Apply in that workspace; Cancel is the default.
A rebuilt or updated Neb app must be trusted again. This extension grants no screen capture.

## MacVim: neb-macvim-source.zip

Copy the extracted neb-source folder into ~/.vim/pack/neb/start/ and read neb-source/README.md.
Use a current signed MacVim GUI with the required job/blob/timer APIs. Run :NebTrust and inspect
the Neb app/helper hashes before choosing Trust. Approve the signed running MacVim app in Neb,
enable its existing Screen Coach click/type permission, and keep one local source window.
After Neb prepares new text, invoke :NebApply at an empty caret. Trust is kept only for this
MacVim process. Optional :NebAutomaticOn enables automatic Apply only for this process;
:NebAutomaticOff stops it. Source changes and expired preparation cancel the edit. An explicit
Visual-mode <Plug>(NebRewrite) previews only the bounded selected excerpt in Neb's own native dialog;
Cancel is the default and no producer acknowledgement can approve sharing by itself.
Do not run these commands in terminal Vim. This plugin grants no capture access.

## mpv, IINA, Roon or Clementine: neb-media-setup.zip

This package needs Node.js 22 or later, installed separately. No Node packages are downloaded.
Open Terminal in the directory containing the extracted media-companion folder and follow
media-companion/README.md. For example, to pin an mpv binary you chose to trust:

    node media-companion/setup.mjs mpv /absolute/path/to/mpv

Use only the producer you intend to configure. The setup script verifies the chosen binary's
existing signature and creates a private code pin; it never launches or queries a player.
Keep ~/.neb-media at 0700, pins at 0600, and mpv/IINA sockets at 0600. Configure the player's
own endpoint and approval as explained in the included guide. Roon pairing uses the bundled
Neb executable's --configure-local-media roon command; Clementine uses its own remote PIN.
Remove only that producer's JSON pin to revoke access; updates require explicit repinning.

MarkEdit uses Neb's built-in fixed source bridge and needs no separate plugin package.
Source-only writing inserts new content at an empty caret. Literal replacement stays local.
An explicitly requested selected-source rewrite needs a separate exact-text native consent
before that bounded excerpt is sent; the included guides explain the source and cancellation checks.
Review normal Undo, permissions and cancellation in your installed producer before relying on it.
The ZIPs and this guide are covered by manifest.json SHA-256 hashes. These resources alone do
not establish Apple signing/notarization or installed app interoperability.
`;

function crc32(bytes) {
  let value = 0xffffffff;
  for (const byte of bytes) {
    value ^= byte;
    for (let bit = 0; bit < 8; bit++) value = (value >>> 1) ^ (value & 1 ? 0xedb88320 : 0);
  }
  return (value ^ 0xffffffff) >>> 0;
}
// Standard stored ZIP records: sorted UTF-8 names, fixed 1980 date and 0644 file mode.
// Source mtimes, uid, platform, compression version and directory enumeration cannot vary bytes.
function archive(entries) {
  const records = [];
  const index = [];
  let offset = 0;
  for (const [name, data] of entries.sort(([a], [b]) =>
    Buffer.compare(Buffer.from(a), Buffer.from(b)),
  )) {
    const filename = Buffer.from(name);
    const crc = crc32(data);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0x800, 6);
    local.writeUInt16LE(0x21, 12);
    local.writeUInt32LE(crc, 14);
    local.writeUInt32LE(data.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(filename.length, 26);
    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50);
    central.writeUInt16LE(0x314, 4);
    central.writeUInt16LE(20, 6);
    central.writeUInt16LE(0x800, 8);
    central.writeUInt16LE(0x21, 14);
    central.writeUInt32LE(crc, 16);
    central.writeUInt32LE(data.length, 20);
    central.writeUInt32LE(data.length, 24);
    central.writeUInt16LE(filename.length, 28);
    central.writeUInt32LE((0o100644 << 16) >>> 0, 38);
    central.writeUInt32LE(offset, 42);
    records.push(local, filename, data);
    index.push(central, filename);
    offset += local.length + filename.length + data.length;
  }
  const directory = Buffer.concat(index);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...records, directory, end]);
}
function sourceFile(repo, relative) {
  const file = path.join(repo, relative);
  const before = lstatSync(file);
  if (
    !before.isFile() ||
    before.isSymbolicLink() ||
    before.size > 1_048_576 ||
    realpathSync(file) !== file
  )
    throw new Error(`Invalid companion source: ${relative}`);
  const bytes = readFileSync(file);
  const after = lstatSync(file);
  if (
    before.dev !== after.dev ||
    before.ino !== after.ino ||
    before.size !== after.size ||
    before.mtimeMs !== after.mtimeMs
  )
    throw new Error(`Changed companion source: ${relative}`);
  return bytes;
}
function priorOutput(output) {
  const refused = () => new Error("Unrecognized companion output directory; refusing replacement");
  let directory;
  try {
    directory = lstatSync(output);
  } catch (error) {
    if (error.code === "ENOENT") return null;
    throw refused();
  }
  if (!directory.isDirectory() || directory.isSymbolicLink()) throw refused();
  const identity = `${directory.dev}:${directory.ino}`;
  if (readdirSync(output).length === 0) return identity;
  const read = (name, limit) => {
    const file = path.join(output, name);
    const before = lstatSync(file);
    if (
      !before.isFile() ||
      before.isSymbolicLink() ||
      before.nlink !== 1 ||
      before.size > limit ||
      realpathSync(file) !== file
    )
      throw refused();
    const bytes = readFileSync(file);
    const after = lstatSync(file);
    if (
      before.dev !== after.dev ||
      before.ino !== after.ino ||
      before.size !== after.size ||
      before.mtimeMs !== after.mtimeMs
    )
      throw refused();
    return bytes;
  };
  try {
    const marker = JSON.parse(read("manifest.json", 16_384));
    const names = ["README.md", ...packages.map((spec) => spec.name)].sort();
    if (
      !marker ||
      typeof marker !== "object" ||
      Array.isArray(marker) ||
      Object.keys(marker).sort().join(",") !== "sha256,version" ||
      marker.version !== 1 ||
      !marker.sha256 ||
      typeof marker.sha256 !== "object" ||
      Array.isArray(marker.sha256) ||
      Object.keys(marker.sha256).sort().join(",") !== names.join(",")
    )
      throw refused();
    for (const name of names) {
      const expected = marker.sha256[name];
      if (
        typeof expected !== "string" ||
        !/^[a-f0-9]{64}$/.test(expected) ||
        createHash("sha256").update(read(name, 16_777_216)).digest("hex") !== expected
      )
        throw refused();
    }
  } catch {
    throw refused();
  }
  return identity;
}
export function buildSourceCompanions({ repo = root, output = outputDirectory } = {}) {
  repo = realpathSync(repo);
  output = path.resolve(output);
  if (
    existsSync(output) &&
    (!lstatSync(output).isDirectory() || lstatSync(output).isSymbolicLink())
  )
    throw new Error("Companion output must be an ordinary directory");
  // Resolve existing ancestors too: /tmp and /var may alias /private on macOS.
  // Lexical path comparison alone would miss an output that replaces a source directory.
  let ancestor = output;
  const suffix = [];
  while (!existsSync(ancestor)) {
    suffix.unshift(path.basename(ancestor));
    ancestor = path.dirname(ancestor);
  }
  output = path.join(realpathSync(ancestor), ...suffix);
  if (
    output === repo ||
    repo.startsWith(output + path.sep) ||
    (output.startsWith(repo + path.sep) &&
      output !== path.join(repo, "desktop/src-tauri/resources/source-companions"))
  )
    throw new Error("Companion output must not replace source files");
  // A custom path is not permission to delete its contents. Only an empty directory or
  // the exact intact manifest/artifact set from an earlier build authorizes replacement.
  const prior = priorOutput(output);
  const built = new Map(
    packages.map((spec) => [
      spec.name,
      archive(
        spec.files.map((file) => [
          spec.prefix + file,
          sourceFile(repo, `${spec.directory}/${file}`),
        ]),
      ),
    ]),
  );
  built.set("README.md", Buffer.from(guide));
  built.set(
    "manifest.json",
    Buffer.from(
      JSON.stringify(
        {
          version: 1,
          sha256: Object.fromEntries(
            [...built]
              .sort(([a], [b]) => (a < b ? -1 : 1))
              .map(([name, bytes]) => [name, createHash("sha256").update(bytes).digest("hex")]),
          ),
        },
        null,
        2,
      ) + "\n",
    ),
  );
  const parent = path.dirname(output);
  mkdirSync(parent, { recursive: true });
  const stage = mkdtempSync(path.join(parent, ".source-companions-"));
  const previous = path.join(parent, `.source-companions-previous-${randomUUID()}`);
  let moved = false;
  try {
    for (const [name, bytes] of built)
      writeFileSync(path.join(stage, name), bytes, { mode: 0o644 });
    if (priorOutput(output) !== prior)
      throw new Error("Unrecognized changed companion output directory; refusing replacement");
    if (existsSync(output)) {
      renameSync(output, previous);
      moved = true;
    }
    try {
      renameSync(stage, output);
    } catch (error) {
      if (moved) renameSync(previous, output);
      throw error;
    }
    if (moved) rmSync(previous, { recursive: true });
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
  return { output, files: [...built.keys()].sort() };
}
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.length !== 2) throw new Error("Usage: node build-source-companions.mjs");
  const result = buildSourceCompanions();
  console.log(`Packaged ${result.files.length} optional companion resources.`);
}
