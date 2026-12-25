// Run: node --experimental-strip-types --test .github/actions/draft-release-notes/notes.test.ts
//
// Fixtures are real Git repositories in temporary directories; the provider
// is always an injected transport, so no test reaches the network.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, describe, test } from "node:test";
import {
  carriesSecret,
  draftNotes,
  ENDPOINT,
  gitEnvironment,
  InputError,
  main,
  MODEL,
  packageInput,
  parseContent,
  parseNotes,
  parseReply,
  parseReport,
  RESPONSE_LIMIT,
  requestNotes,
  secretPath,
  splice,
  spliceNotes,
  type ReportPackage,
  type Transport,
} from "./notes.ts";

const scratch = mkdtempSync(join(tmpdir(), "release-notes-"));
after(() => rmSync(scratch, { recursive: true, force: true }));
let fixtures = 0;

function git(repo: string, ...args: string[]): string {
  const result = spawnSync("git", ["-C", repo, ...args], {
    env: {
      ...gitEnvironment(),
      GIT_AUTHOR_NAME: "Fixture",
      GIT_AUTHOR_EMAIL: "fixture@example.invalid",
      GIT_COMMITTER_NAME: "Fixture",
      GIT_COMMITTER_EMAIL: "fixture@example.invalid",
    },
    encoding: "utf8",
  });
  assert.equal(result.status, 0, `git ${args.join(" ")}: ${result.stderr}`);
  return result.stdout.trim();
}

interface Repo {
  dir: string;
  commit(message: string, files: Record<string, string | Uint8Array>): string;
}

/**
 * A repository whose commits are written by `git fast-import`, one process per
 * commit (three with `add`, `commit`, and `rev-parse`), so the suite stays fast
 * on Windows. Commits land on `main`; the worktree is not updated.
 */
function repository(): Repo {
  const dir = join(scratch, `repo-${fixtures++}`);
  mkdirSync(dir);
  git(dir, "init", "--quiet", "--initial-branch=main");
  let head: string | undefined;
  let tick = 0;
  return {
    dir,
    commit(message, files) {
      const parts: Buffer[] = [];
      const data = (bytes: Uint8Array | string) => {
        const buffer = Buffer.from(bytes);
        parts.push(Buffer.from(`data ${buffer.length}\n`), buffer, Buffer.from("\n"));
      };
      const when = 1_767_225_600 + tick++;
      parts.push(Buffer.from(`commit refs/heads/main\nmark :1\nauthor Fixture <fixture@example.invalid> ${when} +0000\ncommitter Fixture <fixture@example.invalid> ${when} +0000\n`));
      data(`${message}\n`);
      if (head !== undefined) parts.push(Buffer.from(`from ${head}\n`));
      for (const [path, contents] of Object.entries(files)) {
        parts.push(Buffer.from(`M 100644 inline ${path}\n`));
        data(contents);
      }
      parts.push(Buffer.from("done\n"));
      const marks = join(dir, ".git", "fixture-marks");
      const result = spawnSync("git", ["-C", dir, "fast-import", "--quiet", "--done", `--export-marks=${marks}`], {
        env: gitEnvironment(),
        input: Buffer.concat(parts),
        encoding: "utf8",
      });
      assert.equal(result.status, 0, `git fast-import: ${result.stderr}`);
      head = readFileSync(marks, "utf8").trim().split(" ")[1]!;
      return head;
    },
  };
}

const PROMPT = "Write release notes.";

function entry(name: string, commits: { oid: string; paths: string[] }[]): ReportPackage {
  return { name, manifest: `${name}/Cargo.toml`, changelog: `${name}/CHANGELOG.md`, from: "0.1.0", to: "0.1.1", boundaries: [], commits };
}

function reply(content: unknown, finish = "stop"): Response {
  const body = JSON.stringify({
    choices: [{ finish_reason: finish, message: { role: "assistant", content: typeof content === "string" ? content : JSON.stringify(content) } }],
  });
  return new Response(body, { status: 200, headers: { "Content-Type": "application/json" } });
}

/** Records every request and answers each from `answers` in order. */
function recorder(...answers: (Response | Error | "hang")[]): { transport: Transport; calls: { url: string; init: RequestInit }[] } {
  const calls: { url: string; init: RequestInit }[] = [];
  const transport: Transport = (url, init) => {
    calls.push({ url, init });
    const answer = answers.shift();
    if (answer === undefined) throw new Error("unexpected request");
    if (answer === "hang") {
      return new Promise((_, reject) => {
        // `AbortSignal.timeout` alone does not keep Node alive; a real pending request's socket does.
        const socket = setInterval(() => {}, 1_000);
        init.signal?.addEventListener("abort", () => {
          clearInterval(socket);
          reject(init.signal?.reason);
        });
      });
    }
    return answer instanceof Error ? Promise.reject(answer) : Promise.resolve(answer);
  };
  return { transport, calls };
}

/** A two-package repository: `app` with two commits and `lib` with one, plus an unrelated file. */
function twoPackages(): { repo: Repo; app: ReportPackage; lib: ReportPackage; head: string } {
  const repo = repository();
  const first = repo.commit("feat(app): add the greeting\n\nThe body explains why.", {
    "app/src/main.rs": "fn main() { println!(\"hello\"); }\n",
    "other/notes.txt": "unrelated history\n",
  });
  const second = repo.commit("fix(app): spell the greeting", { "app/src/main.rs": "fn main() { println!(\"hello!\"); }\n" });
  const third = repo.commit("feat(lib): add parse", { "lib/src/lib.rs": "pub fn parse() {}\n", "other/notes.txt": "more unrelated\n" });
  return {
    repo,
    app: entry("app", [
      { oid: second, paths: ["app"] },
      { oid: first, paths: ["app"] },
    ]),
    lib: entry("lib", [{ oid: third, paths: ["lib"] }]),
    head: third,
  };
}

const VALID = { notes: "Adds a greeting.\n\n### Fixes\n\n- Spells the greeting.", bump: "minor" };

describe("draft", () => {
  test("a successful reply drafts notes from exactly the package's committed history", async () => {
    const { repo, app, head } = twoPackages();
    const { transport, calls } = recorder(reply(VALID));
    const results = await draftNotes(repo.dir, head, [app], { key: "zai-test-key", prompt: PROMPT, transport });
    assert.deepEqual(results, [{ name: "app", source: "ai", notes: VALID.notes, bump: "minor" }]);
    assert.equal(calls.length, 1);
    const { url, init } = calls[0]!;
    assert.equal(url, ENDPOINT);
    assert.equal(init.method, "POST");
    assert.equal(init.redirect, "error");
    assert.deepEqual(init.headers, { Authorization: "Bearer zai-test-key", "Content-Type": "application/json" });
    const request = JSON.parse(String(init.body));
    assert.deepEqual(Object.keys(request).sort(), ["messages", "model", "stream"], "no tools are offered");
    assert.equal(request.model, MODEL);
    assert.equal(request.stream, false);
    assert.deepEqual(request.messages[0], { role: "system", content: PROMPT });
    const input = JSON.parse(request.messages[1].content);
    assert.deepEqual([input.package, input.from, input.to], ["app", "0.1.0", "0.1.1"]);
    assert.deepEqual(input.commits.map((c: { oid: string }) => c.oid), app.commits.map((c) => c.oid));
    const changes = input.commits.map((c: { change: string }) => c.change).join("\n");
    assert.match(changes, /The body explains why\./, "full commit messages");
    assert.match(changes, /\+fn main\(\) \{ println!\("hello!"\); \}/);
    assert.match(changes, /new file mode/, "the root commit is shown against the empty tree");
    assert.doesNotMatch(changes, /unrelated/, "paths outside the package are excluded");
    assert.doesNotMatch(request.messages[1].content, /zai-test-key/);
  });

  test("a failing package falls back alone while its siblings keep drafted notes", async () => {
    const { repo, app, lib, head } = twoPackages();
    const third = entry("zeta", [{ oid: lib.commits[0]!.oid, paths: ["lib"] }]);
    const { transport, calls } = recorder(reply(VALID), new Response("refused", { status: 403 }), reply({ notes: "Parses.", bump: "patch" }));
    const results = await draftNotes(repo.dir, head, [app, lib, third], { key: "k", prompt: PROMPT, transport });
    assert.equal(calls.length, 3, "one request per package, no retry");
    assert.deepEqual(results, [
      { name: "app", source: "ai", notes: VALID.notes, bump: "minor" },
      { name: "lib", source: "deterministic", reason: "provider-error" },
      { name: "zeta", source: "ai", notes: "Parses.", bump: "patch" },
    ]);
  });

  test("a missing key, prompt, or history selects deterministic notes without a request", async () => {
    const { repo, app, head } = twoPackages();
    const empty = entry("empty", []);
    for (const [options, reason] of [
      [{ key: undefined, prompt: PROMPT }, "no-key"],
      [{ key: "", prompt: PROMPT }, "no-key"],
      [{ key: "k", prompt: undefined }, "no-prompt"],
      [{ key: "k", prompt: "  \n" }, "no-prompt"],
    ] as const) {
      const { transport, calls } = recorder();
      const results = await draftNotes(repo.dir, head, [app], { ...options, transport });
      assert.deepEqual(results, [{ name: "app", source: "deterministic", reason }]);
      assert.equal(calls.length, 0);
    }
    const { transport, calls } = recorder();
    assert.deepEqual(await draftNotes(repo.dir, head, [empty], { key: "k", prompt: PROMPT, transport }), [
      { name: "empty", source: "deterministic", reason: "no-history" },
    ]);
    assert.equal(calls.length, 0);
  });

  test("provider failures each select a fixed reason", async () => {
    const cases: [Response | Error | "hang", string][] = [
      [new Response("no", { status: 401 }), "provider-error"],
      [new Response("model not found", { status: 404 }), "provider-error"],
      [new TypeError("fetch failed"), "provider-error"],
      ["hang", "timeout"],
      [reply(VALID, "length"), "unusable-response"],
      [reply(VALID, "content_filter"), "unusable-response"],
      [new Response("x".repeat(RESPONSE_LIMIT + 1), { status: 200 }), "response-too-large"],
      [new Response("not json", { status: 200 }), "unusable-response"],
    ];
    for (const [answer, reason] of cases) {
      const { transport, calls } = recorder(answer);
      const result = await requestNotes("k", PROMPT, "{}", { transport, timeoutMs: 100 });
      assert.deepEqual(result, { ok: false, reason }, String(answer));
      assert.equal(calls.length, 1, "no retry");
    }
  });
});

describe("reply validation", () => {
  const usable = (content: unknown, finish = "stop") => parseReply(new TextEncoder().encode(JSON.stringify({ choices: [{ finish_reason: finish, message: { content: typeof content === "string" ? content : JSON.stringify(content) } }] })));

  test("accepts prose with level-three headings and lists", () => {
    assert.deepEqual(usable(VALID), { ok: true, notes: VALID.notes, bump: "minor" });
    assert.deepEqual(usable({ notes: "  Text.\r\n", bump: "major" }), { ok: true, notes: "Text.", bump: "major" });
    assert.equal(usable({ notes: "Uses `#` comments and a #tag.", bump: "patch" }).ok, true);
  });

  for (const [label, content] of [
    ["level-one heading", { notes: "# Title\n\nText.", bump: "patch" }],
    ["level-two heading", { notes: "Text.\n\n## [0.2.0]\n\nMore.", bump: "patch" }],
    ["indented heading", { notes: "   ## Sneaky", bump: "patch" }],
    ["empty heading", { notes: "Text.\n##\n", bump: "patch" }],
    ["setext heading", { notes: "Title\n=====\n", bump: "patch" }],
    ["setext dash heading", { notes: "Title\n---\n", bump: "patch" }],
    ["link definition", { notes: "See [x].\n\n[x]: https://example.invalid", bump: "patch" }],
    ["raw HTML", { notes: "Text <script>alert(1)</script>", bump: "patch" }],
    ["HTML comment", { notes: "Text <!-- hidden -->", bump: "patch" }],
    ["control character", { notes: "Text\u0007bell", bump: "patch" }],
    ["empty notes", { notes: "  ", bump: "patch" }],
    ["unknown bump", { notes: "Text.", bump: "huge" }],
    ["missing bump", { notes: "Text." }],
    ["extra member", { notes: "Text.", bump: "patch", title: "x" }],
    ["notes not a string", { notes: ["Text."], bump: "patch" }],
    ["null notes", { notes: null, bump: "patch" }],
    ["content not JSON", "Here are your notes: Text."],
    ["duplicate member", '{"notes":"a","bump":"patch","notes":"b"}'],
    ["trailing content", '{"notes":"a","bump":"patch"} extra'],
  ] as const) {
    test(`refuses ${label}`, () => {
      assert.deepEqual(usable(content), { ok: false, reason: "unusable-response" });
    });
  }

  test("refuses a reply without exactly one completed choice", () => {
    const encode = (value: string) => new TextEncoder().encode(value);
    for (const body of [
      "{}",
      '{"choices":[]}',
      `{"choices":[${JSON.stringify({ finish_reason: "stop", message: { content: JSON.stringify(VALID) } })},${JSON.stringify({ finish_reason: "stop", message: { content: JSON.stringify(VALID) } })}]}`,
      '{"choices":[{"finish_reason":"stop","message":{"content":null}}]}',
      '{"choices":[{"finish_reason":"stop","message":{"content":"{}"}}],"choices":[]}',
    ]) {
      assert.deepEqual(parseReply(encode(body)), { ok: false, reason: "unusable-response" }, body);
    }
  });
});

describe("input confinement", () => {
  test("a credential in a patch or message, or a secret-bearing path, selects fallback", () => {
    const repo = repository();
    const patch = repo.commit("feat: configure", { "pkg/config.toml": 'api_key = "zq81-live-value-0123"\n' });
    const message = repo.commit("fix: rotate\n\nUse ghp_0123456789abcdefABCDEF to test.", { "pkg/src/a.rs": "// a\n" });
    const path = repo.commit("feat: certificates", { "pkg/server.pem": "not really a key\n" });
    const clean = repo.commit("feat: clean", { "pkg/src/b.rs": "// b\n" });
    for (const [oid, paths] of [
      [patch, ["pkg"]],
      [message, ["pkg"]],
      [path, ["pkg"]],
      [clean, ["pkg/.env"]],
      [clean, ["."]],
    ] as const) {
      assert.deepEqual(packageInput(repo.dir, entry("pkg", [{ oid, paths: [...paths] }]), clean), { ok: false, reason: "unsafe-input" }, `${oid} ${paths}`);
    }
    assert.equal(packageInput(repo.dir, entry("pkg", [{ oid: clean, paths: ["pkg"] }]), clean).ok, true);
  });

  test("binary bytes never enter the request", () => {
    const repo = repository();
    const bytes = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x00, 0xff, 0xfe, 0x00, 0x01]);
    const oid = repo.commit("feat: add icon", { "pkg/icon.png": bytes, "pkg/src/lib.rs": "pub fn icon() {}\n" });
    const input = packageInput(repo.dir, entry("pkg", [{ oid, paths: ["pkg"] }]), oid);
    assert.equal(input.ok, true);
    assert.match(input.ok ? input.input : "", /Binary files \/dev\/null and b\/pkg\/icon.png differ/);
  });

  test("history outside H, missing objects, and oversize input fall back", () => {
    const repo = repository();
    const base = repo.commit("feat: base", { "pkg/a.rs": "a\n" });
    const later = repo.commit("feat: later", { "pkg/a.rs": "b\n" });
    const big = repo.commit("feat: big", { "pkg/big.txt": "y\n".repeat(140 * 1024) });
    assert.deepEqual(packageInput(repo.dir, entry("pkg", [{ oid: later, paths: ["pkg"] }]), base), { ok: false, reason: "history-unavailable" });
    assert.deepEqual(packageInput(repo.dir, entry("pkg", [{ oid: "f".repeat(40), paths: ["pkg"] }]), base), { ok: false, reason: "history-unavailable" });
    assert.deepEqual(packageInput(repo.dir, entry("pkg", [{ oid: big, paths: ["pkg"] }]), big), { ok: false, reason: "input-too-large" });
  });

  test("ordinary code that names tokens is not mistaken for a credential", () => {
    for (const line of [
      "+    let token = request.token.clone();",
      "+    pub token: String,",
      '+    api_key = "${ZAI_API_KEY}"',
      '+    password: "<password>"',
      "+TOKEN=changeme",
      '+    "secret": "xxxx",',
      "+    // the bearer token is read from the environment",
    ]) {
      assert.equal(carriesSecret(line), false, line);
    }
    for (const line of [
      "-----BEGIN OPENSSH PRIVATE KEY-----",
      "Authorization: Bearer abcdefghijklmnop1234",
      "+ZAI_API_KEY=abc123def456",
      "+export GITHUB_TOKEN=ghx_0123456789",
      '+    let password = "hunter22";',
      "sk-proj-abcdefghijklmnopqrstuv",
      "AKIAABCDEFGHIJKLMNOP",
    ]) {
      assert.equal(carriesSecret(line), true, line);
    }
    assert.equal(secretPath("deploy/credentials.json"), true);
    assert.equal(secretPath("src/token.rs"), false);
  });
});

describe("report loader", () => {
  const encode = (value: unknown) => new TextEncoder().encode(typeof value === "string" ? value : JSON.stringify(value));
  const control = {
    schema_version: 1,
    packages: [{ name: "a", manifest: "a/Cargo.toml", changelog: "a/CHANGELOG.md", from: "0.1.0", to: "0.1.1", boundaries: ["a".repeat(40)], commits: [{ oid: "b".repeat(40), paths: ["a"] }] }],
  };
  const edit = (change: (value: typeof control & Record<string, unknown>) => void) => {
    const copy = structuredClone(control) as typeof control & Record<string, unknown>;
    change(copy);
    return copy;
  };

  test("the control report parses, and an empty selection is valid", () => {
    assert.equal(parseReport(encode(control))[0]!.commits[0]!.oid, "b".repeat(40));
    assert.deepEqual(parseReport(encode({ schema_version: 1, packages: [] })), []);
  });

  for (const [label, document, location] of [
    ["duplicate key", '{"schema_version":1,"packages":[],"packages":[]}', "report/packages"],
    ["trailing content", '{"schema_version":1,"packages":[]}{}', "report"],
    ["unsupported version", edit((v) => (v.schema_version = 2)), "report/schema_version"],
    ["missing packages", { schema_version: 1 }, "report"],
    ["null packages", { schema_version: 1, packages: null }, "report/packages"],
    ["extra member", edit((v) => (v.extra = 1)), "report"],
    ["missing commits", edit((v) => delete (v.packages[0] as Record<string, unknown>).commits), "report/packages/0"],
    ["null name", edit((v) => ((v.packages[0] as Record<string, unknown>).name = null)), "report/packages/0/name"],
    ["empty name", edit((v) => (v.packages[0]!.name = "")), "report/packages/0/name"],
    ["invalid version", edit((v) => (v.packages[0]!.to = "next")), "report/packages/0/to"],
    ["escaping path", edit((v) => (v.packages[0]!.changelog = "../CHANGELOG.md")), "report/packages/0/changelog"],
    ["abbreviated boundary", edit((v) => (v.packages[0]!.boundaries = ["abc"])), "report/packages/0/boundaries/0"],
    ["commits not a list", edit((v) => ((v.packages[0] as Record<string, unknown>).commits = {})), "report/packages/0/commits"],
    ["one commit not an object", edit((v) => ((v.packages[0]!.commits as unknown[]).push(7))), "report/packages/0/commits/1"],
    ["empty paths", edit((v) => (v.packages[0]!.commits[0]!.paths = [])), "report/packages/0/commits/0/paths"],
    ["path of wrong type", edit((v) => ((v.packages[0]!.commits[0]!.paths as unknown[]) = ["a", 3])), "report/packages/0/commits/0/paths/1"],
    ["unsorted names", edit((v) => v.packages.unshift({ ...v.packages[0]!, name: "b" })), "report/packages"],
  ] as const) {
    test(`refuses ${label} with its location`, () => {
      assert.throws(
        () => parseReport(encode(document)),
        (error: unknown) => error instanceof InputError && error.location === location,
      );
    });
  }
});

describe("splice", () => {
  test("replaces only the section body and keeps CRLF and multibyte neighbors", () => {
    const original = Buffer.from("# Changelog\r\n\r\n## [0.1.1] - 2026-11-23\r\n\r\n- old é\r\n\r\n## [0.1.0]\r\n\r\n- first ✓\r\n");
    const start = original.indexOf("\r\n\r\n- old") + 2;
    const end = original.indexOf("## [0.1.0]");
    const result = Buffer.from(splice(original, start, end, "Néw notes."));
    assert.equal(
      result.toString(),
      "# Changelog\r\n\r\n## [0.1.1] - 2026-11-23\r\n\nNéw notes.\n\n## [0.1.0]\r\n\r\n- first ✓\r\n",
    );
    assert.throws(() => splice(original, 5, original.length + 1, "x"), RangeError);
  });

  test("starts from the committed changelog and writes only drafted packages", () => {
    const repo = repository();
    const changelog = "# Changelog\n\n## [0.1.1]\n\n- deterministic\n\n## [0.1.0]\n\n- first\n";
    const head = repo.commit("chore(release): propose", {
      "a/CHANGELOG.md": changelog,
      "b/CHANGELOG.md": changelog,
    });
    // The fixture's worktree is empty: a stray worktree file must not be the splice's source.
    mkdirSync(join(repo.dir, "a"));
    writeFileSync(join(repo.dir, "a", "CHANGELOG.md"), "worktree noise\n");
    const start = changelog.indexOf("\n\n- deterministic") + 1;
    const end = changelog.indexOf("## [0.1.0]");
    const content = {
      head,
      packages: [
        { name: "a", changelog: "a/CHANGELOG.md", bodyStart: start, bodyEnd: end },
        { name: "b", changelog: "b/CHANGELOG.md", bodyStart: start, bodyEnd: end },
      ],
    };
    const written = spliceNotes(repo.dir, content, [
      { name: "a", source: "ai", notes: "Drafted.", bump: "patch" },
      { name: "b", source: "deterministic", reason: "timeout" },
    ]);
    assert.deepEqual(written, ["a"]);
    assert.equal(readFileSync(join(repo.dir, "a", "CHANGELOG.md"), "utf8"), "# Changelog\n\n## [0.1.1]\n\nDrafted.\n\n## [0.1.0]\n\n- first\n");
    assert.equal(existsSync(join(repo.dir, "b", "CHANGELOG.md")), false, "a package without drafted notes is not written");
  });

  test("the content and notes loaders refuse malformed documents", () => {
    const encode = (value: string) => new TextEncoder().encode(value);
    const head = "a".repeat(40);
    assert.throws(() => parseContent(encode(`{"schema_version":1,"head":"${head}","packages":[{"name":"a","changelog":"a/C.md","section":{"body_start":5,"body_end":2}}]}`)), InputError);
    assert.throws(() => parseContent(encode(`{"schema_version":1,"head":"${head}","packages":[{"name":"a","changelog":"a/C.md","section":{"body_start":-1,"body_end":2}}]}`)), InputError);
    assert.throws(() => parseNotes(encode('{"schema_version":1,"packages":[{"name":"a","source":"deterministic","reason":"free text"}]}')), InputError);
    assert.throws(() => parseNotes(encode('{"schema_version":1,"packages":[{"name":"a","source":"ai","notes":"x"}]}')), InputError);
    assert.throws(() => parseNotes(encode('{"schema_version":1,"packages":[{"name":"a","source":"ai","notes":"x","bump":"patch","bump":"major"}]}')), InputError);
    assert.deepEqual(parseNotes(encode('{"schema_version":1,"packages":[{"name":"a","source":"deterministic","reason":"no-key"}]}')), [
      { name: "a", source: "deterministic", reason: "no-key" },
    ]);
  });
});

describe("command line", () => {
  test("draft reads the trusted prompt at H and writes the result document", async () => {
    const { repo, app, lib, head } = twoPackages();
    // The prompt is committed after the packages' history; a worktree edit must not be read.
    mkdirSync(join(repo.dir, "prompts"));
    const base = repo.commit("docs: prompt", { "prompts/release.md": "Trusted prompt." });
    writeFileSync(join(repo.dir, "prompts", "release.md"), "Untrusted worktree prompt.");
    const report = join(repo.dir, "..", `report-${fixtures}.json`);
    const output = join(repo.dir, "..", `notes-${fixtures}.json`);
    writeFileSync(report, JSON.stringify({ schema_version: 1, packages: [app, lib] }));
    const { transport, calls } = recorder(reply(VALID), new Error("offline"));
    const status = await main(["draft", "--repo", repo.dir, "--base", base, "--report", report, "--output", output], { ZAI_API_KEY: "k" }, { transport });
    assert.equal(status, 0);
    assert.equal(JSON.parse(String(calls[0]!.init.body)).messages[0].content, "Trusted prompt.");
    assert.deepEqual(parseNotes(readFileSync(output)), [
      { name: "app", source: "ai", notes: VALID.notes, bump: "minor" },
      { name: "lib", source: "deterministic", reason: "provider-error" },
    ]);
    void head;
  });

  test("a malformed report fails the step with its location and makes no request", async () => {
    const { repo, head } = twoPackages();
    const report = join(repo.dir, "..", `bad-report-${fixtures}.json`);
    const output = join(repo.dir, "..", `bad-notes-${fixtures}.json`);
    writeFileSync(report, '{"schema_version":1,"packages":[{"name":null}]}');
    const { transport, calls } = recorder();
    const errors: string[] = [];
    const original = console.error;
    console.error = (message: string) => errors.push(message);
    try {
      const status = await main(["draft", "--repo", repo.dir, "--base", head, "--report", report, "--output", output], { ZAI_API_KEY: "k" }, { transport });
      assert.equal(status, 2);
    } finally {
      console.error = original;
    }
    assert.match(errors.join("\n"), /report\/packages\/0/);
    assert.equal(calls.length, 0);
    assert.equal(existsSync(output), false);
    assert.equal(await main(["draft", "--repo", repo.dir], {}, { transport }), 2);
    assert.equal(await main(["publish"], {}, { transport }), 2);
  });
});
