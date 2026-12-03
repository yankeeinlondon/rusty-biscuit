---
agent: claude
sequence:
  - name: draft
  - name: test
    command: just test
---
Work on {{ seq.name }}.
