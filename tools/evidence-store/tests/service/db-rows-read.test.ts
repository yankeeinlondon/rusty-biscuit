// D1 bills every row a statement reads against a small free daily allowance,
// so a lookup driven by a bound JSON array must read rows in proportion to the
// array, never to the repository. Each case runs against a repository that
// already holds many observations and checks the statement's `rows_read`.
import { env } from "cloudflare:workers";
import { beforeAll, describe, expect, it } from "vitest";
import { ingestCollectionBatch } from "../../src/db/ingest.ts";
import { readRetriedBy } from "../../src/db/reads.ts";
import { readCellObservations } from "../../src/db/retention.ts";
import { collection, hex, newRepository, observation, seed } from "./helpers.ts";

/** Observations already stored before each measured statement. */
const STORED = 600;

let repo: string;

beforeAll(async () => {
  repo = await newRepository();
  for (let start = 0; start < STORED; start += 200) {
    await seed(repo, Array.from({ length: 200 }, (_, index) => observation(hex(64), { package: `stored-${start + index}` })));
  }
});

/** A D1 binding that sums `rows_read` over every statement it runs. */
function counting(): { db: D1Database; rowsRead: () => number } {
  let rows = 0;
  const real = env.EVIDENCE_DB;
  const add = (result: D1Result) => {
    rows += result.meta.rows_read ?? 0;
    return result;
  };
  const statement = (prepared: D1PreparedStatement): D1PreparedStatement =>
    new Proxy(prepared, {
      get(target, property) {
        if (property === "bind") return (...values: unknown[]) => statement(target.bind(...values));
        if (property === "all" || property === "run") return async () => add(await target[property]());
        const value = Reflect.get(target, property) as unknown;
        return typeof value === "function" ? (value as (...args: unknown[]) => unknown).bind(target) : value;
      },
    });
  const db = new Proxy(real, {
    get(target, property) {
      if (property === "prepare") return (sql: string) => statement(target.prepare(sql));
      if (property === "batch") return async (statements: D1PreparedStatement[]) => (await target.batch(statements)).map(add);
      const value = Reflect.get(target, property) as unknown;
      return typeof value === "function" ? (value as (...args: unknown[]) => unknown).bind(target) : value;
    },
  });
  return { db, rowsRead: () => rows };
}

describe("rows read by array-driven lookups", () => {
  it("ingestion reads rows in proportion to the collection, not the repository", async () => {
    const { db, rowsRead } = counting();
    const members = Array.from({ length: 4 }, (_, index) => observation(hex(64), { package: `new-${index}` }));
    const outcome = await ingestCollectionBatch(db, collection(repo, members, { principal: "credential:aaaa" }));
    expect(outcome.kind).toBe("ok");
    expect(rowsRead()).toBeLessThan(STORED / 4);
  });

  it("a cell lookup reads only the named cells", async () => {
    const { db, rowsRead } = counting();
    const found = await readCellObservations(db, repo, [{ package: "stored-7", environment: "ubuntu-latest", gate: "L1" }], 10);
    expect(found).toHaveLength(1);
    expect(rowsRead()).toBeLessThan(10);
  });

  it("a retry lookup reads only the retries", async () => {
    const { db, rowsRead } = counting();
    expect(await readRetriedBy(db, repo, hex(64))).toEqual([]);
    expect(rowsRead()).toBeLessThan(10);
  });
});
