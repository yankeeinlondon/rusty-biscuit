---
fail_fast: null
sequence:
  - name: ask
    wth: {}
    prompt: ./ask.md
    agent: claude
    owner: docs
  - name: checks
    group:
      fail_fast: false
      execution: parallel
      max_paralel: 2
      tasks:
        - { name: lïnt, shell: just lint, teardown: ./clean.md }
  - { name: ünï, shell: x, setup: y }
  - { name: shell-data, shell: x, wth: {}, promt: ./other.md }
  - { name: occupied, prompt: ./ask.md, with: {}, wth: {} }
  - { name: corrected, prompt: ./ask.md, with: {} }
  - name: closed
    group:
      tasks:
        - { name: shell-leg, shell: x, wth: {} }
  - name: template-prompt
    template: { prompt: ./ask.md }
    sequence:
      - name: prompt-default
        wth: {}
  - name: template-shell
    template: { shell: x }
    sequence:
      - name: shell-default
        promt: ./other.md
---
Body.
