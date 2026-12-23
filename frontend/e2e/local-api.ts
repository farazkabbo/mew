import { randomBytes } from "node:crypto";

export const localApiPort = Number(process.env.E2E_API_PORT ?? "8100");
if (!Number.isInteger(localApiPort) || localApiPort < 1 || localApiPort > 65_535) {
  throw new Error("E2E_API_PORT must be a valid TCP port");
}
export const localApiURL = `http://127.0.0.1:${localApiPort}`;
// The runner generates this once and worker processes inherit it. It authenticates only
// against the throwaway loopback service started by the Playwright configuration.
export const localApiSecret = (process.env.MEW_E2E_LOCAL_API_SECRET ??=
  randomBytes(24).toString("hex"));

/** Sets up test data in FastAPI's in-memory account without charging the browser's rate budget. */
export function localFixtureRequest(
  path: "/v1/me/settings" | "/v1/notebooks/tree" | "/v1/courses" | `/v1/courses/${string}`,
  method: "GET" | "PATCH" | "PUT" | "DELETE",
  data?: object,
): Promise<Response> {
  // Node fetch keeps the ephemeral internal credential out of browser contexts and traces.
  return fetch(`${localApiURL}${path}`, {
    method,
    headers: {
      "Content-Type": "application/json",
      "X-Internal-Secret": localApiSecret,
      "X-Mew-Local-User": "local",
    },
    body: data === undefined ? null : JSON.stringify(data),
    redirect: "error",
  });
}
