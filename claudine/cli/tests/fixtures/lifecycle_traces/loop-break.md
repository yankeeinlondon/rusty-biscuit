---
loop:
  until: "false"
  max: 3
initialize:
  - append_line: ["trace.log", "event initialize"]
start:
  - append_line: ["trace.log", "event start"]
  - append_line: ["trace.log", "state loop.count={{ loop.count }}"]
success:
  - append_line: ["trace.log", "event success"]
  - when: "loop.count == 2"
    then:
      - break
blocked:
  - append_line: ["trace.log", "event blocked"]
  - append_line: ["trace.log", "err {{ err.code || 'uncoded: ' + err.message }}"]
failure:
  - append_line: ["trace.log", "event failure"]
  - append_line: ["trace.log", "err {{ err.code || 'uncoded: ' + err.message }}"]
finalize:
  - append_line: ["trace.log", "event finalize"]
  - append_line: ["trace.log", "err {{ err ? (err.code || 'uncoded: ' + err.message) : 'none' }}"]
---
Hello
