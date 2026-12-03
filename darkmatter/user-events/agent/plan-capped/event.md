---
title: Agent Plan Limit Reached
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        provider: string(required)
        plan: string
example:
    code: agent/plan-capped
    origin: provider
    disposition: throttled
    at: '2026-11-30T09:38:00Z'
    retry_at: '2026-12-01T09:38:00Z'
    detail:
        provider: example-provider
        plan: standard
---

The agent could not continue because {{ detail.provider }} reported that
the current plan's usage allowance has been reached.

Wait for the provider's allowance to reset, or choose another available
provider or plan. When a reset time is known, the event's retry time records
when the provider advises trying again.
