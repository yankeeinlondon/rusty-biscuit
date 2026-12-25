// A prune or tombstone expiry that commits between a read's snapshot check
// and its row read. A D1 wrapper runs the real retention job runner (and the
// daily tombstone expiry) right after the chosen statement returns, so the
// public route then reads rows from the later state; every such page must be
// refused, never served short or with deletions from after its snapshot.
import { env } from "cloudflare:workers";
import { describe, expect, it } from "vitest";
import { expireChangeTombstones } from "../../src/daily.ts";
import { advanceRetentionJobs } from "../../src/retention.ts";
import { db, expectError, harness, postJson, type Harness } from "./helpers.ts";
import { DAY, headOf, jobState, pruneScenario, type PruneScenario } from "./retention-fixtures.ts";

type Hook = () => Promise<unknown>;

/**
 * The service's D1 binding, except that once `arm`ed, the next statement
 * whose SQL `matches` runs `hook` after its result is read and before the
 * route sees that result.
 */
function interposed(matches: (sql: string) => boolean) {
  let pending: Hook | null = null;
  const real = db();
  const wrap = (statement: D1PreparedStatement): D1PreparedStatement =>
    new Proxy(statement, {
      get(target, key) {
        if (key === "bind") return (...values: unknown[]) => wrap(target.bind(...values));
        if (key === "first" || key === "all" || key === "raw") {
          return async (...args: unknown[]) => {
            const result = await (target[key] as (...a: unknown[]) => Promise<unknown>).apply(target, args);
            const hook = pending;
            pending = null;
            if (hook !== null) await hook();
            return result;
          };
        }
        const value = Reflect.get(target, key) as unknown;
        return typeof value === "function" ? value.bind(target) : value;
      },
    });
  const database = new Proxy(real, {
    get(target, key) {
      if (key === "prepare") return (sql: string) => (matches(sql) ? wrap(target.prepare(sql)) : target.prepare(sql));
      const value = Reflect.get(target, key) as unknown;
      return typeof value === "function" ? value.bind(target) : value;
    },
  });
  return { database, arm: (hook: Hook) => void (pending = hook) };
}

/** The snapshot read every list route starts with (`readRepository`). */
const SNAPSHOT_READ = (sql: string) => sql.includes("evidence_revision") && sql.includes("FROM repositories WHERE repository_id = ?1");

const prune = (s: PruneScenario): Hook => () => advanceRetentionJobs(env, s.runAt);
const pruneAndExpire = (s: PruneScenario): Hook => async () => {
  await advanceRetentionJobs(env, s.runAt);
  await expireChangeTombstones(env.EVIDENCE_DB, s.runAt + 31 * DAY);
};

interface Raced {
  s: PruneScenario;
  request: Harness;
  arm: (hook: Hook) => void;
}

async function raced(matches: (sql: string) => boolean = SNAPSHOT_READ): Promise<Raced> {
  const s = await pruneScenario();
  const { database, arm } = interposed(matches);
  const request = harness([s.repo], database);
  request.clock = s.request.clock;
  return { s, request, arm };
}

const HEADS = [headOf("1"), headOf("2"), headOf("3")];
const historyPath = (repo: string) => `/v1/repos/${repo}/history/query`;
const changesPath = (repo: string) => `/v1/repos/${repo}/changes/query`;
const history = (r: Raced, extra: Record<string, unknown> = {}) =>
  postJson(r.request, historyPath(r.s.repo), { package: "biscuit-hash", gate: "L1", reachable_heads: HEADS, ...extra });
const changes = (r: Raced, body: Record<string, unknown>) => postJson(r.request, changesPath(r.s.repo), body);

interface Page {
  items: Record<string, unknown>[];
  has_more: boolean;
  next_cursor: string | null;
  snapshot: { retention_epoch: number };
}

async function page(response: Response): Promise<Page> {
  expect(response.status).toBe(200);
  return (await response.json()) as Page;
}

/** Runs the scenario's job until it has advanced the epoch but deleted no row yet. */
async function untilDeletingRows(s: PruneScenario): Promise<void> {
  for (let step = 0; step < 20 && (await jobState(s.jobId)) !== "deleting-rows"; step += 1) {
    await advanceRetentionJobs(env, s.runAt, { jobId: s.jobId, maxBatches: 1 });
  }
  expect(await jobState(s.jobId)).toBe("deleting-rows");
}

describe("history reads across a concurrent prune", () => {
  it("serves all three observations when nothing interleaves", async () => {
    const r = await raced();
    const body = await page(await history(r));
    expect(body.items.map((item) => item["head"])).toEqual(HEADS);
    expect(body.items.map((item) => (item["observation"] as { observation_id: string }).observation_id)).toEqual([
      r.s.older.id,
      r.s.newer.id,
      r.s.extra.id,
    ]);
    expect(body).toMatchObject({ has_more: false, next_cursor: null, snapshot: { retention_epoch: 0 } });
  });

  it("refuses a first page whose rows are read after a prune commits", async () => {
    const r = await raced();
    r.arm(prune(r.s));
    await expectError(await history(r), 409, "snapshot_pruned", null);
    expect(await jobState(r.s.jobId)).toBe("completed");
  });

  it("refuses a pinned-snapshot page with the pinned field located", async () => {
    const r = await raced();
    r.arm(prune(r.s));
    await expectError(await history(r, { snapshot: r.s.snapshot }), 409, "snapshot_pruned", "/snapshot/retention_epoch");
  });

  it("refuses a continuation page whose rows are read after a prune commits", async () => {
    const r = await raced();
    const first = await page(await history(r, { page_size: 1 }));
    expect(first.items.map((item) => item["head"])).toEqual([headOf("1")]);
    expect(first.has_more).toBe(true);
    r.arm(prune(r.s));
    await expectError(await history(r, { page_size: 1, cursor: first.next_cursor }), 409, "snapshot_pruned", "/cursor");
  });

  it("refuses a snapshot taken mid-prune once its bounded rows are deleted", async () => {
    const r = await raced();
    await untilDeletingRows(r.s);
    r.arm(prune(r.s));
    await expectError(await history(r), 409, "snapshot_pruned", null);
  });
});

describe("observation change feed across a concurrent prune", () => {
  it("lists all three accepted events when nothing interleaves", async () => {
    const r = await raced();
    const body = await page(await changes(r, { stream: "observations" }));
    expect(body.items.map((item) => [item["type"], item["observation_id"]])).toEqual([
      ["accepted", r.s.older.id],
      ["accepted", r.s.newer.id],
      ["accepted", r.s.extra.id],
    ]);
    expect(body.has_more).toBe(false);
  });

  it("refuses when a prune commits before the event read, even though the events survive it", async () => {
    const r = await raced();
    r.arm(prune(r.s));
    await expectError(await changes(r, { stream: "observations" }), 409, "snapshot_pruned", null);
  });

  it("refuses when a prune and its tombstone expiry commit before the event read", async () => {
    const r = await raced();
    r.arm(pruneAndExpire(r.s));
    await expectError(await changes(r, { stream: "observations" }), 409, "snapshot_pruned", null);
  });

  it("answers cursor_expired when only a tombstone expiry commits before the event read", async () => {
    const r = await raced();
    await advanceRetentionJobs(env, r.s.runAt);
    r.arm(() => expireChangeTombstones(env.EVIDENCE_DB, r.s.runAt + 31 * DAY));
    await expectError(await changes(r, { stream: "observations" }), 409, "cursor_expired", "/after_sequence");
  });

  it("refuses a continuation page when a prune and expiry commit before its event read", async () => {
    const r = await raced();
    const first = await page(await changes(r, { stream: "observations", page_size: 1 }));
    expect(first.items.map((item) => item["observation_id"])).toEqual([r.s.older.id]);
    r.arm(pruneAndExpire(r.s));
    await expectError(await changes(r, { stream: "observations", page_size: 1, cursor: first.next_cursor }), 409, "snapshot_pruned", "/cursor");
  });
});

describe("location change feed across a concurrent prune", () => {
  it("lists the three location events, none pruned, when nothing interleaves", async () => {
    const r = await raced();
    const body = await page(await changes(r, { stream: "locations" }));
    expect(body.items.map((item) => [item["type"], (item["event"] as { observation_id: string }).observation_id])).toEqual([
      ["event", r.s.older.id],
      ["event", r.s.newer.id],
      ["event", r.s.older.id],
    ]);
    expect(body.has_more).toBe(false);
  });

  for (const [name, hook] of [
    ["a prune", prune],
    ["a prune and its tombstone expiry", pruneAndExpire],
  ] as const) {
    it(`refuses when ${name} commits before the event read`, async () => {
      const r = await raced();
      r.arm(hook(r.s));
      await expectError(await changes(r, { stream: "locations" }), 409, "snapshot_pruned", null);
    });
  }

  it("refuses a continuation page instead of projecting a later tombstone onto it", async () => {
    const r = await raced();
    const first = await page(await changes(r, { stream: "locations", page_size: 2 }));
    expect(first.items.map((item) => item["type"])).toEqual(["event", "event"]);
    r.arm(prune(r.s));
    await expectError(await changes(r, { stream: "locations", page_size: 2, cursor: first.next_cursor }), 409, "snapshot_pruned", "/cursor");
  });

  it("refuses a snapshot taken mid-prune once its bounded locations are deleted", async () => {
    const r = await raced();
    await untilDeletingRows(r.s);
    // Withdrawals were appended before the epoch moved; they are within this snapshot.
    r.arm(prune(r.s));
    await expectError(await changes(r, { stream: "locations" }), 409, "snapshot_pruned", null);
  });
});

describe("other readers across a concurrent prune", () => {
  it("collection export answers collection_pruned when the prune lands after its bounds read", async () => {
    const r = await raced((sql) => sql.startsWith("SELECT generation, retention_epoch FROM repositories"));
    const { collection_id: collectionId } = (await db()
      .prepare("SELECT collection_id FROM collection_members WHERE repository_id = ?1 AND observation_id = ?2")
      .bind(r.s.repo, r.s.older.id)
      .first<{ collection_id: string }>())!;
    const path = `/v1/repos/${r.s.repo}/collections/${collectionId}`;
    const control = (await (await r.request(path)).json()) as { member_count: number; items: { observation_id: string }[] };
    expect(control.member_count).toBe(1);
    expect(control.items.map((item) => item.observation_id)).toEqual([r.s.older.id]);
    r.arm(prune(r.s));
    await expectError(await r.request(path), 410, "collection_pruned");
  });

  it("observation fetch never pairs a record with locations read after its prune", async () => {
    const r = await raced((sql) => sql.includes("FROM report_locations l") && sql.includes("MAX(n.seq)"));
    const path = `/v1/repos/${r.s.repo}/observations/${r.s.older.id}`;
    const control = (await (await r.request(path)).json()) as { locations: unknown[] };
    expect(control.locations).toHaveLength(2);
    r.arm(prune(r.s));
    await expectError(await r.request(path), 404, "not_found");
  });
});
