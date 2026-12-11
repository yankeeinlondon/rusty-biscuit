---
failure:
    - when: "err.type == 'agent'"
      then:
          warn: "usage cap hit"
          proxy: "@prompts/feature-codex.md"
          no_error: true
      else:
          - warn: "{{ err.message }}"
---
# bundle in then
