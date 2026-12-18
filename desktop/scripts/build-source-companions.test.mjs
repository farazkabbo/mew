import { test } from "node:test";
import assert from "node:assert/strict";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  symlinkSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createHash } from "node:crypto";

const repo = fileURLToPath(new URL("../../", import.meta.url));
const script = new URL("./build-source-companions.mjs", import.meta.url);
const inputs = [
  "ide-companion/nova/README.md",
  "ide-companion/nova/Neb.novaextension/extension.json",
  ...["confirmation", "core", "main", "source", "trust", "wire"].map(
    (name) => `ide-companion/nova/Neb.novaextension/Scripts/${name}.js`,
  ),
  "ide-companion/macvim/README.md",
  "ide-companion/macvim/plugin/neb.vim",
  "ide-companion/macvim/autoload/neb.vim",
  ...["automatic", "rewrite", "source", "transaction", "wire"].map(
    (name) => `ide-companion/macvim/autoload/neb/${name}.vim`,
  ),
  "media-companion/README.md",
  "media-companion/setup.mjs",
];

async function builder() {
  assert.ok(existsSync(script), "the release packaging entrypoint must exist");
  return (await import(script)).buildSourceCompanions;
}
function fixture(t) {
  const root = mkdtempSync(path.join(tmpdir(), "neb-companion-package-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const source = path.join(root, "repo");
  for (const file of inputs) {
    const target = path.join(source, file);
    mkdirSync(path.dirname(target), { recursive: true });
    copyFileSync(path.join(repo, file), target);
  }
  return { source, output: path.join(root, "Resources/source-companions") };
}
// Read standard ZIP central-directory records rather than relying on the builder's inventory.
function zipEntries(bytes) {
  const end = bytes.length - 22;
  assert.equal(bytes.readUInt32LE(end), 0x06054b50);
  assert.equal(bytes.readUInt16LE(end + 20), 0);
  const count = bytes.readUInt16LE(end + 10);
  const entries = new Map();
  let at = bytes.readUInt32LE(end + 16);
  for (let index = 0; index < count; index++) {
    assert.equal(bytes.readUInt32LE(at), 0x02014b50);
    assert.equal(bytes.readUInt16LE(at + 10), 0, "portable stored ZIP entry");
    const size = bytes.readUInt32LE(at + 24);
    const length = bytes.readUInt16LE(at + 28);
    const name = bytes.subarray(at + 46, at + 46 + length).toString("utf8");
    const local = bytes.readUInt32LE(at + 42);
    assert.equal(bytes.readUInt32LE(local), 0x04034b50);
    const start = local + 30 + bytes.readUInt16LE(local + 26) + bytes.readUInt16LE(local + 28);
    assert.ok(!entries.has(name));
    entries.set(name, bytes.subarray(start, start + size));
    at += 46 + length + bytes.readUInt16LE(at + 30) + bytes.readUInt16LE(at + 32);
  }
  assert.equal(at, end);
  return entries;
}
function artifacts(output) {
  return Object.fromEntries(
    readdirSync(output)
      .sort()
      .map((name) => [name, readFileSync(path.join(output, name))]),
  );
}

test("release packages contain the current installable companions and standalone media setup", async (t) => {
  const build = await builder();
  const { source, output } = fixture(t);
  writeFileSync(
    path.join(source, "ide-companion/nova/Neb.novaextension/Scripts/local-token.json"),
    "must not ship",
  );
  build({ repo: source, output });
  assert.deepEqual(readdirSync(output).sort(), [
    "README.md",
    "manifest.json",
    "neb-macvim-source.zip",
    "neb-media-setup.zip",
    "neb-nova-source.zip",
  ]);
  const nova = zipEntries(readFileSync(path.join(output, "neb-nova-source.zip")));
  assert.equal(nova.size, 8);
  assert.equal(
    JSON.parse(nova.get("Neb.novaextension/extension.json")).identifier,
    "app.neb.source",
  );
  assert.deepEqual(
    nova.get("Neb.novaextension/Scripts/main.js"),
    readFileSync(path.join(source, inputs[4])),
  );
  assert.ok(nova.has("README.md"));
  assert.ok(![...nova.keys()].some((name) => /token|test|\.DS_Store/.test(name)));
  const vim = zipEntries(readFileSync(path.join(output, "neb-macvim-source.zip")));
  assert.deepEqual([...vim.keys()].sort(), [
    "neb-source/README.md",
    "neb-source/autoload/neb.vim",
    "neb-source/autoload/neb/automatic.vim",
    "neb-source/autoload/neb/rewrite.vim",
    "neb-source/autoload/neb/source.vim",
    "neb-source/autoload/neb/transaction.vim",
    "neb-source/autoload/neb/wire.vim",
    "neb-source/plugin/neb.vim",
  ]);
  const media = zipEntries(readFileSync(path.join(output, "neb-media-setup.zip")));
  assert.deepEqual([...media.keys()].sort(), [
    "media-companion/README.md",
    "media-companion/setup.mjs",
  ]);
  assert.deepEqual(
    media.get("media-companion/setup.mjs"),
    readFileSync(path.join(source, "media-companion/setup.mjs")),
  );
  const readme = readFileSync(path.join(output, "README.md"), "utf8");
  for (const text of [
    "Contents/Resources/source-companions",
    "neb-nova-source.zip",
    "neb-macvim-source.zip",
    "neb-media-setup.zip",
    "Node.js 22",
    "node media-companion/setup.mjs",
    "Trust",
    "0700",
  ])
    assert.ok(readme.includes(text), text);
  const manifest = JSON.parse(readFileSync(path.join(output, "manifest.json")));
  for (const [name, hash] of Object.entries(manifest.sha256))
    assert.equal(
      createHash("sha256")
        .update(readFileSync(path.join(output, name)))
        .digest("hex"),
      hash,
    );
});

test("archive bytes are reproducible across source permissions, timestamps and stale build files", async (t) => {
  const build = await builder();
  const { source, output } = fixture(t);
  build({ repo: source, output });
  const first = artifacts(output);
  for (const file of inputs) {
    chmodSync(path.join(source, file), 0o755);
    utimesSync(path.join(source, file), new Date(1), new Date(2));
  }
  writeFileSync(path.join(output, "stale-secret.json"), "must not ship");
  build({ repo: source, output });
  assert.deepEqual(artifacts(output), first);
  writeFileSync(path.join(source, "media-companion/setup.mjs"), "// next reviewed setup version\n");
  build({ repo: source, output });
  const updated = artifacts(output);
  assert.notDeepEqual(updated["neb-media-setup.zip"], first["neb-media-setup.zip"]);
  assert.deepEqual(updated["neb-nova-source.zip"], first["neb-nova-source.zip"]);
});

test("a missing or symlinked source fails without replacing the last valid packages", async (t) => {
  const build = await builder();
  const { source, output } = fixture(t);
  build({ repo: source, output });
  const first = artifacts(output);
  const file = path.join(source, "media-companion/setup.mjs");
  rmSync(file);
  assert.throws(() => build({ repo: source, output }));
  assert.deepEqual(artifacts(output), first);
  symlinkSync(path.join(source, "media-companion/README.md"), file);
  assert.throws(() => build({ repo: source, output }), /source/i);
  assert.deepEqual(artifacts(output), first);
});

test("output cannot replace repository sources or either companion directory", async (t) => {
  const build = await builder();
  for (const name of ["ide-companion", "media-companion"]) {
    for (const child of ["", "build"]) {
      const { source } = fixture(t);
      const output = path.join(source, name, child);
      assert.throws(() => build({ repo: source, output }), /output.*source/i);
      assert.deepEqual(
        readFileSync(path.join(source, "media-companion/setup.mjs")),
        readFileSync(path.join(repo, "media-companion/setup.mjs")),
      );
    }
  }
  const { source } = fixture(t);
  assert.throws(
    () => build({ repo: source, output: path.join(source, "desktop") }),
    /output.*source/i,
  );
});

test("unrecognized external and default output directories retain unrelated files", async (t) => {
  const build = await builder();
  for (const kind of ["external", "default", "ancestor-alias"]) {
    const { source, output: external } = fixture(t);
    const output =
      kind === "default"
        ? path.join(source, "desktop/src-tauri/resources/source-companions")
        : external;
    mkdirSync(output, { recursive: true });
    const unrelated = path.join(output, "unrelated-work.txt");
    writeFileSync(unrelated, "must survive refused packaging");
    let selected = output;
    if (kind === "ancestor-alias") {
      const alias = path.join(path.dirname(source), "alias-resources");
      symlinkSync(path.dirname(output), alias, "dir");
      selected = path.join(alias, path.basename(output));
    }
    assert.throws(() => build({ repo: source, output: selected }), /unrecognized.*output/i);
    assert.equal(readFileSync(unrelated, "utf8"), "must survive refused packaging");
    assert.deepEqual(readdirSync(output), ["unrelated-work.txt"]);
  }
});

test("only an exact intact prior-generated manifest authorizes output replacement", async (t) => {
  const build = await builder();
  for (const fault of [
    "empty-manifest",
    "version",
    "extra-key",
    "missing-artifact",
    "hash",
    "content",
    "manifest-link",
    "artifact-link",
  ]) {
    const { source, output } = fixture(t);
    mkdirSync(output, { recursive: true });
    build({ repo: source, output });
    const marker = path.join(output, "manifest.json");
    const manifest = JSON.parse(readFileSync(marker));
    const artifact = path.join(output, "neb-media-setup.zip");
    if (fault === "empty-manifest") writeFileSync(marker, "{}");
    if (fault === "version") manifest.version = 2;
    if (fault === "extra-key") manifest.unrelated = true;
    if (fault === "missing-artifact") delete manifest.sha256["neb-nova-source.zip"];
    if (fault === "hash") manifest.sha256["neb-media-setup.zip"] = "f".repeat(64);
    if (fault === "content") writeFileSync(artifact, "modified archive must survive refusal");
    if (["version", "extra-key", "missing-artifact", "hash"].includes(fault))
      writeFileSync(marker, JSON.stringify(manifest));
    if (fault === "manifest-link" || fault === "artifact-link") {
      const target = fault === "manifest-link" ? marker : artifact;
      const external = path.join(path.dirname(source), "linked-output");
      copyFileSync(target, external);
      rmSync(target);
      symlinkSync(external, target);
    }
    writeFileSync(path.join(output, "unrelated-work.txt"), "must survive refused packaging");
    assert.throws(() => build({ repo: source, output }), /unrecognized.*output/i, fault);
    assert.equal(
      readFileSync(path.join(output, "unrelated-work.txt"), "utf8"),
      "must survive refused packaging",
    );
  }
});

test("Mac builds create the resources before the native helper and bundle them without changing Windows", () => {
  const config = JSON.parse(
    readFileSync(path.join(repo, "desktop/src-tauri/tauri.macos.conf.json")),
  );
  assert.equal(config.bundle.resources?.["resources/source-companions/"], "source-companions/");
  for (const hook of ["beforeDevCommand", "beforeBuildCommand"])
    assert.match(
      config.build[hook],
      /^pnpm run build:source-companions && node scripts\/browser-companion\.mjs build/,
    );
  const pkg = JSON.parse(readFileSync(path.join(repo, "desktop/package.json")));
  assert.equal(pkg.scripts["build:source-companions"], "node scripts/build-source-companions.mjs");
  assert.ok(pkg.scripts.test.includes("scripts/build-source-companions.test.mjs"));
  const windows = JSON.parse(readFileSync(path.join(repo, "desktop/src-tauri/tauri.conf.json")));
  assert.deepEqual(windows.bundle.targets, ["nsis", "msi"]);
  assert.equal(windows.bundle.resources, undefined);
  const ci = readFileSync(path.join(repo, ".github/workflows/ci.yml"), "utf8");
  assert.match(
    ci,
    /node desktop\/scripts\/build-source-companions\.mjs\s+node desktop\/scripts\/browser-companion\.mjs build --profile debug/,
  );
});
