//! Free CPU feasibility check of the advertised request bounds.
//!
//! ```text
//! prove-free-cpu [--out FILE]
//! prove-free-cpu --local [--repeats N] [--out FILE]
//! ```
//!
//! The deployed check (`free-cpu-check.ts`) deploys a disposable Worker under
//! the account's native CPU budget, sends every advertised bound down a
//! halving ladder, writes a JSON report, and deletes what it created. It
//! never logs in interactively: missing credentials end the run before any
//! network call. `--local` samples Node process CPU time of the same code on
//! this host, a proxy for, never evidence of, the deployed budget.
//!
//! Exit codes: 0 every advertised bound passed (deployed) or the local sample
//! finished; 1 a bound failed, the budget was not shown to be the Free plan's
//! native one, or the run could not complete; 2 a usage error or required
//! credentials are missing.

import { writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { missingEnvironment } from "./prove-d1.ts";

async function main(argv: readonly string[]): Promise<number> {
  const outIndex = argv.indexOf("--out");
  const out = outIndex >= 0 ? argv[outIndex + 1] : undefined;
  const emit = (value: unknown) => {
    const text = `${JSON.stringify(value, null, 2)}\n`;
    if (out) writeFileSync(out, text);
    else process.stdout.write(text);
  };
  if (argv.includes("--local")) {
    const repeatsIndex = argv.indexOf("--repeats");
    const repeats = repeatsIndex >= 0 ? Number(argv[repeatsIndex + 1]) : 5;
    if (!Number.isInteger(repeats) || repeats < 1) {
      process.stderr.write("prove-free-cpu: --repeats needs a positive integer\n");
      return 2;
    }
    const { localSample } = await import("./free-cpu-check.ts");
    emit(await localSample(repeats));
    process.stderr.write("prove-free-cpu: local CPU sample written; it is a proxy, not the deployed check\n");
    return 0;
  }
  const missing = missingEnvironment(process.env);
  if (missing.length > 0) {
    process.stderr.write(
      `prove-free-cpu: the deployed Free CPU check needs a scoped Cloudflare API token; ` +
        `set ${missing.join(" and ")} (no interactive login is attempted). Nothing was deployed and no result was recorded.\n`,
    );
    return 2;
  }
  // Loaded only now: the check's module graph (contracts, ingestion, reads)
  // costs more to transpile than the precondition above, and a precondition
  // failure must stay cheap on a loaded host.
  const { FREE_CPU_MS, proveFreeCpu } = await import("./free-cpu-check.ts");
  const report = await proveFreeCpu();
  emit(report);
  process.stderr.write(
    report.verdict === "pass"
      ? `prove-free-cpu: every advertised bound completed under the Free plan's native CPU budget (documented as ${FREE_CPU_MS} ms per request, enforced with some flexibility for occasional requests)\n`
      : `prove-free-cpu: ${report.verdict.toUpperCase()} — ${[...report.reasons, report.failure].filter(Boolean).join("; ")}\n`,
  );
  return report.verdict === "pass" ? 0 : 1;
}

if (process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = await main(process.argv.slice(2));
}
