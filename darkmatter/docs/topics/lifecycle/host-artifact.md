# Host Lifecycle Artifacts

A host that runs Darkmatter lifecycle stacks can name its own events, rename
Darkmatter's, decide which globals each event may read, and accept verbs the
`md` host ignores. Claudine does all four: `composed` is `start`, `failed` is
`blocked`, it adds `success`, `failure`, and `loop`, and its stacks may
`say`, `retry`, or `proxy`. The editor (DMLS) cannot run the host's Rust
registration, so the host writes that registration down as data: a **host
lifecycle artifact**, a JSON file in the host's registration bundle. DMLS reads
it and types every lifecycle expression with the host's events and verbs,
through the same library walk the host's runtime uses.

With Claudine's artifact in place, the editor shows exactly what a Claudine
launch reports for this document (with `[expressions] strict = true` the
second call is a `expression/arguments/ambiguous`, `expression/arguments/invalid-type`, `expression/arguments/missing`, `expression/arguments/too-many` warning, and the first is
silent):

```yaml
---
$schema:
  count: number
count: 1
success:
  - when: count
    then:
      - say: "{{ min(count, 5) }}"   # silent: the guard proves `count` present
      - set:
          count: 7
      - say: "{{ min(count, 6) }}"   # warns: the write ended the guard's fact
---
```

Without the artifact, DMLS knows only the `md` host: `success` is ordinary
frontmatter, `say` is a verb `md` ignores, and both calls warn.

## Where the artifact lives

The artifact is one member of a host's [registration bundle](../host-registration.md):
the manifest's `lifecycle` field names it, and its digest is listed with
every other member. A document gets the host's lifecycle only when a usable
registered host's trigger matches it, wherever the document lives. Nothing in
a schema root names a host: a `globals.lifecycle.json` found there (an older
host install left one beside a `globals.yaml`) is an ordinary file.

```mermaid
flowchart LR
    R["Host's Rust registration<br/>(EventRegistry + parse options)"] -->|lifecycle_artifact| A["globals.lifecycle.json"]
    N["namespace-schema files<br/>(and the libraries they import)"] -->|namespace_catalog_hash| A
    A -->|HostLifecycleProfile::from_artifact_at| P["Rebuilt registry<br/>and parse options"]
    P -->|lifecycle_call_checks| D["DMLS diagnostics"]
    R -->|lifecycle_call_checks| L["Host's launch check"]
```

## Shipping it with a host registration

```yaml
# ~/.acme/registration/manifest.yaml
kind: darkmatter-host
format_version: 3
host: acme
# …
files:
    - ./schemas/run.yaml           # kind: namespace-schema
    - ./functions/project.yaml     # kind: expression-schema (optional; companion derived)
lifecycle: ./globals.lifecycle.json
# digests: one per listed member, lifecycle, and derived .facts.json companion
```

Lifecycle scope — event names, allowed actions, and which globals each event
sees — lives exclusively in this artifact. Callable catalogs
(`expression-schema` and `mutation-schema`) disallow `when` and never add
lifecycle action keys or alter event availability; host-defined actions are
not supported in host registrations.

The loader holds the artifact to the rules [below](#reading-it), and two
more: the artifact's recorded host must equal the manifest's `host`, and a
stale, missing, or refused artifact refuses the **whole** registration with a
`integration/conflict`, `integration/malformed`, `integration/missing-file`, `expression/unknown` warning (no partial lifecycle, globals, or triggers
are used). See
[How a registration loads](../host-registration.md#how-a-registration-loads).

Claudine publishes its artifact with the rest of its registration, from the
files compiled into its binary, to one tree at fixed paths:
`~/.claudine/registrations/darkmatter/manifest.yaml` and, beside it,
`globals.lifecycle.json` and `schemas/…`. It publishes during `claudine setup`
and when `claudine registrations publish` runs (Claudine's `just install`
calls it); no other `claudine` command touches the files. A publish replaces
only the members whose bytes changed and writes the manifest last, so a
reader that meets a publish in progress finds a member that does not match
its digest and refuses the host for that read rather than pairing a new
trigger with an old artifact. See
[The published host registration](../../../../claudine/docs/topics/schemas.md#the-published-host-registration)
in Claudine's documentation.

```mermaid
flowchart TD
    P[claudine setup, or<br/>claudine registrations publish] --> C{every member already<br/>matches the inventory?}
    C -- yes --> N[write nothing]
    C -- no --> W[replace each changed member,<br/>remove members no longer listed]
    W --> M[replace the manifest, last]
```

## What the artifact records

| Field | What it carries |
|---|---|
| `events` | Darkmatter's five events (each with the host's spelling as `name`), then the host's own in registration order, with `position` and `role`, the admitted action types, and the event's globals view (`scope` and each declaration's `root`, `description`, and `availability`) |
| `outcome_pair` | The host's success and failure alternatives and the explicit-error downgrades, or `null` |
| `host_globals` | The late globals the host adds after `err` and `timing` (Claudine's `loop` and `group`) |
| `global_catalog` | Whether the host types those globals with its namespace catalog. Registration requires every `host_globals` name to be a namespace the bundle declares either way (see [Reading it](#reading-it)) |
| `unknown_verbs` | `"reject"`, `"ignore"`, or `{ "ignore_unprovided": [verbs] }` |
| `effects` | The effect names the host accepts in a literal `effect` operand |
| `errors` | The error codes the host registers, sorted by `code`, each with the names of the `err.detail` fields that code declares (`[]` when the host publishes none). DMLS completes and checks a handler's `err.code` comparisons and `err.detail` reads from it; see [Error codes in a handler](#error-codes-in-a-handler) |
| `catalog_hash`, `format_version` | The hash of the namespace catalog the artifact was generated for, and the format (`3`) |

`catalog_hash` is `config::registration::namespaces::namespace_catalog_hash`
of a map from each namespace file, and each bundled file its preparation
read, to the BLAKE3 digest of its bytes (`namespaces::member_digest`), keyed
by bundle-relative path. Editing a namespace file, or a library one imports,
makes the artifact stale. An artifact whose `format_version` is `1` (the
earlier format, which hashed a single catalog file) or `2` (the format
before `errors`) is refused; the host regenerates and republishes it.

An `errors` entry looks like this:

```json
{ "code": "expression/unknown", "detail": ["path"] }
```

An availability is `"available"`, `"execution-dependent"`, or
`{ "unavailable": { "code": "claudine.event-has-no-error", "parameters": {} } }`.
The writer sorts every object's keys, pretty-prints, and ends with one
newline, so the same registration always writes the same bytes. An effect
name matches when its lowercase letters and digits equal a recorded name's
(`Electronic_Hit_FX1` matches `electronic-hit-fx1`), the rule Playa's own
lookup falls back to.

## Writing it from a host

The host passes its parse options (which hold its registry), the effect names
it knows, and the namespace catalog's hash to one call:

```rust
use std::collections::BTreeMap;
use darkmatter::config::registration::namespaces::{member_digest, namespace_catalog_hash};

let digests = BTreeMap::from([("schemas/run.yaml".to_string(), member_digest(RUN_NAMESPACE.as_bytes()))]);
let text = darkmatter::lifecycle::host_profile::lifecycle_artifact(
    &parse_options,             // the host's LifecycleParseOptions
    playa::SoundEffect::all_names(),
    &namespace_catalog_hash(&digests),
);
```

A host that registers error codes publishes them with
`lifecycle_artifact_with_errors`, which takes the same three arguments plus
one `(code, detail field names)` pair per code. Generate the pairs from the
host's own code registry, never from a hand list, so the editor agrees with
what the host reports at run time; Claudine passes every row of its
diagnostic registry:

```rust
let errors: Vec<(&str, &[&str])> = CODES.iter().map(|spec| (spec.code, spec.detail)).collect();
let text = darkmatter::lifecycle::host_profile::lifecycle_artifact_with_errors(
    &parse_options,
    playa::SoundEffect::all_names(),
    &catalog_hash,
    &errors,
);
```

`namespaces::prepare_catalog` returns the same map and hash after preparing
the namespace files, so a host can generate both from one preparation.
Commit the result in the bundle, and add a test that compares it with the
committed file. The root `just shipped-schemas` rewrites Claudine's, after
loading the candidate against the namespace files' current hash. Regenerate
it whenever a namespace file, a library it imports,
the registration, the effect catalog, or the host's error codes change.

## Reading it

`HostLifecycleProfile::from_artifact_at(catalog, catalog_hash, path, artifact)`
rebuilds the registry through the same registration calls a host makes
(`rename`, `register`, `register_outcome_pair`, `declare_host_global`,
`validate`), so a registration the artifact cannot carry fails exactly as it
would in the host. The registration loader calls it with the prepared
namespace catalog and its hash, from the artifact's verified bytes;
`RegisteredHostProfile::lifecycle()` is the result.
`profile.parse_options(None)` gives the host's `LifecycleParseOptions`, and
`profile.registry()` its `EventRegistry`; pass both to
`parse_lifecycle_config_with` and `lifecycle_call_checks`. Reading is
passive: nothing in a profile runs. The profile owns everything it loaded
(its registry, catalog, host-global names, and ignored verbs), so dropping
the last holder of the profile or its registry releases them.
`profile.error_codes()` maps each published code to its detail field names.

The reader is strict. Each of these makes the whole profile unusable, with a
reason naming the file:

- the file is absent or unreadable;
- it is not strict JSON (a duplicate key or trailing content counts);
- `catalog_hash` is not the hash of the namespace catalog that was loaded,
  so a namespace file changed after the artifact was written (regenerate it);
- `format_version` is not `3`, or a field is missing, unknown, or of the
  wrong type;
- an `errors` entry has an empty code, or its code is not after the previous
  entry's in sorted order (a code listed twice included);
- `global_catalog` is `true` and a `host_globals` name is not a declared
  namespace;
- the registration is refused, such as an outcome alternative naming an event
  the artifact does not list.

Registration adds one rule on top of the reader: every root the artifact
binds must be declared. That covers each event's declaration `root` and
every `host_globals` name, whatever `global_catalog` says. A root is
declared when it is one of Darkmatter's own globals (`err`, `timing`) or a
namespace one of the bundle's `namespace-schema` files declares. An undeclared root refuses the registration. The diagnostic points at the
root string in the artifact:

```json
{ "availability": "available", "description": "Observed durations.", "root": "typo_root" }
```

gives "the lifecycle artifact `…/globals.lifecycle.json` binds `typo_root` at
`/events/0/globals/declarations/1/root`, which neither Darkmatter nor any
namespace of the host's catalog declares", at the line and column of
`"typo_root"`. `md`, `md schema validate`, and DMLS all see the same refusal
because they read the same loaded registrations. A host can run the same
check on an artifact before it publishes it with
`darkmatter::lifecycle::host_profile::undeclared_root(text, &catalog)`;
Claudine's generator does this.

## Error codes in a handler

A handler can select a classification and read that code's typed detail.
DMLS checks guards against the selected host's code inventory. The built-in
`md` and Claudine surfaces are closed, so an unknown, retired, or
out-of-surface code produces an `expression/unknown` warning on the string.
A registered external host can publish its additional codes in `errors`.
When an external host supplies no inventory, DMLS keeps an open fallback
for codes that may belong to that host.

Inside a string compared with `err.code` or `err.cause.code` using `==`
or `!=`, on either side, completion offers the active codes. The same holds
for every member that lists its values, such as `err.severity`, `err.type`, or
a guarded `err.detail.reason`: its values complete, and any other string is an
`expression/unknown` warning. The selected
classification also determines which detail fields complete within the
guarded branch.

  ```yaml
  failed:                      # the md host
    - when: "err.code == 'list/invalid-type'"
      then:
        - info: "row {{ err.detail.row }}"     # completed: number(integer) | null
        - info: "{{ err.detail.roww }}"        # warning: undeclared detail field
  ```

- **Detail.** Where a comparison `err.code == '<code>'` proves the code,
  `err.detail.` completes the fields that code declares (`err.detail.name` for `expression/unknown`), and a field it does not declare is an
  `expression/unknown` warning on the field name, such as `err.detail.namme`. A comparison proves its code
  for the conjuncts after it in a `&&` chain, a ternary's `then` branch, and
  a stack item's `then:` body (or the actions beside a dictionary's `when`),
  at any depth; never for `else:`, and `!=` and `||` prove nothing.
- **Where it applies.** Every expression in the stack is read the same way:
  a `when` guard, and a `{{ … }}` span in any action operand, whether the
  action is in a `then:` body or not. A span such as
  `say: "{{ err.type == 'agent' && err.subtype == 'plan-capped' ? err.detail.reset_at : '' }}"`
  gives Claudine's editor integration the narrow agent family and completes
  its optional `reset_at` field. Use `err.retry_at` to read the computed retry
  bound. A sequence or group written inside a Claudine document has handlers
  of its own, and they get the same completion, hover, and checks:

  ```yaml
  sequence:
    - name: checks
      group:
        tasks:
          - name: test
            shell: just test
        failure:                                  # the group's own handler
          - when: "err.code == 'shell/failed'"
            warn: "exit {{ err.detail.exit_code }}"   # checked like a root handler
  ```

  A property of your own that happens to be named `failure`, such as one under
  `with:`, is not a handler.
- **The cause.** `err.cause` is the next registered diagnostic below the
  selected one, taken from the same catalog, so its code is a registered
  code too. `err.cause.code` comparisons are completed and checked like
  `err.code` ones, and a guard `err.cause.code == '<code>'` narrows
  `err.cause.detail` the same way. Each guard narrows only its own subject:
  `err.code == 'x'` says nothing about `err.cause.detail`, and the reverse.

  ```yaml
  failure:
    - when: "err.cause.code == 'expression/unknown'"
      then:
        - say: "{{ err.cause.detail.name }}"   # completed and checked
        - say: "{{ err.detail.anything }}"     # not narrowed: open object
  ```

- **Nested fields.** For Darkmatter and Claudine's built-in classifications,
  completion and validation follow the selected template into objects and
  list elements. For example, under a `lifecycle/not-allowed/resume` code
  guard, type `err.detail.changed[0].` to see `property`, `before`, and
  `after`. Hover shows the member's type and whether it can read as `null`.
  A partial classification guard offers fields shared by every reachable
  template. The shared fields, such as `err.location.line` and
  `err.cause.related[0].note`, are available without a classification guard.
  A cause contains one event level.
- **External hosts.** A host other than `md` and Claudine publishes the names
  of its detail fields without types. Those names complete, and hover says the
  type is unknown, so a call that reads one is never reported.
- **A canceled group leg.** Claudine's `composition.cancelled` holds the
  failure that began the cancellation in `err.detail.cause`. That value is an
  error of its own, so a guard on its code types its detail:

  ```yaml
  cancelled:
    - when: "err.code == 'composition.cancelled' && err.detail.cause.code == 'shell/failed'"
      then:
        - warn: "{{ err.detail.group }} stopped: exit {{ err.detail.cause.detail.exit_code }}"
  ```

- **The run agrees.** A call the editor reports as an error in a handler is
  refused before the document's first action, because both read the same types.
- **Spelling.** A member is identified by what it selects, as the
  evaluator reads it, so a literal bracket key and a parenthesized base
  count as the dotted name: `err['code'] == '…'` and `(err).code == '…'`
  are code comparisons, and `err.detail['namme']` is checked like
  `err.detail.namme`, with the warning on the quoted key. A bracket key is
  one field even when it contains a dot (`err.detail['a.b']` reads the
  field `a.b`), and a computed key (`err.detail[name]`) is not checked.
  This differs from `current`, where only the dotted path reads a live
  member, because `err` is an ordinary object value, not a key listing.
- **Elsewhere.** Without such a guard, `err.detail` (and `err.cause.detail`)
  stays the open object Darkmatter's `err` type declares: any field is
  accepted and never flagged. Guard on a code to get its detail completions and validation. Shared
  record fields such as `err.location.file` are available without a guard.

## What the editor does without a usable artifact

A registration whose artifact is unusable is refused as a whole, so DMLS
analyzes the documents its triggers would have matched as `md` documents and
reports the registration's `integration/conflict`, `integration/malformed`, `integration/missing-file`, `expression/unknown` warning. It never claims a
narrowing it cannot prove: a host-only event is plain frontmatter and is
checked unguarded, and a verb `md` ignores contributes no guarded surface.

## Limits

- Under a host that renames an event, Darkmatter's spelling (`composed` or
  `failed` under Claudine) is not a stack. The host refuses such a document
  before anything runs, so its values are checked as plain frontmatter, and
  the rest of the document's lifecycle is not narrowed either, because the
  host's parser refuses the whole document.
- Hover, completion, and call checking share the guard's proved detail
  shape inside `then:`. The same positive proof does not apply to the
  `else:` branch. Error and cause guards apply to their own subject.

## See Also

- [Lifecycle](index.md) — events, hosts, and registration
- [Host Registration](../host-registration.md) — the manifest that names
  this artifact, and how a registered host is chosen for a document
- [Host Expression Functions](../host-functions.md) — the facts artifact, the
  same design for host functions
- [DMLS diagnostics](../../../dmls/docs/diagnostics.md)
