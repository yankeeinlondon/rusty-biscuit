// Opt-in test of the live internal prompt `prompts/release.md`. The prompt
// may be a draft, so CI and `just test` never run this; `just test-prompts`
// runs it and reports a failure without failing. The notes adapter's own
// behavior tests (`notes.test.ts`) use prompts committed to temporary Git
// fixtures and never read this file.
//
// Run: node --experimental-strip-types --test .github/actions/draft-release-notes/prompt.test.ts

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { PROMPT_PATH } from "./notes.ts";

test("the shipped prompt asks for the required sections and a JSON reply", () => {
  const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
  const prompt = readFileSync(join(root, PROMPT_PATH), "utf8");
  for (const required of [/functionality/i, /public interface/i, /migration/i, /fix/i, /`bump`/, /`notes`/, /quoted data/i]) {
    assert.match(prompt, required);
  }
});
