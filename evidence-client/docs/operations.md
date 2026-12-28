# Operating the evidence bucket

This page is for the person who sets up and watches the Cloudflare account
that holds CI evidence. It shows how to create the bucket and its
credentials, hand a credential to a new host or to GitHub, check that the
account stays inside Cloudflare's free allowances, and measure what the
bucket holds. Every task is one `evidence-client operator` command; each
section below starts with the command and then explains what it checks.

You need the `evidence-client` binary (see [installation](installation.md))
and, for everything but the inventory, a Cloudflare API token that can
manage the account. No command here prompts, and none takes a credential as
an argument.

## Terms used on this page

- **Cloudflare account ID**: the 32-character hex ID of the Cloudflare
  account (dashboard, right-hand column of the account home). Treated as a
  secret here: no command prints it.
- **API token**: a Cloudflare credential with a name, an ID, a secret
  *value* (shown once, at creation), and *policies* that say what it may do.
  A **permission group** is one named right inside a policy, such as
  `Workers R2 Storage Bucket Item Read`. An **account token** belongs to
  the account rather than to a person, so it outlives any one login.
- **R2** is Cloudflare's object storage; a **bucket** holds the objects.
  Its **storage class** is `Standard` or `InfrequentAccess`; only
  `Standard` is covered by the free allowance.
- **Public access** to a bucket is either the **r2.dev URL** (a public
  Cloudflare-hosted address) or a **custom domain** connected to it. The
  evidence bucket must have neither.
- A **lifecycle rule** makes Cloudflare delete (or move) objects
  automatically, for example "delete objects under this prefix 14 days after
  they were written".
- **S3 credentials** are the access key ID and secret access key the
  client's S3 transport signs requests with. R2 derives them from an API
  token: the access key ID is the token's ID and the secret access key is
  the SHA-256 hex digest of the token's value (Cloudflare's "Get S3 API
  credentials from an API token"). The commands below write both for you.
- **Class A** and **Class B** operations are how R2 bills requests: writes
  and listings are Class A, reads are Class B, deletes are free.
  **GB-month** is storage averaged over a month.
- A **GitHub environment** is a named set of secrets that only jobs naming
  it can read, optionally only from chosen branches. A **repository secret**
  is readable by any workflow job of the repository.

## The order of things

```mermaid
flowchart TD
    token[Create a management API token<br/>in the Cloudflare dashboard] --> inspect[operator provision inspect]
    inspect --> drift{Anything drifted?}
    drift -- yes --> fix[Fix it by hand in the dashboard] --> inspect
    drift -- no --> apply[operator provision apply --host NAME]
    apply --> files[Secret files in<br/>~/.rusty-biscuit/evidence-client/operations/secrets]
    files --> github[gh: environments and secrets]
    files --> hosts[Copy each host-NAME.config.json<br/>to its host]
    github --> monitor[Evidence monitoring workflow<br/>runs operator usage by dispatch]
    hosts --> inventory[operator inventory<br/>once evidence is written]
```

## Provide the management credentials

Operator commands read two environment variables and nothing else:

| Variable | Holds |
| --- | --- |
| `CLOUDFLARE_ACCOUNT_ID` | the account ID |
| `CLOUDFLARE_API_TOKEN` | a management API token |

Create the management token on the account's own **API Tokens** page in the
Cloudflare dashboard (**Manage Account → Account API Tokens**), which makes
an account token. A token from **My Profile → API Tokens** is a user token:
it belongs to a person, and `preflight` and `apply` refuse it whatever its
permissions are. Give the account token these account permissions:
`Workers R2 Storage: Edit` (bucket, domains, lifecycle),
`Account API Tokens: Edit` (create and list tokens), and
`Account Analytics: Read` (usage). Keep it out of shell history, for example
by reading it from your password manager:

```sh
export CLOUDFLARE_ACCOUNT_ID="$(op read op://ops/cloudflare/account-id)"
export CLOUDFLARE_API_TOKEN="$(op read op://ops/cloudflare/management-token)"
```

A missing or malformed variable stops every command with exit 2 before
anything is sent, and the message names the variable, never its value.
These are separate from the bucket's object credentials (`EVIDENCE_R2_*`),
which the inventory uses instead.

## Provision the bucket

```sh
evidence-client operator provision preflight --output json
evidence-client operator provision inspect          # read-only
evidence-client operator provision apply --host mac-studio
```

`preflight` verifies the active account-owned token, its account grant for
R2 storage and account token writes, successful token read access, and
Analytics Read. It returns a SHA-256 fingerprint of the account ID.
`apply` does the same checks before opening its journal. `inspect` reads
the account and reports every resource. `apply` creates
what is missing and is safe to run again: a second run that finds
everything in place sends no write at all. Both print an
`operator_provision` document (`--output json`) or a table:

```json
{"bucket":"rusty-biscuit-evidence","findings":[{"detail":"storage class Standard","name":"rusty-biscuit-evidence","resource":"bucket","status":"ok"},{"detail":"created; its secret is only in /home/me/.rusty-biscuit/evidence-client/operations/secrets/writer.env","id":"4f1c…","name":"rusty-biscuit-evidence-writer","resource":"token","secret_file":"/home/me/.rusty-biscuit/evidence-client/operations/secrets/writer.env","status":"created"}],"kind":"operator_provision","mode":"apply","state":"converged","writes":1}
```

Each finding has a `status`:

| Status | Meaning | What apply does |
| --- | --- | --- |
| `ok` | present and as required | nothing |
| `missing` | absent | creates it |
| `tolerated` | present, not this client's, harmless | keeps it, never adds it |
| `drift` | present and wrong | refuses the whole apply |
| `created` | made by this apply | — |

The overall `state` is `converged`, `missing` (inspect only), or `drift`.
**Apply never modifies, deletes, or revokes anything.** If anything has
drifted it changes nothing at all and exits 1; you fix the drift by hand in
the dashboard and run it again. Apply reads everything before its first
write, so an unreadable or malformed answer from Cloudflare also leaves
nothing applied (exit 7, naming the request and the offending field).

### What is required

- **The bucket** `rusty-biscuit-evidence`, storage class `Standard`, in the
  default location. Apply creates it if absent. A bucket with another
  storage class is drift.
- **No public access**: the r2.dev URL disabled and no custom domain. Either
  one is drift; new buckets have neither.
- **One lifecycle rule**, `rb-superseded-grace`: delete objects under
  `rb/superseded/` 14 days after they were written. These are the grace
  copies retention seals before it deletes a revision (see
  [Retention](retention.md)). A rule is recognized by what it does, so a
  rule with this exact effect under another ID also counts.
  - Cloudflare gives a new bucket a rule named `Default Multipart Abort
    Rule` that aborts multipart uploads left incomplete for 7 days. It never
    touches a stored object (and this client does not use multipart
    uploads), so it is `tolerated`: apply keeps it when it writes the
    lifecycle and never adds it when it is absent.
  - Every other rule is drift, including a grace rule with the wrong prefix
    or age, a disabled one, and any storage-class transition: an unexpected
    rule could delete or move evidence, and nothing removes it for you.
- **Tokens**, each separately revocable and named after the bucket:

  | Token | Policy | Secret file |
  | --- | --- | --- |
  | `rusty-biscuit-evidence-writer` | Item Read + Item Write on this bucket | `writer.env` |
  | `rusty-biscuit-evidence-reader` | Item Read on this bucket | `reader.env` |
  | `rusty-biscuit-evidence-metrics` | Account Analytics Read, no object access | `metrics.env` |
  | `rusty-biscuit-evidence-host-NAME` | Item Read on this bucket | `host-NAME.config.json` |

  A token must be active and hold exactly that one policy. A wrong scope,
  an inactive token, two tokens with the same name, and any other token
  whose name starts with `rusty-biscuit-evidence-` are drift. Host tokens
  of hosts you did not name this time are still recognized and checked.

### Secret files

A created token's secret is written only to a new file under
`~/.rusty-biscuit/evidence-client/operations/secrets/` (change it with
`--secrets-dir`). The file is owner-only, held to the same rules as the
host configuration: mode 0600 on Unix, an ACL granting only you, `SYSTEM`,
and `Administrators` on Windows, with you as its owner even when an elevated
shell would make `Administrators` the owner of new files, and never on a WSL
drvfs (`/mnt/c`) volume. Apply checks that the directory can hold such
files, and that no file it would write already exists, **before** it
creates any token, so a secret is never lost to a refused file. Nothing
overwrites a secret file; move an old one away first. No secret, and no account ID, appears on
stdout, stderr, or in the journal.

If a create fails partway (exit 7), run `inspect`: a token that exists but
whose file was not written must be revoked by hand, because its value
cannot be read again. Writes are sent exactly once for the same reason.

## Issue a host token

Name the host when you apply; each host gets its own token, so revoking one
host never affects another or rewrites past evidence:

```sh
evidence-client operator provision apply --host build-linux
```

Host names are 1 to 40 lowercase letters, digits, and inner hyphens. The
file `secrets/host-build-linux.config.json` is a ready host configuration.
Copy it to that host as `~/.rusty-biscuit/evidence-client/config.json` over
an encrypted channel and make it private there:

```sh
scp ~/.rusty-biscuit/evidence-client/operations/secrets/host-build-linux.config.json \
    build-linux:.rusty-biscuit/evidence-client/config.json
ssh build-linux chmod 600 .rusty-biscuit/evidence-client/config.json
```

On Windows the file under the user profile inherits an owner-only ACL; the
client refuses it otherwise (see [Recording](recording.md#configuring-the-bucket)).
Delete the copy in `secrets/` once it is installed. To retire a host,
revoke its token in the dashboard; the next `inspect` reports it `missing`
only if you name that host again.

A host that pushes commits or runs `just cross-check` also stores results, so
it needs the writer key: see
[the writer key of a host](recording.md#the-writer-key-of-a-host). So does a
host that runs `just ci-seed`
([run what `main` owes on your own machine](open-work.md#run-what-main-owes-on-your-own-machine)).

## Set the GitHub environments and secrets

The client never calls GitHub for this; run these `gh` commands yourself
from the repository checkout. First create the one protected environment,
admitting only the `main` branch:

```sh
gh api -X PUT "repos/{owner}/{repo}/environments/evidence-operator" \
  -F 'deployment_branch_policy[protected_branches]=false' \
  -F 'deployment_branch_policy[custom_branch_policies]=true'
gh api -X POST "repos/{owner}/{repo}/environments/evidence-operator/deployment-branch-policies" \
  -f name=main -f type=branch
```

Then load the secret files (`gh secret set -f` reads `NAME=value` lines):

```sh
cd ~/.rusty-biscuit/evidence-client/operations/secrets
gh secret set -f writer.env --env evidence-operator   # EVIDENCE_R2_*, protected jobs only
gh secret set -f metrics.env --env evidence-operator  # CLOUDFLARE_METRICS_API_TOKEN, CLOUDFLARE_ACCOUNT_ID
gh secret set -f reader.env                           # EVIDENCE_R2_READ_*, repository secrets
```

The writer credential lives only in the `evidence-operator` environment, so
only the protected jobs that name it (ingestion, promotion, retention,
monitoring, operator workflows, and the release job) can read it, and only
when running from `main`. The read-only credential is a repository
secret, readable by same-repository pull-request jobs; a leak exposes only
test reports. Delete the `.env` files once they are loaded.

## Record deployment setup

On the author host, record the exact canonical main SHA, run `provision
preflight --output json`, and inspect the production bucket. Confirm that
it is private Standard storage and that the lifecycle rule covers only
sealed objects under `rb/superseded/` for 14 days. If the lifecycle rule is
the only missing resource, apply it and inspect again. Confirm that both
GitHub environments admit only main, and inspect the active inbox ruleset
and matching default-branch bypass with an identity that can see the full
rules. Record positive reads using the repository reader, the protected
writer, and the account metrics credential separately. The account-owned
management token stays on the author host.

Commit the redacted setup receipt at
`.github/ci/evidence-setup-receipt.json` and record that commit and the
file's SHA-256. The file uses `kind: evidence_setup_receipt` with
`schema_version: 1` in JSON. Record these fields:

| Fields | Meaning |
| --- | --- |
| `repository`, `repository_id`, `main` | Canonical repository name and ID, and the exact main SHA inspected during setup |
| `account_fingerprint`, `bucket`, `storage_class`, `private` | Fingerprint from preflight, `rusty-biscuit-evidence`, `Standard`, and `true` |
| `lifecycle` | `{"id":"rb-superseded-grace","prefix":"rb/superseded/","days":14}` |
| `environments`, `inbox_ruleset` | Exact numeric IDs for `client-bootstrap`, `evidence-operator`, and the inbox ruleset |
| `capabilities` | Set each confirmed capability to `"proven"`. Include `storage_management`, `account_tokens_read`, `account_tokens_write`, `analytics`, `repository_reader`, `operator_writer_read`, `metrics_reader`, `default_branch_only`, `inbox_ruleset`, and `main_bypass`. |
| `monthly_growth_bytes`, `growth_basis` | Estimated additions in a month for `release_pins`, `post_merge_runs`, `conflicts`, `orphan_revisions`, and `grace_copies`. Record the measurements and cleanup cadence behind those estimates. |

After the bootstrap pin merges, dispatch `operation=acceptance` in
**Evidence cutover** with the exact current SHA, `setup-receipt-ref`, and
`setup-receipt-sha256`. The runtime verifies the receipt, current GitHub
resource IDs and environment branch policies, and the writer's bound bucket
and account. The single required `just test-real` run exercises conditional
writes and deletes the disposable object under `rb/acceptance/<run-id>/`.
The acceptance receipt includes the observed bucket inventory and its
projected usage. Run monitoring separately to get the account-wide meters.
Keep these live receipts outstanding until the corresponding runs succeed.

## Check usage

```sh
evidence-client operator usage
```

This reads Cloudflare's account analytics for the current calendar month
(UTC) across **every bucket in the account**, because the free allowance is
shared, and compares the totals with the free allowances:

| Meter | Free allowance | How it is measured |
| --- | --- | --- |
| Storage | 10 GB-month (10,000,000,000 bytes) | each bucket's peak payload plus metadata this month, summed: an upper bound on the month's average |
| Class A operations | 1,000,000 | `PutObject`, `CopyObject`, `ListObjects`, multipart uploads, bucket configuration writes |
| Class B operations | 10,000,000 | `GetObject`, `HeadObject`, bucket configuration reads |
| (free) | — | `DeleteObject`, `DeleteBucket`, `AbortMultipartUpload` |

An operation type the client does not recognize is counted as Class A, to
be safe, and listed under `unclassified`. Some operations belong to the
account rather than to a bucket: Cloudflare reports `ListBuckets` with an
empty bucket name. Those count toward the meters like any other and are
totaled under `account_operations`, never as a bucket.

| State | When | Exit |
| --- | --- | --- |
| `ok` | every meter below 70% | 0 |
| `alert` | any meter at 70% or more (699,999 Class A operations is 69.9%: ok; 700,000 is 70%: alert) | 1 |
| `unavailable` | the metrics could not be read: an auth failure, a transport error, a malformed answer, an analytics error, or an answer that may be truncated | 7 |

`unavailable` is never reported as `ok`. Nothing upgrades the plan or
deletes evidence at any threshold: an alert is for you to decide on. The
`operator_usage` document carries the period, each meter (`used`,
`allowance`, `per_mille`, `alert`), per-bucket totals, the
`account_operations` totals, and a `reason`.

**Where a reader's operations come from.** Usage is an account total; to
see what one reader contributes, run it with its own counts. The OS failure
reporter is the one reader that lists (Class A) on every run: each
`failure-report preview` or `evaluate` ends with an `Evidence bucket:` line
of its object reads, version checks, listing pages, and bytes, and the
reporter workflow's run summary shows the same line
([runbook](../../docs/cicd/os-failure-reports.md#retention-and-cost)).

### The monitoring workflow

`.github/workflows/evidence-monitoring.yml` runs this command by manual dispatch
on the default branch only, in the `evidence-operator`
environment (it maps `CLOUDFLARE_METRICS_API_TOKEN` to
`CLOUDFLARE_API_TOKEN`). The metrics token reads analytics only and holds
no object access. An alert or an unavailable result fails the job with an
annotation and a run-attempt usage receipt. The workflow runs outside the merge
gate. An absent client pin also reports the metrics as unavailable.

## Inventory the bucket

```sh
evidence-client operator inventory
```

The inventory reads the bucket with the **object** credentials
(`EVIDENCE_R2_*`, `EVIDENCE_R2_READ_*`, or the host configuration file),
never writes, and does not depend on the evidence authority. It lists every
object under `rb/` to the last page and reports objects and bytes per class:

| Class | Objects |
| --- | --- |
| `indexes` | cell indexes under `rb/main/`, `rb/prs/`, `rb/branches/` |
| `pointers` | other objects there, such as main's `latest.json` |
| `revisions` | record revisions |
| `release_pins` | release manifests, pin pages, and pinned records under `rb/releases/` (these accumulate) |
| `grace_copies` | sealed copies under `rb/superseded/`, which the lifecycle rule expires |
| `sweeps` | sweep manifests and the sweep pointer under `rb/maintenance/sweeps/` |
| `maintenance` | other retention pages and certificates |
| `blobs` | reports, listings, and completion records |
| `run_records` | an admitted attempt's `admission.json`, `post-merge-record.json`, and `manifest.json` under `rb/runs/<run>/<attempt>/` |
| `run_index` | the admitted-commit index under `rb/runs/by-head/` (start markers and references) |
| `run_audits` | hosted ingestion audits under `rb/runs/<run>/<attempt>/audit/` |
| `anchor_certifications` | historical coverage certifications under `rb/runs/anchor-certifications/` |
| `promotions`, `anchors`, `control`, `plans`, `legacy`, `release_results` | their areas |

`plans` holds the CI planner's stored selections, their lookup records,
and conflict markers ([plan transport](plan-transport.md)); the maintenance
sweep prunes them ([retention](retention.md#plans)).

Run records and their index are never deleted, so these four classes only
grow: about 2 KiB per admitted attempt plus its record (see
[storage.md](storage.md#run-records)).

It also reads every indexed record and reports `mixed_outcome_records`
(records still holding both a pass and a failure: retained conflicts, and a
latest pass kept beside a later failure), an `evaluation_estimate`
(`record_gets`: the index and revision reads one evaluation of every
indexed cell makes; `proof_gets_upper_bound`: the distinct report and proof
blobs the passes cite, which bounds the blob reads when an evaluation
caches by digest; `run_index_heads`: the admitted commits with run-record
index entries, one listing each for a reader that enumerates them;
`run_record_gets_upper_bound`: the reads that verifying every indexed
attempt makes, five per finished attempt and four per unfinished one), the share of the 10 GB allowance the bucket's bytes use,
the requests it made, and the S3 transport's request counts by class
(`transport`). An index or record that does not validate is listed in
`unreadable` rather than counted. It is a report, not a decision; account
usage, including other buckets, comes from `operator usage`.

## The operations journal

`provision apply`, `usage`, and `inventory` each append one line to
`~/.rusty-biscuit/evidence-client/operations/journal.jsonl` (change it with
`--journal PATH`). The journal is opened, and checked owner-only, before
anything is changed, so a change is never made that could not be recorded;
an existing journal that others can read is refused (exit 2). Lines are
never rewritten:

```json
{"command":"operator provision apply","kind":"operator_journal_entry","outcome":"converged","resources":["bucket:rusty-biscuit-evidence","lifecycle-rule:rb-superseded-grace","token:rusty-biscuit-evidence-writer:4f1c…"],"result":{"kind":"operator_provision","…":"…"},"time":1794700800,"timestamp":"2026-11-15T00:00:00Z"}
```

`outcome` is the run's state (`converged`, `drift`, `ok`, `alert`,
`unavailable`, `completed`) or `error`, with the error in `result`. A line
that would contain the API token or the account ID is refused and nothing
is written.

## Exit codes

| Code | `provision inspect` | `provision apply` | `usage` | `inventory` |
| --- | --- | --- | --- | --- |
| 0 | read completed | converged | ok | completed |
| 1 | — | refused: drift | alert | — |
| 2 | missing or invalid credentials, host names, or paths; nothing sent | the same, or a secret file already in place | missing credentials or an unprotected journal | no object credentials |
| 7 | Cloudflare refused or could not answer, or answered malformed | the same | unavailable | the bucket could not be listed |

## Testing against a fake API

`CLOUDFLARE_API_BASE_URL` overrides the API base
(`https://api.cloudflare.com/client/v4`), as it does for Wrangler. Any
`https://` URL is accepted; plain `http://` only to `127.0.0.1`,
`localhost`, or `[::1]`, so a token never crosses a network unencrypted.
The package's L1 tests point it at a loopback fake. Reads are retried on
transport errors, 429, and 5xx with an injected delay; writes are sent
once.

## Retire the legacy Worker

Use the protected [retirement workflow](retirement.md) after cutover and
recovery. It admits the current main, verifies the release pin and the
comparison and recovery runs, and checks the current Cloudflare identities
against a successful inventory before applying it.
