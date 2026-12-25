---
file: "{{ctx.repo_root}}/claudine/docs/research/providers/agent-errors/{{seq.file}}"
# Transient explicit outcome report written by the deterministic gate (spec
# D10). Its frontmatter status is clean, findings, or gate_error; absence never
# means clean. Never committed (lives under `.findings/`).
findings: "{{ctx.repo_root}}/claudine/docs/research/providers/agent-errors/.findings/{{seq.slug}}.md"
# NOTE: `grant:` is not implemented yet. Run with `--yolo` so the provider can
# inspect local source repositories and error corpora when researching.
grant:
    read:
        - "{{seq.user_dir}}"
agent: opencode
model: kimi-for-coding/k2p7
update: "{{file_exists(file) && !markdown_body_empty(file)}}"
initialize:
    - when: "!file_exists(file) || !frontmatter(file, 'last_updated') || date_delta(frontmatter(file, 'last_updated'), ctx.today, '14d')"
      then:
          - message: "The provider **{{seq.name}}** needs to research its **error vocabulary**"
    - when: "file_exists(file) && frontmatter(file, 'last_updated') && !date_delta(frontmatter(file, 'last_updated'), ctx.today, '14d')"
      then:
          - stderr: "The provider **{{seq.name}}** has current **agent-errors** research; skipping."
          - skip
success:
    # 1. The step claimed success but never wrote the document. Resume the
    #    live session so it can satisfy the missing postcondition without
    #    discarding its research context.
    - when: "!file_exists(file) || frontmatter(file, 'last_updated') != ctx.today"
      then:
          - stderr: "The step reported success but <b>{{file}}</b> was not updated — <code>last_updated</code> is not {{ctx.today}}."
          - resume:
                message: "You reported success, but the **agent-errors** research document for **{{seq.name}}** was not saved at `{{file}}` with `last_updated: {{ctx.today}}`. Complete the requested research, save the document with today's date, and run `md schema validate '{{file}}'` before finishing."
                max_attempts: 2
    # 2. Deterministic gate (spec D10): seed preservation, needle hygiene,
    #    provenance coherence (including empirical capture fixtures),
    #    invented-seed, and motivating-class coverage.
    #    A persistence failure stops the stack so stale state cannot be
    #    consumed. Completed executions atomically replace the report.
    - shell:
          command: "claudine providers agent-errors check {{seq.slug}} --findings '{{findings}}'"
    # 3. A missing, invalid, or gate-error outcome is a failed gate, never a
    #    clean research result.
    - when: "!file_exists(findings)"
      then:
          - message: "deterministic gate produced no outcome report ({{seq.name}})"
          - error: "deterministic gate produced no outcome report"
    # 4. Research-document and schema failures belong to the live research
    #    session. Authoritative gate inputs do not.
    - when: "frontmatter(findings, 'status') == 'gate_error' && frontmatter(findings, 'error_scope') == 'research_document'"
      then:
          - warn: "The deterministic gate could not validate **{{seq.name}}**'s research document — resuming to correct it."
          - resume:
                message: "The **agent-errors** research document for **{{seq.name}}** could not be validated. Read the `gate_error` outcome at `{{findings}}`, correct only the provider-authored document at `{{file}}`, then save it and run `md schema validate '{{file}}'`. Do not alter the immutable seed or checker implementation."
                max_attempts: 2
    - when: "frontmatter(findings, 'status') == 'gate_error' && frontmatter(findings, 'error_scope') == 'gate_input'"
      then:
          - message: "deterministic gate input failed and requires maintainer intervention ({{seq.name}})"
          - error: "deterministic gate input failed"
    - when: "frontmatter(findings, 'status') == 'gate_error' && frontmatter(findings, 'error_scope') != 'research_document' && frontmatter(findings, 'error_scope') != 'gate_input'"
      then:
          - message: "deterministic gate produced an unknown error scope ({{seq.name}})"
          - error: "deterministic gate produced an unknown error scope"
    - when: "frontmatter(findings, 'status') != 'clean' && frontmatter(findings, 'status') != 'findings' && frontmatter(findings, 'status') != 'gate_error'"
      then:
          - message: "deterministic gate produced an unknown outcome status ({{seq.name}})"
          - error: "deterministic gate produced an unknown outcome status"
    # 5. When the gate reports findings, resume the SAME research session with
    #    them so the model corrects its own output with full context.
    #    All resume branches share one two-additional-turn run budget; on
    #    exhaustion dispatch falls through to finalize, where the durable
    #    outcome is required to be clean.
    - when: "frontmatter(findings, 'status') == 'findings'"
      then:
          - warn: "Deterministic checks flagged **{{seq.name}}**'s agent-errors research — resuming to correct it."
          - resume:
                message: "The **agent-errors** research for **{{seq.name}}** failed the deterministic gate. Read the outcome report at `{{findings}}` — its frontmatter lists each failed check (missing seed needle, non-lowercase needle, missing provenance data, invented `seed` provenance, or uncovered capacity/overload class). Fix every listed issue in `{{file}}` (re-add dropped seeds with `evidence: seed`, cite non-seed additions, attach a scrubbed `./_fixtures/...` file and capture notes to empirical rows, research or record-as-gap the capacity vocabulary), then re-save and re-run `md schema validate '{{file}}'`."
                max_attempts: 2
    # 6. Clean: the document is written and explicitly passed the gate.
    - when: "frontmatter(findings, 'status') == 'clean'"
      then:
          - info: "The **Agent Errors** research on **{{seq.name}}** passed the deterministic gate: {{ link(file) }}"
          - message: "🎉  the **Agent Errors** research on **{{seq.name}}** completed successfully"
failure:
    - warn: "The Agent Errors research on **{{seq.name}}** failed to complete! (err: {{ err.message }})"
    - message: "💥 the Agent Errors research on **{{seq.name}}** failed to complete!"
    - when: "err.type == 'session' && err.subtype == 'timed-out'"
      then:
          - warn: "The research session timed out — resuming it with its existing context."
          - resume:
                message: "The **agent-errors** research for **{{seq.name}}** timed out. Continue from the existing session, finish the research document at `{{file}}`, and run `md schema validate '{{file}}'` before finishing."
                max_attempts: 2
    - when: "err.disposition == 'transient'"
      then:
          - warn: "The research session hit a transient provider failure — retrying with backoff."
          - retry:
                max_attempts: 2
                backoff: exponential
                delay: "30s"
finalize:
    # Recovery re-enters before finalize, so this guard runs only after the
    # resume budget falls through or another terminal path completes.
    - when: "!file_exists(findings) || frontmatter(findings, 'status') != 'clean'"
      then:
          - message: "deterministic gate did not reach a clean outcome ({{seq.name}})"
          - error: "deterministic gate did not reach a clean outcome"
---
# Error Vocabulary Research on {{seq.name}}
