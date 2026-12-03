---
sequence: "@claudine/docs/research/_provider-tasks.yaml"
initialize:
    - set:
          research_prompt: "@claudine/docs/research/providers/system-prompt/_research.md"
default-values:
    agent: opencode
    model: kimi-for-coding/k2p7
---

# System Prompt Research Fleet

Runs the topic prompt once per roster entry. Each prompt owns its freshness
checks and success validation. An unhandled failure stops the sequence; rerun
the fleet after correcting it to skip research already confirmed as current.
