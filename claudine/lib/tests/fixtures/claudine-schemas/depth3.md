---
failure:
    - when: "(err.code == 'agent/rate-limited')"
      then:
          - retry: 3
      else:
          - when: "err.type == 'agent'"
            then:
                - when: "ctx.has_codex"
                  then:
                      - proxy: "@prompts/feature-codex.md"
                  else:
                      - warn: "no codex"
            else:
                - warn: "unrecoverable: {{ err.message }}"
---
# depth 3
