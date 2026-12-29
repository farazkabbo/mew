// Explicit owner-run provisioning. No player launch, IPC connection or settings mutation.
import { spawnSync } from "node:child_process";
import {
  openSync,
  closeSync,
  readFileSync,
  writeFileSync,
  lstatSync,
  fstatSync,
  mkdirSync,
  realpathSync,
  constants,
} from "node:fs";
import { homedir } from "node:os";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

function refuse() {
  throw Error("Media setup refused unsafe or unverified configuration.");
}
function checkedDirectory(path, privateMode) {
  const value = lstatSync(path);
  if (
    !value.isDirectory() ||
    value.isSymbolicLink() ||
    value.uid !== process.getuid() ||
    (privateMode ? (value.mode & 0o777) !== 0o700 : (value.mode & 0o022) !== 0)
  )
    refuse();
  return value;
}
export function secureDirectory(home = homedir()) {
  if (realpathSync(home) !== home) refuse();
  checkedDirectory(home, false);
  const directory = join(home, ".neb-media");
  try {
    mkdirSync(directory, { mode: 0o700 });
  } catch (error) {
    if (error.code !== "EEXIST") throw error;
  }
  checkedDirectory(directory, true);
  return directory;
}
export function parseSignature(text) {
  const identifiers = text.match(/^Identifier=([^\r\n]+)$/gm) || [];
  const hashes = text.match(/^CDHash=([0-9a-f]{40,128})$/gm) || [];
  if (identifiers.length !== 1 || hashes.length !== 1) refuse();
  const identifier = identifiers[0].slice("Identifier=".length);
  const codeHash = hashes[0].slice("CDHash=".length);
  if (identifier.length > 255 || !/^[A-Za-z0-9._-]+$/.test(identifier) || codeHash.length % 2)
    refuse();
  return { identifier, codeHash };
}
function connection(producer, value) {
  if (!["roon", "clementine"].includes(producer)) {
    if (value !== undefined) refuse();
    return {};
  }
  if (!value || !Number.isInteger(value.port) || value.port < 1 || value.port > 65535) refuse();
  const keys = Object.keys(value).sort().join(",");
  if (producer === "roon") {
    if (
      keys !== "port" &&
      (keys !== "coreId,port,zoneId" ||
        [value.coreId, value.zoneId].some(
          (v) => typeof v !== "string" || !v.length || v.length > 256 || /[\x00-\x1f\x7f]/.test(v),
        ))
    )
      refuse();
  } else if (
    keys !== "authCode,port" ||
    !Number.isInteger(value.authCode) ||
    value.authCode < 0 ||
    value.authCode > 2147483647
  )
    refuse();
  return value;
}
export function createPin(producer, executable, options = {}) {
  if (!["mpv", "iina", "roon", "clementine"].includes(producer)) refuse();
  const settings = connection(producer, options.connection);
  const directory = secureDirectory(options.home || homedir());
  const config = join(directory, `${producer}.json`);
  // No implicit reapproval after a producer update. Remove the old pin explicitly to repin.
  try {
    lstatSync(config);
    refuse();
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
  }
  const path = realpathSync(executable);
  const metadata = lstatSync(path);
  const names = {
    mpv: ["mpv"],
    iina: ["IINA"],
    roon: ["Roon", "RoonServer", "RoonAppliance"],
    clementine: ["clementine", "Clementine"],
  };
  if (
    !names[producer].includes(basename(path)) ||
    !metadata.isFile() ||
    metadata.isSymbolicLink() ||
    !(metadata.mode & 0o111) ||
    (metadata.uid !== 0 && metadata.uid !== process.getuid()) ||
    metadata.mode & 0o022
  )
    refuse();
  const socket = join(directory, `${producer}.sock`);
  if (["mpv", "iina"].includes(producer) && Buffer.byteLength(socket) >= 103) refuse();
  const codesign =
    options.codesign ||
    ((args) => {
      const result = spawnSync("/usr/bin/codesign", args, {
        encoding: "utf8",
        stdio: ["ignore", "pipe", "pipe"],
        timeout: 3000,
        maxBuffer: 16384,
      });
      if (result.error || result.status !== 0 || result.signal) refuse();
      return result.stdout + result.stderr;
    });
  codesign(["--verify", "--strict", path]);
  // codesign writes display output to stderr; never print it (paths may be present).
  const display = codesign(["--display", "--verbose=4", path]);
  const pin = { version: 1, producer, executable: path, ...parseSignature(display), ...settings };
  if (producer === "iina" && pin.identifier !== "com.colliderli.iina") refuse();
  const after = lstatSync(path);
  if (
    metadata.ino !== after.ino ||
    metadata.dev !== after.dev ||
    metadata.size !== after.size ||
    metadata.mtimeMs !== after.mtimeMs
  )
    refuse();
  const directoryBefore = checkedDirectory(directory, true);
  const fd = openSync(
    config,
    constants.O_CREAT | constants.O_EXCL | constants.O_WRONLY | constants.O_NOFOLLOW,
    0o600,
  );
  try {
    const directoryAfter = checkedDirectory(directory, true);
    const opened = fstatSync(fd);
    if (
      directoryBefore.ino !== directoryAfter.ino ||
      directoryBefore.dev !== directoryAfter.dev ||
      opened.uid !== process.getuid() ||
      (opened.mode & 0o777) !== 0o600 ||
      opened.nlink !== 1
    )
      refuse();
    writeFileSync(fd, JSON.stringify(pin) + "\n");
  } finally {
    closeSync(fd);
  }
  return { socket };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const [producer, executable, ...extra] = process.argv.slice(2);
    if (!executable || !(extra.length === 0 || (extra.length === 2 && extra[0] === "--settings")))
      refuse();
    let settings;
    if (extra.length) {
      const path = extra[1];
      const before = lstatSync(path);
      if (
        !before.isFile() ||
        before.isSymbolicLink() ||
        before.uid !== process.getuid() ||
        (before.mode & 0o777) !== 0o600 ||
        before.nlink !== 1 ||
        before.size > 4096
      )
        refuse();
      const fd = openSync(path, constants.O_RDONLY | constants.O_NOFOLLOW);
      try {
        const opened = fstatSync(fd);
        if (opened.ino !== before.ino || opened.dev !== before.dev) refuse();
        settings = JSON.parse(readFileSync(fd, "utf8"));
      } finally {
        closeSync(fd);
      }
    }
    const { socket } = createPin(producer, executable, { connection: settings });
    if (["mpv", "iina"].includes(producer))
      process.stdout.write(
        `Pinned ${producer}. Set the player's input-ipc-server option to:\n${socket}\nKeep the socket owner-only (0600).\n`,
      );
    else
      process.stdout.write(
        `Pinned ${producer} for its configured local loopback endpoint. Finish the player's own remote approval yourself.\n`,
      );
    process.stdout.write("Setup did not launch or query a player.\n");
  } catch {
    // Child-process errors include private executable paths; expose only the fixed message.
    process.stderr.write(
      "Media setup refused. Check the setup guide, permissions and valid code signature.\n",
    );
    process.exitCode = 1;
  }
}
