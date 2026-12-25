# Schematic API definition review

December 24, 2026 · Repository revision `58534ef5a`

**Fix requests that can silently return the wrong data first.** GitLab and Gitea send Rust field names as query keys. ElevenLabs sends the wrong voice cursor key. Three generated Unfolded Circle clients dial paths reserved for documentation groups. These problems can be corrected with the current grammar. Schedule typed failures and multiple success shapes separately because they change public return types.

[Repository hosts](#repository-hosts) · [Hosted models and benchmarks](#hosted-models-and-benchmarks) · [Local inference](#local-inference) · [Speech](#speech) · [Broker management](#broker-management) · [Devices](#devices) · [Unfolded Circle](#unfolded-circle) · [Authoring improvements](#what-to-change-in-schematic) · [Delivery order](#suggested-delivery-order-and-checks)

## Scope and evidence

The inventory is `schematic/definitions/src/registry/inventory.rs:123–148`. It registers 18 REST APIs and five WebSocket APIs. Each received a separate subagent review. I checked the findings against the definitions, the grammar in `schematic-define`, generated code and exports, and where available, pinned specifications, provider references and local consumers. Paths below start in `schematic/` unless they name another package area. Within each provider, file references are relative to its directory under `definitions/src/` unless otherwise indicated.

This is a static review. The counts describe committed output. There were no live provider calls, firmware trials or fresh generation runs. Provider coverage suggestions prioritize complete workflows. Only the pinned specifications provide a local baseline for comparing entire surfaces. **Fix** marks a contract or implementation problem, **extend** proposes additional coverage, **improve** recommends a refinement and **verify** identifies questions for a versioned spec or recorded exchange.

| Measurement | Result | Interpretation |
|---|---:|---|
| Generated REST requests | 539 | Count `EndpointSpec` implementations by `type Api` under `schema/src`. The 36 common EMQX routes count once per client. |
| OpenAPI operations | 503 | Count HTTP methods under `paths` in 15 files. Shared EMQX routes appear once. |
| Generated pagers | 93 | Count `pager::Paginated` implementations. OpenAI has 57, the four forges have 34 and ElevenLabs has two. |
| Requests with declared HTTP errors | 0 | All 539 specify `NoDeclaredError`. Callers still receive HTTP failures, but lack a provider-specific decoded error body. |
| OpenAPI operations with path placeholders | 314 | Across those operations all 476 path parameter occurrences are strings. Count path-level parameters once per operation. Many IDs really are strings. |
| Operation-level security overrides and deprecated operations | 0 of each | Look for `security` and `deprecated: true` on each operation. Login and retired routes are immediate candidates. |
| AsyncAPI channels | 10 | Count `channels` keys in five documents. Three Core channels duplicate the same 13 messages. |

The REST headings give **requests / pagers**. Each name is the exact registry identifier. All shipped REST providers already use typed module assembly. The main opportunities are the facts supplied to builders and what survives generation.

## Repository hosts

### GitLab · 19 / 9

**Fix** `gitlab/endpoints/projects.rs:23,39,42` and `endpoints/pipelines.rs:40`. The [repository tree](https://docs.gitlab.com/api/repositories/#list-repository-tree) and [pipeline](https://docs.gitlab.com/api/pipelines/#list-project-pipelines) filters use `ref`. Generated code sends `git_ref` at `schema/src/gitlab/requests.rs:94,1446`. A branch filter can silently be ignored. Follow the existing file request at line 163, keeping the two filters optional.

```rust
.query(ParamDef::new("ref", QueryParamType::String).rust_name("git_ref"))
```

Assert all three requests send only `ref=feature%2Fone` for `feature/one`. Correct the advice to pre-encode the project path. A raw `group/project` must become one segment containing `%2F` exactly once. Retain string project identifiers and type issue and merge-request IIDs as positive integers.

**Extend** Mark `ListMergeRequestChanges` in `endpoints/merge_requests.rs:38` [deprecated](https://docs.gitlab.com/api/merge_requests/#retrieve-merge-request-changes). Keep its object result and expose overflow. Add paged `/diffs` with a registered diff item and exercise its array response across two pages.

### Gitea · 15 / 8

**Fix** `gitea/mod.rs:196–222` describes `type` but emits `issue_type` (`schema/src/gitea/requests.rs:514`). Use wire `type`, Rust `issue_type`, and [the documented values](https://raw.githubusercontent.com/go-gitea/gitea/v1.25.0/routers/api/v1/repo/issue.go) `issues` and `pulls`. Omit the key for both. Preserve a migration path for the current `all` variant.

**Fix** `GetGitTree` explicitly disables paging at `mod.rs:147–151`. [Gitea 1.25](https://raw.githubusercontent.com/go-gitea/gitea/release/v1.25/routers/api/v1/repo/tree.go) provides `page`, `per_page` and a `truncated` continuation flag. Override the API's usual size key with `PageSize::new("per_page")`, use `MoreSignal::has_more("truncated")` and retain `tree[*]`. Update `definitions/tests/pagination_coverage/forges.rs`. Test a second page that retains `recursive=true`. Review the subtree workaround at `sniff/lib/src/remote/gitea.rs:145–170` for replacement on supported versions.

**Extend** Add single-PR retrieval, positive numeric `index` paths and [revision selection](https://raw.githubusercontent.com/go-gitea/gitea/release/v1.25/routers/api/v1/repo/file.go) for raw files. Apply the byte-preservation change below to `mod.rs:154–157` as well.

### GitHub · 16 / 9

**Fix** `github/mod.rs:141–151` models `recursive` as an optional Boolean. [GitHub enables recursion for any supplied value](https://docs.github.com/en/rest/git/trees?apiVersion=2022-11-28#get-a-tree), including `false`. Reject explicit false via `Constraints::new().constant(true)` with guidance to omit the key, or support omission on false in the encoder. Test absent, true and false. GitHub truncation calls for subtree traversal, unlike Gitea's page model. Keep the recovery in `sniff/lib/src/remote/github.rs:87–138`.

**Fix** `GetRepositoryContentRaw` at `mod.rs:153–160` uses text. `runtime/src/codec.rs:401` performs lossy UTF-8 conversion. Return binary, add optional `ref` via the alias above and preserve the greedy path. Offer explicit text decoding for `sniff/lib/src/remote/github.rs:279` and `gitea.rs:315`. Test invalid UTF-8 and nested paths.

**Extend** Use positive integer `pull_number` and `issue_number`, declare repository 404 and applicable validation errors, and add single-PR lookup and head/base filters. Keep the Link pager, request ID and rate-limit declaration. Fix the repeated per-page default of 100 at lines 167, 200 and 208 to match [30](https://docs.github.com/en/rest/pulls/pulls?apiVersion=2022-11-28#list-pull-requests) in the strategy. A first GraphQL operation could fetch a PR and its review connection via `AddressRule::github()` and forward `Relay` when a consumer needs both. Budget for partial-data tests and the documented OpenAPI omission.

### Bitbucket · 15 / 8

**Fix** `bitbucket/mod.rs:20–24,221–231` and `sniff/lib/src/remote/bitbucket.rs:24–57` teach username and app password. Keep Basic, switch guidance and mappings to [Atlassian email and scoped API token](https://support.atlassian.com/bitbucket-cloud/kb/getting-401-http-error-while-authenticating-to-bitbucket-cloud-rest-apis/). Migrate the pair together and test partial configuration. [Atlassian retired Issues](https://community.atlassian.com/forums/discussion/3193882/announcing-sunset-of-bitbucket-issues-and-wikis). Mark the four operations at lines 165–186 deprecated and surface unsupported functionality in Sniff before removing methods. Three of the eight pagers belong to this group.

**Fix** `ListPullRequests` at lines 143–152 promises all states. [The default is open](https://developer.atlassian.com/cloud/bitbucket/rest/api-group-pullrequests/). Use an exploded form array for repeated `state` keys and test the next link. Align page-size prose with the strategy. Add branch listing beside `GetBranch`.

**Verify** Keep the documented `send_raw` escape hatch at lines 130–141. A JSON file and directory listing can share a media type and an empty JSON object can decode as a directory. A caller-selected file or directory decoder would allow directory-only pagination. Test both with the same URL pattern. For [download redirects](https://developer.atlassian.com/cloud/bitbucket/rest/api-group-downloads/), capture the destination before permitting any additional origin. Verify credentials never follow to storage.

## Hosted models and benchmarks

### Anthropic · 4 / 0

**Fix** `anthropic/mod.rs:104–112` opts out of pagination and `types/api.rs:315–326` requires two non-null IDs. The [Models reference](https://platform.claude.com/docs/en/api/models/list) resolves the open question in `definitions/tests/pagination_coverage/others.rs:40–52`. Make both IDs optional. Use the following collection and test forward and backward requests plus an empty terminal page with null IDs.

```rust
Collection::at("data").item_type("ModelInfo").paginate(
    Strategy::cursor("after_id", CursorSource::body("last_id"))
        .backward("before_id", CursorSource::body("first_id"))
        .more_when(MoreSignal::has_more("has_more"))
        .page_size(PageSize::new("limit").server_default(20).max(1000))
)
```

**Extend** Enforce the documented 0–1 temperature range at `types/api.rs:110–114` through the request model. Retain the version header, JSON and server-sent event (SSE) alternatives and `message_stop`. Add [request ID and documented errors](https://platform.claude.com/docs/en/api/errors) via `.request_id_header("request-id")` and a shared JSON error set including 429 and 529. Test an error after streaming starts separately from an HTTP error. Narrow the module's completeness claim to Messages, token counting and model lookup. [Message Batches](https://platform.claude.com/docs/en/api/messages/batches) with streamed JSON Lines results would complete an asynchronous workflow.

### OpenAI · 258 / 57

The outbound route set matches the pinned file. Counting HTTP methods in the top-level `paths` block gives 288 operations. Excluding the 23 Assistants and Threads operations in the import recipe and collapsing seven beta duplicates leaves exactly the 258 method/path pairs in `openapi/openai.json`. The 16 incoming webhook operations starting at spec line 27898 are a separate opportunity for event models and examples.

**Fix in stages** The importer reads six SSE alternatives and 14 endpoint error tables from the pinned spec. `definitions/src/openai_pagination.rs:8–18,54–69` deliberately reduces each endpoint to one success and clears every error, then separately adds SSE for `GetResponse`. This explains why `CreateResponse` still decodes only JSON and `CreateSpeech` only bytes (`schema/src/openai/requests.rs:61–65,17178–17184`). A caller requesting a stream can get a decode failure or buffered event text.

1. Allowlist `CreateResponse` for JSON and SSE using the imported event type. Test both content types, event decoding and end-of-stream behavior. Preserve the `GetResponse` addition and `GetConversationItem` union restoration. Replace the blanket one-shape assertion at overlay line 345 with explicit expectations.
2. Restore `DeleteEval` 404 from `openai/mod.rs:2826`, then review each remaining status. Change the generated failure types deliberately. Keep unsupported statuses visible through the runtime's ordinary HTTP errors.
3. Migrate speech, transcription, image edits, image generation and chat. Chat needs a distinct generated enum name because `CreateChatCompletionResponse` is already a model (`types.rs:3839`, `gen/src/validation.rs:1068`). Test its terminal sentinel separately from Responses events.

**Extend** `specs/openai/openapi.yaml:8178–8208` accepts multipart uploads and JSON references for image edits. Only JSON survives in `mod.rs:3502–3509`. This needs alternative request bodies for one method/path. Also track unchecked composition warnings by operation and turn common inline objects into usable models before narrowing the blanket opt-in. Preserve the seven beta route merges, deliberate Assistants exclusion and pager bounds. The import also supplies no bearer environment names (`mod.rs:10010–10015`). Make the explicit credential requirement clear in client examples instead of implying that `OPENAI_API_KEY` is read automatically. Edit the importer or overlay, run `just import-openai` then `just generate`, and compare discarded alternatives on each import.

### HuggingFaceHub · 26 / 0

**Fix** `huggingface/mod.rs:137–160,174–188,202–209,255` combines an `/api` base with browser and download paths. For example, model README retrieval becomes `/api/models/org/name/resolve/main/README.md`. [File resolution](https://huggingface.co/docs/huggingface_hub/en/package_reference/file_download) uses `/org/name/resolve/main/README.md`. Use a host-root base with explicit `/api` metadata paths, or isolate downloads in a sibling client to preserve base URL overrides. Use README for the model card. Replace metadata lookups through `/blob/` with [the SDK's paths-info request](https://github.com/huggingface/huggingface_hub/blob/main/src/huggingface_hub/hf_api.py). Test nested paths, slash-containing revisions and redirects without forwarding the token.

**Fix** All three tree calls require `RepoFile.rfilename` (`types/common.rs:266–274`). Use a tagged file/directory entry matching the [SDK tree response](https://github.com/huggingface/huggingface_hub/blob/main/src/huggingface_hub/hf_api.py#L3971-L3979) with `path`, `oid` and optional LFS metadata. Keep repository sibling records distinct. Decode a mixed tree.

**Extend** Expose the search and author filters now only advertised in prose. Apply [Link continuation](https://github.com/huggingface/huggingface_hub/blob/main/src/huggingface_hub/utils/_pagination.py) selectively to catalogs, trees and [commits](https://github.com/huggingface/huggingface_hub/blob/main/src/huggingface_hub/hf_api.py#L4189). Replace the speculative commit page-number rule in the coverage notes. [Discussions](https://github.com/huggingface/huggingface_hub/blob/main/src/huggingface_hub/hf_api.py#L7099-L7124) need zero-based `p` and a count-based stop. Leave user routes without a verified contract out of automatic inference.

### ArtificialAnalysisData · 6 / 0

**Fix** `artificial_analysis/mod.rs:57–101` lists six `/api/v2/data/…` paths. The [current reference](https://artificialanalysis.ai/data-api/docs/reference) describes `/api/v2/language/models/free` and separate media rankings. The [v1 retirement notice](https://artificialanalysis.ai/data-api/docs) does not establish the status of those six v2 paths. Add the documented free contract, verify legacy availability before removal and keep paid operations explicit.

The old `types.rs:52–119,145–153` requires benchmark values, blended pricing, median metrics, `status` and `prompt_options`. Model the new envelope with tier, index version, pagination and data. Accept nullable scores and retired metrics, and expose `performance_v3`. Use one-based `page` with `pagination.has_more` over `data[*]` where documented. Test two pages with a missing paid field and null score. Expand free rankings to speech recognition, music and video with and without audio. Preserve attribution and `x-api-key`. Declare the [Data API's epoch reset headers](https://artificialanalysis.ai/data-api/docs) with `RateLimit`, `Retry-After` and its own error model.

### ArtificialAnalysisCritPt · 1 / 0

**Fix** Keep the single grading operation. Both the [CritPt guide](https://artificialanalysis.ai/api-reference) and [reference](https://artificialanalysis.ai/data-api/docs/reference) require object-valued `generation_config` and `batch_metadata`. `artificial_analysis/types.rs:237–269` permits arbitrary JSON and omits null metadata. Replace both with string-keyed maps and always serialize empty metadata as `{}`. Reverse the omission assertion at `schema/tests/artificial_analysis_client.rs:425–478`. Require nonempty submissions via Schemars. Verify the minimum complete problem set before imposing a fixed size. The guide calls for the complete public problem set while the reference describes one or more submissions.

**Extend** Register the existing documentation-only `RateLimitError` at `types.rs:299–319` and declare exact 429. Test JSON `retryAfter`, header `Retry-After` and a separate 403 approval error. CritPt documents a human-readable reset. Avoid inheriting Data's epoch unit. Explain approval, attribution, the default ten requests per day and caller timeout selection. Avoid replaying a grading POST after an ambiguous timeout.

## Local inference

### LmStudio · 6 / 0

**Fix** All six [native v1 operations](https://lmstudio.ai/docs/developer/rest) have names in the catalog. The requests and models mix different protocols. Correct the native workflow before adding compatibility endpoints.

| Evidence in `lmstudio/` | Required change and regression case |
|---|---|
| `types.rs:29–54` | [Chat](https://lmstudio.ai/docs/developer/rest/chat) takes `input` as text or a typed array, and `max_output_tokens`. Replace `messages` and `max_tokens`, constrain temperature to 0–1 and add `previous_response_id`. Keep both response formats and the retained `chat.end` aggregate. |
| `types.rs:142–292` | [List](https://lmstudio.ai/docs/developer/rest/list) returns `models` with `key`, while the decoder requires `object/data` and `id`. Put [load settings](https://lmstudio.ai/docs/developer/rest/load) at the top level and pass the resulting `instance_id` to [unload](https://lmstudio.ai/docs/developer/rest/unload). Replay the three official examples as one sequence. |
| `mod.rs:108–120`, `types.rs:307–409` | Replace status POST plus JSON body with [GET /api/v1/models/download/status/{job_id}](https://lmstudio.ai/docs/developer/rest/download-status). Declare the string path, byte counters and job ID. Add [quantization](https://lmstudio.ai/docs/developer/rest/download) and skip polling when already downloaded. |
| `mod.rs:44,124–127` | The explicit empty mapping cancels the advertised `LM_API_TOKEN` fallback. `schema/src/lmstudio.rs:76–85` accepts only an explicit bearer. Keep explicit-only behavior as documented in `docs/generation/generated-clients.md:701–707` and correct the module docs. If enabling fallback deliberately, remove the empty mapping and test both environment-only and anonymous sends. This changes credential delivery. |

### OllamaNative · 11 / 0

**Fix** `ollama/types/models.rs:271–285` limits creation to `name`, `modelfile`, `path` and `stream`. Support [create](https://docs.ollama.com/api/create) with `model`, `from` or `files` and typed customization options. Test both sources, preserving progress NDJSON and single JSON responses. Document migration from the old fields.

**Extend** Add [`/api/embed`](https://docs.ollama.com/api/embed) with scalar or batch input, dimensions, truncation and a matrix result. Deprecate the legacy singular operation separately. Add version lookup. Expand [chat](https://docs.ollama.com/api/chat) beyond text and string format to tools, calls, thinking and schema output (`types/completion.rs:73–82,198–219`). Keep final chunk statistics. Declare [HTTP errors](https://docs.ollama.com/api/errors) separately from errors inside the stream. Test a terminal error followed by close against premature EOF.

### OllamaOpenAI · 4 / 0

**Fix** `ollama/types/openai.rs:88–99,268–280` reuses completion usage for embeddings. [Ollama emits only two counters](https://github.com/ollama/ollama/blob/main/openai/openai.go#L240-L260). A valid usage object such as `{"prompt_tokens":2,"total_tokens":2}` fails because `completion_tokens` is required. Use a distinct embedding usage type and pin that fixture.

**Extend** Add batch input, content parts, tool declarations and tool-call deltas. Test a tool-only chunk and retain the existing `[DONE]` handling in `mod.rs:199–225`. Add [model retrieval and Responses](https://docs.ollama.com/openai) with their own wire contracts. Keep `OaiRequest` distinct from `NativeRequest` in the shared module and test that regenerating either preserves both.

## Speech

### ElevenLabs · 42 / 2

**Fix** `elevenlabs/endpoints/workspace.rs:7–10` generates a parameterless `GetUsageStats`. The [legacy usage route](https://elevenlabs.io/docs/api-reference/legacy/usage/get) requires `start_unix` and `end_unix` in milliseconds. Add required integer queries and `.deprecated()`. Assert both timestamps on the wire. Model the self-serve usage-by-product and enterprise workspace analytics replacements separately.

**Fix** `endpoints/voices.rs:13–22` sends `page_token` and `mod.rs:104–107` disables the pager. The [voices reference](https://elevenlabs.io/docs/api-reference/voices/search) confirms `next_page_token` on request and response. Adopt that key, retaining the Rust alias where compatible. Page `voices[*]` with `has_more`, default size 10 and maximum 100. Exercise an opaque token on page two and stop on the flag even if the count changes. The response fields already exist at `types/voices.rs:131–139`.

**Extend** Keep history and shared voices on distinct strategies. Add the [output format query](https://elevenlabs.io/docs/api-reference/text-to-speech/convert/) to supported speech routes, sourcing choices consistently with `types/common.rs`. Preserve buffered audio, byte streaming and newline-delimited timestamp frames. Test a typed 422 on a streaming route before the first audio byte.

### ElevenLabsTTS · 2 WebSocket channels

**Fix** `elevenlabs/types/websocket.rs:45–56,87–99` expects camelCase. The [single](https://elevenlabs.io/docs/api-reference/text-to-speech/v-1-text-to-speech-voice-id-stream-input) and [multi-context](https://elevenlabs.io/docs/api-reference/text-to-speech/v-1-text-to-speech-voice-id-multi-stream-input/) examples use snake_case. A final frame can lose `is_final` silently, and `{"context_id":"c","is_final":true}` lacks the required `contextId`. Add field aliases, including timing data in `types/common.rs:294–300`, while retaining the camelCase fixtures at `schema/tests/ws_runtime.rs:842–904`. An unrelated object also decodes as an empty single-context chunk. Require actual audio, completion, alignment or a recognized error.

**Verify** The opening field is spelled `xi-api-key` at `mod.rs:261`, while both linked opening examples use `xi_api_key`. Check the opening payload independently of the HTTP header on each channel before changing either.

**Extend** Keep socket open and close lifecycle messages. At `mod.rs:274–299` expose repeatable initialization with settings for later contexts and supported handshake options such as language, alignment and inactivity timeout. Test two interleaved contexts and close one independently. Chunk streams have no one-to-one reply, so leave correlation off.

## Broker management

### EmqxBasic · 36 / 0

Keep API key and secret as Basic credentials. The following corrections apply to **both** EMQX registrations through `build_common_endpoints`. Target [EMQX 5.8.6 publishing](https://raw.githubusercontent.com/emqx/emqx/v5.8.6/apps/emqx_management/src/emqx_mgmt_api_publish.erl) and check version support before changing other deployment contracts.

**Fix** `emqx/endpoints/messaging_endpoints.rs:15–24` and `types/messaging.rs:173–217` send an object containing `messages` and discard both publish results. Send a root `Vec<PublishBody>`, group MQTT properties under `properties`, and constrain QoS to 0–2 on the model. Use status-selected JSON successes for 200 and 202. A 202 is a successful HTTP response that may include unmatched publishes. Preserve IDs and reasons in input order. Test a mixed batch, one ordinary publish and typed 400/503 errors.

**Fix** `endpoints/client_endpoints.rs:8–12` advertises pagination but opts out. Use [the clients contract](https://raw.githubusercontent.com/emqx/emqx/v5.8.6/apps/emqx_management/src/emqx_mgmt_api_clients.erl) for `data[*]`, `page`, `limit` and `meta.hasnext`, with optional `meta.count`. Test two pages without count under both credentials. Verify the six other opted-out envelopes individually and resolve whether `ListAuthUsers` really returns an array before assigning it a pager. Extend individual subscriptions to return their data and add batch subscribe/unsubscribe.

### EmqxBearer · 38 / 0

**Fix** The two additional routes at `emqx/mod.rs:199–208` inherit bearer auth. Login can send a stale token and logout sends an empty body (`schema/src/emqx/requests.rs:4018–4038`). Match the [5.8.6 dashboard contract](https://raw.githubusercontent.com/emqx/emqx/v5.8.6/apps/emqx_dashboard/src/emqx_dashboard_api.erl). Mark login `.public()`, require JSON `{username}` on authenticated logout and keep the empty 204 success. Verify with `EMQX_TOKEN` set. Login must omit Authorization and export `security: []` and Postman `noauth`. Logout must send username and bearer together. Check that the merged OpenAPI document no longer offers Basic for bearer-only logout.

**Extend** Expose role, version and typed license edition on login. Declare session 401s with `code` and `message`. The existing `types/common.rs:42–58` shape uses `reason` and needs separate verification. Dashboard accounts and MQTT authenticator users should have distinct operations.

## Devices

### Eversolo · 24 / 0

**Improve** Sixteen of the 24 GETs change device state (`eversolo/mod.rs:106–306`). Retain the device's methods and unusual spellings such as `changVUDisplay`. Explicitly discourage replay with `RetryGuidance::new([], false, 1, Backoff::None)?` on commands. A second `MusicPlayOrPause` can undo the first. Guidance documents behavior and the runtime already makes no automatic retries.

Convert required query inputs to constrained `ParamDef`s. Allow integer 0 or 1 for `isMute`, nonnegative volume and nonnegative seek milliseconds. Get upper bounds and available tags from device state. Mark `RemoteInputText.text` secret and test redaction and rejection before sending. Add a checked helper for application failures in HTTP 200 `StatusResponse.status` (`types.rs:10–16`). A status-based HTTP error table alone cannot catch them. The Homelab wrapper covers the existing operations (`homelab/lib/src/eversolo.rs:84–213`). Verify alternate discovery paths against firmware before adding them.

### SamsungSmartTv · 7 / 0

**Improve** `samsung_smart_tv/mod.rs:84–110` has five implicit application paths. The default generated launch request can send an empty ID (`schema/src/samsung_smart_tv.rs:173–205`). Use string `path_param` declarations with minimum length one for `app_id` and `app_name`. Test empty input, dotted package IDs and names with spaces encoded once.

Preserve optional device fields and empty-success decoding. `homelab/lib/src/samsung_tv.rs:605–659` exercises 200 with and without a body, 204 and text 404. Verify error media across firmware before typing 404 and migrating the wrapper's concrete error conversion. Describe install as a request that may prompt the viewer. Keep installed-app discovery on the remote socket.

### SamsungSmartTvRemote · 2 WebSocket channels

**Fix** Both token parameters use `.secret()` in `samsung_smart_tv/remote_ws/mod.rs:17–25`. Both generated connection parameter structs still derive `Debug` over plain token strings (`schema/src/samsung_smart_tv_remote_ws.rs:189–203`). The inbound connect data does too (`types.rs:214–222`). Generate redacted formatting and cover the inbound model explicitly. Assert a sentinel is absent from debug output and present only where needed on the wire.

**Fix** `homelab/lib/src/samsung_tv.rs:204–253` promises a wait for `ms.channel.connect` but sends immediately after connecting. Wait for approval or denial before sending keys, including on reconnect. The current setup callback is tied to challenge auth. A readiness hook would serve this flow without inventing a challenge or request ID. Test delayed approval, denial and timeout.

**Extend** Capture the `ed.installedApp.get` reply and add an event selector using the existing installed-app model. Decode Art Mode's inner JSON, add denial/error cases and retain the unknown-event fallback. Ensure query helpers receive the event before closing (`samsung_tv.rs:276–358`).

## Unfolded Circle

The following comparisons use `specs/unfolded-circle/`. The pinned files are the review baseline. Record firmware differences explicitly if observed.

### UnfoldedCircleCoreRest · 11 / 0

All 11 method/path pairs match the 314-operation `UCR-core-openapi.yaml` after normalizing placeholder names. The largest omissions within the existing slice concern sessions and logs.

- **Fix authentication.** `unfolded_circle/core_rest/mod.rs:61–69,113–134` accepts bearer only despite Basic environment variables. The spec declares Basic or cookie globally, public login returning an `id` cookie and cookie logout (lines 22–24, 154–214). Use `.public()` on login, an explicit Basic/cookie policy on protected calls and cookie-only `.auth(...)` on logout. Verify bearer support by firmware before withdrawing it. Session reuse also needs runtime work. Both `.full()` and `send_raw` redact `Set-Cookie` in metadata (`runtime/src/raw.rs:81–84`, `runtime/src/redact.rs:30`). Add an opt-in, origin-bound session mechanism that captures the named cookie before redaction, sends it only where authorized and clears it on logout. Test all three stages while keeping metadata redacted.
- **Fix decoding.** `core_rest/types.rs:29–34` reads `status` where `ApiResponse` sends `code` (spec line 11504). Map the wire name and reuse the envelope for matching errors. `QueryLogsText` at line 107 accepts only text. Declare text and JSON `SystemLogEntry[]` by media type, and expose `p` (0–8), `limit` (0–10000), `s`, `from`, `to`, `q` and `boot_ids` (9777–9873). Verify content negotiation and decode both fixtures.
- **Extend** Add restore `merge` and constrain resource type length to 1–32. The three examples in prose omit `BtDeviceProfile` (4896, 15213). Avoid a closed enum. Add public health/version, resource listing and backup snapshots before pursuing the remaining surface.

### UnfoldedCircleCoreWs · 4 declared channels, 1 transport

**Fix** `unfolded_circle/core_ws/mod.rs:146–151` generates connections to `/intg`, `/profiles` and `/events` (`schema/src/unfolded_circle_core_ws.rs:666,734,802`). `UCR-core-asyncapi.yaml:357–364,433–439,488–494` explicitly groups these messages on `/ws`. Keep one physical endpoint. Preserve useful logical group names in docs or forwarding helpers. Replace the four-path test with integration, profile and event traffic on one mock connection.

**Fix** The typed authentication result in `types.rs:248–256` drops inherited `code` and `req_id` (spec 602–609, 3215–3230). Success and rejection share a message name. Keep setup callback responsibility explicit, retain both fields and check 200 and 401 with echoed IDs. The request type also omits the required `id` (spec 3105–3122, 3199–3214). Check both direct setup sends and generated correlated requests, which can inject an ID. Introduce typed `get_profiles` → `profiles`, subscription commands and `entity_change` events while retaining generic fallbacks.

### UnfoldedCircleDockWs · 1 WebSocket channel

**Fix** `unfolded_circle/dock_ws/types.rs:99–126` requires an ID and command on requests. The application ping at `UCD2-asyncapi.yaml:980–1003` is `{"type":"dock","msg":"ping"}`. Add a send-only ping and optionally specialize pong, which the generic response already accepts. Neither carries a correlation ID. Preserve the uncorrelated post-connect auth exchange and test a 401 rejection.

**Extend** Keep the optional challenge feature bitmask, including unknown bits (`types.rs:165–179`, spec 572–590, 1252–1260). Expose typed system info, IR send and port mode over the flattened envelope. Keep a send-only option for commands that may reboot or suppress acknowledgments. Redact the auth token in debug output.

### UnfoldedCircleIntegrationWs · 1 WebSocket channel, both roles

**Fix** `unfolded_circle/integration_ws/mod.rs:57–82` correctly supports both roles and bidirectional events. It models requests only from remote to driver. `UCR-integration-asyncapi.yaml:128–165,519–552` also lists five driver queries, including `get_version` → `version`. A driver request can fall through to the client's response decoder and the host has no response selector. Declare server requests and client replies using `kind` and `msg`. Test simultaneous traffic both ways. Today a server-side `.responds_with` is rejected (`docs/websocket-definitions.md:226`), so use send and dispatch until host correlation exists.

**Extend** Model `get_device_state` as send-only with a separate state event (350–378), avoiding a wait for an ID that never arrives. Add driver metadata and typed setup and entity commands to replace conversions in `homelab/unfolded-integration-helper/src/envelope.rs:142–175`. Verify whether connect and disconnect omit `msg_data` before relaxing the common event type. The individual descriptions and shared schema differ.

## What to change in Schematic

### Use the existing grammar first

| Decision | Authoring rule | First application |
|---|---|---|
| Where to validate | Use `ParamDef::constraints` for parameters, Schemars attributes for registered request models and the strategy for adopted page-size bounds. A format annotation alone does not validate. | Eversolo mute, EMQX QoS, ElevenLabs page size |
| How to type paths | Declare every placeholder on an endpoint once any is typed. Share small provider-local helpers for owner/repo pairs. Keep opaque IDs as strings. | GitHub numbers, GitLab IIDs and Samsung IDs |
| How to select a response | Use `Success::json(...).status(202)` for a distinct successful status, explicit media for alternatives and `.errors(...)` for non-2xx. Preserve in-band application errors in the payload. | Publish results, Core logs and CritPt 429 |
| How to reduce duplication | Use `definition_type!` for new nominal models, and migrate routine manual implementations as models change. Keep explicit aliases and concrete generic registration where required. | `artificial_analysis/types.rs` has repeated registration blocks. Preserve `bitbucket/types/common.rs:88` for concrete page types. |
| How to describe credentials | Use `.public()` only when the operation must suppress credentials. Keep inherited optional auth for reads that gain private results when authenticated. A mapping alone does not enable an auth method. | Broker login, Core REST and local inference |

### Proposed features, in priority order

1. **Protect secrets and sessions.** Respect secret annotations in generated WebSocket parameter formatting. Add a scoped session option for login flows and explicit redaction for typed auth messages. Test logs and metadata independently of payload serialization.
2. **Report contract loss.** Extend validation with a per-operation comparison from source spec through overlays to emitted artifacts. Report discarded request media, success alternatives, errors, disabled pagers with cursor metadata and advertised environment names with no effective fallback. Allow documented exceptions. This would make deliberate OpenAI compatibility choices visible at re-import and catch LM Studio documentation drift.
3. **Support multiple encodings without duplicate routes.** Let an author name a generated success enum independently of its endpoint, declare alternative request media and select a decoder when response metadata cannot distinguish two meanings. Use chat, image edits and Bitbucket source as separate acceptance cases. Keep the existing uniqueness check on method and normalized path.
4. **Make repeated parameters easier to maintain.** Support reusable nominal scalar enums for query choices, presence-only flags and page-size docs derived from the strategy. Preserve original wire spelling, independent Rust names and current one-shot controls. Start with output format, GitHub recursion and forge paging.
5. **Separate socket transport from protocol behavior.** Allow documentation groups on one connection, an optional readiness callback without challenge auth, and host-initiated correlation. For event streams, consider Boolean and field-presence selectors and explicit terminal error conditions. Validate these against Core, Samsung, Integration, ElevenLabs and Ollama respectively before generalizing.

## Suggested delivery order and checks

1. **Correct silent failures and credential handling.** Start with GitLab and Gitea keys, ElevenLabs cursor and frame aliases, public login, Samsung token formatting and the Core socket addresses. Preserve source-compatible names where possible. Mark retired routes now.
2. **Migrate breaking contracts by provider.** Required arguments, numeric paths, binary results, multi-shape enums and typed failures all change callers. Prioritize native LM Studio, EMQX publishing, Hub trees, Ollama embeddings and the Artificial Analysis contracts. Introduce one declared error and one streaming migration before expanding defaults. Compile the affected consumers, especially `sniff/lib/src/remote/`, `homelab/lib/src/` and tests that name `CallError<NoDeclaredError>`.
3. **Complete workflows and add generator features.** Add verified pagers, then missing read operations. Treat paid tiers, new authentication behavior, new media alternatives and host-side requests as separate decisions. Avoid widening the catalog solely to increase operation counts.

For each change, pin one minimal real-shaped request and response, including a failure or terminal page. Exercise the generated method against a local mock and compare method, encoded path, query, credentials, payload and decoder outcome. Update `definitions/tests/pagination_coverage/` including its totals, `api_policy.rs` for policy changes, and `ws_conformance.rs` for socket changes. Record intentional scope limits alongside the fixtures.

Regenerate the complete module group with `just generate-one <key>` for REST or `just generate` for the full set. Check Rust, OpenAPI, Postman and AsyncAPI as applicable, including siblings. Review the baseline and artifact differences with `just migration-check`. Run `just test`, `just test-schema` and the affected downstream tests. Existing count and shape assertions measure consistency with the old definition. Use fixtures derived from the provider contract to catch a wrong request even when every generated artifact agrees.
