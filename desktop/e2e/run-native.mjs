import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

if (process.platform !== "darwin") throw new Error("Native Mac UI tests require macOS");
const desktop = fileURLToPath(new URL("../", import.meta.url));
const built = spawnSync(
  "cargo",
  [
    "build",
    "--manifest-path",
    "src-tauri/Cargo.toml",
    "--locked",
    "--features",
    "native-e2e",
    "--bin",
    "neb-native-e2e",
  ],
  { cwd: desktop, stdio: "inherit", env: { ...process.env, MACOSX_DEPLOYMENT_TARGET: "14.0" } },
);
if (built.error) throw built.error;
if (built.status !== 0) process.exit(built.status ?? 1);
const tested = spawnSync(process.execPath, ["--test", "e2e/native.test.mjs"], {
  cwd: desktop,
  stdio: "inherit",
});
if (tested.error) throw tested.error;
process.exitCode = tested.status ?? 1;
