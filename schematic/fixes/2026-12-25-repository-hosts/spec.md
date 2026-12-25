---
kind: fix
created: 2026-12-25
status: draft-spec
area: schematic
reviewed: false
review-iterations: 0
clarified: false
implemented: false
depends-on: []
next-spec: 2026-12-25-speech
packages:
    - schematic-definitions
    - schematic-schema
    - sniff
related:
    - 2026-12-25-request-and-response-alternatives
    - 2026-12-25-reusable-parameters
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        )
    reviewed: boolean
    reviewed-by: string
    reviewed-on: date
    review-iterations: number(integer)
    clarified: boolean
    implemented: boolean
    implemented-by: string
---

# Send accurate repository filters and preserve file bytes

GitLab can return the default branch instead of the requested branch. Gitea can
include pull requests in an issues-only list. Both requests can succeed with
HTTP 200, so a regression test must inspect the actual query and the data the
caller receives. The affected consumer is `sniff/lib/src/remote/`.

## Correct filters and mark retirements first

| API | Request | Observable result |
| --- | --- | --- |
| GitLab | `ListRepositoryTree` and `ListProjectPipelines` | The optional Rust `git_ref` sends `ref`. Omission sends neither key. |
| GitLab | `GetRepositoryFile` | Keep the existing required alias. All three requests send exactly one `ref=feature%2Fone` for `feature/one` and no `git_ref`. |
| Gitea | `ListIssues` | Rust `issue_type` sends `type=issues` or `type=pulls`. For both kinds, omit `type`. Keep the separate `state` filter intact. |
| GitHub | `GetGitTree` | Send `recursive=true` only on request. Omission is shallow. Reject explicit false before I/O with advice to omit the setter, since even `recursive=false` selects recursion. |

Use `ParamDef::new("ref", QueryParamType::String).rust_name("git_ref")`
in `schematic/definitions/src/gitlab/endpoints/`. Correct the project-path
examples there. A raw `group/project` must appear as `group%2Fproject` in
one segment, with no double encoding. Use the same alias technique for
Gitea. Document the migration from `ListIssuesRequestIssueType::All` to
omitting the setter and migrate callers before dropping the variant. Use
`Constraints::new().constant(true)` for GitHub pending any general flag support.

Mark GitLab `ListMergeRequestChanges` deprecated, retain its object response
and expose overflow. Deprecate Bitbucket `ListIssues`, `GetIssue`,
`ListIssueComments` and `ListIssueChanges`. Retain the methods and three
pagers during migration. Sniff must report unavailable issue support without
presenting an empty result as a successful search.

## Migrate callers by provider

- **GitLab** keeps project IDs as strings. Require positive integer issue
  and merge-request IIDs. Add paged merge-request `/diffs` with a registered
  item type and two root-array pages. Do not treat the older changes object
  as a page.
- **Gitea** targets 1.25 for tree paging. Override the default size key with
  `per_page` and use `page`, `tree[*]` and `MoreSignal::has_more("truncated")`.
  Verify the second request retains the SHA and `recursive=true` and stops
  on false. Replace Sniff's subtree workaround only where the supported
  version can recover every entry. Require positive `index` paths.
- **GitHub** keeps subtree recovery for truncated trees, Link continuation,
  request IDs and rate limits. Align `per_page` descriptions with default 30
  and maximum 100. Require positive `pull_number` and `issue_number`.
  Migrate the repository 404 and verified validation statuses to typed errors
  separately, including Sniff's concrete error conversions.
- **GitHub and Gitea** return bytes from `GetRepositoryContentRaw`. Preserve
  greedy nested paths and expose optional revision selection with wire `ref`.
  Assert that `[0x61, 0xff]` arrives unchanged. Move text decoding into the
  two Sniff adapters and document how they handle invalid UTF-8. Add single
  pull-request reads on both and GitHub head/base filters.
- **Bitbucket** keeps Basic auth. The draft proposes `BITBUCKET_EMAIL` and
  `BITBUCKET_API_TOKEN` for the Atlassian email and scoped token. Replace
  the username/app-password pair together in the policy, examples and Sniff
  diagnostics. Test both values, each alone, neither and mixed old/new inputs.
  Only the complete new pair supplies environment credentials. Preserve
  explicit credentials and anonymous public reads.
- **Bitbucket** defaults to open pull requests. Encode multiple states as
  exploded form values, e.g. `state=OPEN&state=MERGED`. Adapt Sniff's scalar
  calls and request all intended states explicitly for its all-states view.
  Follow the returned next link without duplicating filters. Align `pagelen`
  prose with default 10 and maximum 100. Add branch listing beside `GetBranch`.

Declare all placeholders on each newly typed path. Reject zero and negative
numbers locally and accept 1. Keep opaque owner, repo and revision strings.
Retain concrete `PaginatedResponse<Item>` registrations in Bitbucket.

## Boundaries and evidence

Use `send_raw` for Bitbucket file bytes until a caller can explicitly choose
the decoder. Test a JSON file containing `{}` and a directory with the same
media type and route pattern. Directory-only paging belongs with
`2026-12-25-request-and-response-alternatives`. Capture the actual download
redirect destination before widening any origin policy. A second mock origin
must receive no credentials.

A combined GitHub PR and reviews GraphQL query is conditional on a consumer
needing both. If adopted, use `AddressRule::github()`, forward `Relay`,
partial-data tests and documented omission from OpenAPI. It is outside the
REST acceptance criteria.

## Acceptance

Exercise generated requests against a mock that distinguishes wrong filters
from correct ones. Inspect Rust signatures, OpenAPI parameter names and
deprecations, and Postman requests after `just generate-one <key>` for
`gitlab`, `gitea`, `github` and `bitbucket` in `schematic/`. Update
`schematic/definitions/tests/pagination_coverage/forges.rs`, pager totals
and `api_policy.rs`. Run `just migration-check`, `just test`, `just test-schema`
and Sniff's remote tests. Include before/after examples for each breaking setter,
credential pair and return type.

## Review source

See `schematic/reviews/2026-12-24-schematic-improvements/review.md`,
“Repository hosts”.
