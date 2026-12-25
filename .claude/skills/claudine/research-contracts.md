# Research Contracts and Fleets

How Claudine's provider research is specified, run, and checked. Read this
before writing or changing a research contract, a fleet prompt, or the
`research` recipe.

Reasoning level (`claudine/docs/research/providers/reasoning-level/`) is the reference
topic. Copy its files when starting or narrowing another topic. Agent CLI
(`agent-cli/`) is the reference for a topic the generator reads: its
relations gate also runs the generator over the document.

Run `just test-prompts research_sequence_artifacts::` to check the live
rosters, lifecycle graphs, and CLI previews. `just test-prompts all` also
checks research document schemas and the agent-errors recovery policy.
The normal source suites exercise freshness and recovery with frozen
examples. They still read provider data and the schemas used by generators.

## What a topic consists of

| File | Holds |
| --- | --- |
| `docs/research/<topic>/_schema.yaml` | The properties of a research document |
| `docs/research/<topic>/_types.yaml` | The topic's named types when kept in a separate file |
| `docs/research/_types.yaml` | Types every topic shares: identifier, version, pointer, evidence, the researchers |
| `docs/research/<topic>/_relations.py` | The relations gate, until one configurable checker replaces it |
| `docs/research/<topic>/_fleet.md` | Sequence coordinator; selects the shared task roster and topic prompt |
| `docs/research/<topic>/_research.md` | Per-row prompt, freshness checks, and success validation |
| `docs/research/_provider-tasks.yaml`, `_local-runner-tasks.yaml` | Formal task projections of canonical rosters, with per-row prompt execution; parity tests enforce identical row data/order |
| `docs/research/<topic>/<slug>.md` | One research document per provider |

A fleet's root lifecycle belongs to its container. Its one root hook is the
`initialize` `set` of `research_prompt`. The fleet uses the shared roster
as its root `sequence:` source, and the roster's `template:` reads the
runtime value supplied by that hook.
Keep row-dependent hooks on `_research.md`, where `seq` holds the current
provider or runner. A failed
row stops the sequence; rerun after correcting it to skip current research.

## Running research

```sh
cd claudine
just research <topic>              # every provider in the roster
just research <topic> only=kilo    # one provider, for a pilot or a repair
```

The recipe starts one run per researcher, in parallel. When a researcher
reaches its usage limit, the others cover for it in rotation order. It ends
by checking that every rostered provider has a document that carries the
contract's revision and the fleet's stamp.

Logs are under `<repo>/.claudine/tmp/research-runs/<topic>/<time>/`.

## The contract standard

1. **Narrow types.** A closed set is an `enum`. An identifier, version, field
   path, flag, or token has a `pattern`. A plain `string` is for text a
   person reads, and is `not-empty`. `unknown` is a member of a set wherever
   research may fail to establish the fact.
2. **Named types, nested notation.** Every object is a named type declared
   in the contract's `types` table or imported from `_types.yaml`, one property
   per line. Never a quoted `{ ... }` string.
3. **A description on every property** that says something the name and type
   do not. Descriptions appear in validation errors, so the researcher reads
   them when a document is rejected.
4. **Lifecycle events communicate and validate.** See the reference prompt.

Check a contract with the lint:

```sh
python3 features/2026-09-29-update-research/prototypes/contract_description_lint.py \
    docs/research/_types.yaml docs/research/<topic>/_schema.yaml docs/research/<topic>/_types.yaml
```

## Limits of the schema grammar

Found with `md` 0.1.0. Several differ from the Darkmatter documentation.

| Limit | Do this |
| --- | --- |
| A `pattern(...)` with parentheses or a space does not parse | Use character classes: `^[a-z][a-z0-9-]*$`, `[.]` for a dot |
| A multi-line inline object does not parse | Use a named type |
| A contract needs reusable types | Declare `types` beside `$schema`, or import a named type from a separate file; both forms can be mixed |
| A mapping nested directly in another accepts unknown keys | Use a named type, which is closed |
| A description containing a colon followed by a space breaks the file | Reword it |
| `json` reads a bare string as encoded JSON | For a scalar, use a union of `string`, `number`, `boolean` |
| An array of unions is not supported | Give the object optional properties instead |
| `yes`, `no`, `on`, `off` are truth values to a YAML 1.1 reader | Avoid them in a closed set; read documents as text in Python with `yaml.BaseLoader` |

Reference a type with `name(required)@this`, `name[](required)@this`, or
`name@../_types.yaml`.

`claudine-gen`'s schema/catalog gate inlines a top-level record type
declared in the sidecar's `types` (`local_runners: runner[]`) or in a
`./` types file before checking its fields; a shared `../` import is not
inlined, so a registry-read record must not live there.

A sidecar edit that changes a property's type (for example `notes: string` to
`notes: string[]`) migrates every shipped document in the same change, then
runs `claudine-gen generate` (the catalog embeds research frontmatter) and
updates the catalog's hash in `gen/tests/fixtures/generated-artifact-baseline.json`.
Otherwise the generator rejects the topic with `ResearchInvalid`.

## The two gates

| Gate | Command | Checks |
| --- | --- | --- |
| Shape | `md schema validate <doc> --disable schema-triggers` | Types, closed sets, patterns, unknown keys |
| Relations | `python3 docs/research/<topic>/_relations.py <doc>` | An identifier names an existing entry; a property required only in some cases; every `unknown` has a gap |

Both run in the prompt's `success` event. A failure raises an error, the
run becomes a failure, and `finalize` retries once with the findings shown
to the researcher.

For a topic `claudine-gen` projects into the compiled catalog, the relations
script ends by running `claudine-gen --area <claudine> validate <slug>`, which
generates that provider from the working tree and fails only when the
generator refuses an input (drift from the committed `data.rs` is expected
mid-fleet). The generator's own rules then judge the document, and the script
does not repeat them. `agent-cli/_relations.py` shows the pattern.

## Researchers

The rotation is written once, in the prompt's `assigned` property, by
position in the roster. It is ordered so that no agent researches its own
provider. The recipe and `docs/research/_types.yaml` repeat the models and
efforts; change all three together.

A document records the researcher that wrote it. A model that has left the
rotation stays in the contract while a document it wrote remains.

## Traps

Each of these cost a failed run.

| Trap | Rule |
| --- | --- |
| A dry run composes prompts and fires no lifecycle event | Prove a prompt with a real run. For events alone, use a copy of the prompt with a one-line task |
| A fleet dry run makes no `initialize` write, so the roster's `prompt` is `null` | Preview with the value as a setter: `claudine sequence docs/research/<topic>/_fleet.md --dry-run research_prompt=@claudine/docs/research/<topic>/_research.md` |
| A lifecycle command may not take its executable from interpolation | Use `has_binary(name)`, or a literal executable with interpolated arguments |
| `err.message` is not a field | Use `err.message` |
| A lifecycle write outside the repository is dropped without a message, with every later action in its list | Keep test documents inside the repository, such as under `target/` |
| `validate_schema()` in a lifecycle event cannot resolve a relative `$schema` | Run `md schema validate` through `set` with `$( … )::result` |
| Runs work in parallel and may read a document another is writing | Guard file reads with `env.AGENT == agent &&` |
| A usage limit is not cured by retrying | Test `(err.type == 'agent' && (err.subtype == 'rate-limited' || err.subtype == 'plan-capped' || err.subtype == 'out-of-credit'))` before `retry` |
| A sequence plans one agent before any step exists | Name the agent on the command line; the prompt skips providers assigned to others |
| A contract changed without a revision change leaves documents invalid and looking current | Change `schema_revision` with every contract change |
| A revision change makes every committed document fail `claudine-gen` until the fleet reruns | For a topic the generator reads, copy the old contract to `_schema.r<old>.yaml` first; the generator validates an older document against it (a document without `schema_revision` is revision 1). Delete the copy once no document is at that revision |
| A constraint after `[]` applies to the list, not its items | `string(pattern(^x$))[]` constrains each item; `string[](required)` constrains the list |
| A flow sequence followed by ` -> description` is invalid YAML | Write a property-level union as a block list, one `- "arm -> description"` per line |
| `md schema validate` accepts `null` for an optional property, an empty list without `min`, and a number where a string is required | A generator coercion that decides behavior reads the frontmatter as authored and rejects each of these itself |
| `cargo run -p claudine-cli` fails: the package has four binaries | Add `--bin claudine` |
| A build replaces the binary a running fleet is using | Do not build while a fleet runs |
| `cargo` is a denied lifecycle command, and a lifecycle command may not take its executable from interpolation | Call a built tool from the relations script, which runs under a literal `python3`; the `research` recipe builds `claudine-gen` before the fleet starts |

## Design and history

The decisions, the order in which topics are narrowed, and the open
questions are in the feature `2026-09-29-update-research`.
