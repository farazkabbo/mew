import { PdfPageText } from "@mew/shared";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const identity = vi.hoisted(() => ({
  configured: true,
  getToken: vi.fn(),
  issueToken: vi.fn(),
  sessionId: "verified-session" as string | null,
}));
vi.mock("@clerk/nextjs/server", () => ({
  auth: async () => ({ getToken: identity.getToken, sessionId: identity.sessionId }),
  clerkClient: async () => ({ sessions: { getToken: identity.issueToken } }),
}));
vi.mock("@/lib/auth-mode", () => ({
  get isClerkConfigured() {
    return identity.configured;
  },
}));

import { userApi, userApiBytes } from "./user-api";

const PDF_TEXT = "/v1/pdfs/11111111-1111-4111-8111-111111111111/pages/0/text";
const healthy = () => Response.json({ text: "Two plus two equals four.", words: [] });

describe("user API session recovery", () => {
  beforeEach(() => {
    identity.configured = true;
    identity.sessionId = "verified-session";
    identity.issueToken.mockReset().mockResolvedValue({ jwt: "fresh-session" });
    identity.getToken.mockReset().mockResolvedValue("current-session");
    vi.stubEnv("API_BASE_URL", "http://api.internal:8000");
    vi.stubEnv("INTERNAL_API_SECRET", "s".repeat(32));
  });
  afterEach(() => {
    vi.unstubAllEnvs();
    vi.unstubAllGlobals();
  });

  it("refreshes a refused session once for a read", async () => {
    identity.getToken.mockResolvedValueOnce("old-session");
    const fetch = vi
      .fn()
      .mockResolvedValueOnce(new Response(null, { status: 401 }))
      .mockResolvedValueOnce(healthy());
    vi.stubGlobal("fetch", fetch);

    await expect(userApi(PDF_TEXT, PdfPageText)).resolves.toMatchObject({
      text: "Two plus two equals four.",
    });
    expect(identity.issueToken).toHaveBeenCalledWith("verified-session", "");
    expect(
      new Headers((fetch.mock.calls[1]?.[1] as RequestInit | undefined)?.headers).get(
        "Authorization",
      ),
    ).toBe("Bearer fresh-session");
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it("also recovers binary PDF reads", async () => {
    const fetch = vi
      .fn()
      .mockResolvedValueOnce(new Response(null, { status: 401 }))
      .mockResolvedValueOnce(
        new Response(new Uint8Array([137, 80, 78, 71]), {
          headers: { "Content-Type": "image/png" },
        }),
      );
    vi.stubGlobal("fetch", fetch);
    const result = await userApiBytes("/v1/pdfs/test/pages/0/image");
    expect(new Uint8Array(result.bytes)).toEqual(new Uint8Array([137, 80, 78, 71]));
    expect(identity.issueToken).toHaveBeenCalledWith("verified-session", "");
  });

  it.each(["POST", "PUT", "PATCH", "DELETE"] as const)(
    "never replays %s after an authentication failure",
    async (method) => {
      const fetch = vi.fn().mockResolvedValue(new Response(null, { status: 401 }));
      vi.stubGlobal("fetch", fetch);
      await expect(userApi(PDF_TEXT, PdfPageText, { method, body: {} })).rejects.toMatchObject({
        status: 401,
      });
      expect(fetch).toHaveBeenCalledTimes(1);
      expect(identity.getToken).toHaveBeenCalledTimes(1);
      expect(identity.issueToken).not.toHaveBeenCalled();
    },
  );

  it("stops after one unsuccessful refresh", async () => {
    const fetch = vi
      .fn()
      .mockImplementation(() => Promise.resolve(new Response(null, { status: 401 })));
    vi.stubGlobal("fetch", fetch);
    await expect(userApi(PDF_TEXT, PdfPageText)).rejects.toMatchObject({ status: 401 });
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(identity.getToken).toHaveBeenCalledTimes(1);
    expect(identity.issueToken).toHaveBeenCalledTimes(1);
  });

  it("does not send another request if the session ended", async () => {
    identity.issueToken.mockResolvedValueOnce(null);
    const fetch = vi.fn().mockResolvedValue(new Response(null, { status: 401 }));
    vi.stubGlobal("fetch", fetch);
    await expect(userApi(PDF_TEXT, PdfPageText)).rejects.toMatchObject({ status: 401 });
    expect(fetch).toHaveBeenCalledTimes(1);
  });

  it.each([403, 404, 500])("does not refresh for HTTP %s", async (status) => {
    const fetch = vi.fn().mockResolvedValue(new Response(null, { status }));
    vi.stubGlobal("fetch", fetch);
    await expect(userApi(PDF_TEXT, PdfPageText)).rejects.toThrow();
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(identity.getToken).toHaveBeenCalledTimes(1);
    expect(identity.issueToken).not.toHaveBeenCalled();
  });

  it("cannot refresh an identity without its original verified session", async () => {
    identity.sessionId = null;
    const fetch = vi.fn().mockResolvedValue(new Response(null, { status: 401 }));
    vi.stubGlobal("fetch", fetch);
    await expect(userApi(PDF_TEXT, PdfPageText)).rejects.toMatchObject({ status: 401 });
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(identity.issueToken).not.toHaveBeenCalled();
  });

  it("does not replay lesson generation or other non-PDF GETs", async () => {
    const fetch = vi.fn().mockResolvedValue(new Response(null, { status: 401 }));
    vi.stubGlobal("fetch", fetch);
    await expect(
      userApi("/v1/courses/course/concepts/concept/lesson", PdfPageText),
    ).rejects.toMatchObject({ status: 401 });
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(identity.issueToken).not.toHaveBeenCalled();
  });

  it("pins renewal to the session verified before the first request", async () => {
    const fetch = vi
      .fn()
      .mockImplementationOnce(() => {
        identity.sessionId = "another-session";
        return Promise.resolve(new Response(null, { status: 401 }));
      })
      .mockResolvedValueOnce(healthy());
    vi.stubGlobal("fetch", fetch);
    await userApi(PDF_TEXT, PdfPageText);
    expect(identity.issueToken).toHaveBeenCalledWith("verified-session", "");
  });

  it("does not renew or convert the local development identity", async () => {
    identity.configured = false;
    const fetch = vi.fn().mockResolvedValue(new Response(null, { status: 401 }));
    vi.stubGlobal("fetch", fetch);
    await expect(userApi(PDF_TEXT, PdfPageText)).rejects.toMatchObject({ status: 401 });
    expect(identity.getToken).not.toHaveBeenCalled();
    expect(identity.issueToken).not.toHaveBeenCalled();
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(
      new Headers((fetch.mock.calls[0]?.[1] as RequestInit | undefined)?.headers).get(
        "X-Mew-Local-User",
      ),
    ).toBe("local");
  });
});
