//! Draft release notes for a calculated Release PR, and splice them into the
//! new changelog sections.
//!
//! `draft` is the only release step that holds `ZAI_API_KEY`. It reads the
//! release-plz draft report, builds one bounded request per package from the
//! committed history the report names, and writes a local result document:
//!
//!   {schema_version: 1, packages: [{name, source: "ai", notes, bump}
//!                                 | {name, source: "deterministic", reason}]}
//!
//! Every failure is per package and selects release-plz's deterministic notes
//! with a fixed reason; no request, response, or key text is ever reported.
//! `splice` holds no credential. It writes validated notes over the exact body
//! span `release_path.py draft-content` reported for the deterministic commit;
//! `draft-content --notes` then checks every byte and guards the result.
//!
//! Operator guide: `docs/releases.md`. Plan rules: release-process Rule 16.

import { spawnSync } from "node:child_process";
import { readFileSync, realpathSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { isJsonNumber, isJsonObject, memberOf, type JsonObject, type JsonValue } from "../../lib/strict-json/json.ts";
import { loadStrict } from "../../lib/strict-json/loader.ts";

export const INPUT_LIMIT = 256 * 1024;
export const RESPONSE_LIMIT = 64 * 1024;
export const REQUEST_TIMEOUT_MS = 45_000;
export const ENDPOINT = "https://api.z.ai/api/paas/v4/chat/completions";
export const MODEL = "glm-5.3-flash";
export const PROMPT_PATH = "prompts/release.md";

/** The fixed reasons a package falls back to release-plz's notes. */
export const FALLBACK_REASONS = [
  "no-key",
  "no-prompt",
  "no-history",
  "history-unavailable",
  "unsafe-input",
  "input-too-large",
  "provider-error",
  "timeout",
  "response-too-large",
  "unusable-response",
] as const;
export type FallbackReason = (typeof FALLBACK_REASONS)[number];

export type Bump = "patch" | "minor" | "major";

export type PackageNotes =
  | { name: string; source: "ai"; notes: string; bump: Bump }
  | { name: string; source: "deterministic"; reason: FallbackReason };

export interface ReportCommit {
  oid: string;
  paths: string[];
}

export interface ReportPackage {
  name: string;
  manifest: string;
  changelog: string;
  from: string;
  to: string;
  boundaries: string[];
  commits: ReportCommit[];
}

/** A malformed input document: the step fails and no request is made. */
export class InputError extends Error {
  readonly location: string;

  constructor(location: string, message: string) {
    super(`${location}: ${message}`);
    this.location = location;
  }
}

// ---------------------------------------------------------------------------
// Strict document readers

function load(bytes: Uint8Array, where: string): JsonValue {
  const loaded = loadStrict(bytes);
  if (!loaded.ok) {
    const problem = loaded.problems[0]!;
    throw new InputError(`${where}${problem.location}`, `${problem.code}: ${problem.message}`);
  }
  return loaded.value;
}

function object(value: JsonValue | undefined, where: string, keys: readonly string[]): JsonObject {
  if (!isJsonObject(value)) throw new InputError(where, "expected an object");
  const actual = Object.keys(value).sort();
  const expected = [...keys].sort();
  if (actual.length !== expected.length || actual.some((key, index) => key !== expected[index])) {
    throw new InputError(where, `expected exactly the members ${expected.join(", ")}`);
  }
  return value;
}

function text(value: JsonValue | undefined, where: string): string {
  if (typeof value !== "string" || value === "") throw new InputError(where, "expected a nonempty string");
  return value;
}

function integer(value: JsonValue | undefined, where: string): number {
  if (!isJsonNumber(value) || !value.integer) throw new InputError(where, "expected an integer");
  const parsed = Number(value.lexeme);
  if (!Number.isSafeInteger(parsed) || parsed < 0) throw new InputError(where, "expected a non-negative integer");
  return parsed;
}

function list(value: JsonValue | undefined, where: string): JsonValue[] {
  if (!Array.isArray(value)) throw new InputError(where, "expected an array");
  return value;
}

const OID = /^[0-9a-f]{40}$/;
const SEMVER = /^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;

function oid(value: JsonValue | undefined, where: string): string {
  const found = text(value, where);
  if (!OID.test(found)) throw new InputError(where, "expected a full lower-case commit ID");
  return found;
}

/** A repository-relative literal path; `.` is the whole tree. */
function literalPath(value: JsonValue | undefined, where: string): string {
  const found = text(value, where);
  if (found === ".") return found;
  if (found.split("/").some((part) => part === "" || part === "." || part === "..") || /[\\:\0\n\r]/.test(found)) {
    throw new InputError(where, `invalid repository path ${JSON.stringify(found)}`);
  }
  return found;
}

function sortedDistinct(names: string[], where: string): void {
  for (let index = 1; index < names.length; index++) {
    if (!(names[index - 1]! < names[index]!)) throw new InputError(where, "package names must be sorted and distinct");
  }
}

/** The release-plz `--release-draft-report` document. */
export function parseReport(bytes: Uint8Array, where = "report"): ReportPackage[] {
  const root = object(load(bytes, where), where, ["schema_version", "packages"]);
  if (integer(memberOf(root, "schema_version"), `${where}/schema_version`) !== 1) {
    throw new InputError(`${where}/schema_version`, "unsupported version");
  }
  const packages = list(memberOf(root, "packages"), `${where}/packages`).map((item, index) => {
    const here = `${where}/packages/${index}`;
    const entry = object(item, here, ["name", "manifest", "changelog", "from", "to", "boundaries", "commits"]);
    const version = (key: string): string => {
      const found = text(memberOf(entry, key), `${here}/${key}`);
      if (!SEMVER.test(found)) throw new InputError(`${here}/${key}`, "expected a SemVer version");
      return found;
    };
    return {
      name: text(memberOf(entry, "name"), `${here}/name`),
      manifest: literalPath(memberOf(entry, "manifest"), `${here}/manifest`),
      changelog: literalPath(memberOf(entry, "changelog"), `${here}/changelog`),
      from: version("from"),
      to: version("to"),
      boundaries: list(memberOf(entry, "boundaries"), `${here}/boundaries`).map((value, at) =>
        oid(value, `${here}/boundaries/${at}`),
      ),
      commits: list(memberOf(entry, "commits"), `${here}/commits`).map((value, at) => {
        const location = `${here}/commits/${at}`;
        const commit = object(value, location, ["oid", "paths"]);
        const paths = list(memberOf(commit, "paths"), `${location}/paths`).map((path, step) =>
          literalPath(path, `${location}/paths/${step}`),
        );
        if (paths.length === 0) throw new InputError(`${location}/paths`, "expected at least one path");
        return { oid: oid(memberOf(commit, "oid"), `${location}/oid`), paths };
      }),
    };
  });
  sortedDistinct(
    packages.map((entry) => entry.name),
    `${where}/packages`,
  );
  return packages;
}

// ---------------------------------------------------------------------------
// Committed input

/**
 * Git with no user, system, or worktree configuration, no prompts, and an
 * environment holding only what Git needs; the provider key never reaches it.
 */
export function gitEnvironment(): NodeJS.ProcessEnv {
  const env: NodeJS.ProcessEnv = {
    GIT_CONFIG_NOSYSTEM: "1",
    // Not `os.devNull`: on Windows that is `\\.\nul`, which Git cannot open
    // as a configuration file ("unable to access"); Git for Windows accepts `NUL`.
    GIT_CONFIG_GLOBAL: process.platform === "win32" ? "NUL" : "/dev/null",
    GIT_TERMINAL_PROMPT: "0",
    GIT_NO_REPLACE_OBJECTS: "1",
    LC_ALL: "C",
  };
  for (const key of ["PATH", "Path", "SYSTEMROOT", "SystemRoot", "TEMP", "TMP", "HOME"]) {
    if (process.env[key] !== undefined) env[key] = process.env[key];
  }
  return env;
}

function git(repo: string, args: string[]): { status: number; stdout: Buffer } {
  const result = spawnSync("git", ["-C", repo, ...args], {
    env: gitEnvironment(),
    maxBuffer: INPUT_LIMIT * 4,
    stdio: ["ignore", "pipe", "ignore"],
  });
  return { status: result.status ?? -1, stdout: result.stdout ?? Buffer.alloc(0) };
}

const PRIVATE_KEY = /-----BEGIN [A-Z ]*PRIVATE KEY-----/;
const PROVIDER_TOKEN =
  /(?:\bgh[pousr]_|\bgithub_pat_|\bsk-(?:proj-|ant-)?|\bglpat-|\bxox[abprs]-|\bAIza)[A-Za-z0-9_-]{12,}|\b(?:AKIA|ASIA)[A-Z0-9]{16}\b/;
const BEARER = /\bBearer\s+[-._~+/A-Za-z0-9]{16,}/i;
const SECRET_NAME = String.raw`[\w.-]*(?:token|password|passwd|secret|api[_-]?key)[\w.-]*`;
/** A secret-named key given a quoted literal: `api_key = "…"`, `"password": "…"`. */
const QUOTED_ASSIGNMENT = new RegExp(String.raw`\b${SECRET_NAME}['"]?\s*[:=]\s*(['"])([^'"\r\n]+)\1`, "gi");
/** A whole configuration line assigning a bare value with a digit: `API_KEY=abc123…`. */
const BARE_ASSIGNMENT = new RegExp(
  String.raw`^[+\- ]?\s*(?:export\s+)?${SECRET_NAME}\s*[:=]\s*([A-Za-z0-9][-A-Za-z0-9_./+=@]{7,})\s*$`,
  "gim",
);
const PLACEHOLDER = /^(?:\$|<|\{\{|%|\*+$|x+$|\.\.\.)|^(?:changeme|example|dummy|placeholder|redacted|none|null|test|secret|password|token)$/i;
const SECRET_PATH =
  /(?:^|\/)(?:\.env(?:[.\w-]*)?|id_(?:rsa|dsa|ecdsa|ed25519)(?:\.pub)?|[^/]*(?:secret|credential)[^/]*|[^/]+\.(?:pem|p12|pfx|key|keystore|jks))$/i;

/** True when the text looks like it carries a credential. Applies to patches and messages alike. */
export function carriesSecret(input: string): boolean {
  if (PRIVATE_KEY.test(input) || PROVIDER_TOKEN.test(input) || BEARER.test(input)) return true;
  for (const match of input.matchAll(QUOTED_ASSIGNMENT)) {
    if (!PLACEHOLDER.test(match[2]!.trim())) return true;
  }
  for (const match of input.matchAll(BARE_ASSIGNMENT)) {
    const value = match[1]!;
    if (/[0-9]/.test(value) && !PLACEHOLDER.test(value)) return true;
  }
  return false;
}

/** True when a repository path names a file that usually holds credentials. */
export function secretPath(path: string): boolean {
  return SECRET_PATH.test(path);
}

const DIFF_PATH = /^(?:diff --git a\/(.*) b\/(.*)|rename (?:from|to) (.*)|(?:\+\+\+|---) [ab]\/(.*))$/;

export type InputResult = { ok: true; input: string } | { ok: false; reason: FallbackReason };

/**
 * The provider input for one package: its committed first-parent patches,
 * restricted to the report's package paths, with each full message. A root
 * commit is shown against the empty tree; binary bodies are never included.
 */
export function packageInput(repo: string, entry: ReportPackage, base: string): InputResult {
  if (entry.commits.length === 0) return { ok: false, reason: "no-history" };
  if (entry.commits.some((commit) => commit.paths.includes(".") || commit.paths.some(secretPath))) {
    return { ok: false, reason: "unsafe-input" };
  }
  // Only history H already contains is in scope. One walk proves it for every
  // commit: it fails on a missing object and lists any commit H lacks.
  const outside = git(repo, ["rev-list", ...entry.commits.map((commit) => `${commit.oid}^{commit}`), "--not", base, "--"]);
  if (outside.status !== 0 || outside.stdout.length !== 0) return { ok: false, reason: "history-unavailable" };
  const commits: { oid: string; change: string }[] = [];
  let size = 0;
  for (const commit of entry.commits) {
    const shown = git(repo, [
      "--literal-pathspecs",
      "show",
      "--first-parent",
      "--diff-merges=first-parent",
      "--format=%B",
      "--patch",
      "--no-ext-diff",
      "--no-textconv",
      "--no-color",
      commit.oid,
      "--",
      ...commit.paths,
    ]);
    if (shown.status !== 0) return { ok: false, reason: "history-unavailable" };
    size += shown.stdout.length;
    if (size > INPUT_LIMIT) return { ok: false, reason: "input-too-large" };
    let change: string;
    try {
      change = new TextDecoder("utf-8", { fatal: true }).decode(shown.stdout);
    } catch {
      return { ok: false, reason: "unsafe-input" };
    }
    if (change.includes("\0") || carriesSecret(change)) return { ok: false, reason: "unsafe-input" };
    for (const line of change.split("\n")) {
      const match = DIFF_PATH.exec(line);
      if (match && match.slice(1).some((path) => path !== undefined && secretPath(path))) {
        return { ok: false, reason: "unsafe-input" };
      }
    }
    commits.push({ oid: commit.oid, change });
  }
  const input = JSON.stringify({ package: entry.name, from: entry.from, to: entry.to, commits });
  if (Buffer.byteLength(input) > INPUT_LIMIT) return { ok: false, reason: "input-too-large" };
  return { ok: true, input };
}

// ---------------------------------------------------------------------------
// Provider

/** The subset of `fetch` the adapter uses, so tests can answer without a network. */
export type Transport = (url: string, init: RequestInit) => Promise<Response>;

export type ReplyResult = { ok: true; notes: string; bump: Bump } | { ok: false; reason: FallbackReason };

const HEADING = /^ {0,3}(?:#{1,2}(?!#)(?:[ \t]|$)|\[[^\]\n]+\]:|(?:=+|-+)[ \t]*$)/m;
const HTML = /<(?:\/?[A-Za-z]|!|\?)/;
const CONTROL = /[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]/;

/** Validate the provider's chat completion body, then its JSON message content. */
export function parseReply(bytes: Uint8Array): ReplyResult {
  const unusable = { ok: false, reason: "unusable-response" } as const;
  const document = loadStrict(bytes);
  if (!document.ok || !isJsonObject(document.value)) return unusable;
  const choices = memberOf(document.value, "choices");
  if (!Array.isArray(choices) || choices.length !== 1 || !isJsonObject(choices[0])) return unusable;
  const choice = choices[0];
  const message = memberOf(choice, "message");
  if (memberOf(choice, "finish_reason") !== "stop" || !isJsonObject(message)) return unusable;
  const content = memberOf(message, "content");
  if (typeof content !== "string") return unusable;
  const reply = loadStrict(new TextEncoder().encode(content));
  if (!reply.ok || !isJsonObject(reply.value)) return unusable;
  const keys = Object.keys(reply.value).sort();
  if (keys.length !== 2 || keys[0] !== "bump" || keys[1] !== "notes") return unusable;
  const notes = memberOf(reply.value, "notes");
  const bump = memberOf(reply.value, "bump");
  if (typeof notes !== "string" || (bump !== "patch" && bump !== "minor" && bump !== "major")) return unusable;
  const prose = notes.replace(/\r\n?/g, "\n").trim();
  if (prose === "" || CONTROL.test(prose) || HEADING.test(prose) || HTML.test(prose)) return unusable;
  return { ok: true, notes: prose, bump };
}

async function boundedBody(response: Response): Promise<Uint8Array | null> {
  if (response.body === null) return new Uint8Array();
  const reader = response.body.getReader();
  const parts: Uint8Array[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > RESPONSE_LIMIT) {
      await reader.cancel();
      return null;
    }
    parts.push(value);
  }
  return Buffer.concat(parts);
}

export interface RequestOptions {
  transport?: Transport;
  /** Test seam; production always uses `REQUEST_TIMEOUT_MS`. */
  timeoutMs?: number;
}

/** One non-streaming request with no tools, no redirect, no retry, and one deadline. */
export async function requestNotes(
  key: string,
  prompt: string,
  input: string,
  options: RequestOptions = {},
): Promise<ReplyResult> {
  const transport = options.transport ?? fetch;
  const signal = AbortSignal.timeout(options.timeoutMs ?? REQUEST_TIMEOUT_MS);
  try {
    const response = await transport(ENDPOINT, {
      method: "POST",
      redirect: "error",
      signal,
      headers: { Authorization: `Bearer ${key}`, "Content-Type": "application/json" },
      body: JSON.stringify({
        model: MODEL,
        stream: false,
        messages: [
          { role: "system", content: prompt },
          { role: "user", content: input },
        ],
      }),
    });
    if (!response.ok) {
      await response.body?.cancel();
      return { ok: false, reason: "provider-error" };
    }
    const body = await boundedBody(response);
    if (body === null) return { ok: false, reason: "response-too-large" };
    return parseReply(body);
  } catch {
    return { ok: false, reason: signal.aborted ? "timeout" : "provider-error" };
  }
}

export interface DraftOptions extends RequestOptions {
  key: string | undefined;
  /** The trusted prompt's bytes at H, or `undefined` when it is missing. */
  prompt: string | undefined;
}

/** Notes for every reported package, in report order; one package's failure never affects another. */
export async function draftNotes(
  repo: string,
  base: string,
  packages: ReportPackage[],
  options: DraftOptions,
): Promise<PackageNotes[]> {
  const results: PackageNotes[] = [];
  for (const entry of packages) {
    const fallback = (reason: FallbackReason): PackageNotes => ({ name: entry.name, source: "deterministic", reason });
    if (!options.key) {
      results.push(fallback("no-key"));
      continue;
    }
    if (!options.prompt || options.prompt.trim() === "") {
      results.push(fallback("no-prompt"));
      continue;
    }
    const input = packageInput(repo, entry, base);
    if (!input.ok) {
      results.push(fallback(input.reason));
      continue;
    }
    const reply = await requestNotes(options.key, options.prompt, input.input, options);
    results.push(reply.ok ? { name: entry.name, source: "ai", notes: reply.notes, bump: reply.bump } : fallback(reply.reason));
  }
  return results;
}

/** The trusted prompt, read from the committed tree at H rather than any worktree. */
export function trustedPrompt(repo: string, base: string): string | undefined {
  const shown = git(repo, ["cat-file", "blob", `${base}:${PROMPT_PATH}`]);
  if (shown.status !== 0) return undefined;
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(shown.stdout);
  } catch {
    return undefined;
  }
}

// ---------------------------------------------------------------------------
// Splice

export interface ContentPackage {
  name: string;
  changelog: string;
  bodyStart: number;
  bodyEnd: number;
}

/** The deterministic content document `release_path.py draft-content` wrote. */
export function parseContent(bytes: Uint8Array, where = "content"): { head: string; packages: ContentPackage[] } {
  const root = load(bytes, where);
  if (!isJsonObject(root)) throw new InputError(where, "expected an object");
  if (integer(memberOf(root, "schema_version"), `${where}/schema_version`) !== 1) {
    throw new InputError(`${where}/schema_version`, "unsupported version");
  }
  const head = oid(memberOf(root, "head"), `${where}/head`);
  const packages = list(memberOf(root, "packages"), `${where}/packages`).map((item, index) => {
    const here = `${where}/packages/${index}`;
    if (!isJsonObject(item)) throw new InputError(here, "expected an object");
    const section = memberOf(item, "section");
    if (!isJsonObject(section)) throw new InputError(`${here}/section`, "expected an object");
    const bodyStart = integer(memberOf(section, "body_start"), `${here}/section/body_start`);
    const bodyEnd = integer(memberOf(section, "body_end"), `${here}/section/body_end`);
    if (bodyEnd < bodyStart) throw new InputError(`${here}/section`, "body_end precedes body_start");
    return {
      name: text(memberOf(item, "name"), `${here}/name`),
      changelog: literalPath(memberOf(item, "changelog"), `${here}/changelog`),
      bodyStart,
      bodyEnd,
    };
  });
  sortedDistinct(
    packages.map((entry) => entry.name),
    `${where}/packages`,
  );
  return { head, packages };
}

/** The notes result document `draft` wrote. */
export function parseNotes(bytes: Uint8Array, where = "notes"): PackageNotes[] {
  const root = object(load(bytes, where), where, ["schema_version", "packages"]);
  if (integer(memberOf(root, "schema_version"), `${where}/schema_version`) !== 1) {
    throw new InputError(`${where}/schema_version`, "unsupported version");
  }
  const packages = list(memberOf(root, "packages"), `${where}/packages`).map((item, index): PackageNotes => {
    const here = `${where}/packages/${index}`;
    if (!isJsonObject(item)) throw new InputError(here, "expected an object");
    const source = memberOf(item, "source");
    if (source === "ai") {
      const entry = object(item, here, ["name", "source", "notes", "bump"]);
      const bump = memberOf(entry, "bump");
      if (bump !== "patch" && bump !== "minor" && bump !== "major") throw new InputError(`${here}/bump`, "unknown bump");
      return { name: text(memberOf(entry, "name"), `${here}/name`), source, notes: text(memberOf(entry, "notes"), `${here}/notes`), bump };
    }
    if (source === "deterministic") {
      const entry = object(item, here, ["name", "source", "reason"]);
      const reason = text(memberOf(entry, "reason"), `${here}/reason`);
      if (!(FALLBACK_REASONS as readonly string[]).includes(reason)) throw new InputError(`${here}/reason`, "unknown reason");
      return { name: text(memberOf(entry, "name"), `${here}/name`), source, reason: reason as FallbackReason };
    }
    throw new InputError(`${here}/source`, "expected ai or deterministic");
  });
  sortedDistinct(
    packages.map((entry) => entry.name),
    `${where}/packages`,
  );
  return packages;
}

/** Replace the section body `[start, end)` with the notes, keeping the heading and every other byte. */
export function splice(original: Uint8Array, start: number, end: number, notes: string): Uint8Array {
  if (!(0 <= start && start <= end && end <= original.length)) throw new RangeError("section span is outside the changelog");
  return Buffer.concat([original.subarray(0, start), Buffer.from(`\n${notes}\n\n`, "utf8"), original.subarray(end)]);
}

/**
 * Write every AI package's notes into its changelog in `repo`'s worktree,
 * starting from the committed bytes at the content's deterministic head.
 * Returns the names written.
 */
export function spliceNotes(repo: string, content: { head: string; packages: ContentPackage[] }, notes: PackageNotes[]): string[] {
  const byName = new Map(notes.map((entry) => [entry.name, entry]));
  const written: string[] = [];
  for (const entry of content.packages) {
    const drafted = byName.get(entry.name);
    if (drafted?.source !== "ai") continue;
    const blob = git(repo, ["cat-file", "blob", `${content.head}:${entry.changelog}`]);
    if (blob.status !== 0) throw new InputError(entry.changelog, "cannot read the committed changelog");
    writeFileSync(join(repo, ...entry.changelog.split("/")), splice(blob.stdout, entry.bodyStart, entry.bodyEnd, drafted.notes));
    written.push(entry.name);
  }
  return written;
}

// ---------------------------------------------------------------------------
// Command line

function flags(argv: string[], names: readonly string[]): Map<string, string> {
  const values = new Map<string, string>();
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index]!;
    const value = argv[index + 1];
    const name = flag.replace(/^--/, "");
    if (!flag.startsWith("--") || !names.includes(name) || value === undefined || values.has(name)) {
      throw new InputError("arguments", `unexpected or repeated argument ${JSON.stringify(flag)}`);
    }
    values.set(name, value);
  }
  for (const name of names) if (!values.has(name)) throw new InputError("arguments", `--${name} is required`);
  return values;
}

export async function main(argv: string[], env: NodeJS.ProcessEnv = process.env, options: RequestOptions = {}): Promise<number> {
  const [command, ...rest] = argv;
  try {
    if (command === "draft") {
      const args = flags(rest, ["repo", "base", "report", "output"]);
      const repo = args.get("repo")!;
      const base = args.get("base")!;
      if (!OID.test(base)) throw new InputError("--base", "expected a full lower-case commit ID");
      const packages = parseReport(readFileSync(args.get("report")!), "report");
      const results = await draftNotes(repo, base, packages, {
        ...options,
        key: env.ZAI_API_KEY,
        prompt: trustedPrompt(repo, base),
      });
      writeFileSync(args.get("output")!, `${JSON.stringify({ schema_version: 1, packages: results }, null, 2)}\n`);
      for (const result of results) {
        console.log(result.source === "ai" ? `${result.name}: drafted notes` : `${result.name}: release-plz notes (${result.reason})`);
      }
      return 0;
    }
    if (command === "splice") {
      const args = flags(rest, ["repo", "content", "notes"]);
      const content = parseContent(readFileSync(args.get("content")!), "content");
      const notes = parseNotes(readFileSync(args.get("notes")!), "notes");
      const written = spliceNotes(args.get("repo")!, content, notes);
      console.log(`spliced notes for ${written.length} package(s)${written.length ? `: ${written.join(", ")}` : ""}`);
      return 0;
    }
    throw new InputError("arguments", "expected the draft or splice command");
  } catch (error) {
    console.error(`release notes: ${error instanceof Error ? error.message : String(error)}`);
    return 2;
  }
}

// `import.meta.main` is newer than the Node 22 the action installs.
if (process.argv[1] !== undefined && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))) {
  process.exitCode = await main(process.argv.slice(2));
}
