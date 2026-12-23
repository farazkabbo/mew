import test from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
const source = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../safari");
test(
  "Safari native relay synthetic socket and identity tests",
  { skip: process.platform !== "darwin" },
  () => {
    const temporary = mkdtempSync(path.join(tmpdir(), "neb-safari-tests-"));
    try {
      const binary = path.join(temporary, "native-tests");
      execFileSync(
        "/usr/bin/xcrun",
        [
          "swiftc",
          "-module-cache-path",
          path.join(temporary, "modules"),
          "-target",
          `${process.arch === "arm64" ? "arm64" : "x86_64"}-apple-macosx14.0`,
          "-o",
          binary,
          path.join(source, "NativeSession.swift"),
          path.join(source, "PeerIdentity.swift"),
          path.join(source, "SafariSessions.swift"),
          path.join(source, "NativeSessionTests.swift"),
        ],
        { timeout: 60000, stdio: "pipe" },
      );
      // Link every production file through the real app-extension entry point. Runtime trust
      // still requires the separate signed-bundle/OS acceptance tests.
      execFileSync(
        "/usr/bin/xcrun",
        [
          "swiftc",
          "-module-cache-path",
          path.join(temporary, "modules"),
          "-target",
          `${process.arch === "arm64" ? "arm64" : "x86_64"}-apple-macosx14.0`,
          "-application-extension",
          "-parse-as-library",
          "-emit-executable",
          "-module-name",
          "NebSafariExtension",
          "-Xlinker",
          "-e",
          "-Xlinker",
          "_NSExtensionMain",
          "-o",
          path.join(temporary, "NebSafariExtension"),
          path.join(source, "NativeSession.swift"),
          path.join(source, "PeerIdentity.swift"),
          path.join(source, "SafariSessions.swift"),
          path.join(source, "SafariWebExtensionHandler.swift"),
        ],
        { timeout: 60000, stdio: "pipe" },
      );
      const result = execFileSync(binary, [], { timeout: 5000, encoding: "utf8", stdio: "pipe" });
      assert.match(result, /Safari native session synthetic tests passed/);
    } finally {
      rmSync(temporary, { recursive: true, force: true });
    }
  },
);
