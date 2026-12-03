---
agent: claude
sequence:
  - name: draft
  - name: test
    shell: just test
---
Work on {{ seq.name }}.
