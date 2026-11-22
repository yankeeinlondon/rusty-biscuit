---
spec: "/Volumes/coding/rusty-biscuit/fixes/2026-10-06-archive-guard-full-tree/spec.md"
plan: "/Volumes/coding/rusty-biscuit/fixes/2026-10-06-archive-guard-full-tree/plan.md"
implemented_by: "claude/opus"
started_phase: "1"
---

# Implementation Log for 2026-10-06-archive-guard-full-tree (3 phases)

## Phase 1

### Baseline found in the tree (2026-11-21)

The plan assumes the prerequisite delivered one resolved-plan generation 8
carrying the reporting arrays, so this fix would move 8 → 9. The tree differs:

- the planner writes **two** generations, both carrying `archive_guard`:
  version 8 (no reporting arrays) by default and while the activation is
  `legacy`/`refused`, and version 9 (`REPORTING_PLAN_SCHEMA_VERSION`, the
  reporting arrays) only under `--plan-generation 9`, which callers pass when
  the activation is `active`;
- every current reader admits {8, 9}; version 7 is admitted only on
  historical reads;
- the activation (`evidence_client::activation`) requires main's pin to
  advertise `resolved-plan` at the reporting generation before it activates.

Version 9 is therefore already taken. See `decisions_for_review` for the
generation mapping chosen.
