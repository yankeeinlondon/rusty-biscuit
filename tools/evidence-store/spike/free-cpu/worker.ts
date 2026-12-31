//! Disposable Worker for the Free CPU feasibility check (`cli/prove-free-cpu.ts`).
//!
//! It is the evidence-store Worker (`createWorker`) with three substitutions,
//! so ingestion, part upload, finalization, reads, and the scheduled daily
//! job run the production code paths under the account's native CPU budget
//! (the deployment sets no `limits.cpu_ms`):
//! - authentication accepts one random bearer token (`PROBE_TOKEN`) as a
//!   producer and verifier on the probe repository, instead of OIDC
//!   verification, which needs a GitHub-signed token. A host token (`ebt_…`)
//!   goes through the production authenticator (D1 lookup and secret digest);
//! - rate limiters always allow, because the check sends more than 60
//!   mutations a minute and rate refusal is not what it measures;
//! - `/probe/*` routes register the probe repository, burn CPU on purpose (the
//!   calibration that proves the budget is enforced), issue a reader host
//!   token, run the `scheduled` entry point on demand (Cloudflare cannot fire
//!   a deployed cron trigger on request), and empty the bucket so it can be
//!   deleted.
//! It is deployed to throwaway D1 and R2 resources and deleted after the run;
//! it is never the evidence-store service.

import { createAuthenticator, type Principal } from "../../src/auth.ts";
import { TOKEN_PREFIX } from "../../src/tokens.ts";
import { insertRepository } from "../../src/db/repositories.ts";
import { issueCredential } from "../../src/operator.ts";
import { createWorker, type Env } from "../../src/worker.ts";
import { PROBE_REPOSITORY } from "./probe.ts";

export interface ProbeEnv extends Omit<Env, "READ_LIMITER" | "MUTATION_LIMITER" | "OPERATOR_LIMITER"> {
  PROBE_TOKEN: string;
}

const ALLOW: RateLimit = { limit: async () => ({ success: true }) };

const PRINCIPAL: Principal = {
  publisher: { kind: "credential", credential_id: "c0ffee00".repeat(4) },
  grants: new Map([[PROBE_REPOSITORY, new Set(["producer", "verifier", "reader"] as const)]]),
};

function authorized(request: Request, env: ProbeEnv): boolean {
  return request.headers.get("authorization") === `Bearer ${env.PROBE_TOKEN}`;
}

const production = createAuthenticator();

const service = createWorker({
  authenticate: async (request, env, nowMs) => {
    if (request.headers.get("authorization")?.startsWith(`Bearer ${TOKEN_PREFIX}`)) return production(request, env, nowMs);
    if (!authorized(request, env as unknown as ProbeEnv)) throw new Error("probe request without the probe token");
    return PRINCIPAL;
  },
});

function serviceEnv(env: ProbeEnv): Env {
  return { ...env, READ_LIMITER: ALLOW, MUTATION_LIMITER: ALLOW, OPERATOR_LIMITER: ALLOW };
}

async function probeRoute(url: URL, env: ProbeEnv, context: ExecutionContext): Promise<Response> {
  const path = url.pathname;
  if (path === "/probe/ready") return Response.json({ ready: true });
  if (path === "/probe/setup") {
    const existing = await env.EVIDENCE_DB.prepare("SELECT 1 FROM repositories WHERE repository_id = ?1").bind(PROBE_REPOSITORY).first();
    if (existing === null) {
      await insertRepository(env.EVIDENCE_DB, { repository_id: PROBE_REPOSITORY, slug: "probe/free-cpu", generation: "0".repeat(32) });
    }
    return Response.json({ repository_id: PROBE_REPOSITORY });
  }
  if (path === "/probe/burn") {
    // Timers do not advance during Worker execution, so the burn is a fixed
    // amount of work: about 100 ms of integer mixing on a laptop. That is
    // several times the Free plan's 10 ms on any host and far under Workers
    // Paid's 30 s default, so without a CPU override (which the CLI checks
    // separately) only the Free plan's budget stops it.
    let state = 0x9e3779b9 | 0;
    for (let round = 0; round < 40_000_000; round += 1) state = (Math.imul(state ^ (state >>> 15), 0x2c1b3c6d) + round) | 0;
    return Response.json({ burned: state });
  }
  if (path === "/probe/credential") {
    // The production operator handler, called as an operator, so the token
    // the reads present is stored exactly as a real one is.
    const request = { label: "free-cpu probe reader", repository_ids: [PROBE_REPOSITORY], roles: ["reader"], expires_in_days: 1 };
    const operator = { ...PRINCIPAL, grants: new Map(), operator: true as const };
    const requestContext = { db: env.EVIDENCE_DB, cursorKey: env.CURSOR_HMAC_KEY, requestId: crypto.randomUUID(), nowMs: Date.now(), principal: operator };
    return issueCredential(requestContext, new TextEncoder().encode(JSON.stringify(request)));
  }
  if (path === "/probe/scheduled") {
    const offsetHours = Number(url.searchParams.get("offset_hours") ?? "0");
    const controller: ScheduledController = { scheduledTime: Date.now() + offsetHours * 3_600_000, cron: "probe", noRetry: () => {} };
    try {
      await service.scheduled!(controller, serviceEnv(env), context);
    } catch (error) {
      return Response.json({ error: error instanceof Error ? error.message : String(error) }, { status: 500 });
    }
    return Response.json({ ran: true });
  }
  if (path === "/probe/purge") {
    let removed = 0;
    for (;;) {
      const listed = await env.EVIDENCE_BUCKET.list({ limit: 1000 });
      if (listed.objects.length === 0) break;
      await env.EVIDENCE_BUCKET.delete(listed.objects.map((object) => object.key));
      removed += listed.objects.length;
    }
    return Response.json({ removed });
  }
  return Response.json({ error: "not_found" }, { status: 404 });
}

export default {
  async fetch(request, env, context): Promise<Response> {
    const url = new URL(request.url);
    if (url.pathname.startsWith("/probe/")) {
      if (!authorized(request as unknown as Request, env)) return Response.json({ error: "denied" }, { status: 401 });
      return probeRoute(url, env, context);
    }
    return service.fetch!(request, serviceEnv(env), context);
  },
} satisfies ExportedHandler<ProbeEnv>;
