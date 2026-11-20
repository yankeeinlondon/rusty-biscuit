---
status: draft-spec
created: 2026-11-18
related:
  - 2026-11-13-r2-evidence
  - 2026-11-06-rust-evidence-client
  - 2026-11-06-any-host-evidence
  - 2026-11-06-merge-triggered-os-runs
  - 2026-11-06-os-failure-reports
  - 2026-10-27-release-process
  - 2026-11-06-publish-more-channels
  - 2026-11-06-rust-ci-planner
  - 2026-11-06-python-retirement
  - 2026-10-26-change-detection
  - 2026-11-18-frontmatter-env-include
---

# Evidence pipeline readiness

## Why this exists

`2026-11-13-r2-evidence` stalled at Phase 6 three times, and the pipeline
recorded Phases 7–9 as "closed" on top of the failure. The causes were not in
the code. They were preconditions no plan named:

- credentials that were exported, but that Claudine stripped from the agent's
  environment;
- a Cloudflare token without the permissions provisioning needs;
- GitHub environments, secrets and a GitHub App that nobody had created;
- workflows that only run from `main`, in a plan that forbids the agent to push;
- a loop that advances whenever the agent's process exits 0, which it always
  does.

An audit of the nine queued specs found the same gaps in every plan, and found
that r2-evidence has absorbed or contradicted large parts of five of them. This
document records the findings (as of 2026-11-18), the order of work that gets
r2-evidence finished, and what changes in each downstream spec and plan.

## Findings

### The pipeline advances past failed phases

`prompts/_implement/implement-plan.md` tells a blocked agent to "exit with an
error". An agent session cannot choose its process's exit status; Codex exits
0 when its turn ends. The `success` hook then sets `phase: N+1`, commits, and
the loop starts the next phase. A blocked phase must be signaled through a file
the hook reads, not through an exit code.

### Credentials and where they are read

Claudine's sensitive-name filter (`claudine/lib/src/secrets/mod.rs`) removes
names containing `TOKEN`, `SECRET`, `ACCESS_KEY` or `CREDENTIAL`, or ending in
`_KEY`, `_AUTH`, `_PAT`, `_PWD` or `_PEM`.

| Credential | Used locally by | Used in GitHub Actions by | Survives Claudine? |
|---|---|---|---|
| bucket writer (`EVIDENCE_R2_{ENDPOINT,BUCKET,ACCESS_KEY_ID,SECRET_ACCESS_KEY}`) | pre-push, `ci-local`, `ci-seed`, `cross-check` publication, `test-real`, `import-notes` | `promote`, ingest, certify, release `publish`, retention (`evidence-operator` environment) | **no**: the key ID and secret are stripped, the endpoint and bucket are not |
| bucket reader (`EVIDENCE_R2_READ_*`) | — | every authority step, scope verification, distribution preflight and upload, bootstrap `verify` (repository secrets) | no, same split |
| host config file `~/.rusty-biscuit/evidence-client/config.json` | every local bucket interaction above | — | yes: a file, not a variable |
| Cloudflare management (`CLOUDFLARE_API_TOKEN`) | operator `provision`, `usage` | — | **no** |
| Cloudflare metrics (`CLOUDFLARE_METRICS_API_TOKEN`) | — | `evidence-monitoring.yml` (passed to the client as `CLOUDFLARE_API_TOKEN`) | — |
| `CLOUDFLARE_ACCOUNT_ID` | operator | monitoring | yes |
| Cloudflare retirement (proposed `CLOUDFLARE_RETIREMENT_API_TOKEN`) | Phase 9 only | — | **no** |
| GitHub (`GH_TOKEN`, `GITHUB_TOKEN`) | `gh` in agents, `import-notes` artifact fetch, `gh secret set` | the workflow token | **no** |
| release App (`RELEASE_APP_ID` var, `RELEASE_APP_PRIVATE_KEY` secret, `RELEASE_APP_BOT_LOGIN` var) | — | bootstrap `publish`, `release-publication.yml` | — |
| Z.ai release notes (`ZAI_API_KEY` secret) | — | the job that opens the draft Release PR (release-process rulings `ci-ai-release-notes`, `ci-notes-provider`); optional, absence falls back to deterministic notes | — |


**Permissions of each Cloudflare token.**

- **Management** (`CLOUDFLARE_API_TOKEN`): account-owned (created under the
  account, not a user profile), with *Workers R2 Storage: Edit*, *Account API
  Tokens: Read*, *Account API Tokens: Write*, and *Account Analytics: Read*,
  scoped to this account only.
- **Metrics** (`CLOUDFLARE_METRICS_API_TOKEN`): exactly one permission,
  *Account Analytics: Read* on this account. `evidence-client operator usage`
  makes a single call, `POST /graphql` with the account tag
  (`r2StorageAdaptiveGroups`, `r2OperationsAdaptiveGroups`); it reads no
  bucket, object, or token, so it needs no R2 or token permission. Account-
  or user-owned both work, since it never reads its own policies. Its
  absence leaves monitoring reporting "unavailable"; it never affects CI.
- **Where the management token lives in GitHub:** the `evidence-operator`
  environment (created 2026-11-19), with `CLOUDFLARE_ACCOUNT_ID`. Its
  deployment branches are restricted to `main`, so only workflows running
  from `main` (the manually dispatched operator workflows) can read it. The
  secret must be named `CLOUDFLARE_API_TOKEN`, the name the client reads; as
  of 2026-11-19 it is stored as `CLOUDFLARE_API_KEY` and is to be renamed.
- **The bucket is created by hand** (done 2026-11-19, private, Standard).
  `scripts/check-evidence-bucket.sh` validates it: storage class Standard,
  r2.dev URL disabled, no custom domain, and only the grace and default
  multipart-abort lifecycle rules; `--apply` adds the grace rule
  (`rb/superseded/`, 14 days) when that is all that is missing, and never
  changes anything else. Reading bucket settings needs an account-level
  *Workers R2 Storage* permission (Read to check, Write to apply);
  bucket-scoped object permissions do not cover them.

**Local rule: bucket credentials come from the host file, never from
variables.** A partly stripped `EVIDENCE_R2_*` family is invalid input, and the
pre-push hook then treats the store as paused instead of falling back to the
file, so evidence silently stops. With the host file, an agent session needs
only `CLOUDFLARE_API_TOKEN` and `GH_TOKEN` admitted (plus the retirement token
in Phase 9). That is the job of `2026-11-18-frontmatter-env-include`; until it
lands, each run passes `--include` for those names.

### GitHub Actions is the central actor (proposed, 2026-11-19)

**Principle (author):** wherever possible, GitHub Actions is what talks to R2,
because it holds the secrets in one place. A local host interacts with R2
only where Actions cannot do the job.

This reverses part of r2's ruling `pr-protected-ingestion`, which made
"developer hosts and test rigs … individually revocable per-host read-write
tokens as trusted writers". Under the principle:

```mermaid
flowchart LR
  H[host: pre-push runs its OS cells] -->|git push: branch + evidence ref| GH[(GitHub repo)]
  R[rig via cross-check / ci-seed] -->|results fetched by the pushing host| H
  GH -->|PR CI / post-merge / dispatch| I[protected ingest job<br/>default-branch code]
  I -->|verify: signed commit, head, tree, digests| W[(R2)]
  H -.->|optional read-only token, by availability| W
```

- **Hosts submit; Actions writes.** The pre-push hook records its cells into
  a Git ref pushed with the branch (the Git-note transport that exists today,
  demoted from authority to inbox). The protected ingestion job, which
  already verifies PR artifacts before writing `prs/{number}/`, verifies
  host submissions the same way and writes them. A push needs only the Git
  credentials the host already has; **no host holds a bucket writer token**,
  and the "client rule" prefix restrictions become server-side checks.
- **Git is the queue.** A submission that is not ingested yet stays in the
  repository; ingestion catches up on the next run. Local `pending-upload/`
  replay is no longer needed for writes.
- **Local reads by availability.** Pre-push reuse and `ci-local --plan` read
  R2 if a read-only credential is present; without one they reuse nothing and
  run the cells. A read-only leak exposes only test reports.
- **Operator work runs as workflows.** Provisioning, `usage`, `test-real`
  (live conditional writes), `import-notes` (Phase 7) and retirement (Phase 9)
  become `workflow_dispatch` jobs in protected environments holding the
  management or retirement token. A host with the management token can still
  run them locally (availability logic), but the plan's path is Actions.
- **What stays local:** native Windows/WSL2 proof on the rigs (no R2
  involved), and the one-time act of putting credentials into GitHub.

Consequences to decide:

1. **Decided: no App.** Creating the bucket tokens and setting them as GitHub
   secrets is a one-time author task (dashboard or `provision apply` from any
   host with the management token, then `gh secret set`). Only recurring
   work moves to Actions.
2. **Ordering: secrets before merge, and fix `is_configured` anyway.** The
   plan sets the secrets before the branch merges. GitHub hands an *empty*
   value for any secret a run cannot see, and today that reads as `paused`.
   On a fork PR that is harmless: `paused` reuses and publishes nothing, so
   the PR runs its cells (with a misleading warning), and the post-merge run
   proves all four environments anyway because fork evidence is never
   ingested. It matters on `main`: a deleted or renamed secret, or a new job
   that forgets its environment, turns a post-merge run `paused`, so it
   publishes nothing and the bootstrap refuses. It should read as
   unconfigured and fail loudly where a secret is required.
3. **Code already written for host writes** (`scripts/ci-push/bucket.rs`,
   `ci-seed`, `cross-check`'s `publish-receipt`, pending replay) changes from
   writing R2 to writing the submission ref; ingestion gains a
   host-submission source. This is new r2 work, placed before Phase 7.
4. **Submission trust: the submitter must be allowed to merge into `main`,
   resolved live from GitHub** (author, 2026-11-19: not the author's
   signature, and not a static list).
   - A submission is a short-lived branch, `evidence/inbox/<id>`, pushed with
     the change. Branch pushes are recorded in GitHub's repository activity
     (`GET /repos/{o}/{r}/activity`), whose `actor` is the
     GitHub-authenticated identity that pushed. That is the submitter.
   - At ingest time, default-branch code asks GitHub whether that actor may
     merge into the default branch: their repository permission
     (`collaborators/{actor}/permission`, at least write) combined with the
     active rulesets targeting the default branch and their bypass actors
     (`rules/branches/main`, `rulesets/{id}`). Today that resolves to
     `yankeeinlondon` alone (only collaborator, `admin`; ruleset
     `protect-your-bacon` requires status checks, bypass for the admin role
     via pull request). Granting or removing merge rights changes who is
     trusted with no change here.
   - It then checks what can be checked: the head commit the submission
     claims exists here and its tree matches, every report digest matches
     its bytes, each cell's key matches that head and environment. Then it
     writes to R2 and deletes the inbox branch.
   - Rejected submissions (unknown actor, actor not merge-capable, failed
     check) are listed in the ingest summary, never written.
   - Revoking one host is revoking that host's GitHub credential (its SSH key
     or token); no evidence-specific keys exist.
   - Like a token, this proves who submitted, not that the tests really
     passed.
   - Every workflow that triggers on branch pushes must ignore
     `evidence/inbox/**`: today `pr-health.yml` (`branches-ignore: [main]`)
     would run on each submission. Workflows that a push triggers run the
     *pushed* branch's workflow file, so ingestion is never push-triggered.

If adopted, the per-host writer credentials, self-enrollment, and host files
below shrink to the *read-only* credential, obtained by availability.

**Functionality compared with direct host writes:**

| Capability | Direct host writes | Submissions + ingest | Kept by |
|---|---|---|---|
| PR CI reuses cells the host just proved | reads R2 at planning | evidence not in R2 until ingest | planning also reads open inbox branches, applying the same checks read-only |
| Post-merge reuses `ci-seed` Windows/WSL2 proof | reads R2 | same latency | post-merge planning reads inbox branches too |
| Host B reuses host A's not-yet-ingested proof | immediate | after ingest | reads inbox branches when present; otherwise runs the cells |
| Revoke one host | revoke its token | revoke its GitHub SSH key/token | GitHub |
| Writes when the bucket is down | queued locally | queued in Git | — |
| Prefix rules (`main/`, `anchors/`, `releases/`) | client-side only | enforced by ingest | — (gain) |
| Repository size | unaffected | report bytes pass through Git | inbox branches deleted after ingest; `git fetch` should exclude `evidence/inbox/*` (negative refspec) so clones do not download them |
| A single component that must work | each host | the ingest job | an outage delays evidence, loses none |

Net: no capability is lost if planning reads inbox branches. The cost is a
second read path in planning and a short window between push and ingest.

**Who gets a writer credential** (superseded if the proposal above is adopted). Bucket write access belongs to an
identity, not to a kind of machine: **every host on which `yankeeinlondon`
commits and pushes gets a host file**, each with its own separately revocable
token, because the pre-push hook on that host writes evidence directly.
Whether a host also serves as a test rig is irrelevant. A host used only as a
`cross-check` target, never pushed from, needs none: its results are fetched
over SSH and published by the host that ran `cross-check`. Contributors under
any other identity get no writer credential; their evidence comes from CI.
### Availability, not host roles

No tool, recipe or plan step branches on *which* host it is on. There is no
"operator host", no host list, and no rig/developer distinction. The set of
hosts grows (bolt, shazam, build-linux, build-win, build-wsl, build-ubu, ubu,
…), and the management token is expected on most of them. Every step asks
what is **available here** and acts on that:

```mermaid
flowchart TD
  S[step needs bucket write] --> H{host file present<br/>and valid?}
  H -- yes --> W[write]
  H -- no --> M{management token present<br/>with Account API Tokens Write<br/>and R2 Storage Edit?}
  M -- yes --> E[self-enroll: issue this host's token,<br/>write the host file locally, owner-only] --> W
  M -- no --> F[fail: name what is missing<br/>and which permission would fix it]
```

- **Probe, don't assume.** A capability check makes harmless reads: the
  host file parses and a bucket `HEAD` succeeds; the management token
  verifies, lists permission groups, and reads its own policies. Each check
  reports present / missing / insufficient (with the missing permission
  group), never a host name.
- **Self-enrollment** (`evidence-client host enroll`, also run automatically
  by the pre-push hook when the host file is absent and the management
  token qualifies): issue a token for this host, write
  `~/.rusty-biscuit/evidence-client/config.json` locally (0600; owner-only ACL
  on Windows; refused on WSL drvfs), then prove it with a read. No SSH, no
  copying secrets between machines. The host's name appears only as the
  token's *label*, derived from the hostname, so one host can be revoked
  alone; nothing reads it back as a role.
- **Insufficient beats absent.** A token that is present but lacks a
  permission is reported as such, with the group to add, before any write is
  attempted. (This is exactly how Phase 6 failed: the token read R2 but got
  403 on the token endpoints.)
- **Make the management token account-owned.** A user-owned token cannot read
  its own policies (`GET /user/tokens/{id}` returns 9109), so its permissions
  can only be guessed from 403s. An account-owned token with Account API
  Tokens Read can read its own policy list, so the check can state exactly
  what is missing.
- **Operator phases use the same rule.** Their preflight is a capability
  check (management token sufficient, `gh` authenticated with the needed
  scopes, the expected commit on `main`), runnable from whichever host the
  agent happens to be on.
- **No capability, clear failure.** Once the authority is `r2`, a push from a
  host with neither a valid host file nor a qualifying management token
  stops and says what to provide; it never quietly pauses evidence.
  (Today's behavior with no configuration is unverified and must be
  specified.)

Phase 6A therefore enrolls whatever host it runs on, as a side effect of its
own checks; every other host enrolls itself the first time it needs to
write.

### Phase 6 cannot pass as planned

1. **The Cloudflare token lacks two of three permission groups.** It reads R2,
   but `GET /accounts/{id}/tokens` and `…/tokens/permission_groups` return 403.
   Provisioning reads those first, so even `provision inspect` fails. The
   token needs **Workers R2 Storage Edit**, **Account API Tokens Read + Write**
   (account-scoped; the code creates account-owned tokens) and **Account
   Analytics Read**.
2. **Nothing is provisioned in GitHub.** The repository has one secret
   (`BENCHER_API_KEY`), one variable (`EVIDENCE_STORE_ENDPOINT`, old service)
   and no environments. The release App does not exist.
3. **`client-bootstrap` is never created by a documented step.** The
   `operations.md` loop creates only `evidence-operator` and
   `evidence-monitoring`. A job that names a missing environment gets an
   unprotected one created on first use.
4. **The bootstrap needs `main`.** `distribute-binaries.yml` bootstrap mode and
   `evidence-client-bootstrap.yml` run only from `main`, and the bootstrap
   certifies the client at `main`'s commit. None of the r2 work is on `main`
   (`feat/fuzz-infra-release` is 36 commits ahead, no PR), so the whole branch
   must merge before the bootstrap. It also needs a green push run of `ci.yml`
   that publishes `ubuntu-latest` notes, which only the merged `ci.yml` does.
5. **Merging before the bucket and reader secrets exist breaks CI.** GitHub
   passes a missing secret as an empty variable, `is_configured`
   (`scripts/ci/evidence_client.py:84`) only checks that the name exists, the
   client rejects the empty value, and the authority reads `paused`. Bootstrap
   and push-time note publication both refuse under `paused`. Fix the check
   (empty means unset) and provision first.
6. **The pin is a second merge.** `.github/ci/evidence-client-pin.json` is
   generated from the real release, and every hosted `setup-evidence-client`
   step and the monitoring workflow need it on `main`.
7. Rigs are ready: `build-win`, `build-wsl` and `build-linux` answer
   `ssh -o BatchMode=yes`, and `build-win` has 68 GiB free.

### Phase 7 depends on commands that do not exist

The cutover `pause` and `activate` commands that write `rb/control/cutover.json`
are documented as planned (`evidence-client/docs/cutover.md`), and no document
says where they run or which credential they use. Wave 13 cannot run until
they are built, so they move into a code phase before activation.

### Phase 9 needs its own token and its own code

- `operator retire-worker-store` is not implemented, and the Cloudflare client
  has no `DELETE` method.
- Live inventory: Worker `evidence-store-development`, its D1 database
  (`960d8e9e-…`) and its R2 bucket (46 objects) belong to the old service.
  `evidence-store-restore-test` was never created. A second D1 database,
  `rusty-biscuit`, is not named by any config and **must survive**; a prefix
  match would delete it. Rate limits are Worker config and go with the Worker.
- Permissions: Workers Scripts Edit, D1 Edit, Workers R2 Storage Edit (empty
  the bucket over S3 first), Account API Tokens Read (and Write only if an
  account-owned old-service token is found). User-owned old tokens and the
  `evidence-store-acceptance` repository (needs `delete_repo`) are removed by
  the author.
- The current token cannot list KV or tokens, so nothing can yet prove which
  Cloudflare tokens belong only to the old service.

### Downstream specs

| Spec | Verdict | Main reasons |
|---|---|---|
| `2026-11-06-rust-evidence-client` | **superseded** | r2 rule 1 absorbs it; the rest targets the Worker r2 deletes |
| `2026-11-06-any-host-evidence` | **re-plan on r2** | r2 delivered the PR flow, lookups, report blobs and lint proof; its v4/plan-8 formats, snapshot freshness and "release pull request" wording are obsolete; its rig rule conflicts with r2 rule 13 |
| `2026-11-06-merge-triggered-os-runs` | **shrink to the remainder** | r2 Phase 5 delivered the push events, shared queue and promotion in `ci.yml`; still open: per-environment certification, Windows/WSL2 not waiting behind PR CI, the `ci-admission`/`ci-post-merge-record` documents, `ci-infra-retry`, seed wording |
| `2026-11-06-os-failure-reports` | **re-spec** | built on the Worker change feed, D1 run records and OIDC roles; its Wave 1 probe requires files r2 will never create and would halt the run; needs a decision on where durable run records live in R2; needs its own GitHub App |
| `2026-10-27-release-process` | **rewrite, smaller** | r2's `publish-means-release` replaces proposals; most rules are obsolete or conflict (`release-ready` recipe, `ProposalProof`, a gate that always fails); keep the pinned-test fixes, `release-guard`, and `release prepare` opening an ordinary PR |
| `2026-11-06-publish-more-channels` | **not audited in depth** | needs npm/PyPI prep (`NPM_FIRST_PUBLISH_TOKEN`, a `pypi` environment, trusted publisher) |
| `2026-11-06-rust-ci-planner` | **re-plan storage and gating** | its plan records target the Worker; R2 already holds `rb/plans/sha256/…`; decision fields it checks do not exist; r2's new callers are missing from its ledger; its Windows target conflicts with r2 rule 22; Wave 12 can leave two planners live |
| `2026-11-06-python-retirement` | **refresh inventory and gates** | r2 Phase 8 deletes modules it plans to port; both specs delete `capture-parity.ts`; release subcommands and the `release/` crate it names are gone; its stop condition is too narrow |
| `2026-10-26-change-detection` | **nearly ready** | no credentials or merges; its spike will likely stop on `insufficient-data` without report blobs; Windows/WSL2 wording must say post-merge |

Every reviewed spec that has a `plan.md` still says `status: finalized-spec`;
each should say `planned`.

## Plan rules every remaining plan adopts

1. **Declare credentials.** Plan frontmatter `env:` lists the variable names
   its agent needs (`2026-11-18-frontmatter-env-include`); bucket access always
   comes from the host file.
2. **Separate code, operator and merge phases.** A phase is one of: *code*
   (agent, local, no live writes), *operator* (agent with named credentials,
   live writes, journaled), or *merge* (author only). Live steps never share a
   phase with code.
3. **Preconditions are capability checks.** Each operator phase opens with
   an automated check of what is available, never of which host it is on:
   credentials present *and* holding the needed permissions, environments
   exist, required hosts reachable, the expected commit on `main`. A failing
   check fails the phase before any work and names what to provide.
4. **A failed phase stops the run.** The agent records the failure in the
   implementation log's frontmatter, and the loop does not advance (see Phase 1
   below).
5. **`main` is explicit.** A step that needs a workflow or setting on `main`
   names the merge it waits for.

## Order of work

```mermaid
flowchart TD
  P1[1. Pipeline and Claudine fixes] --> A0[2. Author prep]
  A0 --> R6A[3. r2 Phase 6A: provision, secrets, native proof, live write test]
  R6A --> M1[4. Merge 1: the branch]
  M1 --> R6B[5. r2 Phase 6B: bootstrap release, pin]
  R6B --> M2[6. Merge 2: the pin]
  M2 --> R7[7. r2 cutover code, then Phase 7 activation]
  R7 --> R8[8. r2 Phase 8]
  R8 --> A9[9. Author: retirement token] --> R9[10. r2 Phase 9]
  P1 --> DS[Downstream spec and plan revisions, in parallel]
```

1. **Pipeline and Claudine fixes (code).**
   - `implement-plan.md`: the agent sets `phase_failed: <N>` (with a reason) on
     the log when a phase cannot complete; `success` checks it, refuses to
     advance or commit a phase bump, and errors. `start` clears a stale flag.
   - Implement `2026-11-18-frontmatter-env-include`, and forward `env` from the
     plan in `implement-plan.md`.
   - `evidence_client.py` `is_configured`: an empty variable counts as unset,
     with a test.
   - Commit the stopped run's `ListBuckets` usage fix; restore r2's plan to
     `phase: 6`.
2. **Author prep (human).**
   - Reissue the Cloudflare management token, **account-owned**, with the
     three groups above, plus Account API Tokens Read so it can read its own
     policies; install it on whichever hosts you choose.
   - Create the release App; set `RELEASE_APP_ID`, `RELEASE_APP_BOT_LOGIN`,
     `RELEASE_APP_PRIVATE_KEY`.
   - Create `evidence-operator`, `evidence-monitoring` and `client-bootstrap`,
     each limited to `main`.
   - Restore the stored `gh` login.
   - Checkpoint: `evidence-client operator provision inspect` exits 0 reporting
     the bucket missing; `gh api user` succeeds.
3. **r2 Phase 6A (operator, before merge).** `provision apply` for the bucket,
   lifecycle rule and CI tokens; build the capability checks and
   `host enroll`, and self-enroll the host it runs on; load writer,
   reader and metrics secrets; install host files; `operator usage`; `just
   test-real` against the production bucket; native Windows L1; seed Windows
   and WSL2 notes. Checkpoint: converged journal, secrets present, live
   conditional-write test green, Windows green.
4. **Merge 1 (author).** The branch reaches `main`; a push run of `ci.yml`
   goes green and publishes `ubuntu-latest` notes. Checkpoint: all four
   `refs/notes/ci-local/*` cover the client at `main`'s commit, and CI's
   authority step prints `notes`.
5. **r2 Phase 6B (operator, after merge).** Dispatch the bootstrap build and
   the bootstrap; verify the five assets; generate the pin; check `--version`
   and `compatibility` on all four environments. The bootstrap build's run ID
   is passed to the bootstrap dispatch by the agent, not by hand.
6. **Merge 2 (author).** The pin reaches `main`; dispatch monitoring once.
7. **r2 cutover code, then Phase 7.** Build `pause`/`activate` (and decide where
   they run and with which credential) in a code phase; then Phase 7 Wave 13.
8. **r2 Phase 8** unchanged, plus correcting the docs contradictions listed in
   *Docs to correct*.
9. **Phase 9 prep.** Code: `Method::Delete`, `retire-worker-store` reading only
   `CLOUDFLARE_RETIREMENT_API_TOKEN`, deletions pinned to exact names and ids
   with a must-survive list. Author: create the short-lived retirement token
   (not named with the `rusty-biscuit-evidence-` prefix), revoke user-owned old
   tokens, decide on `evidence-store-acceptance`.
10. **r2 Phase 9**, then the author revokes the retirement token.

Downstream revisions (the table above) can be written in parallel with steps
2–10; none of those specs runs before r2's Phase 8.

## Docs to correct

- `evidence-client/docs/operations.md`: create `client-bootstrap` with the
  others; state that local bucket access uses the host file; name which hosts
  get one.
- `docs/distribution.md`: bootstrap `verify` does run the client and reads
  `EVIDENCE_R2_READ_*`; add the release App items to the credentials table.
- `.claude/skills/rust-devops/`: host credentials, not only the writer
  environment.
- r2's spec says writers use a repository secret and rigs hold tokens; the
  docs (environment secret, rigs hold none) are right. Record the departure in
  the implementation log; leave the spec as decided.

## Decisions needed

Decided 2026-11-19:

- `2026-11-06-rust-evidence-client` is abandoned as superseded by r2; r2's
  `next_spec` and any-host's `depends_on` skip it.
- `2026-10-27-release-process` shrinks to the pinned-test fixes,
  `release-guard`, and `release prepare` opening an ordinary PR.
- Writer credentials go to every host on which `yankeeinlondon` commits and
  pushes (see *Who gets a writer credential*), obtained by availability, not
  by a host list (see *Availability, not host roles*).

Still open:

1. **os-failure-reports run records:** written by `evidence-ingest` under a
   new R2 prefix (and owned by which spec)?
2. **`2026-11-18-frontmatter-env-include` open questions:** keep the name
   `env`; and should a document be able to require a variable to be set?
