// Synthetic fixtures for the storage tests. Payloads are canonical-shaped
// (sorted keys, no whitespace) but are not real contract output: storage
// treats them as opaque bytes apart from the generated columns.
import { env } from "cloudflare:workers";
import { expect } from "vitest";
import type { Principal } from "../../src/auth.ts";
import type { Role } from "../../src/contracts/api.ts";
import { canonical, jsonNumber, loadStrict, observationIdentity, type JsonNumber, type JsonObject } from "../../src/contracts/index.ts";
import { ingestCollectionBatch, type IngestCollectionInput, type IngestObservation } from "../../src/db/ingest.ts";
import { insertRepository } from "../../src/db/repositories.ts";
import { createWorker, type Env } from "../../src/worker.ts";
import rigFixture from "../fixtures/parity/collection-rig.json?raw";

export const db = (): D1Database => env.EVIDENCE_DB;

export function hex(length: number): string {
  const bytes = crypto.getRandomValues(new Uint8Array(Math.ceil(length / 2)));
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0"))
    .join("")
    .slice(0, length);
}

/** A fresh repository per test, so tests never depend on storage isolation. */
export async function newRepository(): Promise<string> {
  const digits = crypto.getRandomValues(new Uint32Array(2));
  const repositoryId = `${1 + (digits[0]! % 9)}${String(digits[1]).padStart(10, "0")}`;
  await insertRepository(db(), {
    repository_id: repositoryId,
    slug: `owner/repo-${repositoryId}`,
    generation: hex(32),
  });
  return repositoryId;
}

export interface CellShape {
  package?: string;
  gate?: string;
  outcome?: string;
  variant?: string;
}

export function observation(id: string = hex(64), cell: CellShape = {}): IngestObservation {
  const payload =
    `{"cell":{"gate":${JSON.stringify(cell.gate ?? "L1")},` +
    `"gate_input_identity":"0123abcd",` +
    `"outcome":${JSON.stringify(cell.outcome ?? "pass")},` +
    `"package":${JSON.stringify(cell.package ?? "biscuit-hash")}},` +
    `"completion":"complete",` +
    `"observation_id":${JSON.stringify(id)}` +
    (cell.variant === undefined ? "" : `,"variant":${JSON.stringify(cell.variant)}`) +
    "}";
  return { observation_id: id, payload_json: payload };
}

export function sorted(observations: IngestObservation[]): IngestObservation[] {
  return [...observations].sort((a, b) => (a.observation_id < b.observation_id ? -1 : 1));
}

export const HEAD = "a".repeat(40);
export const TREE = "b".repeat(40);

export function collection(
  repositoryId: string,
  observations: IngestObservation[],
  overrides: Partial<IngestCollectionInput> = {},
): IngestCollectionInput {
  return {
    repository_id: repositoryId,
    collection_id: hex(64),
    environment: "ubuntu-latest",
    head: HEAD,
    tree: TREE,
    source_version: 3,
    principal: "credential:producer-a",
    request_id: crypto.randomUUID(),
    now_ms: 1_700_000_000_000,
    observations: sorted(observations),
    ...overrides,
  };
}

export interface RepositoryState {
  revision: number;
  observation_watermark: number;
  observations: string[];
  collections: string[];
  members: number;
  events: { kind: string; observation_id: string }[];
}

export async function repositoryState(repositoryId: string): Promise<RepositoryState> {
  const d = db();
  const repo = await d
    .prepare(
      "SELECT evidence_revision, observation_event_watermark FROM repositories WHERE repository_id = ?1",
    )
    .bind(repositoryId)
    .first<{ evidence_revision: number; observation_event_watermark: number }>();
  const ids = await d
    .prepare("SELECT observation_id FROM observations WHERE repository_id = ?1 ORDER BY observation_id")
    .bind(repositoryId)
    .all<{ observation_id: string }>();
  const collections = await d
    .prepare("SELECT collection_id FROM collections WHERE repository_id = ?1 ORDER BY collection_id")
    .bind(repositoryId)
    .all<{ collection_id: string }>();
  const members = await d
    .prepare("SELECT COUNT(*) AS n FROM collection_members WHERE repository_id = ?1")
    .bind(repositoryId)
    .first<{ n: number }>();
  const events = await d
    .prepare("SELECT kind, observation_id FROM observation_events WHERE repository_id = ?1 ORDER BY seq")
    .bind(repositoryId)
    .all<{ kind: string; observation_id: string }>();
  return {
    revision: repo?.evidence_revision ?? -1,
    observation_watermark: repo?.observation_event_watermark ?? -1,
    observations: ids.results.map((row) => row.observation_id),
    collections: collections.results.map((row) => row.collection_id),
    members: members?.n ?? 0,
    events: events.results,
  };
}

/** Creates a certificate and a job in `state` whose members are `observationIds`. */
export async function retentionJob(
  repositoryId: string,
  state: string,
  observationIds: string[],
): Promise<string> {
  const d = db();
  const certificateId = crypto.randomUUID();
  const jobId = hex(32);
  await d.batch([
    d
      .prepare(
        `INSERT INTO retention_certificates(repository_id, certificate_id, certificate_json,
           certificate_sha256, generation, retention_epoch, evidence_revision,
           verifier_policy_digest, submitted_by, submitted_request_id, submitted_at_ms)
         VALUES (?1, ?2, '{}', ?3, 'g', 0, 0, ?3, ?4, 'req', 1)`,
      )
      // Publisher JSON, as the service stores it: the job runner parses it as the job's audit actor.
      .bind(repositoryId, certificateId, hex(64), credentialPublisher("ffff")),
    d
      .prepare(
        `INSERT INTO retention_jobs(job_id, repository_id, certificate_id, state, generation,
           retention_epoch, evidence_revision, not_before_ms, created_at_ms, updated_at_ms)
         VALUES (?1, ?2, ?3, ?4, 'g', 0, 0, 0, 1, 2)`,
      )
      .bind(jobId, repositoryId, certificateId, state),
    ...observationIds.map((id) =>
      d
        .prepare(
          `INSERT INTO retention_job_members(job_id, repository_id, observation_id, package,
             environment, gate, superseded_at_ms)
           VALUES (?1, ?2, ?3, 'biscuit-hash', 'ubuntu-latest', 'L1', 0)`,
        )
        .bind(jobId, repositoryId, id),
    ),
  ]);
  return jobId;
}

export async function rejection(promise: Promise<unknown>): Promise<string> {
  try {
    await promise;
  } catch (error) {
    return error instanceof Error ? error.message : String(error);
  }
  throw new Error("expected the statement to be refused");
}

// ---- Worker harness shared by the read, change-feed, and location tests ----

/** Stored principal JSON as `publisherKey` writes it; synthetic rows need it to render. */
export function credentialPublisher(id: string): string {
  return JSON.stringify({ kind: "credential", credential_id: id.padEnd(32, "0").slice(0, 32) });
}

export function principal(id: string, repositories: readonly string[], roles: readonly Role[]): Principal {
  return {
    publisher: { kind: "credential", credential_id: id.padEnd(32, "0").slice(0, 32) },
    grants: new Map(repositories.map((repo) => [repo, new Set(roles)])),
  };
}

export interface Harness {
  /** Sends a request as the principal named by `as` (default `reader`). */
  (path: string, init?: RequestInit & { as?: string }): Promise<Response>;
  /** Milliseconds the worker reads as now; tests may move it. */
  clock: number;
}

/**
 * A Worker whose authenticator resolves the `x-test-principal` header to one
 * of: `reader`, `producer`, `verifier`, `verifier-b`, `retention-verifier`,
 * each granted its role on every repository in `repositories`, or
 * `operator`, an operator credential with no repository grants. `database`
 * replaces the Worker's D1 binding, to interpose on its statements.
 */
export function harness(repositories: readonly string[], database?: D1Database): Harness {
  const principals: Record<string, Principal> = {
    reader: principal("cccc", repositories, ["reader"]),
    producer: principal("aaaa", repositories, ["producer"]),
    verifier: principal("dddd", repositories, ["verifier"]),
    "verifier-b": principal("eeee", repositories, ["verifier"]),
    "retention-verifier": principal("ffff", repositories, ["retention-verifier"]),
    operator: { ...principal("9999", [], []), operator: true },
  };
  const request = ((path: string, init: RequestInit & { as?: string } = {}) =>
    worker.fetch!(
      new Request(`https://evidence.test${path}`, {
        ...init,
        headers: { "x-test-principal": init.as ?? "reader", ...(init.headers as Record<string, string>) },
      }) as never,
      (database === undefined ? env : { ...env, EVIDENCE_DB: database }) as unknown as Env,
      {} as ExecutionContext,
    )) as Harness;
  request.clock = 1_800_000_000_000;
  const worker = createWorker({
    authenticate: async (incoming) => {
      const who = principals[incoming.headers.get("x-test-principal") ?? ""];
      if (who === undefined) throw new Error("test request without a principal");
      return who;
    },
    now: () => request.clock,
  });
  return request;
}

/** POSTs `body` (an object, serialized with `JSON.stringify`) and returns the response. */
export function postJson(request: Harness, path: string, body: unknown, as?: string): Promise<Response> {
  return request(path, { method: "POST", body: typeof body === "string" ? body : JSON.stringify(body), ...(as === undefined ? {} : { as }) });
}

export interface ErrorEnvelope {
  error: { code: string; location: string | null; retryable: boolean; message: string; retry_after_ms: number | null };
  request_id: string;
}

export async function expectError(response: Response, status: number, code: string, location?: string | null): Promise<ErrorEnvelope> {
  const body = (await response.json()) as ErrorEnvelope;
  expect({ status: response.status, code: body.error.code }).toEqual({ status, code });
  if (location !== undefined) expect(body.error.location).toBe(location);
  return body;
}

/** Ingests synthetic observations directly (bypassing the API) with a renderable publisher. */
export async function seed(
  repositoryId: string,
  observations: IngestObservation[],
  overrides: Partial<IngestCollectionInput> = {},
): Promise<string[]> {
  const outcome = await ingestCollectionBatch(
    db(),
    collection(repositoryId, observations, { principal: credentialPublisher("aaaa"), ...overrides }),
  );
  if (outcome.kind !== "ok") throw new Error(`seed failed: ${outcome.kind}`);
  return outcome.result.accepted;
}

/** Deletes observations (and their location rows) through a sanctioned retention job. */
export async function prune(repositoryId: string, observationIds: string[]): Promise<string> {
  const jobId = await retentionJob(repositoryId, "deleting-rows", observationIds);
  const ids = JSON.stringify(observationIds);
  await db().batch([
    db()
      .prepare("DELETE FROM report_locations WHERE repository_id = ?1 AND observation_id IN (SELECT value FROM json_each(?2))")
      .bind(repositoryId, ids),
    db()
      .prepare("DELETE FROM observations WHERE repository_id = ?1 AND observation_id IN (SELECT value FROM json_each(?2))")
      .bind(repositoryId, ids),
  ]);
  return jobId;
}

export interface IngestedFixture {
  collectionId: string;
  /** The fixture's first observation, as loaded. */
  observation: JsonObject;
  observationId: string;
  /** Its first report entry. */
  report: JsonObject;
}

/** Ingests the authentic `collection-rig` fixture through `POST /collections` as the producer. */
export async function ingestRig(request: Harness, repositoryId: string): Promise<IngestedFixture> {
  const loaded = loadStrict(new TextEncoder().encode(rigFixture));
  if (!loaded.ok) throw new Error("collection-rig fixture does not load");
  const fixture = loaded.value as JsonObject;
  const response = await postJson(request, `/v1/repos/${repositoryId}/collections`, `{"source_version":3,"collection":${canonical(fixture)}}`, "producer");
  if (response.status !== 200) throw new Error(`fixture ingestion answered ${response.status}`);
  const { collection_id: collectionId } = (await response.json()) as { collection_id: string };
  const observation = (fixture["observations"] as JsonObject[])[0]!;
  return {
    collectionId,
    observation,
    observationId: observation["observation_id"] as string,
    report: (observation["reports"] as JsonObject[])[0]!,
  };
}

/**
 * Ingests `fixtureText`'s first observation after `edit` changes it (the
 * observation ID is recomputed), alone in its collection, as the producer.
 */
export async function ingestEdited(
  request: Harness,
  repositoryId: string,
  fixtureText: string,
  edit: (observation: JsonObject) => void,
): Promise<IngestedFixture> {
  const loaded = loadStrict(new TextEncoder().encode(fixtureText));
  if (!loaded.ok) throw new Error("fixture does not load");
  const fixture = loaded.value as JsonObject;
  const observation = (fixture["observations"] as JsonObject[])[0]!;
  edit(observation);
  observation["observation_id"] = observationIdentity(observation);
  fixture["observations"] = [observation];
  const response = await postJson(request, `/v1/repos/${repositoryId}/collections`, `{"source_version":3,"collection":${canonical(fixture)}}`, "producer");
  if (response.status !== 200) throw new Error(`edited fixture ingestion answered ${response.status}: ${await response.text()}`);
  const { collection_id: collectionId } = (await response.json()) as { collection_id: string };
  return {
    collectionId,
    observation,
    observationId: observation["observation_id"] as string,
    report: (observation["reports"] as JsonObject[])[0]!,
  };
}

/** A valid `LocationEventRequest` for `fixture`'s first report at a host directory. */
export function reportEvent(fixture: IngestedFixture, overrides: Record<string, unknown> = {}): Record<string, unknown> {
  const kind = (overrides["kind"] as string | undefined) ?? "verified";
  return {
    event_id: crypto.randomUUID(),
    observation_id: fixture.observationId,
    reference_kind: "report",
    reference_digest: fixture.report["sha256"],
    path: fixture.report["path"],
    locator: { kind: "host-dir", host: "rig-mac", directory: "/reports/run7" },
    kind,
    ...(kind === "verified" ? { verification_method: "bytes" } : {}),
    ...overrides,
  };
}

// ---- Transfer helpers shared by the upload and fetch tests ----

export const PART = 1024 * 1024;

export async function sha256Hex(bytes: Uint8Array): Promise<string> {
  return Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)), (b) => b.toString(16).padStart(2, "0")).join("");
}

/** `length` deterministic bytes; `seed` makes two payloads of one length differ. */
export function payload(length: number, seed = 1): Uint8Array {
  const bytes = new Uint8Array(length);
  for (let index = 0; index < length; index += 1) bytes[index] = (index * 31 + seed) & 255;
  return bytes;
}

/** Ingests the rig fixture with its first report rewritten to describe `content`. */
export async function ingestReport(request: Harness, repositoryId: string, content: Uint8Array): Promise<IngestedFixture> {
  const digest = await sha256Hex(content);
  return ingestEdited(request, repositoryId, rigFixture, (observation) => {
    const report = (observation["reports"] as JsonObject[])[0]!;
    report["sha256"] = digest;
    report["bytes"] = jsonNumber(String(content.byteLength));
  });
}

/** Ingests the rig fixture with its proof digests rewritten to cite `expected` and `completion`. */
export async function ingestProof(
  request: Harness,
  repositoryId: string,
  documents: { expected: Uint8Array; completion: Uint8Array },
  fixtureText: string = rigFixture,
): Promise<IngestedFixture> {
  const expected = await sha256Hex(documents.expected);
  const completion = await sha256Hex(documents.completion);
  return ingestEdited(request, repositoryId, fixtureText, (observation) => {
    const proof = observation["proof"] as JsonObject;
    proof["expected_listing_digest"] = expected;
    proof["completion_record_digest"] = completion;
  });
}

/** A valid `UploadRequest` for `fixture`'s first report. */
export function reportUpload(fixture: IngestedFixture, overrides: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    observation_id: fixture.observationId,
    reference_kind: "report",
    reference_digest: fixture.report["sha256"],
    bytes: Number((fixture.report["bytes"] as JsonNumber).lexeme),
    path: fixture.report["path"],
    ...overrides,
  };
}

export function putPart(request: Harness, repositoryId: string, uploadId: string, index: number, bytes: Uint8Array, as = "producer"): Promise<Response> {
  return request(`/v1/repos/${repositoryId}/uploads/${uploadId}/parts/${index}`, { method: "PUT", body: bytes, as });
}

export function finalize(request: Harness, repositoryId: string, uploadId: string, as = "verifier"): Promise<Response> {
  return request(`/v1/repos/${repositoryId}/uploads/${uploadId}/finalize`, { method: "POST", as });
}

/** Opens an upload for `body` and sends every part of `content`; returns the upload ID. */
export async function stage(request: Harness, repositoryId: string, body: Record<string, unknown>, content: Uint8Array): Promise<string> {
  const created = await postJson(request, `/v1/repos/${repositoryId}/uploads`, body, "producer");
  if (created.status !== 201) throw new Error(`createUpload answered ${created.status}: ${await created.text()}`);
  const { upload_id: uploadId } = (await created.json()) as { upload_id: string };
  for (let index = 0; index * PART < content.byteLength; index += 1) {
    const response = await putPart(request, repositoryId, uploadId, index, content.slice(index * PART, (index + 1) * PART));
    if (response.status !== 200) throw new Error(`part ${index} answered ${response.status}`);
  }
  return uploadId;
}

/** Keys of every R2 object under `prefix`. */
export async function r2Keys(prefix: string): Promise<string[]> {
  const listed = await env.EVIDENCE_BUCKET.list({ prefix });
  return listed.objects.map((object) => object.key).sort();
}

export async function uploadRow(uploadId: string): Promise<{ state: string; staging_key: string; sha256: string | null } | null> {
  return db().prepare("SELECT state, staging_key, sha256 FROM uploads WHERE upload_id = ?1").bind(uploadId).first();
}

/** Location rows and stream events of a repository, plus its revision. */
export async function locationState(repositoryId: string): Promise<{ revision: number; locations: number; events: number; watermark: number }> {
  return (await db()
    .prepare(
      `SELECT evidence_revision AS revision, location_event_watermark AS watermark,
              (SELECT COUNT(*) FROM report_locations WHERE repository_id = ?1) AS locations,
              (SELECT COUNT(*) FROM location_events WHERE repository_id = ?1) AS events
       FROM repositories WHERE repository_id = ?1`,
    )
    .bind(repositoryId)
    .first())!;
}
