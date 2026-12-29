const core = require("./core");
// A publisher may fill this for release packaging. Development trust always pins both builds.
const RELEASE_TEAM = "";
const PIN = "app.neb.source.trustedBuild";

function command(api, args) {
  return new Promise((resolve, reject) => {
    const process = new api.Process("/usr/bin/codesign", {
      args,
      stdio: ["ignore", "pipe", "pipe"],
      shell: false,
      cwd: "/",
    });
    let output = "",
      finished = false;
    const timer = setTimeout(() => done(new Error("Neb trust verification timed out")), 3000);
    function done(error) {
      if (finished) return;
      finished = true;
      clearTimeout(timer);
      if (error) {
        process.kill();
        reject(error);
      } else resolve(output);
      output = "";
    }
    const line = (value) => {
      if (finished) return;
      if (typeof value !== "string" || output.length + value.length > 16384)
        return done(new Error("Neb trust verification refused"));
      output += value + "\n";
    };
    process.onStdout(line);
    process.onStderr(line);
    process.onDidExit((status) =>
      status === 0 ? done() : done(new Error("Neb signature refused")),
    );
    try {
      process.start();
    } catch (error) {
      done(error);
    }
  });
}

function field(value, key) {
  const rows = value.split(/\r?\n/).filter((row) => row.startsWith(key + "="));
  core.requireValue(rows.length === 1);
  return rows[0].slice(key.length + 1).trim();
}

async function inspect(api, path, identifier) {
  await command(api, ["--verify", "--strict", path]);
  const info = await command(api, ["--display", "--verbose=4", path]);
  core.requireValue(field(info, "Identifier") === identifier);
  const hash = field(info, "CDHash");
  core.requireValue(/^[0-9a-f]{40,64}$/.test(hash));
  if (RELEASE_TEAM) core.requireValue(field(info, "TeamIdentifier") === RELEASE_TEAM);
  return hash;
}

async function resolve(api, path) {
  core.requireValue(
    typeof path === "string" &&
      path.startsWith("/") &&
      path.endsWith("/Neb.app") &&
      !/[\x00-\x1f]/.test(path) &&
      !path.split("/").some((v, i) => (i > 0 && v === "") || v === "." || v === ".."),
  );
  const helper = path + "/Contents/MacOS/neb-browser-host";
  return {
    app: path,
    helper,
    appHash: await inspect(api, path, "app.mew.desktop"),
    helperHash: await inspect(api, helper, "app.mew.desktop.browser-host"),
  };
}

async function saved(nova, api) {
  const encoded = nova.config.get(PIN);
  core.requireValue(typeof encoded === "string" && encoded.length < 16384);
  const pin = JSON.parse(encoded);
  core.exact(pin, ["app", "helper", "appHash", "helperHash"]);
  const current = await resolve(api, pin.app);
  core.requireValue(Object.keys(current).every((k) => current[k] === pin[k]));
  return current;
}

async function choose(nova, api) {
  const paths = await new Promise((resolve) =>
    nova.workspace.showFileChooser(
      "Choose the Neb.app you built or trust.",
      {
        allowFiles: true,
        allowFolders: false,
        allowMultiple: false,
        filetype: ["app"],
        relative: false,
      },
      resolve,
    ),
  );
  core.requireValue(Array.isArray(paths) && paths.length === 1);
  const pin = await resolve(api, paths[0]);
  const explanation = RELEASE_TEAM
    ? "Trust this signed Neb app?"
    : "Development build: no release publisher is configured. Trust only a Neb app you built or verified.";
  const choice = await new Promise((resolve) =>
    nova.workspace.showActionPanel(
      explanation +
        "\n" +
        pin.app +
        "\nApp CDHash: " +
        pin.appHash +
        "\nHelper CDHash: " +
        pin.helperHash,
      { buttons: ["Cancel", "Trust This Build"] },
      resolve,
    ),
  );
  core.requireValue(choice === 1);
  nova.config.set(PIN, JSON.stringify(pin));
}

function reset(nova) {
  nova.config.remove(PIN);
}
module.exports = { PIN, field, command, resolve, saved, choose, reset };
