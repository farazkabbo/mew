import test from "node:test";
import assert from "node:assert/strict";
import {
  mkdtempSync,
  mkdirSync,
  writeFileSync,
  chmodSync,
  symlinkSync,
  rmSync,
  readFileSync,
  realpathSync,
  lstatSync,
  readdirSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createPin, parseSignature, secureDirectory } from "./setup.mjs";

test("code pins require a valid exact identifier and CDHash, never merely an app name", () => {
  assert.deepEqual(parseSignature("Identifier=mpv\nCDHash=" + "a".repeat(40) + "\n"), {
    identifier: "mpv",
    codeHash: "a".repeat(40),
  });
  for (const output of [
    "Identifier=mpv\n",
    "CDHash=" + "a".repeat(40),
    "Identifier=mpv\nCDHash=nope",
    "Identifier=mpv\nIdentifier=other\nCDHash=" + "a".repeat(40),
  ]) {
    assert.throws(() => parseSignature(output));
  }
});

test("setup pins a selected executable without launching it or contacting a player", () => {
  const home = realpathSync(mkdtempSync(join(tmpdir(), "neb-media-setup-")));
  try {
    chmodSync(home, 0o700);
    const binary = join(home, "mpv");
    writeFileSync(binary, "synthetic executable", { mode: 0o700 });
    const calls = [];
    const result = createPin("mpv", binary, {
      home,
      codesign(args) {
        calls.push(args);
        return args.includes("--display") ? "Identifier=mpv\nCDHash=" + "b".repeat(40) + "\n" : "";
      },
    });
    assert.equal(calls.length, 2);
    assert.ok(calls.every((args) => args.at(-1) === binary));
    const saved = JSON.parse(readFileSync(join(home, ".neb-media", "mpv.json"), "utf8"));
    assert.deepEqual(saved, {
      version: 1,
      producer: "mpv",
      executable: binary,
      identifier: "mpv",
      codeHash: "b".repeat(40),
    });
    assert.equal(result.socket, join(home, ".neb-media", "mpv.sock"));
    assert.throws(() =>
      createPin("mpv", binary, {
        home,
        codesign() {
          throw Error("must refuse existing pin");
        },
      }),
    );
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
});

test("unsafe setup directories, links, producers and unsigned executables refuse", () => {
  const home = realpathSync(mkdtempSync(join(tmpdir(), "neb-media-setup-denials-")));
  try {
    chmodSync(home, 0o700);
    const privateDir = join(home, ".neb-media");
    mkdirSync(privateDir, { mode: 0o700 });
    chmodSync(privateDir, 0o755);
    assert.throws(() => secureDirectory(home));
    rmSync(privateDir, { recursive: true });
    const target = join(home, "target");
    mkdirSync(target, { mode: 0o700 });
    symlinkSync(target, privateDir);
    assert.throws(() => secureDirectory(home));
    assert.throws(() => createPin("unknown", "/not-a-player", { home }));
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
});

test("local remote pins require explicit bounded ports and exact core/zone or auth settings", () => {
  const home = realpathSync(mkdtempSync(join(tmpdir(), "neb-media-local-")));
  try {
    chmodSync(home, 0o700);
    const binary = join(home, "RoonAppliance");
    writeFileSync(binary, "synthetic", { mode: 0o700 });
    const codesign = (args) =>
      args.includes("--display")
        ? "Identifier=com.roon.synthetic\nCDHash=" + "a".repeat(40) + "\n"
        : "";
    for (const settings of [
      undefined,
      { port: 0 },
      { port: 9330, coreId: "c" },
      { port: 9330, coreId: "c", zoneId: "z", host: "remote" },
    ]) {
      assert.throws(() => createPin("roon", binary, { home, codesign, connection: settings }));
    }
    createPin("roon", binary, {
      home,
      codesign,
      connection: { port: 9330, coreId: "configured-core", zoneId: "configured-zone" },
    });
    const pin = JSON.parse(readFileSync(join(home, ".neb-media", "roon.json"), "utf8"));
    assert.equal(pin.zoneId, "configured-zone");
    assert.equal(pin.port, 9330);
    assert.equal(pin.host, undefined);
    const clementine = join(home, "clementine");
    writeFileSync(clementine, "synthetic", { mode: 0o700 });
    createPin("clementine", clementine, {
      home,
      codesign,
      connection: { port: 5500, authCode: 123456 },
    });
    assert.equal(
      JSON.parse(readFileSync(join(home, ".neb-media", "clementine.json"), "utf8")).authCode,
      123456,
    );
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
});

test("port-only Roon setup remains pending without selecting a core or zone or creating an endpoint", () => {
  const home = realpathSync(mkdtempSync(join(tmpdir(), "neb-media-roon-pending-")));
  try {
    chmodSync(home, 0o700);
    const binary = join(home, "RoonAppliance");
    writeFileSync(binary, "synthetic executable; never launched", { mode: 0o700 });
    const calls = [];
    createPin("roon", binary, {
      home,
      connection: { port: 9330 },
      codesign(args) {
        calls.push(args);
        return args.includes("--display")
          ? "Identifier=com.roon.synthetic\nCDHash=" + "c".repeat(40) + "\n"
          : "";
      },
    });
    assert.deepEqual(calls, [
      ["--verify", "--strict", binary],
      ["--display", "--verbose=4", binary],
    ]);
    const directory = join(home, ".neb-media");
    const file = join(directory, "roon.json");
    assert.deepEqual(readdirSync(directory), ["roon.json"]);
    assert.equal(lstatSync(directory).mode & 0o777, 0o700);
    assert.equal(lstatSync(file).mode & 0o777, 0o600);
    assert.deepEqual(JSON.parse(readFileSync(file, "utf8")), {
      version: 1,
      producer: "roon",
      executable: binary,
      identifier: "com.roon.synthetic",
      codeHash: "c".repeat(40),
      port: 9330,
    });
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
});
