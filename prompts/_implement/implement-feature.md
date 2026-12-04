---
description: |-
    Implement a feature or fix one verified phase at a time. Pass its spec or
    plan file. The legacy orchestrator option uses the same phase driver.
$schema:
    - plan: file(required;eager;match(**/*plan*.md))
      orchestrator: boolean
      spec: file
      log: file
      commit-phase: boolean
      commit-message: string
    - spec: file(required;eager;match(**/*spec*.md))
      orchestrator: boolean
      plan: file
      log: file
      commit-phase: boolean
      commit-message: string
spec: "{{ plan && file_exists(dirname(absolute(plan)) + '/spec.md') ? dirname(absolute(plan)) + '/spec.md' : null }}"
plan: "{{ spec && file_exists(dirname(absolute(spec)) + '/plan.md') ? dirname(absolute(spec)) + '/plan.md' : null }}"
log: "{{ dirname(absolute(spec || plan)) + '/implementation-log.md' }}"
commit-phase: false
commit-message: ""
initialize:
    - proxy:
        target: ./implement-plan.md
        with:
            plan: "{{ plan }}"
            spec: "{{ spec }}"
            log: "{{ log }}"
            commit-phase: "{{ commit-phase }}"
            commit-message: "{{ commit-message }}"
---
The phase driver implements this plan.
