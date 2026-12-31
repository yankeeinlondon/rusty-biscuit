//! The Free CPU feasibility check run by `cli/prove-free-cpu.ts`.
//!
//! Workers Free documents 10 ms of CPU per request, enforced with some
//! flexibility for occasional requests. The deployed check builds a
//! disposable Worker from `spike/free-cpu/worker.ts` (the production request
//! handlers with a probe authenticator) on throwaway D1 and R2 resources and
//! deploys it with no CPU setting, so it runs under the account's native
//! budget: the Free plan rejects an explicit `limits.cpu_ms` (API error
//! 100328). The budget counts as the Free plan's native one only when the
//! script-settings API reports no `limits.cpu_ms` override and a deliberate
//! CPU burn, repeated because an isolate's occasional overrun is tolerated,
//! is stopped with Cloudflare error 1102; a Workers Paid account (30 s
//! default) completes every burn, so the check fails closed there. It then
//! sends, from the advertised maximum down through powers of two until one
//! passes `rungSends` times in a row:
//! - collection ingestion (observation count and request bytes halve together);
//! - report and expected-listing uploads, from the advertised maximum object
//!   down to 64 KiB (sent in parts of the advertised size, so an object below
//!   one part is one shorter part), then finalization, which hashes the whole
//!   object and parses a proof; each rung records the step that stopped it
//!   (`setup`, `parts`, or `finalize`);
//! - history, collection-export, and both change-feed pages (page size, and
//!   for history `reachable_heads`, halve), each with its signed-cursor
//!   continuation, over state seeded through ingestion and location appends,
//!   authenticated with a real host token.
//! Last, it runs the Worker's `scheduled` entry point once; that job has no
//! bound to reduce, so anything but a pass fails the run.
//! It deletes every resource it created. `proveFreeCpu` assumes the caller
//! has already confirmed the Cloudflare credentials are set.
//!
//! `localSample` instead samples Node process CPU time of the same validation,
//! hashing, proof-parsing, and page-rendering code on this host. That is a
//! proxy for, never evidence of, the deployed budget.

import { createHash, randomBytes } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { cpus, tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { LIMITS } from "../src/contracts/api.ts";
import { canonical, compareCodePoints, observationIdentity } from "../src/contracts/canonical.ts";
import { jsonNumber, type JsonObject } from "../src/contracts/json.ts";
import { loadStrict } from "../src/contracts/loader.ts";
import { proofCellOf, proofProblems, type ProofCell } from "../src/contracts/proofs.ts";
import { exportCollection, parseSubmission } from "../src/ingestion.ts";
import { queryChanges, queryHistory } from "../src/reads.ts";
import { PROBE_REPOSITORY } from "../spike/free-cpu/probe.ts";
import { deleteWorker, parseDatabaseId, parseWorkerUrl, wrangler } from "./prove-d1.ts";

/** Cloudflare's documented Workers Free per-request CPU allowance; the check never sets it. */
export const FREE_CPU_MS = 10;

const PACKAGE_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const FIXTURES = join(PACKAGE_ROOT, "tests", "fixtures", "parity");
const MIB = 1024 * 1024;

// ---- Bound ladders --------------------------------------------------------

function isPowerOfTwo(value: number): boolean {
  return Number.isInteger(value) && value > 0 && (value & (value - 1)) === 0;
}

/** `max`, `max / 2`, … down to `min`; both must be powers of two with `min <= max`. */
export function powerOfTwoLadder(max: number, min: number): number[] {
  if (!isPowerOfTwo(max) || !isPowerOfTwo(min) || min > max) {
    throw new Error(`a power-of-two ladder needs powers of two with min <= max, not ${max} and ${min}`);
  }
  const ladder: number[] = [];
  for (let value = max; value >= min; value /= 2) ladder.push(value);
  return ladder;
}

export interface IngestionBound {
  readonly observations: number;
  readonly request_bytes: number;
}

/**
 * The advertised collection bound, then both dimensions halved together
 * (about 4 KiB per observation) down to one observation.
 */
export function ingestionLadder(): IngestionBound[] {
  const counts = powerOfTwoLadder(LIMITS.collection_observations, 1);
  const bytes = powerOfTwoLadder(LIMITS.request_json_bytes, LIMITS.request_json_bytes / LIMITS.collection_observations);
  return counts.map((observations, index) => ({ observations, request_bytes: bytes[index]! }));
}

/**
 * The smallest sampled object. Below one part, an object is sent as a single
 * shorter part, so these rungs also sample smaller part requests.
 */
export const OBJECT_LADDER_MIN_BYTES = 64 * 1024;

/** Object sizes from the advertised upload maximum down to `OBJECT_LADDER_MIN_BYTES`. */
export function objectLadder(): number[] {
  return powerOfTwoLadder(LIMITS.upload_object_max_bytes, Math.min(OBJECT_LADDER_MIN_BYTES, LIMITS.upload_object_max_bytes));
}

export interface PageBound {
  readonly page_records: number;
  /** Set only on history pages, whose `reachable_heads` halves with the page size. */
  readonly reachable_heads?: number;
}

/** Page sizes from the advertised maximum down to one record. */
export function pageLadder(): PageBound[] {
  return powerOfTwoLadder(LIMITS.page_max_records, 1).map((page_records) => ({ page_records }));
}

/** History pages: the page size and `reachable_heads` start at their maxima and halve together. */
export function historyLadder(): PageBound[] {
  return pageLadder().map(({ page_records }) => ({
    page_records,
    reachable_heads: Math.max(1, Math.round((LIMITS.reachable_heads * page_records) / LIMITS.page_max_records)),
  }));
}

// ---- Response classification and verdict -----------------------------------

/**
 * - `pass`: the expected status;
 * - `resource_limit`: Cloudflare stopped the invocation (error 1102, which
 *   covers both the CPU limit and the 128 MB memory limit);
 * - `worker_error`: an uncaught exception (1101) or any other 5xx;
 * - `rejected`: the service refused the request (a defect of the probe);
 * - `network`: no response.
 */
export type Outcome = "pass" | "resource_limit" | "worker_error" | "rejected" | "network";

const RESOURCE_LIMIT = /error code:?\s*1102|exceeded resource limits|exceeded cpu time limit/i;

export function classifyResponse(status: number, text: string, expected: readonly number[]): Outcome {
  if (expected.includes(status)) return "pass";
  // The service's own errors are JSON envelopes; Cloudflare's platform pages are not.
  if (!text.trimStart().startsWith("{") && RESOURCE_LIMIT.test(text)) return "resource_limit";
  if (status >= 500) return "worker_error";
  return "rejected";
}

/** The method, path, status, and a short body excerpt of the first request that did not pass. */
type Detail = string | null;

/**
 * Every rung is sent `sends` times in a row (fresh evidence each time) and
 * passes only if every send passes: Cloudflare lets an isolate run over its
 * budget now and then, so one passing request does not show that a bound fits.
 * `sends` counts the sends made, up to and including the first that did not pass.
 */
interface Repeated {
  readonly sends: number;
}

export interface IngestionRung extends IngestionBound, Repeated {
  readonly outcome: Outcome;
  readonly status: number | null;
  readonly detail: Detail;
}

/**
 * Where a transfer stopped: `setup` (ingesting its observation or opening the
 * upload), `parts` (a part PUT), or `finalize`.
 */
export type TransferStep = "setup" | "parts" | "finalize";

export interface ObjectRung extends Repeated {
  readonly object_bytes: number;
  /** The step of the first request that did not pass; `null` when the transfer passed. */
  readonly step: TransferStep | null;
  /** The first request before finalization (ingestion, upload, parts) that did not pass, else `pass`. */
  readonly parts: Outcome;
  /** `null` when an earlier request failed and finalization was not attempted. */
  readonly finalize: Outcome | null;
  readonly outcome: Outcome;
  readonly detail: Detail;
}

export interface PageRung extends PageBound, Repeated {
  /** The first request before the continuation; the rung's outcome is the first that did not pass. */
  readonly outcome: Outcome;
  readonly status: number | null;
  /** Items and encoded bytes of the first page, when it passed. */
  readonly items: number | null;
  readonly response_bytes: number | null;
  /** The page fetched with the first page's signed `next_cursor`; `null` when there was none or the first page failed. */
  readonly continuation: Outcome | null;
  readonly detail: Detail;
}

/** A single request with no bound to reduce, such as the scheduled daily job. */
export interface JobSample {
  readonly outcome: Outcome | null;
  readonly status: number | null;
  readonly detail: Detail;
}

export type Verdict = "pass" | "reduce" | "fail";

/** The most deliberate CPU burns the calibration sends before concluding no budget is enforced. */
export const CALIBRATION_MAX_BURNS = 32;

/** The fewest consecutive sends of each rung, however soon the calibration was stopped. */
export const MIN_RUNG_SENDS = 4;

/**
 * Consecutive sends per rung: twice the burns Cloudflare allowed before
 * stopping one, and at least `MIN_RUNG_SENDS`. Cloudflare does not publish
 * how much occasional overrun an isolate tolerates; a request only slightly
 * over budget may be tolerated longer than the ~100 ms burn was, hence the
 * margin. `null` (calibration not stopped) samples nothing.
 */
export function rungSends(burnsUntilStopped: number | null): number {
  return burnsUntilStopped === null ? 0 : Math.max(MIN_RUNG_SENDS, 2 * burnsUntilStopped);
}

/** Sends `attempt(index)` up to `sends` times, stopping at the first result that did not pass. */
async function repeated<T extends { readonly outcome: Outcome }>(sends: number, attempt: (index: number) => Promise<T>): Promise<T & Repeated> {
  let last: T | null = null;
  for (let index = 0; index < sends; index += 1) {
    last = await attempt(index);
    if (last.outcome !== "pass") return { ...last, sends: index + 1 };
  }
  if (last === null) throw new Error("a rung needs at least one send");
  return { ...last, sends };
}

/**
 * The deployed Worker's CPU setting as the script-settings API reports it:
 * - `native`: a successful answer with no `limits.cpu_ms`, so the account's
 *   plan sets the budget;
 * - `explicit`: an override, which the Free plan does not accept;
 * - `unknown`: no answer, a refusal, or a malformed or wrong-typed one.
 */
export type CpuSettings = { readonly kind: "native" } | { readonly kind: "explicit"; readonly cpu_ms: number } | { readonly kind: "unknown" };

/**
 * Where the sampled budget came from: `free-plan-native` only when the
 * settings are `native` and the calibration burn was stopped.
 */
export type BudgetSource = "free-plan-native" | "unknown";

export function budgetSource(settings: CpuSettings, calibration: Outcome | null): BudgetSource {
  return settings.kind === "native" && calibration === "resource_limit" ? "free-plan-native" : "unknown";
}

export interface VerdictInput {
  readonly settings: CpuSettings;
  readonly calibration: Outcome | null;
  readonly ladders: Readonly<Record<string, readonly { readonly outcome: Outcome }[]>>;
  /** Unbounded samples: anything but `pass`, including a resource limit, is a failure. */
  readonly jobs?: Readonly<Record<string, Outcome | null>>;
}

/**
 * `pass` when the budget is shown to be the Free plan's native one, every
 * ladder passed at its advertised maximum, and every job passed; `reduce`
 * when only resource limits failed in ladders and a smaller bound passed in
 * every ladder; otherwise `fail`, with every reason.
 */
export function computeVerdict(input: VerdictInput): { verdict: Verdict; reasons: string[] } {
  const reasons: string[] = [];
  if (input.settings.kind === "unknown") {
    reasons.push("the Worker's CPU settings could not be read, so the budget is unknown");
  } else if (input.settings.kind === "explicit") {
    reasons.push(`an explicit limits.cpu_ms = ${input.settings.cpu_ms} override is set, so this is not the Free plan's native budget`);
  }
  // Without an override, Workers Paid allows 30 s of CPU, which the ~100 ms
  // burn fits easily; only a stopped burn tells Free's budget apart.
  if (input.calibration !== "resource_limit") {
    reasons.push(
      `the CPU burns answered ${input.calibration ?? "nothing"}, not resource_limit (up to ${CALIBRATION_MAX_BURNS} consecutive burns), so the Free plan's native ${FREE_CPU_MS} ms budget was not shown to be enforced (a Workers Paid account completes every burn)`,
    );
  }
  const reduced: string[] = [];
  for (const [name, rungs] of Object.entries(input.ladders)) {
    if (rungs.length === 0) {
      reasons.push(`${name}: no bound was sampled`);
      continue;
    }
    const other = rungs.find((rung) => rung.outcome !== "pass" && rung.outcome !== "resource_limit");
    if (other !== undefined) reasons.push(`${name}: a request failed with ${other.outcome}, not a resource limit`);
    else if (!rungs.some((rung) => rung.outcome === "pass")) reasons.push(`${name}: no sampled bound passed`);
    if (rungs[0]!.outcome !== "pass") reduced.push(name);
  }
  for (const [name, outcome] of Object.entries(input.jobs ?? {})) {
    if (outcome === null) reasons.push(`${name}: not sampled`);
    else if (outcome === "resource_limit") reasons.push(`${name}: stopped by error 1102 (CPU or memory); it has no bound to reduce, so the job itself must do less per run`);
    else if (outcome !== "pass") reasons.push(`${name}: failed with ${outcome}`);
  }
  if (reasons.length > 0) return { verdict: "fail", reasons };
  return reduced.length > 0
    ? { verdict: "reduce", reasons: reduced.map((name) => `${name}: the advertised maximum exceeded the budget; lower it to the largest passing bound`) }
    : { verdict: "pass", reasons };
}

/** The value of the first (largest) passing rung, or null. */
export function largestPassing<T extends { readonly outcome: Outcome }>(rungs: readonly T[], value: (rung: T) => number): number | null {
  const passed = rungs.find((rung) => rung.outcome === "pass");
  return passed === undefined ? null : value(passed);
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/**
 * Reads the Workers script-settings API answer. Absent `limits` or
 * `limits.cpu_ms` means `native` only inside a successful answer; anything
 * else that is not a finite number is `unknown`, never `native`.
 */
export function parseCpuSettings(answer: unknown): CpuSettings {
  if (!isObject(answer) || answer["success"] !== true || !isObject(answer["result"])) return { kind: "unknown" };
  const limits = answer["result"]["limits"];
  if (limits === undefined) return { kind: "native" };
  if (!isObject(limits)) return { kind: "unknown" };
  const cpuMs = limits["cpu_ms"];
  if (cpuMs === undefined) return { kind: "native" };
  return typeof cpuMs === "number" && Number.isFinite(cpuMs) ? { kind: "explicit", cpu_ms: cpuMs } : { kind: "unknown" };
}

// ---- Request bodies built from the frozen parity fixtures -------------------

function loadFixture(name: string): JsonObject {
  const loaded = loadStrict(readFileSync(join(FIXTURES, name)));
  if (!loaded.ok) throw new Error(`fixture ${name} does not load`);
  return loaded.value as JsonObject;
}

function submissionText(collection: JsonObject): string {
  return `{"collection":${canonical(collection)},"source_version":3}`;
}

/**
 * A valid version-3 submission of exactly `bytes` bytes holding `observations`
 * distinct failing hosted observations, each padded through its failed test
 * name. `seed` keeps observation IDs fresh between runs and between
 * collections; `packageName` puts every observation in one package (a history
 * query's cell) instead of one package each.
 */
export function buildSubmission(observations: number, bytes: number, seed: string, packageName?: string): Uint8Array {
  const template = loadFixture("collection-hosted-fail.json");
  const base = canonical((template["observations"] as JsonObject[])[0]!);
  const build = (pads: readonly number[]): string => {
    const members = pads.map((pad, index) => {
      const observation = (loadStrict(new TextEncoder().encode(base)) as { value: JsonObject }).value;
      const cell = observation["cell"] as JsonObject;
      cell["package"] = packageName ?? `probe-${seed}-${index}`;
      cell["failed_tests"] = [`probe_${seed}_${index}::case_${"x".repeat(pad)}`];
      observation["observation_id"] = observationIdentity(observation);
      return observation;
    });
    members.sort((left, right) => compareCodePoints(left["observation_id"] as string, right["observation_id"] as string));
    return submissionText({ ...template, observations: members });
  };
  const floor = build(new Array<number>(observations).fill(0)).length;
  if (floor > bytes) throw new Error(`${observations} observations need at least ${floor} bytes, more than ${bytes}`);
  const spare = bytes - floor;
  const pads = new Array<number>(observations).fill(Math.floor(spare / observations));
  pads[0] = pads[0]! + (spare % observations);
  const text = build(pads);
  // Canonical text is ASCII, so its length is its byte count.
  if (text.length !== bytes) throw new Error(`built a ${text.length}-byte submission, not ${bytes}`);
  return new TextEncoder().encode(text);
}

/** An expected-listing (schema version 2) for `cell` of exactly `bytes` bytes, padded with test names. */
export function buildExpectedListing(bytes: number, cell: ProofCell): Uint8Array {
  const marker = "@@TESTS@@";
  const shell = JSON.stringify({
    schema_version: 2,
    environment: cell.environment,
    tier: cell.gate,
    target: cell.target,
    nextest_version: "0.9.99",
    from_archive: false,
    selection: { filter: "not test(/^level2_/)", profile: "ci", test_args: "" },
    packages: { [cell.package]: { tests: [marker], ignored: [], excluded: [] } },
  });
  const [prefix, suffix] = shell.split(`"${marker}"`) as [string, string];
  const room = bytes - prefix.length - suffix.length;
  if (room < 3) throw new Error(`an expected listing needs more than ${bytes} bytes`);
  const name = (index: number, length: number) => {
    const head = `t${index}_`;
    return length >= head.length ? head + "x".repeat(length - head.length) : "x".repeat(length);
  };
  // Every entry but the last is `"name",` of ENTRY bytes; the last takes the rest.
  const ENTRY = 64;
  const count = Math.max(1, Math.floor(room / ENTRY));
  const entries: string[] = [];
  for (let index = 0; index < count - 1; index += 1) entries.push(`"${name(index, ENTRY - 3)}"`);
  entries.push(`"${name(count - 1, room - (count - 1) * ENTRY - 2)}"`);
  const text = prefix + entries.join(",") + suffix;
  if (text.length !== bytes) throw new Error(`built a ${text.length}-byte expected listing, not ${bytes}`);
  return new TextEncoder().encode(text);
}

function sha256Hex(bytes: Uint8Array): string {
  return createHash("sha256").update(bytes).digest("hex");
}

export interface TransferCase {
  readonly submission: Uint8Array;
  readonly observation: JsonObject;
  readonly cell: ProofCell;
  readonly report: Uint8Array;
  readonly listing: Uint8Array;
}

/**
 * The rig fixture's observation rewritten to cite a random `bytes`-byte
 * report and a `bytes`-byte expected listing, alone in its collection.
 */
export function buildTransferCase(bytes: number): TransferCase {
  const collection = loadFixture("collection-rig.json");
  const observation = (collection["observations"] as JsonObject[])[0]!;
  const cell = proofCellOf(observation, { environment: collection["environment"] as string, head: collection["head"] as string });
  const report = new Uint8Array(randomBytes(bytes));
  const listing = buildExpectedListing(bytes, cell);
  const entry = (observation["reports"] as JsonObject[])[0]!;
  entry["sha256"] = sha256Hex(report);
  entry["bytes"] = jsonNumber(String(bytes));
  (observation["proof"] as JsonObject)["expected_listing_digest"] = sha256Hex(listing);
  observation["observation_id"] = observationIdentity(observation);
  collection["observations"] = [observation];
  return { submission: new TextEncoder().encode(submissionText(collection)), observation, cell, report, listing };
}

// ---- Deployed check ---------------------------------------------------------

export interface ProbeResponse {
  readonly status: number;
  readonly text: string;
}

/**
 * Sends one request to the probe Worker; a thrown error is a network failure.
 * `token` replaces the probe token as the bearer credential.
 */
export type ProbeSend = (method: string, path: string, body?: Uint8Array, token?: string) => Promise<ProbeResponse>;

async function outcomeOf(
  send: ProbeSend,
  method: string,
  path: string,
  expected: readonly number[],
  body?: Uint8Array,
  token?: string,
): Promise<{ outcome: Outcome; response: ProbeResponse | null; detail: Detail }> {
  try {
    const response = await send(method, path, body, token);
    const outcome = classifyResponse(response.status, response.text, expected);
    // Service errors never quote submitted evidence, and the probe's evidence is synthetic.
    const detail = outcome === "pass" ? null : `${method} ${path} answered ${response.status}: ${response.text.slice(0, 300)}`;
    return { outcome, response, detail };
  } catch (error) {
    return { outcome: "network", response: null, detail: `${method} ${path} failed: ${String(error)}` };
  }
}

const REPO_PATH = `/v1/repos/${PROBE_REPOSITORY}`;

async function ingestionChecks(send: ProbeSend, seed: string, sends: number): Promise<IngestionRung[]> {
  const rungs: IngestionRung[] = [];
  for (const bound of ingestionLadder()) {
    const rung = await repeated(sends, async (index) => {
      // A repeated identical delivery is an idempotent no-op, so every send carries fresh observations.
      const body = buildSubmission(bound.observations, bound.request_bytes, `${seed}${bound.observations}s${index}`);
      const { outcome, response, detail } = await outcomeOf(send, "POST", `${REPO_PATH}/collections`, [200], body);
      return { ...bound, outcome, status: response?.status ?? null, detail };
    });
    rungs.push(rung);
    // Descend only past a resource limit; anything else is a failure to report.
    if (rung.outcome !== "resource_limit") break;
  }
  return rungs;
}

type UploadKind = "report" | "expected-listing";

type ObjectSample = Omit<ObjectRung, "sends">;

async function uploadRung(send: ProbeSend, kind: UploadKind, transfer: TransferCase): Promise<ObjectSample> {
  const content = kind === "report" ? transfer.report : transfer.listing;
  const proof = transfer.observation["proof"] as JsonObject;
  const report = (transfer.observation["reports"] as JsonObject[])[0]!;
  const request = {
    observation_id: transfer.observation["observation_id"],
    reference_kind: kind,
    reference_digest: kind === "report" ? report["sha256"] : proof["expected_listing_digest"],
    bytes: content.byteLength,
    path: kind === "report" ? report["path"] : `${transfer.cell.package}-${transfer.cell.gate}.expected.json`,
  };
  const fail = (step: TransferStep, sent: { outcome: Outcome; detail: Detail }): ObjectSample => ({
    object_bytes: content.byteLength,
    step,
    parts: sent.outcome,
    finalize: null,
    outcome: sent.outcome,
    detail: sent.detail,
  });
  const created = await outcomeOf(send, "POST", `${REPO_PATH}/uploads`, [201], new TextEncoder().encode(JSON.stringify(request)));
  if (created.outcome !== "pass") return fail("setup", created);
  const uploadId = (JSON.parse(created.response!.text) as { upload_id: string }).upload_id;
  const part = LIMITS.upload_part_bytes;
  for (let index = 0; index * part < content.byteLength; index += 1) {
    const sent = await outcomeOf(send, "PUT", `${REPO_PATH}/uploads/${uploadId}/parts/${index}`, [200], content.subarray(index * part, (index + 1) * part));
    if (sent.outcome !== "pass") return fail("parts", sent);
  }
  const finalized = await outcomeOf(send, "POST", `${REPO_PATH}/uploads/${uploadId}/finalize`, [200]);
  const step = finalized.outcome === "pass" ? null : "finalize";
  return { object_bytes: content.byteLength, step, parts: "pass", finalize: finalized.outcome, outcome: finalized.outcome, detail: finalized.detail };
}

async function finalizationChecks(send: ProbeSend, sends: number, objectSizes: readonly number[]): Promise<Record<UploadKind, ObjectRung[]>> {
  const ladders: Record<UploadKind, ObjectRung[]> = { report: [], "expected-listing": [] };
  for (const kind of ["report", "expected-listing"] as const) {
    for (const bytes of objectSizes) {
      // Each send is a fresh observation with fresh random bytes, so no upload is a duplicate.
      const rung = await repeated(sends, async (): Promise<ObjectSample> => {
        const transfer = buildTransferCase(bytes);
        const ingested = await outcomeOf(send, "POST", `${REPO_PATH}/collections`, [200], transfer.submission);
        return ingested.outcome === "pass"
          ? uploadRung(send, kind, transfer)
          : { object_bytes: bytes, step: "setup", parts: ingested.outcome, finalize: null, outcome: ingested.outcome, detail: ingested.detail };
      });
      ladders[kind].push(rung);
      if (rung.outcome !== "resource_limit") break;
    }
  }
  return ladders;
}

/** Observations (and location events) seeded for the reads: two maximum pages, so a maximum page has a continuation. */
export const READ_SEED_OBSERVATIONS = 2 * LIMITS.page_max_records;
/** The one package every seeded observation shares, so a history query matches all of them. */
const READ_PACKAGE = "probe-reads";

export interface ReadSeed {
  /** The first seeded collection, which the export ladder pages. */
  collection_id: string | null;
  collections: number;
  observations: number;
  location_events: number;
}

/** `reachable_heads` of `count` distinct heads, the seeded head first so every rung matches it. */
export function reachableHeads(seededHead: string, count: number): string[] {
  const heads = [seededHead];
  for (let index = 1; heads.length < count; index += 1) {
    const head = createHash("sha1").update(`probe-head-${index}`).digest("hex");
    if (head !== seededHead) heads.push(head);
  }
  return heads;
}

/**
 * Ingests `READ_SEED_OBSERVATIONS` observations of one package in collections
 * of the largest passing ingestion bound, then one verified host-dir location
 * event for each. Throws with the first request that did not pass.
 */
async function seedReads(send: ProbeSend, seed: string, bound: IngestionBound, into: ReadSeed): Promise<void> {
  const observations: JsonObject[] = [];
  for (let index = 0; observations.length < READ_SEED_OBSERVATIONS; index += 1) {
    const body = buildSubmission(bound.observations, bound.request_bytes, `${seed}r${index}`, READ_PACKAGE);
    const ingested = await outcomeOf(send, "POST", `${REPO_PATH}/collections`, [200], body);
    if (ingested.outcome !== "pass") throw new Error(`seeding the reads: ${ingested.detail}`);
    into.collection_id ??= (JSON.parse(ingested.response!.text) as { collection_id: string }).collection_id;
    into.collections += 1;
    const collection = (JSON.parse(new TextDecoder().decode(body)) as { collection: { observations: JsonObject[] } }).collection;
    observations.push(...collection.observations);
    into.observations = observations.length;
  }
  for (const observation of observations.slice(0, READ_SEED_OBSERVATIONS)) {
    const report = (observation["reports"] as JsonObject[])[0]!;
    const event = {
      event_id: crypto.randomUUID(),
      observation_id: observation["observation_id"],
      reference_kind: "report",
      reference_digest: report["sha256"],
      path: report["path"],
      locator: { kind: "host-dir", host: "probe", directory: "/probe" },
      kind: "verified",
      verification_method: "bytes",
    };
    const appended = await outcomeOf(send, "POST", `${REPO_PATH}/locations`, [200, 201], new TextEncoder().encode(JSON.stringify(event)));
    if (appended.outcome !== "pass") throw new Error(`seeding the reads: ${appended.detail}`);
    into.location_events += 1;
  }
}

export type ReadKind = "history" | "export" | "observation-changes" | "location-changes";

interface PageRequest {
  readonly method: string;
  readonly path: string;
  readonly body?: Uint8Array;
}

/** The first page (`cursor` undefined) or its continuation for one read kind at one bound. */
function pageRequest(kind: ReadKind, bound: PageBound, seededHead: string, collectionId: string, cursor?: string): PageRequest {
  const json = (value: unknown) => new TextEncoder().encode(JSON.stringify(value));
  const page = bound.page_records;
  switch (kind) {
    case "history": {
      const query = { package: READ_PACKAGE, gate: "L1", reachable_heads: reachableHeads(seededHead, bound.reachable_heads ?? 1), page_size: page };
      return { method: "POST", path: `${REPO_PATH}/history/query`, body: json(cursor === undefined ? query : { ...query, cursor }) };
    }
    case "export":
      return {
        method: "GET",
        path: `${REPO_PATH}/collections/${collectionId}?page_size=${page}${cursor === undefined ? "" : `&cursor=${encodeURIComponent(cursor)}`}`,
      };
    case "observation-changes":
    case "location-changes": {
      const stream = kind === "observation-changes" ? "observations" : "locations";
      return { method: "POST", path: `${REPO_PATH}/changes/query`, body: json(cursor === undefined ? { stream, page_size: page } : { stream, page_size: page, cursor }) };
    }
  }
}

/** One read kind from its advertised maximum down, each rung a first page and, when it has one, its continuation. */
async function pageChecks(send: ProbeSend, kind: ReadKind, seededHead: string, collectionId: string, token: string, sends: number): Promise<PageRung[]> {
  const rungs: PageRung[] = [];
  for (const bound of kind === "history" ? historyLadder() : pageLadder()) {
    const rung = await repeated(sends, async (): Promise<Omit<PageRung, "sends">> => {
      const first = pageRequest(kind, bound, seededHead, collectionId);
      const sent = await outcomeOf(send, first.method, first.path, [200], first.body, token);
      let sample: Omit<PageRung, "sends"> = { ...bound, outcome: sent.outcome, status: sent.response?.status ?? null, items: null, response_bytes: null, continuation: null, detail: sent.detail };
      if (sent.outcome === "pass") {
        const page = JSON.parse(sent.response!.text) as { items: unknown[]; next_cursor: string | null };
        sample = { ...sample, items: page.items.length, response_bytes: new TextEncoder().encode(sent.response!.text).byteLength };
        if (page.next_cursor !== null) {
          const next = pageRequest(kind, bound, seededHead, collectionId, page.next_cursor);
          const continued = await outcomeOf(send, next.method, next.path, [200], next.body, token);
          sample = { ...sample, outcome: continued.outcome, status: continued.response?.status ?? null, continuation: continued.outcome, detail: continued.detail };
        }
      }
      return sample;
    });
    rungs.push(rung);
    if (rung.outcome !== "resource_limit") break;
  }
  return rungs;
}

const READ_KINDS: readonly ReadKind[] = ["history", "export", "observation-changes", "location-changes"];

/**
 * How far past `now` the scheduled run's synthetic `scheduledTime` lies: past
 * `staging_cleanup_hours`, so the uploads the finalization ladders left open
 * expire and their staged parts are deleted in the sampled run.
 */
export const SCHEDULED_OFFSET_HOURS = LIMITS.staging_cleanup_hours + 1;

export interface FreeCpuReport {
  verdict: Verdict;
  reasons: string[];
  ran_at: string;
  wrangler: string;
  budget: {
    /** The Free plan's documented allowance, for reference; never measured or set. */
    cpu_ms: number;
    /** The deployed probe's CPU setting as the Workers API reports it. */
    settings: CpuSettings;
    /**
     * The last deliberate CPU burn's outcome; `resource_limit` shows a budget
     * far below Paid's default is enforced. Burns repeat (up to
     * `CALIBRATION_MAX_BURNS`) while they pass.
     */
    calibration: Outcome | null;
    /** How many burns were sent, the last being the one reported in `calibration`. */
    calibration_burns: number | null;
    /** Consecutive sends of every rung (`rungSends`); null when nothing was sampled. */
    rung_sends: number | null;
    source: BudgetSource;
  };
  advertised: {
    collection_observations: number;
    request_json_bytes: number;
    upload_part_bytes: number;
    upload_object_max_bytes: number;
    page_max_records: number;
    page_max_encoded_bytes: number;
    reachable_heads: number;
  };
  ingestion: IngestionRung[];
  finalization: Record<UploadKind, ObjectRung[]>;
  reads: {
    /** What was seeded for the pages; `failure` says why the read ladders are empty. */
    seed: ReadSeed & { failure: string | null };
    /** Every read authenticates with a real host token (`ebt_…`), not the probe token. */
    authentication: "host-token";
  } & Record<ReadKind, PageRung[]>;
  /** The Worker's `scheduled` entry point, run once against the seeded state. */
  scheduled: JobSample & { scheduled_offset_hours: number };
  largest_passing: {
    collection_observations: number | null;
    request_json_bytes: number | null;
    report_object_bytes: number | null;
    proof_object_bytes: number | null;
    history_page_records: number | null;
    history_reachable_heads: number | null;
    export_page_records: number | null;
    observation_changes_page_records: number | null;
    location_changes_page_records: number | null;
  };
  /** A setup, transport, or cleanup error outside the sampled requests. */
  failure: string | null;
}

/** Seeds the reads, mints a real host token, and samples every read ladder. */
async function readChecks(send: ProbeSend, report: FreeCpuReport, seed: string, sends: number): Promise<void> {
  const seeding = report.reads.seed;
  try {
    const bound = report.ingestion.find((rung) => rung.outcome === "pass");
    if (bound === undefined) throw new Error("no ingestion bound passed, so nothing can be seeded");
    await seedReads(send, seed, bound, seeding);
    const issued = await outcomeOf(send, "POST", "/probe/credential", [201]);
    if (issued.outcome !== "pass") throw new Error(`minting the host token: ${issued.detail}`);
    const token = (JSON.parse(issued.response!.text) as { secret: string }).secret;
    const head = loadFixture("collection-hosted-fail.json")["head"] as string;
    for (const kind of READ_KINDS) report.reads[kind] = await pageChecks(send, kind, head, seeding.collection_id!, token, sends);
  } catch (error) {
    seeding.failure = error instanceof Error ? error.message : String(error);
  }
}

/**
 * Runs the calibration and every ladder against a ready, set-up probe Worker.
 * `objectSizes` replaces `objectLadder()` only in tests, where building
 * 64 MiB objects for every send would dominate the run.
 */
export async function runChecks(send: ProbeSend, report: FreeCpuReport, seed: string, objectSizes: readonly number[] = objectLadder()): Promise<void> {
  // Cloudflare tolerates an isolate's occasional overrun and stops one that
  // keeps running over, so the burn repeats until it is stopped.
  for (let burn = 1; burn <= CALIBRATION_MAX_BURNS; burn += 1) {
    report.budget.calibration = (await outcomeOf(send, "POST", "/probe/burn", [200])).outcome;
    report.budget.calibration_burns = burn;
    if (report.budget.calibration !== "pass") break;
  }
  report.budget.source = budgetSource(report.budget.settings, report.budget.calibration);
  // An unenforced budget makes every later pass meaningless; stop here.
  if (report.budget.calibration === "resource_limit") {
    const sends = rungSends(report.budget.calibration_burns);
    report.budget.rung_sends = sends;
    report.ingestion = await ingestionChecks(send, seed, sends);
    report.finalization = await finalizationChecks(send, sends, objectSizes);
    await readChecks(send, report, seed, sends);
    // Last, because its staging cleanup deletes what the ladders left behind.
    // Sent once: the job runs once a day, so it is the occasional request the
    // platform's flexibility is meant for, and a rerun finds nothing to clean.
    const scheduled = await outcomeOf(send, "POST", `/probe/scheduled?offset_hours=${SCHEDULED_OFFSET_HOURS}`, [200]);
    report.scheduled = { ...report.scheduled, outcome: scheduled.outcome, status: scheduled.response?.status ?? null, detail: scheduled.detail };
  }
  const pages = (kind: ReadKind) => largestPassing(report.reads[kind], (rung) => rung.page_records);
  report.largest_passing = {
    collection_observations: largestPassing(report.ingestion, (rung) => rung.observations),
    request_json_bytes: largestPassing(report.ingestion, (rung) => rung.request_bytes),
    report_object_bytes: largestPassing(report.finalization.report, (rung) => rung.object_bytes),
    proof_object_bytes: largestPassing(report.finalization["expected-listing"], (rung) => rung.object_bytes),
    history_page_records: pages("history"),
    history_reachable_heads: largestPassing(report.reads.history, (rung) => rung.reachable_heads ?? 0),
    export_page_records: pages("export"),
    observation_changes_page_records: pages("observation-changes"),
    location_changes_page_records: pages("location-changes"),
  };
  const verdict = computeVerdict({
    settings: report.budget.settings,
    calibration: report.budget.calibration,
    ladders: {
      ingestion: report.ingestion,
      "report finalization": report.finalization.report,
      "proof finalization": report.finalization["expected-listing"],
      "history page": report.reads.history,
      "collection export page": report.reads.export,
      "observation change page": report.reads["observation-changes"],
      "location change page": report.reads["location-changes"],
    },
    jobs: { "scheduled daily job": report.scheduled.outcome },
  });
  if (report.reads.seed.failure !== null) verdict.reasons.unshift(`reads: ${report.reads.seed.failure}`);
  Object.assign(report, verdict);
}

/**
 * The disposable probe Worker's Wrangler configuration. It carries no
 * `limits`: the Free plan refuses a CPU setting (API error 100328), and the
 * check samples the account's native budget.
 */
export function probeConfig(resources: { name: string; databaseId: string; serviceConfig: string }): Record<string, unknown> {
  return {
    name: resources.name,
    main: join(PACKAGE_ROOT, "spike", "free-cpu", "worker.ts"),
    compatibility_date: "2026-11-01",
    compatibility_flags: ["nodejs_compat"],
    workers_dev: true,
    preview_urls: false,
    d1_databases: [
      { binding: "EVIDENCE_DB", database_name: resources.name, database_id: resources.databaseId, migrations_dir: join(PACKAGE_ROOT, "migrations") },
    ],
    r2_buckets: [{ binding: "EVIDENCE_BUCKET", bucket_name: resources.name }],
    vars: { SERVICE_CONFIG: resources.serviceConfig },
  };
}

/** A valid service configuration that lists only the probe repository. */
export function probeServiceConfig(): string {
  return JSON.stringify({
    api_version: "v1",
    repositories: [{ repository_id: PROBE_REPOSITORY, owner_id: "1", slug: "probe/free-cpu" }],
    oidc: { issuer: "https://token.actions.githubusercontent.com", audience: "rusty-biscuit-evidence-store", clock_tolerance_seconds: 60, trusted_workflows: [] },
    quotas: {
      rate_mutations_per_minute: 60,
      rate_reads_per_minute: 300,
      operator_rate_mutations_per_minute: 30,
      capacity: {
        alert_ratio: 0.7,
        refuse_ratio: 0.8,
        r2_live_plus_staging_bytes: 8589934592,
        r2_class_a_per_month: 800000,
        r2_class_b_per_month: 8000000,
        d1_database_bytes: 500000000,
        d1_rows_read_per_day: 5000000,
        d1_rows_written_per_day: 100000,
        worker_requests_per_day: 100000,
      },
    },
  });
}

function httpSend(base: string, probeToken: string): ProbeSend {
  return async (method, path, body, token) => {
    const response = await fetch(`${base}${path}`, {
      method,
      headers: { authorization: `Bearer ${token ?? probeToken}`, ...(method === "PUT" ? {} : { "content-type": "application/json" }) },
      ...(body === undefined ? {} : { body }),
      signal: AbortSignal.timeout(120_000),
    });
    return { status: response.status, text: await response.text() };
  };
}

async function readCpuSettings(name: string): Promise<CpuSettings> {
  const account = process.env["CLOUDFLARE_ACCOUNT_ID"]!;
  const response = await fetch(`https://api.cloudflare.com/client/v4/accounts/${account}/workers/scripts/${name}/settings`, {
    headers: { authorization: `Bearer ${process.env["CLOUDFLARE_API_TOKEN"]!}` },
    signal: AbortSignal.timeout(60_000),
  });
  return response.ok ? parseCpuSettings(await response.json().catch(() => null)) : { kind: "unknown" };
}

async function waitUntilReady(send: ProbeSend): Promise<void> {
  for (let attempt = 0; attempt < 60; attempt += 1) {
    const answer = await send("GET", "/probe/ready").catch(() => null);
    if (answer?.status === 200 && answer.text.includes('"ready"')) return;
    await new Promise((done) => setTimeout(done, 2_000));
  }
  throw new Error("the deployed probe Worker never became ready (120 s)");
}

export function emptyReport(): FreeCpuReport {
  return {
    verdict: "fail",
    reasons: [],
    ran_at: new Date().toISOString(),
    wrangler: "",
    budget: { cpu_ms: FREE_CPU_MS, settings: { kind: "unknown" }, calibration: null, calibration_burns: null, rung_sends: null, source: "unknown" },
    advertised: {
      collection_observations: LIMITS.collection_observations,
      request_json_bytes: LIMITS.request_json_bytes,
      upload_part_bytes: LIMITS.upload_part_bytes,
      upload_object_max_bytes: LIMITS.upload_object_max_bytes,
      page_max_records: LIMITS.page_max_records,
      page_max_encoded_bytes: LIMITS.page_max_encoded_bytes,
      reachable_heads: LIMITS.reachable_heads,
    },
    ingestion: [],
    finalization: { report: [], "expected-listing": [] },
    reads: {
      seed: { collection_id: null, collections: 0, observations: 0, location_events: 0, failure: null },
      authentication: "host-token",
      history: [],
      export: [],
      "observation-changes": [],
      "location-changes": [],
    },
    scheduled: { outcome: null, status: null, detail: null, scheduled_offset_hours: SCHEDULED_OFFSET_HOURS },
    largest_passing: {
      collection_observations: null,
      request_json_bytes: null,
      report_object_bytes: null,
      proof_object_bytes: null,
      history_page_records: null,
      history_reachable_heads: null,
      export_page_records: null,
      observation_changes_page_records: null,
      location_changes_page_records: null,
    },
    failure: null,
  };
}

export async function proveFreeCpu(): Promise<FreeCpuReport> {
  const workDir = mkdtempSync(join(tmpdir(), "evidence-free-cpu-"));
  const name = `evidence-cpu-probe-${randomBytes(4).toString("hex")}`;
  const token = randomBytes(32).toString("base64url");
  const report = emptyReport();
  const created = { database: false, bucket: false, worker: false };
  let send: ProbeSend | null = null;
  const cleanupFailure = (what: string, error: unknown) => {
    report.failure = `${report.failure ?? ""} cleanup: ${what} ${name} was not deleted: ${String(error)}`.trim();
    report.verdict = "fail";
  };
  try {
    report.wrangler = wrangler(["--version"], { cwd: workDir }).trim();
    const databaseId = parseDatabaseId(wrangler(["d1", "create", name], { cwd: workDir }));
    created.database = true;
    if (databaseId === null) throw new Error("could not read database_id from `wrangler d1 create`");
    wrangler(["r2", "bucket", "create", name], { cwd: workDir });
    created.bucket = true;
    const config = join(workDir, "wrangler.json");
    writeFileSync(config, JSON.stringify(probeConfig({ name, databaseId, serviceConfig: probeServiceConfig() })));
    wrangler(["d1", "migrations", "apply", name, "--remote", "--config", config], { cwd: workDir });
    const secrets = join(workDir, "secrets.json");
    writeFileSync(secrets, JSON.stringify({ PROBE_TOKEN: token, CURSOR_HMAC_KEY: randomBytes(32).toString("base64url") }), { mode: 0o600 });
    const deployed = wrangler(["deploy", "--config", config, "--secrets-file", secrets], { cwd: workDir });
    created.worker = true;
    rmSync(secrets, { force: true });
    const url = parseWorkerUrl(deployed);
    if (url === null) throw new Error("could not read the workers.dev URL from `wrangler deploy`");
    report.budget.settings = await readCpuSettings(name);
    send = httpSend(url, token);
    await waitUntilReady(send);
    const setup = await send("POST", "/probe/setup");
    if (setup.status !== 200) throw new Error(`probe setup answered ${setup.status}`);
    await runChecks(send, report, randomBytes(3).toString("hex"));
  } catch (error) {
    report.failure = error instanceof Error ? error.message.replaceAll(token, "<redacted>") : String(error);
    report.verdict = "fail";
  } finally {
    // The bucket must be empty before it can be deleted; the Worker empties it.
    if (created.worker && send !== null) await send("POST", "/probe/purge").catch((error) => cleanupFailure("the objects of bucket", error));
    if (created.worker) await deleteWorker(name).catch((error) => cleanupFailure("worker", error));
    if (created.bucket) {
      try {
        wrangler(["r2", "bucket", "delete", name], { cwd: workDir });
      } catch (error) {
        cleanupFailure("bucket", error);
      }
    }
    if (created.database) {
      try {
        wrangler(["d1", "delete", name, "--skip-confirmation"], { cwd: workDir });
      } catch (error) {
        cleanupFailure("database", error);
      }
    }
    rmSync(workDir, { recursive: true, force: true });
  }
  return report;
}

// ---- Local CPU sample (a proxy) ---------------------------------------------

function cpuMs(work: () => unknown): number {
  const start = process.cpuUsage();
  work();
  const used = process.cpuUsage(start);
  return (used.user + used.system) / 1000;
}

function medianCpuMs(repeats: number, work: () => unknown): number {
  work(); // warm-up, not counted
  const samples = Array.from({ length: repeats }, () => cpuMs(work)).sort((a, b) => a - b);
  return Math.round(samples[Math.floor(samples.length / 2)]! * 100) / 100;
}

/** Per-request work of finalization: native incremental SHA-256 over 1 MiB chunks, plus the proof copy and parse. */
function finalizeWork(content: Uint8Array, kind: UploadKind, cell: ProofCell): void {
  const hash = createHash("sha256");
  const kept: Uint8Array[] = [];
  for (let offset = 0; offset < content.byteLength; offset += LIMITS.upload_part_bytes) {
    const chunk = content.subarray(offset, offset + LIMITS.upload_part_bytes);
    hash.update(chunk);
    if (kind !== "report") kept.push(chunk);
  }
  hash.digest();
  if (kind === "report") return;
  const bytes = new Uint8Array(content.byteLength);
  let at = 0;
  for (const chunk of kept) {
    bytes.set(chunk, at);
    at += chunk.byteLength;
  }
  if (proofProblems(kind, bytes, cell).length > 0) throw new Error("the sampled expected listing is not valid");
}

async function cpuMsAsync(work: () => Promise<unknown>): Promise<number> {
  const start = process.cpuUsage();
  await work();
  const used = process.cpuUsage(start);
  return (used.user + used.system) / 1000;
}

async function medianCpuMsAsync(repeats: number, work: () => Promise<unknown>): Promise<number> {
  await work(); // warm-up, not counted
  const samples: number[] = [];
  for (let index = 0; index < repeats; index += 1) samples.push(await cpuMsAsync(work));
  samples.sort((a, b) => a - b);
  return Math.round(samples[Math.floor(samples.length / 2)]! * 100) / 100;
}

/**
 * A D1 stand-in that answers the read handlers' statements from memory with
 * `READ_SEED_OBSERVATIONS` maximum-size observations, so only the handlers'
 * own work (request parsing, rendering, cursor signing) is timed. Statements
 * are told apart by text the read modules use; an unknown one throws.
 */
function memoryReadDb(): D1Database {
  const principal = JSON.stringify({ kind: "credential", credential_id: "c0ffee00".repeat(4) });
  const generation = "0".repeat(32);
  const observations: JsonObject[] = [];
  for (let index = 0; observations.length < READ_SEED_OBSERVATIONS; index += 1) {
    const body = buildSubmission(LIMITS.collection_observations, LIMITS.request_json_bytes, `local${index}`, READ_PACKAGE);
    observations.push(...(loadStrict(body) as unknown as { value: { collection: { observations: JsonObject[] } } }).value.collection.observations);
  }
  const collectionId = "f".repeat(64);
  const rows = observations.map((observation, index) => ({ observation, payload: canonical(observation), seq: index + 1 }));
  const total = rows.length;
  const repository = {
    repository_id: PROBE_REPOSITORY,
    generation,
    retention_epoch: 0,
    evidence_revision: total * 2,
    observation_event_watermark: total,
    location_event_watermark: total,
    observation_event_horizon: 0,
    location_event_horizon: 0,
  };
  const range = (after: number, watermark: number, limit: number) => rows.filter((row) => row.seq > after && row.seq <= watermark).slice(0, limit);
  const cell = (row: (typeof rows)[number]) => row.observation["cell"] as JsonObject;
  const report = (row: (typeof rows)[number]) => (row.observation["reports"] as JsonObject[])[0]!;
  const answer = (sql: string, args: unknown[]): { first: unknown; all: unknown[] } => {
    const [, a, b, c, d, e, f] = args as number[];
    if (sql.includes("observations_pruned_after")) {
      return { first: { generation, retention_epoch: 0, observation_event_horizon: 0, location_event_horizon: 0, observations_pruned_after: 0, locations_pruned_after: 0 }, all: [] };
    }
    if (sql.includes("FROM repositories")) return { first: repository, all: [] };
    if (sql.includes("json_each(?4)")) {
      const history = range(d!, e!, f!).map((row) => ({
        observation_id: row.observation["observation_id"],
        environment: "ubuntu-latest",
        head: "b".repeat(40),
        tree: "c".repeat(40),
        payload_json: row.payload,
        source_version: 3,
        accepted_principal: principal,
        accepted_request_id: crypto.randomUUID(),
        accepted_collection_id: collectionId,
        received_at_ms: 1_700_000_000_000,
        sequence: row.seq,
      }));
      return { first: null, all: history };
    }
    if (sql.includes("missing_member_count")) {
      const manifest = { collection_id: collectionId, environment: "ubuntu-latest", head: "b".repeat(40), tree: "c".repeat(40) };
      return { first: { ...manifest, observation_count: LIMITS.collection_observations, source_version: 3, accepted_principal: principal, accepted_request_id: "r", received_at_ms: 1, missing_member_count: 0 }, all: [] };
    }
    if (sql.includes("FROM collection_members m")) {
      const members = rows.slice(0, LIMITS.collection_observations).map((row, position) => ({ position, observation_id: row.observation["observation_id"], payload_json: row.payload }));
      return { first: null, all: members.filter((member) => member.position > b!).slice(0, c!) };
    }
    if (sql.includes("LEFT JOIN report_locations l")) {
      const events = range(a!, b!, c!).map((row) => ({
        seq: row.seq,
        kind: "verified",
        observation_id: row.observation["observation_id"],
        location_key: "d".repeat(64),
        tombstone_job_id: null,
        tombstone_recorded_at_ms: null,
        row_event_id: crypto.randomUUID(),
        row_observation_id: row.observation["observation_id"],
        reference_kind: "report",
        reference_digest: report(row)["sha256"],
        report_path: report(row)["path"],
        row_location_key: "d".repeat(64),
        locator_json: '{"directory":"/probe","host":"probe","kind":"host-dir"}',
        state: "verified",
        verification_method: "bytes",
        checked_at_ms: 1,
        valid_until_ms: 2,
        checked_by: principal,
      }));
      return { first: null, all: events };
    }
    if (sql.includes("FROM observation_events")) {
      const events = range(a!, b!, c!).map((row) => ({
        seq: row.seq,
        kind: "accepted",
        observation_id: row.observation["observation_id"],
        environment: "ubuntu-latest",
        package: cell(row)["package"],
        gate: cell(row)["gate"],
        head: "b".repeat(40),
        tree: "c".repeat(40),
        outcome: cell(row)["outcome"],
        completion: row.observation["completion"],
        job_id: null,
        recorded_at_ms: 1,
      }));
      return { first: null, all: events };
    }
    throw new Error(`the local read sample has no answer for: ${sql.slice(0, 80)}`);
  };
  return {
    prepare: (sql: string) => ({
      bind: (...args: unknown[]) => ({
        first: async () => answer(sql, args).first,
        all: async () => ({ results: answer(sql, args).all }),
      }),
    }),
  } as unknown as D1Database;
}

/** Each read kind's maximum page from the in-memory store, through the production handlers. */
async function localPageSample(repeats: number): Promise<Record<ReadKind, { page_records: number; items: number; response_bytes: number; median_cpu_ms: number }>> {
  const context = {
    db: memoryReadDb(),
    cursorKey: randomBytes(32).toString("base64url"),
    requestId: "local",
    nowMs: Date.now(),
    principal: { publisher: { kind: "credential" as const, credential_id: "c0ffee00".repeat(4) }, grants: new Map() },
  };
  const json = (value: unknown) => new TextEncoder().encode(JSON.stringify(value));
  const page = LIMITS.page_max_records;
  const head = loadFixture("collection-hosted-fail.json")["head"] as string;
  const reads: Record<ReadKind, () => Promise<string>> = {
    history: async () => (await queryHistory(context, PROBE_REPOSITORY, json({ package: READ_PACKAGE, gate: "L1", reachable_heads: reachableHeads(head, LIMITS.reachable_heads), page_size: page }))).text(),
    export: async () => exportCollection(context, PROBE_REPOSITORY, "f".repeat(64), new URLSearchParams({ page_size: String(page) })),
    "observation-changes": async () => (await queryChanges(context, PROBE_REPOSITORY, json({ stream: "observations", page_size: page }))).text(),
    "location-changes": async () => (await queryChanges(context, PROBE_REPOSITORY, json({ stream: "locations", page_size: page }))).text(),
  };
  const sampled = {} as Record<ReadKind, { page_records: number; items: number; response_bytes: number; median_cpu_ms: number }>;
  for (const kind of READ_KINDS) {
    const text = await reads[kind]();
    sampled[kind] = {
      page_records: page,
      items: (JSON.parse(text) as { items: unknown[] }).items.length,
      response_bytes: new TextEncoder().encode(text).byteLength,
      median_cpu_ms: await medianCpuMsAsync(repeats, reads[kind]),
    };
  }
  return sampled;
}

export async function localSample(repeats: number): Promise<Record<string, unknown>> {
  const ingestion = ingestionLadder().map((bound) => {
    const body = buildSubmission(bound.observations, bound.request_bytes, `local${bound.observations}`);
    if (!parseSubmission(body).ok) throw new Error(`the ${bound.observations}-observation sample submission is not valid`);
    return { ...bound, median_cpu_ms: medianCpuMs(repeats, () => parseSubmission(body)) };
  });
  const part = new Uint8Array(randomBytes(LIMITS.upload_part_bytes));
  const upload_part = { bytes: part.byteLength, median_cpu_ms: medianCpuMs(repeats, () => createHash("sha256").update(part).digest()) };
  const finalization: Record<UploadKind, { object_bytes: number; median_cpu_ms: number }[]> = { report: [], "expected-listing": [] };
  for (const bytes of objectLadder()) {
    const transfer = buildTransferCase(bytes);
    for (const kind of ["report", "expected-listing"] as const) {
      const content = kind === "report" ? transfer.report : transfer.listing;
      finalization[kind].push({ object_bytes: bytes, median_cpu_ms: medianCpuMs(repeats, () => finalizeWork(content, kind, transfer.cell)) });
    }
  }
  return {
    mode: "local",
    note: "Node process CPU time (process.cpuUsage, user + system) on this host: a proxy for, not evidence of, the deployed Workers budget. Excludes D1, R2, routing, and authentication; pages are rendered by the production read handlers from an in-memory store.",
    host: { platform: process.platform, arch: process.arch, node: process.version, cpu: cpus()[0]?.model ?? "unknown" },
    budget_cpu_ms: FREE_CPU_MS,
    repeats,
    ingestion,
    upload_part,
    finalization,
    pages: await localPageSample(repeats),
  };
}
