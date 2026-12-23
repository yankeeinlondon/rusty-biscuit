---
model: claude-model-one
initialize:
  - append_line: ["trace.log", "event initialize"]
start:
  - append_line: ["trace.log", "event start"]
success:
  - append_line: ["trace.log", "event success"]
blocked:
  - append_line: ["trace.log", "event blocked"]
  - append_line: ["trace.log", "err {{ err.code || 'uncoded: ' + err.message }}"]
failure:
  - append_line: ["trace.log", "event failure"]
  - append_line: ["trace.log", "err {{ err.code || 'uncoded: ' + err.message }}"]
  - append_line: ["failures.log", "{{ as_json([err.code, err.detail, err.message]) }}"]
  - set_frontmatter: ["resume-incompatible.md", "model", "claude-model-two"]
  - set_frontmatter: ["resume-incompatible.md", "interactive", true]
  - resume: "continue"
finalize:
  - append_line: ["trace.log", "event finalize"]
  - append_line: ["trace.log", "err {{ err ? (err.code || 'uncoded: ' + err.message) : 'none' }}"]
---
Hello
