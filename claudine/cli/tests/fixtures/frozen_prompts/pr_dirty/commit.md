---
description: |-
    Stub for the repository's `prompts/commit.md`, the target of the frozen `_pr/dirty.md` handoff. It records its own launch by appending `commit` to `recorder.log` at the repository root, then skips, as the real prompt does when nothing is staged, so no agent launches.
$schema:
    message: string -> context the caller gives about the staged changes
initialize:
    - append_line: ["{{ ctx.repo_root }}/recorder.log", "commit"]
    - skip
---

# Commit Staged Files

If you are an agent reading this, the stub's `skip` did not fire. Do nothing and stop.
