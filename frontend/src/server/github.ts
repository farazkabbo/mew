import "server-only";

import {
  createCipheriv,
  createDecipheriv,
  createHash,
  randomBytes,
  timingSafeEqual,
} from "node:crypto";

import { clerkClient } from "@clerk/nextjs/server";
import {
  type PrFile,
  PR_WALKTHROUGH_PROMPT,
  PrWalkthroughModelResponse,
  type PrWalkthroughReply,
  renderWalkthroughInput,
  type ReviewRequest,
  ReviewRequest as ReviewRequestSchema,
  topFiles,
} from "@mew/shared";
import { z } from "zod";

import { screenModel } from "./env";
import { type GenerateStructured, generateStructured } from "./gemini";
import { HttpError } from "./http-error";

/**
 * PR review reminders (master plan WS-4), the server half. The user connects GitHub through a
 * **GitHub App** (user access tokens), so access is only what the App's permissions grant:
 * "Pull requests: read" and "Metadata: read", on the repositories the App is installed on.
 * Nothing here can approve, comment or merge.
 *
 * - The token never reaches a browser or the desktop app. It's sealed with AES-256-GCM
 *   (GITHUB_TOKEN_SECRET) and kept in the user's Clerk private metadata, which only the server
 *   can read.
 * - The sign-in carries a random `state` and a PKCE verifier in an HttpOnly cookie, checked on
 *   the way back.
 * - Logs hold counts only: never a repository, a title, a description or a diff.
 */

const AUTHORIZE = "https://github.com/login/oauth/authorize";
const TOKEN = "https://github.com/login/oauth/access_token";
const API = "https://api.github.com";
export const STATE_COOKIE = "neb_gh_state";

export function githubEnv() {
  const env = z
    .object({
      GITHUB_APP_CLIENT_ID: z.string().min(1),
      GITHUB_APP_CLIENT_SECRET: z.string().min(1),
      GITHUB_TOKEN_SECRET: z.string().min(40),
    })
    .safeParse(process.env);
  if (!env.success) throw new HttpError(503, "GitHub isn't set up on this server yet.");
  return env.data;
}

// ─── Sign-in ──────────────────────────────────────────────────────────────────────────────

const b64url = (b: Buffer) => b.toString("base64url");

/** A new sign-in: the address to send the user to, and the cookie value to set. */
export function startSignIn(
  clientId: string,
  redirectUri: string,
): { url: string; cookie: string } {
  const state = b64url(randomBytes(24));
  const verifier = b64url(randomBytes(48));
  const challenge = b64url(createHash("sha256").update(verifier).digest());
  const url = new URL(AUTHORIZE);
  url.searchParams.set("client_id", clientId);
  url.searchParams.set("redirect_uri", redirectUri);
  url.searchParams.set("state", state);
  url.searchParams.set("code_challenge", challenge);
  url.searchParams.set("code_challenge_method", "S256");
  url.searchParams.set("allow_signup", "false");
  return { url: url.toString(), cookie: `${state}.${verifier}` };
}

/** The verifier, when the state that came back matches the cookie's (constant time). */
export function checkState(cookie: string | undefined, returned: string | null): string | null {
  if (!cookie || !returned) return null;
  const [state, verifier] = cookie.split(".");
  if (!state || !verifier) return null;
  const a = Buffer.from(state);
  const b = Buffer.from(returned);
  return a.length === b.length && timingSafeEqual(a, b) ? verifier : null;
}

const TokenResponse = z.object({
  access_token: z.string().min(1),
  expires_in: z.number().optional(),
  refresh_token: z.string().optional(),
});

export type GithubToken = { access: string; expiresAt: number | null; refresh: string | null };

export type GithubDeps = {
  fetch: typeof fetch;
  load: (userId: string) => Promise<string | null>;
  save: (userId: string, sealed: string | null) => Promise<void>;
  generate: GenerateStructured;
  now: () => number;
};

export const githubDeps: GithubDeps = {
  fetch: (...args) => fetch(...args),
  load: async (userId) => {
    const user = await (await clerkClient()).users.getUser(userId);
    const value = (user.privateMetadata as { github?: unknown }).github;
    return typeof value === "string" ? value : null;
  },
  save: async (userId, sealed) => {
    await (
      await clerkClient()
    ).users.updateUserMetadata(userId, {
      privateMetadata: { github: sealed },
    });
  },
  generate: generateStructured,
  now: () => Date.now(),
};

async function tokenCall(deps: GithubDeps, body: Record<string, string>): Promise<GithubToken> {
  const { GITHUB_APP_CLIENT_ID, GITHUB_APP_CLIENT_SECRET } = githubEnv();
  const response = await deps
    .fetch(TOKEN, {
      method: "POST",
      headers: { Accept: "application/json", "Content-Type": "application/json" },
      body: JSON.stringify({
        client_id: GITHUB_APP_CLIENT_ID,
        client_secret: GITHUB_APP_CLIENT_SECRET,
        ...body,
      }),
      cache: "no-store",
      redirect: "error",
      signal: AbortSignal.timeout(15_000),
    })
    .catch(() => null);
  const parsed = TokenResponse.safeParse(await response?.json().catch(() => null));
  if (!response?.ok || !parsed.success)
    throw new HttpError(502, "GitHub didn't connect. Try again.");
  const t = parsed.data;
  return {
    access: t.access_token,
    expiresAt: t.expires_in ? deps.now() + t.expires_in * 1000 : null,
    refresh: t.refresh_token ?? null,
  };
}

/** Finishes the sign-in: exchanges the code and keeps the sealed token. */
export async function finishSignIn(
  userId: string,
  code: string,
  verifier: string,
  redirectUri: string,
  deps: GithubDeps = githubDeps,
): Promise<void> {
  const token = await tokenCall(deps, { code, code_verifier: verifier, redirect_uri: redirectUri });
  await deps.save(userId, seal(token));
}

export async function disconnect(userId: string, deps: GithubDeps = githubDeps): Promise<void> {
  await deps.save(userId, null);
}

// ─── Sealing ──────────────────────────────────────────────────────────────────────────────

function key(): Buffer {
  return createHash("sha256").update(githubEnv().GITHUB_TOKEN_SECRET).digest();
}

export function seal(token: GithubToken): string {
  const iv = randomBytes(12);
  const cipher = createCipheriv("aes-256-gcm", key(), iv);
  const body = Buffer.concat([cipher.update(JSON.stringify(token), "utf8"), cipher.final()]);
  return `v1.${b64url(iv)}.${b64url(body)}.${b64url(cipher.getAuthTag())}`;
}

export function unseal(sealed: string): GithubToken | null {
  const [v, iv, body, tag] = sealed.split(".");
  if (v !== "v1" || !iv || !body || !tag) return null;
  try {
    const decipher = createDecipheriv("aes-256-gcm", key(), Buffer.from(iv, "base64url"));
    decipher.setAuthTag(Buffer.from(tag, "base64url"));
    const text = Buffer.concat([decipher.update(Buffer.from(body, "base64url")), decipher.final()]);
    return JSON.parse(text.toString("utf8")) as GithubToken;
  } catch {
    return null;
  }
}

/** The user's token, refreshed when it has (nearly) expired; null when not connected. */
async function tokenFor(userId: string, deps: GithubDeps): Promise<string | null> {
  const sealed = await deps.load(userId);
  const token = sealed ? unseal(sealed) : null;
  if (!token) return null;
  if (token.expiresAt === null || token.expiresAt - deps.now() > 60_000) return token.access;
  if (!token.refresh) return null;
  const fresh = await tokenCall(deps, {
    grant_type: "refresh_token",
    refresh_token: token.refresh,
  });
  await deps.save(userId, seal(fresh));
  return fresh.access;
}

// ─── Reading ──────────────────────────────────────────────────────────────────────────────

async function api<T>(
  deps: GithubDeps,
  token: string,
  path: string,
  schema: z.ZodType<T>,
): Promise<T> {
  const response = await deps
    .fetch(`${API}${path}`, {
      headers: {
        Accept: "application/vnd.github+json",
        Authorization: `Bearer ${token}`,
        "X-GitHub-Api-Version": "2022-11-28",
        "User-Agent": "neb",
      },
      cache: "no-store",
      redirect: "error",
      signal: AbortSignal.timeout(15_000),
    })
    .catch(() => null);
  if (response?.status === 401) throw new HttpError(409, "Reconnect GitHub in Settings.");
  if (!response?.ok) throw new HttpError(502, "GitHub didn't answer. Try again soon.");
  const parsed = schema.safeParse(await response.json().catch(() => null));
  if (!parsed.success) throw new HttpError(502, "GitHub sent something unexpected.");
  return parsed.data;
}

const SearchResult = z.object({
  items: z
    .array(
      z.object({
        number: z.number(),
        title: z.string(),
        html_url: z.string(),
        repository_url: z.string(),
        user: z.object({ login: z.string() }).nullable(),
        updated_at: z.string(),
      }),
    )
    .max(100),
});

/** Open PRs waiting on the user's review, or null when GitHub isn't connected. */
export async function reviewRequests(
  userId: string,
  deps: GithubDeps = githubDeps,
): Promise<ReviewRequest[] | null> {
  const token = await tokenFor(userId, deps);
  if (!token) return null;
  const q = encodeURIComponent("is:pr is:open review-requested:@me archived:false");
  const found = await api(deps, token, `/search/issues?q=${q}&per_page=50`, SearchResult);
  const items: ReviewRequest[] = [];
  for (const it of found.items) {
    const repo = it.repository_url.replace(`${API}/repos/`, "");
    const parsed = ReviewRequestSchema.safeParse({
      repo,
      number: it.number,
      title: it.title.slice(0, 200),
      url: it.html_url,
      author: it.user?.login ?? "",
      requestedAt: new Date(it.updated_at).toISOString(),
    });
    if (parsed.success) items.push(parsed.data);
  }
  console.info(`[github] ${items.length} review requests`);
  return items;
}

const Pull = z.object({ title: z.string(), body: z.string().nullable(), html_url: z.string() });
const Files = z.array(
  z.object({ filename: z.string(), additions: z.number(), deletions: z.number() }),
);

/** The 2–4 line walkthrough of a PR, and its biggest files. One model call (redacted input). */
export async function walkthrough(
  userId: string,
  repo: string,
  number: number,
  signal?: AbortSignal,
  deps: GithubDeps = githubDeps,
): Promise<PrWalkthroughReply> {
  const token = await tokenFor(userId, deps);
  if (!token) throw new HttpError(409, "Connect GitHub in Settings first.");
  const pull = await api(deps, token, `/repos/${repo}/pulls/${number}`, Pull);
  const files: PrFile[] = (
    await api(deps, token, `/repos/${repo}/pulls/${number}/files?per_page=100`, Files)
  ).map((f) => ({
    filename: f.filename.slice(0, 300),
    additions: f.additions,
    deletions: f.deletions,
  }));
  const made = await deps.generate({
    model: screenModel(),
    purpose: "pr-walkthrough",
    system: PR_WALKTHROUGH_PROMPT.system,
    input: [
      {
        type: "text" as const,
        text: renderWalkthroughInput({ title: pull.title, body: pull.body ?? "", files }),
      },
    ],
    schema: PrWalkthroughModelResponse,
    thinkingLevel: "low" as const,
    maxOutputTokens: 400,
    timeoutMs: 20_000,
    ...(signal && { signal }),
  });
  return { lines: made.lines, topFiles: topFiles(files), url: pull.html_url };
}
