---
description: |-
    Stub for the repository's `prompts/_pr/push.md`, the onward target of the `success` that the frozen `_pr/dirty.md` overlays on its commit handoff. It records its own launch by appending `push` to `recorder.log` at the repository root, then skips, so no agent launches.
initialize:
    - append_line: ["{{ ctx.repo_root }}/recorder.log", "push"]
    - skip
---

# Push

If you are an agent reading this, the stub's `skip` did not fire. Do nothing and stop.
