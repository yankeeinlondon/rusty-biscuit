import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import {
  buildExpectedListing,
  CALIBRATION_MAX_BURNS,
  buildSubmission,
  buildTransferCase,
  classifyResponse,
  computeVerdict,
  emptyReport,
  historyLadder,
  ingestionLadder,
  largestPassing,
  objectLadder,
  pageLadder,
  parseCpuSettings,
  powerOfTwoLadder,
  probeConfig,
  probeServiceConfig,
  reachableHeads,
  READ_SEED_OBSERVATIONS,
  runChecks,
  rungSends,
  SCHEDULED_OFFSET_HOURS,
  type CpuSettings,
  type Outcome,
  type ProbeSend,
} from "../../cli/free-cpu-check.ts";
import { parseServiceConfig } from "../../src/config.ts";
import { proofProblems } from "../../src/contracts/proofs.ts";
import { parseSubmission } from "../../src/ingestion.ts";

const MIB = 1024 * 1024;

describe("bound ladders", () => {
  it("halves from the maximum to the minimum and refuses anything but powers of two", () => {
    expect(powerOfTwoLadder(8, 1)).toEqual([8, 4, 2, 1]);
    expect(powerOfTwoLadder(4, 4)).toEqual([4]);
    expect(() => powerOfTwoLadder(6, 1)).toThrow(/power-of-two/);
    expect(() => powerOfTwoLadder(8, 3)).toThrow(/power-of-two/);
    expect(() => powerOfTwoLadder(2, 4)).toThrow(/power-of-two/);
  });

  it("starts ingestion at the advertised count and request bytes and halves both together", () => {
    const ladder = ingestionLadder();
    expect(ladder[0]).toEqual({ observations: 256, request_bytes: MIB });
    expect(ladder[2]).toEqual({ observations: 64, request_bytes: 256 * 1024 });
    expect(ladder.at(-1)).toEqual({ observations: 1, request_bytes: 4096 });
    expect(ladder).toHaveLength(9);
  });

  it("starts uploads at the advertised 64 MiB object and continues below one part to 64 KiB", () => {
    expect(objectLadder()).toEqual([64, 32, 16, 8, 4, 2, 1, 1 / 2, 1 / 4, 1 / 8, 1 / 16].map((n) => n * MIB));
  });

  it("starts pages at the advertised 256 records and halves history's reachable heads with them", () => {
    expect(pageLadder().map((bound) => bound.page_records)).toEqual([256, 128, 64, 32, 16, 8, 4, 2, 1]);
    expect(pageLadder()[0]).toEqual({ page_records: 256 });
    expect(historyLadder()[0]).toEqual({ page_records: 256, reachable_heads: 256 });
    expect(historyLadder().at(-1)).toEqual({ page_records: 1, reachable_heads: 1 });
  });

  it("lists distinct reachable heads with the seeded head first", () => {
    const heads = reachableHeads("b".repeat(40), 256);
    expect(heads).toHaveLength(256);
    expect(heads[0]).toBe("b".repeat(40));
    expect(new Set(heads).size).toBe(256);
    expect(heads.every((head) => /^[0-9a-f]{40}$/.test(head))).toBe(true);
    expect(reachableHeads("b".repeat(40), 1)).toEqual(["b".repeat(40)]);
  });
});

describe("classifyResponse", () => {
  it("separates Cloudflare's resource-limit stop from every other failure", () => {
    expect(classifyResponse(200, "{}", [200])).toBe("pass");
    expect(classifyResponse(503, "error code: 1102", [200])).toBe("resource_limit");
    expect(classifyResponse(503, "<!DOCTYPE html><title>Worker exceeded resource limits</title>", [200])).toBe("resource_limit");
    expect(classifyResponse(503, "Error 1102: Worker exceeded CPU time limit.", [200])).toBe("resource_limit");
    expect(classifyResponse(500, "error code: 1101", [200])).toBe("worker_error");
    expect(classifyResponse(503, '{"error":{"code":"unavailable","message":"exceeded resource limits"}}', [200])).toBe("worker_error");
    expect(classifyResponse(400, '{"error":{"code":"invalid_input"}}', [200])).toBe("rejected");
    expect(classifyResponse(200, "{}", [201])).toBe("rejected");
  });
});

describe("computeVerdict", () => {
  const rungs = (...outcomes: Outcome[]) => outcomes.map((outcome) => ({ outcome }));
  const native: CpuSettings = { kind: "native" };
  const live = { settings: native, calibration: "resource_limit" as Outcome };

  it("passes only when the budget is the Free plan's native one and every ladder passed at its advertised maximum", () => {
    expect(computeVerdict({ ...live, ladders: { a: rungs("pass"), b: rungs("pass") } })).toEqual({ verdict: "pass", reasons: [] });
    // No explicit CPU setting, a stopped burn, and passing samples: the Free plan's own deployment.
    expect(computeVerdict({ ...live, ladders: { a: rungs("pass") }, jobs: { cron: "pass" } })).toEqual({ verdict: "pass", reasons: [] });
  });

  it("asks for a reduction when only resource limits failed and a smaller bound passed", () => {
    expect(computeVerdict({ ...live, ladders: { a: rungs("resource_limit", "pass"), b: rungs("pass") } }).verdict).toBe("reduce");
  });

  it("fails when the native budget is not proven, whatever the ladders show", () => {
    // A Workers Paid account without an override completes the burn.
    const paid = computeVerdict({ settings: native, calibration: "pass", ladders: { a: rungs("pass") } });
    expect(paid).toEqual({ verdict: "fail", reasons: [expect.stringMatching(/^the CPU burns answered pass, not resource_limit \(up to 32 consecutive burns\), .*Workers Paid/)] });
    for (const cpu_ms of [10, 30_000]) {
      const explicit = computeVerdict({ settings: { kind: "explicit", cpu_ms }, calibration: "resource_limit", ladders: { a: rungs("pass") } });
      expect(explicit).toEqual({ verdict: "fail", reasons: [`an explicit limits.cpu_ms = ${cpu_ms} override is set, so this is not the Free plan's native budget`] });
    }
    const unknown = computeVerdict({ settings: { kind: "unknown" }, calibration: "resource_limit", ladders: { a: rungs("pass") } });
    expect(unknown).toEqual({ verdict: "fail", reasons: ["the Worker's CPU settings could not be read, so the budget is unknown"] });
  });

  it("fails on a non-resource failure, a ladder with no passing bound, or an unsampled ladder", () => {
    expect(computeVerdict({ ...live, ladders: { a: rungs("worker_error") } }).reasons).toEqual(["a: a request failed with worker_error, not a resource limit"]);
    expect(computeVerdict({ ...live, ladders: { a: rungs("resource_limit", "resource_limit") } }).reasons).toEqual(["a: no sampled bound passed"]);
    expect(computeVerdict({ ...live, ladders: { a: [] } }).reasons).toEqual(["a: no bound was sampled"]);
  });

  it("fails on any job that did not pass, a resource limit included, since a job has no bound to reduce", () => {
    const stopped = computeVerdict({ ...live, ladders: { a: rungs("pass") }, jobs: { cron: "resource_limit" } });
    expect(stopped.verdict).toBe("fail");
    expect(stopped.reasons).toEqual([expect.stringMatching(/^cron: stopped by error 1102 .*no bound to reduce/)]);
    expect(computeVerdict({ ...live, ladders: { a: rungs("pass") }, jobs: { cron: null } }).reasons).toEqual(["cron: not sampled"]);
    expect(computeVerdict({ ...live, ladders: { a: rungs("pass") }, jobs: { cron: "worker_error" } }).reasons).toEqual(["cron: failed with worker_error"]);
    expect(computeVerdict({ ...live, ladders: { a: rungs("pass") }, jobs: { cron: "pass" } }).verdict).toBe("pass");
  });

  it("names every ladder whose advertised maximum must be reduced", () => {
    const reduced = computeVerdict({ ...live, ladders: { a: rungs("pass"), page: rungs("resource_limit", "pass") }, jobs: { cron: "pass" } });
    expect(reduced).toEqual({ verdict: "reduce", reasons: ["page: the advertised maximum exceeded the budget; lower it to the largest passing bound"] });
  });

  it("reports the largest passing bound, or null", () => {
    const sampled = [
      { outcome: "resource_limit" as Outcome, n: 256 },
      { outcome: "pass" as Outcome, n: 128 },
    ];
    expect(largestPassing(sampled, (rung) => rung.n)).toBe(128);
    expect(largestPassing(sampled.slice(0, 1), (rung) => rung.n)).toBeNull();
  });
});

describe("probe deployment", () => {
  it("deploys the disposable Worker with no CPU setting, which the Free plan refuses, and binds what the service reads", () => {
    const config = probeConfig({ name: "evidence-cpu-probe-0", databaseId: "id", serviceConfig: "{}" }) as Record<string, any>;
    expect(config).not.toHaveProperty("limits");
    expect(config["d1_databases"][0]).toMatchObject({ binding: "EVIDENCE_DB", database_name: "evidence-cpu-probe-0", database_id: "id" });
    expect(config["r2_buckets"]).toEqual([{ binding: "EVIDENCE_BUCKET", bucket_name: "evidence-cpu-probe-0" }]);
    expect(existsSync(config["main"])).toBe(true);
    expect(existsSync(config["d1_databases"][0].migrations_dir)).toBe(true);
  });

  it("gives the probe a service configuration the Worker accepts", () => {
    expect(parseServiceConfig(probeServiceConfig()).ok).toBe(true);
  });

  it("reads the script-settings answer as native, explicit, or unknown", () => {
    expect(parseCpuSettings({ success: true, result: {} })).toEqual({ kind: "native" });
    expect(parseCpuSettings({ success: true, result: { limits: {} } })).toEqual({ kind: "native" });
    expect(parseCpuSettings({ success: true, result: { limits: { cpu_ms: 10 } } })).toEqual({ kind: "explicit", cpu_ms: 10 });
    expect(parseCpuSettings({ success: false, result: {} })).toEqual({ kind: "unknown" });
    expect(parseCpuSettings({ result: {} })).toEqual({ kind: "unknown" });
    expect(parseCpuSettings({ success: true, result: { limits: { cpu_ms: null } } })).toEqual({ kind: "unknown" });
    expect(parseCpuSettings({ success: true, result: { limits: { cpu_ms: "10" } } })).toEqual({ kind: "unknown" });
    expect(parseCpuSettings({ success: true, result: { limits: null } })).toEqual({ kind: "unknown" });
    expect(parseCpuSettings({ success: true, result: null })).toEqual({ kind: "unknown" });
    expect(parseCpuSettings(null)).toEqual({ kind: "unknown" });
    expect(parseCpuSettings("<html>")).toEqual({ kind: "unknown" });
  });
});

describe("request bodies", () => {
  it("builds valid submissions of exactly the sampled size", () => {
    for (const bound of [ingestionLadder()[0]!, ingestionLadder().at(-1)!]) {
      const body = buildSubmission(bound.observations, bound.request_bytes, "t");
      expect(body.byteLength).toBe(bound.request_bytes);
      const parsed = parseSubmission(body);
      expect(parsed.ok).toBe(true);
      if (parsed.ok) expect(parsed.value.observations).toHaveLength(bound.observations);
    }
  });

  it("puts every observation in one package when asked, with fresh IDs per seed", () => {
    const first = parseSubmission(buildSubmission(4, 16 * 1024, "s0", "probe-reads"));
    const second = parseSubmission(buildSubmission(4, 16 * 1024, "s1", "probe-reads"));
    expect(first.ok && second.ok).toBe(true);
    if (!first.ok || !second.ok) return;
    const packages = first.value.observations.map((observation) => (JSON.parse(observation.payload_json) as { cell: { package: string } }).cell.package);
    expect(new Set(packages)).toEqual(new Set(["probe-reads"]));
    const ids = [...first.value.observations, ...second.value.observations].map((observation) => observation.observation_id);
    expect(new Set(ids).size).toBe(8);
  });

  it("builds a valid expected listing of exactly the sampled size, cited by an ingestible observation", () => {
    const transfer = buildTransferCase(MIB);
    expect(parseSubmission(transfer.submission).ok).toBe(true);
    expect([transfer.report.byteLength, transfer.listing.byteLength]).toEqual([MIB, MIB]);
    expect(proofProblems("expected-listing", transfer.listing, transfer.cell)).toEqual([]);
    expect(buildExpectedListing(400, transfer.cell).byteLength).toBe(400);
  });
});

describe("runChecks", () => {
  it("rounds sends to twice the burns needed, at least four, and none without a stopped burn", () => {
    expect([null, 1, 2, 3, 7].map(rungSends)).toEqual([0, 4, 4, 6, 14]);
  });

  it("stops after the calibration when no CPU burn is stopped", async () => {
    const paths: string[] = [];
    const send: ProbeSend = async (_method, path) => {
      paths.push(path);
      return { status: 200, text: "{}" };
    };
    const report = emptyReport();
    report.budget.settings = { kind: "native" };
    await runChecks(send, report, "s");
    expect(paths).toEqual(new Array(CALIBRATION_MAX_BURNS).fill("/probe/burn"));
    expect(report.budget).toMatchObject({ calibration: "pass", calibration_burns: CALIBRATION_MAX_BURNS, rung_sends: null, source: "unknown" });
    expect(report.verdict).toBe("fail");
  });

  const stopped = { status: 503, text: "error code: 1102" };
  const ok = { status: 200, text: "{}" };

  /**
   * A probe Worker that completes two CPU burns and stops the third, stops
   * ingestion over 256 KiB, finalization of objects over 1 MiB, and history
   * pages over 128 records, pages every read with a continuation, and runs
   * the scheduled job as `scheduled` answers. Records the bearer of each request.
   */
  function fakeProbe(scheduled: { status: number; text: string }) {
    const tokens: { path: string; token: string | undefined }[] = [];
    let burns = 0;
    let uploadBytes = 0;
    const send: ProbeSend = async (method, path, body, token) => {
      tokens.push({ path, token });
      const request = body === undefined || method === "PUT" ? null : (JSON.parse(new TextDecoder().decode(body)) as Record<string, unknown>);
      // Two burns are tolerated, as Cloudflare tolerates an occasional overrun.
      if (path === "/probe/burn") return (burns += 1) < 3 ? ok : stopped;
      if (path === "/probe/credential") return { status: 201, text: '{"secret":"ebt_host"}' };
      if (path.startsWith("/probe/scheduled")) return scheduled;
      if (path.endsWith("/collections")) return body!.byteLength > 256 * 1024 ? stopped : { status: 200, text: '{"collection_id":"' + "e".repeat(64) + '"}' };
      if (path.endsWith("/locations")) return { status: 201, text: "{}" };
      if (path.endsWith("/uploads")) {
        uploadBytes = request!["bytes"] as number;
        return { status: 201, text: '{"upload_id":"u"}' };
      }
      if (path.endsWith("/finalize")) return uploadBytes > MIB ? stopped : ok;
      if (method === "PUT") return ok;
      const pageSize = request === null ? Number(new URL(path, "https://probe").searchParams.get("page_size")) : (request["page_size"] as number);
      const continuation = request === null ? path.includes("cursor=") : "cursor" in request;
      if (path.endsWith("/history/query") && pageSize > 128) return stopped;
      return { status: 200, text: JSON.stringify({ items: new Array(pageSize).fill(0), next_cursor: continuation ? null : "next" }) };
    };
    return { send, tokens };
  }

  it("descends past resource limits and records the largest passing bounds", async () => {
    const { send, tokens } = fakeProbe(ok);
    const report = emptyReport();
    report.budget.settings = { kind: "native" };
    await runChecks(send, report, "s", [2 * MIB, MIB]);
    // The third burn is the first stopped, so every rung is sent six times in a row.
    expect(report.budget).toMatchObject({ calibration: "resource_limit", calibration_burns: 3, rung_sends: 6 });
    expect(report.ingestion.map((rung) => [rung.outcome, rung.sends])).toEqual([
      ["resource_limit", 1],
      ["resource_limit", 1],
      ["pass", 6],
    ]);
    expect(report.finalization.report.map((rung) => [rung.object_bytes, rung.finalize, rung.sends])).toEqual([
      [2 * MIB, "resource_limit", 1],
      [MIB, "pass", 6],
    ]);
    expect(report.ingestion[0]!.detail).toContain("answered 503: error code: 1102");
    expect(report.reads.seed).toEqual({ collection_id: "e".repeat(64), collections: READ_SEED_OBSERVATIONS / 64, observations: READ_SEED_OBSERVATIONS, location_events: READ_SEED_OBSERVATIONS, failure: null });
    expect(report.reads.history.map((rung) => [rung.page_records, rung.reachable_heads, rung.outcome])).toEqual([
      [256, 256, "resource_limit"],
      [128, 128, "pass"],
    ]);
    expect(report.reads["location-changes"]).toEqual([
      { page_records: 256, outcome: "pass", status: 200, items: 256, response_bytes: expect.any(Number), continuation: "pass", detail: null, sends: 6 },
    ]);
    expect(report.scheduled).toEqual({ outcome: "pass", status: 200, detail: null, scheduled_offset_hours: SCHEDULED_OFFSET_HOURS });
    expect(report.largest_passing).toEqual({
      collection_observations: 64,
      request_json_bytes: 256 * 1024,
      report_object_bytes: MIB,
      proof_object_bytes: MIB,
      history_page_records: 128,
      history_reachable_heads: 128,
      export_page_records: 256,
      observation_changes_page_records: 256,
      location_changes_page_records: 256,
    });
    expect(report.budget.source).toBe("free-plan-native");
    expect(report.verdict).toBe("reduce");
    expect(report.reasons).toEqual(expect.arrayContaining([expect.stringMatching(/^history page: /), expect.stringMatching(/^ingestion: /)]));
    // Reads present the real host token; everything else the probe token.
    const reads = tokens.filter(({ path }) => /\/(history|changes)\/query$|\/collections\/[0-9a-f]{64}/.test(path));
    expect(reads.length).toBeGreaterThan(0);
    expect(reads.every(({ token }) => token === "ebt_host")).toBe(true);
    expect(tokens.filter(({ token }) => token !== undefined).length).toBe(reads.length);
    expect(tokens.at(-1)!.path).toBe(`/probe/scheduled?offset_hours=${SCHEDULED_OFFSET_HOURS}`);
  });

  it("records which transfer step stopped: setup, parts, or finalize", async () => {
    const { send } = fakeProbe(ok);
    let declared = 0;
    const staged: ProbeSend = async (method, path, body, token) => {
      if (path.endsWith("/uploads")) declared = (JSON.parse(new TextDecoder().decode(body!)) as { bytes: number }).bytes;
      if (path.endsWith("/uploads") && declared === 4 * MIB) return stopped;
      if (method === "PUT" && declared === 2 * MIB) return stopped;
      if (path.endsWith("/finalize")) return declared >= 128 * 1024 ? stopped : ok;
      return send(method, path, body, token);
    };
    const report = emptyReport();
    report.budget.settings = { kind: "native" };
    await runChecks(staged, report, "s", [4 * MIB, 2 * MIB, MIB, 128 * 1024, 64 * 1024]);
    expect(report.finalization.report.map((rung) => [rung.object_bytes, rung.step, rung.outcome])).toEqual([
      [4 * MIB, "setup", "resource_limit"],
      [2 * MIB, "parts", "resource_limit"],
      [MIB, "finalize", "resource_limit"],
      [128 * 1024, "finalize", "resource_limit"],
      [64 * 1024, null, "pass"],
    ]);
    expect(report.largest_passing.report_object_bytes).toBe(64 * 1024);
  });

  it("fails closed when the settings were never read, even though the burn was stopped", async () => {
    const { send } = fakeProbe(ok);
    const report = emptyReport();
    await runChecks(send, report, "s", [MIB]);
    expect(report.budget).toMatchObject({ settings: { kind: "unknown" }, calibration: "resource_limit", source: "unknown" });
    expect(report.verdict).toBe("fail");
    expect(report.reasons[0]).toBe("the Worker's CPU settings could not be read, so the budget is unknown");
  });

  it("fails when the scheduled daily job is stopped by the budget", async () => {
    const { send } = fakeProbe(stopped);
    const report = emptyReport();
    report.budget.settings = { kind: "native" };
    await runChecks(send, report, "s", [MIB]);
    expect(report.scheduled.outcome).toBe("resource_limit");
    expect(report.verdict).toBe("fail");
    expect(report.reasons).toEqual([expect.stringMatching(/^scheduled daily job: stopped by error 1102/)]);
  });

  it("fails with the reason when the reads cannot be seeded", async () => {
    const { send } = fakeProbe(ok);
    const refusing: ProbeSend = async (method, path, body, token) =>
      path.endsWith("/locations") ? { status: 400, text: '{"error":{"code":"invalid_input"}}' } : send(method, path, body, token);
    const report = emptyReport();
    report.budget.settings = { kind: "native" };
    await runChecks(refusing, report, "s", [MIB]);
    expect(report.reads.seed.failure).toMatch(/^seeding the reads: POST .*\/locations answered 400/);
    expect(report.verdict).toBe("fail");
    expect(report.reasons[0]).toMatch(/^reads: seeding the reads/);
    expect(report.reasons).toContain("history page: no bound was sampled");
  });
});

describe("prove-free-cpu preconditions", () => {
  it("exits 2 without credentials, names them, and records no result", () => {
    const script = fileURLToPath(new URL("../../cli/prove-free-cpu.ts", import.meta.url));
    const tsx = fileURLToPath(new URL("../../node_modules/tsx/dist/cli.mjs", import.meta.url));
    const environment = { ...process.env };
    delete environment.CLOUDFLARE_API_TOKEN;
    delete environment.CLOUDFLARE_ACCOUNT_ID;
    const run = spawnSync(process.execPath, [tsx, script], { env: environment, encoding: "utf8", timeout: 30_000 });
    expect(run.status).toBe(2);
    expect(run.stderr).toContain("CLOUDFLARE_API_TOKEN and CLOUDFLARE_ACCOUNT_ID");
    expect(run.stderr).toContain("Nothing was deployed and no result was recorded");
    expect(run.stdout).toBe("");
  });
});
