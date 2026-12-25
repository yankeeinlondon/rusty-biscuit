# Schematic draft specifications

The [December 24 review](./review.md) describes 18 REST and five WebSocket
APIs at revision `58534ef5a`. The seven provider drafts cover all 23.
The five feature drafts cover shared capabilities in the review's priority
order. Each identifier below names a dated directory containing `spec.md`
in Schematic's fixes or features area.

## Provider fixes

| Review group | Draft | APIs |
| --- | --- | --- |
| [Repository hosts](./review.md#repository-hosts) | `2026-12-25-repository-hosts` | GitLab, Gitea, GitHub, Bitbucket |
| [Hosted models and benchmarks](./review.md#hosted-models-and-benchmarks) | `2026-12-25-hosted-models-and-benchmarks` | Anthropic, OpenAI, HuggingFaceHub, ArtificialAnalysisData, ArtificialAnalysisCritPt |
| [Local inference](./review.md#local-inference) | `2026-12-25-local-inference` | LmStudio, OllamaNative, OllamaOpenAI |
| [Speech](./review.md#speech) | `2026-12-25-speech` | ElevenLabs, ElevenLabsTTS |
| [Broker management](./review.md#broker-management) | `2026-12-25-broker-management` | EmqxBasic, EmqxBearer |
| [Devices](./review.md#devices) | `2026-12-25-devices` | Eversolo, SamsungSmartTv, SamsungSmartTvRemote |
| [Unfolded Circle](./review.md#unfolded-circle) | `2026-12-25-unfolded-circle` | UnfoldedCircleCoreRest, UnfoldedCircleCoreWs, UnfoldedCircleDockWs, UnfoldedCircleIntegrationWs |

## Shared features

The [authoring proposals](./review.md#what-to-change-in-schematic) use
provider examples to define acceptance. Each feature owns its reusable
behavior. Each provider draft owns the corresponding API and caller changes.
The `related` field supplies context. Only `depends-on` lists prerequisites.

| Priority | Draft | First evidence |
| --- | --- | --- |
| 1 | `2026-12-25-secrets-and-sessions` | Samsung redaction, Dock auth and a Core cookie session |
| 2 | `2026-12-25-contract-loss-reporting` | OpenAI import and overlay losses, LM Studio credential mapping |
| 3 | `2026-12-25-request-and-response-alternatives` | Chat enum naming, image edit uploads and Bitbucket file decoding |
| 4 | `2026-12-25-reusable-parameters` | ElevenLabs formats, GitHub recursion and forge page sizes |
| 5 | `2026-12-25-socket-and-stream-behavior` | Core groups, Samsung approval, Integration host requests, ElevenLabs frames and Ollama errors |

## Recommended run order

Start with `2026-12-25-repository-hosts` and follow each draft's
`next-spec` until the last draft, which omits that field. Each `depends-on`
list names the direct prerequisites for completing the full draft. An empty
list means the draft can start independently. The table uses step numbers
for those prerequisites.

| Step | Draft | Requires steps | Purpose |
| --- | --- | --- | --- |
| 1 | `2026-12-25-repository-hosts` | None | Correct forge query keys and pin ambiguous Bitbucket responses. |
| 2 | `2026-12-25-speech` | None | Correct the voice cursor and socket frames using the existing grammar. |
| 3 | `2026-12-25-secrets-and-sessions` | None | Protect socket credentials and provide scoped cookie storage. |
| 4 | `2026-12-25-broker-management` | None | Correct public login and publishing with existing REST capabilities. |
| 5 | `2026-12-25-unfolded-circle` | 3 | Use scoped sessions for Core and establish the single socket and driver exchanges. |
| 6 | `2026-12-25-contract-loss-reporting` | None | Record losses before restoring imported alternatives. |
| 7 | `2026-12-25-request-and-response-alternatives` | 1, 6 | Reuse the Bitbucket fixtures and verify recovery of missing OpenAI media in the report. |
| 8 | `2026-12-25-hosted-models-and-benchmarks` | 6, 7 | Check re-imports and restore chat streaming and image uploads. |
| 9 | `2026-12-25-reusable-parameters` | 1, 2 | Reuse the verified recursion, output format and paging contracts. |
| 10 | `2026-12-25-socket-and-stream-behavior` | 5 | Build host correlation and logical groups on the corrected Integration and Core exchanges. |
| 11 | `2026-12-25-local-inference` | 10 | Distinguish terminal Ollama error frames from premature closure. |
| 12 | `2026-12-25-devices` | 3, 10 | Use redacted parameters and the readiness callback for Samsung approval. |

Before launching an agent, `prompts/_implement/implement-plan.md` checks
each prerequisite for `implemented: true` across Schematic's active and
completed features and fixes. For example, step 5 waits for the session
support in step 3 even though they belong to different categories.

## Priorities within the drafts

1. **Correct silent failures and credential handling.** Start with GitLab
   and Gitea filters, the ElevenLabs cursor and frame aliases, public logins,
   Samsung token formatting and the single Core socket. Mark retired routes.
2. **Migrate breaking contracts one provider at a time.** Prioritize LM Studio,
   EMQX publishing, Hub trees, Ollama embedding usage and Artificial Analysis.
   Isolate required inputs, numeric paths and binary returns from success
   enums and typed failures. Pilot streaming on OpenAI `CreateResponse` and
   declared errors on `DeleteEval` separately before broadening defaults.
3. **Complete verified workflows.** Add pagers before expanding read coverage.
   Decide paid access, new credential delivery, alternative media and host
   requests separately. Keep speculative extensions conditional on the
   evidence named in each draft.

## Checks shared by the drafts

The review is static. Its counts of 539 generated REST requests, 503 OpenAPI
operations, 93 pagers and 10 AsyncAPI channels are starting measurements.
Reconcile changes with the affected workflows. A passing snapshot comparison
alone cannot establish that a provider accepts a request.

- Use the existing grammar first. Apply parameter constraints, model-level
  Schemars rules and strategy-owned page bounds at their respective layers.
  Declare every placeholder on a typed path. Keep optional authentication
  for private reads and reserve public overrides for credential suppression.
- Pin minimal, sanitized request and response examples with source version,
  failure or terminal case and intentional scope limits. Exercise generated
  methods against local mocks. Compare the method, encoded path, query,
  credentials, body, decoded result and number of exchanges.
- Regenerate whole module groups and inspect sibling outputs. Update affected
  policy, pagination and socket expectations, caller examples and current
  documentation. Compile downstream consumers, especially concrete error
  conversions. Each draft lists the relevant commands and fixtures.
