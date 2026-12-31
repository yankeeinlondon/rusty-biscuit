---
name: claudine
description: Use when working in the claudine/ package area or with the Claudine library/CLI — normalizing agentic-CLI lifecycle events and hooks, wrapping providers (Claude Code, Codex, Gemini, Goose, Kimi, OpenCode, Qwen, Kilo, Pi, Antigravity), composing Markdown prompts (compose/inline-compose/sequence), managing the MCP catalog, linking skills/commands/agents across providers, or researching agentic CLI platform behavior.
---

## Overview

Claudine is a universal event handler, shared-resource linker, MCP catalog manager, and composition harness for agentic CLIs. It normalizes **16 lifecycle events** across **10 providers** (Claude Code, Codex CLI, Gemini CLI, Goose, Kimi Code, OpenCode, Qwen Code, Kilo, Pi, and Antigravity) into a single configuration model, fires **6 action types** — TTS, sound effects, logging, shell commands, reports, and blocking calls — when those events fire, synchronizes skills/commands/agents/scripts between providers, manages a provider-agnostic MCP catalog plus provider-specific import/sync/runtime behavior, and provides three Markdown composition commands (`compose`, `inline-compose`, `sequence`) that flow through the same wrapper-grade execution pipeline as the provider wrappers.

## Golden rule: CLI arguments are order independent

Claudine parses and consumes **all** of a command line (options, key-value
setters, switches) and only then acts. Where a Claudine argument sits never
changes what it means. A command line whose meaning depends on position is a
bug: fix it, never document it as behavior.

- Every option Claudine declares on a command is Claudine's wherever it
  appears before the first `--`, before or after the prompt or file, on the
  provider wrappers (`claudine claude …`) and the composition commands alike.
  These mean the same thing:

  ```sh
  claudine claude -m opus --dry-run "fix the bug"
  claudine claude "fix the bug" --dry-run -m opus
  ```
- The first `--` is the only boundary. Everything after it belongs to the
  provider, verbatim, even a token that matches a Claudine option name
  (`claudine claude "hi" -- --output-format json`).
- `--help`/`-h` anywhere before `--` shows help and exits 0, over any other
  argument or usage error. The remaining arguments only choose which help
  (for example, the subcommand's). Help never needs configuration.
- A Claudine option is never forwarded to the provider because of where it
  was written. In particular `-o`/`--output` is refused in every position and
  never reaches the provider.
- Which tokens Claudine owns comes from the clap definitions, never from a
  hand-maintained list; a drift test keeps the two equal.

Load [argv-normalization](../../../claudine/docs/topics/argv-normalization.md)
before changing argument parsing.

Lifecycle `say`/`speak`/`effect` and hook `speak`/`sound_effect` audio is
fire-and-forget after durable publication to Playa's private per-user queue.
Lifecycle audio is published in stack order: put `effect` before `say` to hear it first.

**TTS pre-warm** (`lifecycle/prewarm/`) prepares early `say`/`speak`
phrases ahead of their events. Each top-level command (compose,
inline-compose, sequence, provider wrapper) owns one deferred
`PrewarmWorker`. The worker starts on the first submission that speaks and
is cancelled on drop. Its gates read only the user's bridged settings
(`tts_prewarm`); each submission also carries the settings of the speech path
that plays it, and each candidate is prepared and keyed (`PrewarmKey`) with
that path's `TtsConfig`. Document and container lifecycles play with the user's settings.
Internal legacy task stages retain `sequence::task::task_playback_settings()`;
those model fields do not authorize retired task YAML. Its `PrewarmHandle` travels on `InvocationContext`
(`with_prewarm`; `DocumentEpoch::prewarm`). Every preparation site calls
`prewarm::collect_and_submit`: the pipeline's lifecycle phase, the staged
bootstrap, the loop bootstrap, and harness re-materialization. Sequence
preflight calls `submit_sequence_preflight` for prompt documents and the root
and nested sequence/group lifecycles. Containers resubmit from their lexical
bootstrap and start-time snapshots, using their captured `ctx`/`env`; they
share the same invocation worker and de-duplication. Internal legacy task stages are
reconsidered by `submit_task_stacks` wherever the task's context is
established (`run_step_task`, `open_member_run`, `open_leg_run` in
`cli/src/commands/wrap/sequence/task_run.rs`), against the step's effective
frontmatter and the task's captured `ctx`/`env`. A sequence step or prompt task
scopes the handle with `with_prewarm_injected_keys` so per-step values stay
late. A new preparation site submits through the same entry point. CLI tests
observe preparations through the `test-fixtures` seam
`CLAUDINE_TEST_PREWARM=record:<path>` or `block:<path>`, with
`PLAYA_DRY_RUN=0` and only never-firing phrases (`cli/tests/l1/tts_prewarm.rs`).
Only phrases *ready early* are submitted: literal text, or reads of `fm`/bare
properties, `ctx`, `env` with no function call and no `$(`/backtick
(`prewarm/classify.rs`); late globals, sequence overlay keys, `--set` keys and
task `with` keys wait for their event. A lifecycle `set` changes runtime state,
not the reread, so a phrase reading a `set` key misses the cache (never wrong
audio). User docs: [Lifecycle → pre-warm](topics/flow-control/lifecycle.md#speech-is-prepared-ahead-of-time-pre-warm).

**Configuration loading** (`config/{schema,load,json_conversion}.rs`,
`dispatch/loader.rs`): both files are YAML judged strictly by
`claudine/registration/claudine-config.yaml` (`include_str!`, prepared with
Darkmatter's shipped sources so `permissions@darkmatter:config` resolves; not
part of the trigger bundle or shipped artifact). Schema defaults are inserted,
replacing an absent or `null` value alike, before serde reads `ClaudineConfig`
(no top-level serde defaults; `ClaudineConfig::default()` is the projection of
`{}`); `RepoOverrideConfig`'s overrides declare no default and read absent and
`null` as unset (`config/wire.rs::{null_as_default, null_entries_unset}`;
`active_messenger` is `Option<String>`). Actions and messenger routes are
one-key mappings in the file (`- bash: { command: … }`,
`team: { slack: { channel_id: … } }`); `config/wire.rs`'s serde adapters on
the `actions` and `configurations` fields turn them into the internally tagged
`HookAction`/`MessengerProviderConfig`, which keep their tagged serialization
everywhere else. A flat (`type:`/`provider:`) entry is refused by `load.rs`
with its keyed spelling; the document's other problems come from judging its
`wire::upgrade_flat` view, mapped back to the keys the file wrote
(`FlatEntry::authored`), so a typo inside a flat entry is still a located
`UnknownKey`. `json_conversion` rewrites flat entries with the same function. Errors are
`ClaudineError::ConfigInvalid`/`ConfigConversion` with file:line:column and
JSON pointer; each `ConfigProblem` carries a `ConfigProblemKind`
(`UnknownKey`, whose pointer names the key and whose position is the key
token; `Syntax`; `InvalidSetting`), which `claudine doctor`
(`lib/src/doctor/`) reports without the message, since messages can quote
authored values. An `InvalidSetting` problem also carries `ConfigProblem::rule`
(`load.rs::ConfigRule`: the schema refusal with its type, value, and limit, a
pair rule, a flat entry, an unreadable file, or a conversion failure), which
`diagnostics/user_events.rs::config_rule_facts` sends as `detail.rule` and
typed operands, the value masked and bounded. A semantic refusal carries
`ConfigRule::Refused(Refusal)`, a typed-read failure `TypedRead` (serde's
words in `parser_message`), and an unlocated save refusal `EditRefused`; only
a problem built with `rule: None` reaches the template's general sentence.
**A producer sends facts, never its own sentence**: `error::Refusal`
(`Check` token, `name`, `value`, `provider`; `text` is `Display` only) backs
`ConfigValidation`, `LinkingError`, `PolicySourceDiscovery`, and
`PolicyAmbiguousContext`; `composition::error::Fault<R>` (`LoopRule`,
`LoopActionRule`, `SequenceRule`) and Darkmatter's `ShapeFault` back the
lifecycle, loop, and sequence grammar variants, and `RemovedSpelling` backs
`RemovedGrammar`. Every new producer site names a rule; the template words
it (`docs/topics/error-architecture.md`, "A producer sends facts"). A legacy `config.json` beside a canonical
`<base>/.claudine/config.yaml` is converted by the temporary
`json_conversion` module through Darkmatter's `ConfigTransaction` and
migration receipt. Event and provider maps list their keys explicitly; the
shared default engine treats an entry selected by `patternProperties` or a
catch-all as a property like any other, so a pattern-keyed map's existing
`null` entry would take its own default and its values their child defaults.

**Configuration writes** (`config/persist.rs`): nothing re-serializes an
existing config. Every writer hands `persist` per-path `YamlEdit`s, applied
under Darkmatter's `ConfigTransaction` lock to the re-read file and judged by
the scope's schema plus `ClaudineConfig::validate` before replacement
(`ConfigEditRefused` / `ConfigWrite` on failure; the file is untouched).
`edit_config` takes explicit edits (setters); `save_changes(path, scope,
opened, edited)` diffs two serialized values (`changed_edits`: mappings
recurse while the file holds a mapping, sequences/scalars are replaced whole,
a lost key is removed when the file writes it, left alone when it came from a
default) — the config TUI keeps `App::opening_config`/`opening_repo_config` for this;
`initialize_config(path, scope, defaults, chosen)` is setup's form, always
creating a missing file: the scope's projection value goes to
`TargetChange::create_yaml` (laid out under the lock with the destination's
Sniff indentation preference; diffs are computed against that value), while
public `initial_text(scope)` is only its default four-space preview. The
legacy `json_conversion` publishes with `create_yaml` too, and its staged
validator checks the candidate reads back as the converted JSON value
(`ConfigWriteError::Layout`/`ValidationFailed` become `ConfigConversion`
naming `config.json`). Tests: `lib/tests/l1/config_indentation.rs`,
`cli/tests/l1/first_run_config_layout.rs`. Edits that already hold
are dropped, so an unchanged save starts no transaction. A user file spelling
`favorite_agent` has `preferred_agent` edits applied to that key.

**Setup handshake** (`config/setup.rs::setup_with_darkmatter`): first-run
initialization (`init_wizard::write_with_darkmatter_setup`, used by the
headless and interactive wizard, `claudine setup`, and the test-only
`commands/init`) passes its own config write as a closure (`claudine setup`
on an existing config passes a no-op write); the service refuses a missing home or
repository before calling it, records Claudine's pre-existing `permissions`,
then moves an inline `~/.darkmatter.yaml` block into Claudine's file (only
when Claudine had none or a semantically equal one, compared through
`darkmatter::config::init::effective_permissions`; `null` on either side
is no block, as both loaders read it, so setup never copies `null`) and rewrites
`.darkmatter.yaml` to `~/.claudine/config.yaml` (`./.claudine/config.yaml`
at repository scope) in one two-target transaction with the Darkmatter file
`published_last`. Differing blocks are `SetupError::Conflict`; a reference
to Claudine is left, a third-party reference is kept. The CLI turns every
handshake error except Claudine's own write into a warning, and with no home
writes only Claudine's file at its old fallback. Tests:
`lib/tests/l1/darkmatter_setup.rs` (the interrupted-transfer case uses
darkmatter's `fail_replacement_after`, enabled by the lib dev-dependency
feature). A first claudine run in a fixture with no Claudine config therefore
rewrites `~/.darkmatter.yaml` to the reference; read saved rules from
`~/.claudine/config.yaml` there. The full setup order is
`config/setup.rs::setup_claudine`: `composition::registration::publish` the
fixed tree in the installed manifest's format, read under the publisher lock
(`registration::installed_format` via Darkmatter's `admit_installed_manifest`,
`Publisher::retained_inventory`, `RegistrationInventory::retaining`: 4 stays
4, anything else, fresh, format 2, or unadmitted, gets format 3 from
`RegistrationInventory::claudine`; a manifest whose `unsupported_format` is
above `LIST_FORMAT_VERSION` is `PublishError::NewerFormat`, which setup returns
as `SetupError::Publish` before any write and the repair as
`RepairFailure::Publish`, and doctor's check reports as one unfixable
`newer_finding`; only `claudine registrations publish` replaces it), each inventory verified through Darkmatter's
embedded bundle preparation. Two inventories are compiled in
(`registration/published.rs`): format 3 (`claudine`, the sources exactly) and
format 4 (`claudine_lists`, `SEQUENCE_KIND_MEMBER` plus a generated
`list-rendering` from `sequence_list_rendering()`, derived from
`sequence/reserved.rs` and `removed.rs`; never hand-written in the YAML);
`claudine_hosts` serves format 4, so `sequence` is a registered list kind
in process. Doctor's check and repair choose the same way (`Inventories`;
`Inventories::Only` pins one inventory for tests); tests
`lib/tests/l1/registration_formats.rs`, `repair_tests.rs::formats`.
`RegistrationInventory::from_embedded_sources` uses the same encoder and
verifies supplied YAML and facts companions. Fresh generation takes the
encoded inventory through `compiled_claudine` and verifies the snapshot
before preparing trigger payloads from source, without consulting Claudine's
runtime payload cache. A successful publish is followed by the permissions
handshake and then `darkmatter::config::init::replace_manifest_registration`.
That edit puts `registration::MANIFEST_REFERENCE` in the user `~/.darkmatter.yaml`
in place of any spelling of the retired `~/.claudine/darkmatter-host.yaml`
(even after a handshake `Conflict`; failure is a warning), then, only after
that succeeded, `registration::remove_legacy_registration` deletes exactly
the retired manifest and `~/.claudine/darkmatter-host/` after a no-follow
preflight of the whole tree (a link is `CleanupError::Obstructed`, nothing
removed). `ClaudineSetup.{registration, cleanup}` carry both results (a
partial cleanup is `CleanupFailure { removed, error }`, outermost removed
entries only; a failed publish is `SetupError::Publish { error, changes }`;
every removal of `composition/registration/` goes through
`registration.rs::remove_entry`, whose `#[cfg(test)]` seam
`fail_removals` makes chosen paths fail on every OS); a name that is not the inventory's spelling is matched to an inventory path by `registration.rs::one_entry` (no-follow file identity plus a listing check), never by string, in the extras scan, the publisher's retirement and empty-folder removal, and the digest-mismatch lookup, so a case-only alias on APFS/NTFS is the member, not an extra; the CLI reports them in `init_wizard.rs::write_with_darkmatter_setup`. Tests:
`lib/tests/l1/installed_registration.rs` (migration section). User docs:
[Schemas → published host registration](topics/schemas.md#the-published-host-registration).
`setup_claudine` holds the publisher lock for the whole sequence
(`composition::registration::Publisher`: `acquire`, `publish`,
`finalize_legacy`; plain `publish` is one acquire plus one publish), lock
order publisher then each configuration transaction's own locks. The
`permissions` decision is shared with doctor: `config/setup.rs::
plan_permissions_handoff(context, scope, HandoffMode::{Setup, Doctor}, …)`
and `commit_permissions_handoff`; setup mode keeps setup's create-and-complete
behavior through `init::setup_change`, doctor mode edits only `permissions`
of existing valid files against their observed bytes (Claudine's block
judged also by `darkmatter::config::init::check_referenced_permissions`;
`doctor/permissions.rs::assess` makes an edit of a `.darkmatter.yaml`
whose `ConfigFile::registration_findings()` is non-empty manual, since the
writer's whole-file check refuses it, and a plan failing
`HandoffPlan::reference_in_scope` manual, the same rule the committer checks
again before its transaction, and a plan whose `HandoffPlan::layout_obstacle`
is `Some` manual, both files unchanged).
Repair eligibility also follows the format-preserving editor's layout
rules, never schema validity alone: `TargetChange::edit_refusal` (Darkmatter)
dry-runs a planned change's edits on the bytes it expects, and
`registration/inspect.rs::edit_layout` maps a refusal other than parse or
path to `EditLayout::{Root, Setting}`; registration uses
`inspect::entry_layout` (`init::replace_manifest_refusal`, planned before
publication with a missing manifest identified by location) as
`EntryPrecondition::Layout` in both doctor's check and the repair's
`editable`, so an inline `register` list or root the edit reaches makes the
whole repair manual and nothing is published. An inline collection the
planned edit does not reach is no obstacle. Tests:
`doctor/{registration,permissions}_tests.rs` (`layout_cases!`).
A broken reference target is never the handoff's to report alone:
`doctor/config.rs::observe` follows every valid working-copy `permissions`
reference through `darkmatter::config::init::observe` whatever state the
scope's Claudine file is in (`DarkmatterState::Valid(file, Some(BrokenReference))`),
`config` reports it located by `ConfigFile::permissions_position`, and the
handoff's `ManualReason::BrokenReference` finding keeps its `error` but
refers to `config` (tests: `doctor/config_tests.rs::broken_target_cases!`).
Doctor's registration repair is `composition/registration/repair.rs::
repair_registration` (requires a valid existing user `.darkmatter.yaml`
whose entry edit the editor can make in place; preflight with the no-follow guard, publish, delete extras deepest first,
verify, `init::replace_manifest_registration_existing`, verify both entry
conditions (`entry_registered` and no `inspect::retired_entries`), then legacy
cleanup, all under one `Publisher`). A user `register` entry naming the
retired manifest, by Darkmatter's `registration::entry_names_location` (the
writer's own match, so any spelling, file present or gone), is its own
fixable `warn` located by entry position and line/column, routed through the
same precondition and `entry_layout` as the missing-entry finding, with read-only inspection in
`registration/inspect.rs` (`inspect_installation`; `config_target_blockers`
is the no-follow guard both doctor writers use for a destination and its
`LOCK_SUFFIX` sidecar). Claudine source may not call Darkmatter's
installed-bundle loaders (`registrations_command.rs` guard), so
`inspect_installation` only compares bytes and doctor then calls
`Installation::judge_manifest(home, context)`: it locates the members with
Darkmatter's installed-member resolution (`bundle::admit_installed_manifest`,
confined to the bundle folder, so `../darkmatter/schemas/x.yaml` is the member
`schemas/x.yaml` and `../x.yaml` is refused, as the loader does), sets
`ExpectedFile::digest_mismatch` (a changed member's note alleges a digest
mismatch only then) from those locations, and for a changed manifest reads
the bundle itself without following links and hands the bytes to
`bundle::verify_read` then `registration::load_verified`, the loader's own
digest checks and preparation (byte integrity alone never counts as loading).
Repair never judges: it verifies by byte equality with the inventory.
Retirement (`previous_member_paths`) keeps the stricter lexical
`bundle::admit_manifest`, so an old manifest spelled any other way retires
nothing. Tests: `doctor/registration_tests.rs`
(`publish_with_edited_member`, `member_spelling_cases!`).
Doctor's two host rows never build an engine or run `claudine`:
`doctor/tts.rs::assess(user_config, candidates)` reads enablement and the
provider through `bridge_tts_settings` and judges biscuit-speaks' detected
providers (a recognized name pins to that one, as `SpecificProvider` does);
`doctor/path.rs::assess(current, shells)` judges
`ExecutableIndex::build_path_only().find("claudine")` plus, on native
Windows only, `sniff::programs::windows_shells::{detect, probe}` (a miss
there is `warn`). Tests inject both slices; library tests of the file rows
run `doctor::file_checks()` (the registry without `tts`/`path`) so no test
starts a shell. The CLI adapter `cli/src/commands/doctor.rs` only renders
`claudine::doctor::run(request::snapshot(), fix)`: `main.rs::dispatch`
returns it right after `registrations`, before `request::darkmatter_config()`
and `ensure_config_exists`, so a broken home is diagnosed with no setup,
conversion, created `~/.darkmatter.yaml`, or refresh (its `Commands` arm is
`unreachable!`). It writes stdout directly (not `log::data`, which drops
errors) so a failed write is a top-level error, exit 1; report exit is 1 on
any `error` row, else 0. Human output turns plain when stdout is not a
terminal (`log::set_plain`). Tests: `cli/tests/l1/doctor.rs` (the held-lock
repair case shortens Darkmatter's 2 s `LOCK_DEADLINE` through the
`test-fixtures` seam `CLAUDINE_TEST_DOCTOR_LOCK_DEADLINE_MS`, read in
`doctor/registration.rs::test_lock_deadline`, which installs Darkmatter's
writer hook: claudine lib's `test-fixtures` feature enables
`darkmatter/effects-instrumentation` for it; the `/dev/full`
write-error case is Linux-only; every spawned case but the healthy home sets
the `test-fixtures` seam `CLAUDINE_TEST_DOCTOR_SKIP_SHELL_PROBES`, read in
`doctor/path.rs`, so a Windows child starts no real shell); user docs
`claudine/docs/cli/doctor.md`.
`claudine setup` (`cli/src/commands/setup.rs`, outside `needs_config`, never
prompts) is the repeatable route to all of this for a configured home, and
the command Darkmatter's format 1 warning names; tests
`cli/tests/l1/setup_command.rs`. Besides `doctor --fix` (`repair_registration`), the only other publisher is the hidden `claudine registrations [<filepath>|publish]`
(`cli/src/commands/registrations.rs`, dispatched before configuration
loads): listing and detail read only `RegistrationInventory::claudine_lists()` (format 4)
(XXH64 seed 0 as 16 hex digits), `publish` calls the same
`registration::publish`, always installs format 4, and never edits `~/.darkmatter.yaml`, and
`just install` runs it via `just publish-registrations` with the release
binary it built. No per-command refresh exists, and no other command reads
the tree: in a `test-fixtures` build every file-system call of
`composition/registration/` appends a line to the file the
`CLAUDINE_TEST_REGISTRATION_ACCESS` seam names (`access_log.rs`; a new call
there goes through `access_log::note`), which ordinary commands must leave
empty, and a source scan keeps Darkmatter's installed-bundle loader
(`load_snapshot`, `load_registrations`, `RegisteredHosts::load`) and the
tree's locators out of every other Claudine file. Tests:
`cli/tests/l1/registrations_command.rs`. Maintainer docs:
[`claudine registrations`](../../../claudine/docs/cli/registrations.md).

**`tts` in `~/.claudine/config.yaml`** (`config/tts.rs::TtsValue`) is `true`,
`false`, or an object whose keys are all optional: `provider` (absent = default
provider, as `true`), `voice` (string or `{ male, female }`), `gender`
(`female` default), `prewarm` (default `true`, inserted by the schema).
Explicit `null` is the same as absent; unknown keys are rejected. `bridge_tts_settings` maps
it to `GlobalSettings { tts, tts_prewarm }`; read the switch only through
`TtsValue::prewarm_enabled`.

| Value | Hook `speak` | Lifecycle `say` config | Pre-warm |
| --- | --- | --- | --- |
| absent / `false` | off | auto-detect | on |
| `true` | on, auto-detect | auto-detect | on |
| object with `provider` | on, object's provider/voice | object's provider/voice | `prewarm` (default on) |
| object without `provider` | on, as `true` | as `true` | `prewarm` (default on) |

Full table and validation rules: [Configuring Actions → `tts`](topics/configuring-actions.md#text-to-speech-settings-tts).

**Lifecycle grammar.** Each lifecycle stack (the seven events, the `loop:`
block's loose verbs or `gate:` list, and container events) parses
into ordered `LifecycleNode`s — a leaf `LifecycleAction` or a
`LifecycleConditional` (`when` + `then`/`else` bodies, at most five levels) —
and every node carries its authored `LifecyclePath`
(`failure[0].else[1].shell`), which is what diagnostics name. A dictionary
bundle expands in a fixed canonical order at parse time. An action may also be
one scalar call (`- set_frontmatter(spec, 'k', [])`, a call's path is the
scalar's own, `start[0]`) as a list item or a whole root, parsed by
Darkmatter (see the `darkmatter` skill's `lifecycle.md`, "Actions written as
calls"); its failure is `CompositionError::LifecycleCall` carrying the
`LifecycleCallFailure` whole, located through `FrontmatterHighlight::Call`.
Claudine rejects an unknown called verb (`LifecycleUnknownVerb`). A
`side_effect:` task is not a stack and refuses a call. `shell` call bytes are
resolved at approval: standalone in `prepare.rs` through the shared shell
walk, in a sequence at preflight (`PreflightGraph::record_call_stamps`, carried
by `PromptTaskRequest.shell_call_stamps` → `PrepareOptions.shell_call_stamps`
→ `ShellWalkOptions.call_stamps`; a task with no stamp is refused at launch),
and `preflight.rs::approve_commands` requires a byte approval for them
(`DiscoveredCommand::exact_call`). Prewarm skips a `say` call. Every retired spelling
(the old stack/aggregator keys, the speech-ordering flag, communication
`message`/`sound`/`route` parameters, and the retired loop-value names) is
`CompositionError::RemovedGrammar` with a replacement hint. When the
registered schema refuses a document, `schema/mod.rs::prefer_removed_grammar`
reports the lifecycle parser's error instead of the schema's `parameters/*`
problem for a retired spelling and for an action written as a call
(`LifecycleCall`, `LifecycleCallRejected`, and `LifecycleUnknownVerb` whose
value is a call scalar), and, when the lifecycle parses, the passive call
check's `LifecycleCallRejected` (`lifecycle::reject_incompatible_calls`, no
schema: an operand of the wrong type, a nested expression's own code), so a
call keeps its registered code on every schema-aware route (direct, inline,
values, launch pre-validation) and in a `prep` caller's `err.code`; a bare
verb or a mapping keeps the schema's finding. The directive
verbs live in one list (`signatures.rs::LIFECYCLE_CONTROL_VERBS`); `prep` is
the one directive that returns (`LifecycleControlAction::returns`), so it is
exempt from the last-item rule. `edit` (open a file in the user's editor
and wait) is a parser-owned expression action beside `prep` and
`ensure_file`, typed in every expression slot, all three bundles, and both
loop arms; it is never a task side effect, and a parallel group member may
run only a GUI editor (each member thread enters
`darkmatter::editor::deny_terminal_in_this_thread()`). A loop `gate:` is never `null` or `{}`. The parser,
executor, run accounting, catch protocol, and control admission live in
`darkmatter::lifecycle` (see the `darkmatter` skill's `lifecycle.md`); Claudine
re-exports them at their old paths and adapts them: `effects.rs`
(`ClaudineLifecycleEffects`: TTS and messaging configuration), `executor.rs`
(`StackExecutionContext` is the `LifecycleHost`), `ClaudineRunHost` for the run
guard, the `*Ext` traits for the old constructors, and `CompositionError`
twins of `LifecycleError`. Event names come from the host registry:
`claudine_registry()` (`composition/lifecycle/registry.rs`) renames
Darkmatter's `composed`/`failed` to `start`/`blocked` (the Darkmatter spelling
is `LifecycleRenamedEvent`) and registers `success`/`failure` and `loop`;
derive event keys from `authored_event_keys()`, never a hand list. The host
globals `seq`, `loop`, and `group` are declared once, by the namespace files
`claudine/registration/{group,loop,seq}.yaml`, prepared into the host catalog
by `composition/schema/globals.rs` (`prepare_namespace_catalog` over the
embedded inventory, `claudine_globals()`/`host_global()`; never a trigger or
document schema), and
`bindings.rs` and the registry take their names from it; Darkmatter's own
globals (`fm`, `ctx`, `current`, `env`, `err`, `timing`) are declared one
file each in `darkmatter/registration/`, whose resolved `fm` is the built-in
baseline. `claudine/registration/current.yaml` (`extend: true`) adds
`claudine_pid`/`agent_pid` to Darkmatter's `current`. That is no global:
`GlobalCatalog::current_extension()` holds it, `current_member()` reads it
after the built-in members, and `shipped.rs::accept_globals` requires exactly
`CURRENT_EXTENSION_MEMBERS`. Darkmatter admits an extension member only
under a catalog it was handed: `CurrentAuthority::with_catalog` at runtime
(the lifecycle executor adds the registry's `global_catalog_handle()`, so
Claudine lifecycle and sequence sites already type and admit the PIDs) and
`DeclaredTypes::with_global_catalog` for call checks; composition gets it
from `ComposeOptions::with_global_catalog` or the selected host. Every
Claudine composition takes both catalog and provider through
`composition::with_claudine_current(options, invocation, attempt)` (canonical
preparation, sequence approval discovery `approval_compose_request`, the
system prompt, the passthrough harness seed), and every `EffectiveState` a
sequence task's values evaluate against carries
`with_current_authority` (the root task state in `task_run.rs`; nested
children and group legs rebuild with `TaskExecution::current_authority`, the
stack's provider-free authority): a state or request built without one reads
Darkmatter's default `current` and refuses a declared PID as unknown
(`cli/tests/l1/current_pid.rs::sequence_values`). Shell approval states
(`templates.rs`, `reapproval.rs::early_binding_state`) deliberately carry
none: PID reads stay refused as command bytes. A read with
no provider answer is `null` plus a partial-capture warning, never a launch.
The answers come from `invocation_context.rs::LaunchRefresh`
(`claudine_current_authority`/`claudine_current_provider(invocation, attempt)`):
`claudine_pid` is always `std::process::id()` (never the environment);
`agent_pid` reads the attempt's `AttemptPid` cell (`Arc<AtomicU32>`, 0 is
empty), observed `null` with no cell; other keys go to the invocation's
refresh. Every provider spawn goes through
`cli/.../exec/spawn/observation.rs::spawn_observed`, which publishes the child
into the launch's `SpawnObservation` before protocol setup (a sticky
`any_child_spawned` bit routes `failure` vs `blocked`; a fallback launch
clears the visible ID first; unit tests inject failures with the
`SpawnFault` queue, and CLI tests through the `test-fixtures` seam
`CLAUDINE_TEST_SPAWN_FAULTS`, e.g. `pass,refuse` or `fail-after-exit`;
`cli/tests/l1/current_pid.rs::launch_boundaries` compares every launch
boundary's event reads with the PID the fake provider recorded). One cell per attempt: `PrepareOptions::attempt_pid` →
`PreparedComposition`/`HarnessPromptState`, each `MaterializedHarnessPrompt`
keeps the cell it was made with (terminal and proxy cleanup read the old
child), and every harness re-entry (retry, resume, proxy adoption) and loop
pass after the first allocates a fresh one. Loop gates and conditions read
the pass's final attempt (`LoopIterationOutput::attempt_pid`) through
`looping::loop_current_state` on `LoopExpressionLookup::with_current`;
container (sequence/group) events and lookups have no attempt, so
`agent_pid` is `null` there. User docs:
[Context Variables → Process IDs in `current`](claudine/docs/topics/state-management/context-variables.md#process-ids-in-current)
and [Lifecycle → Process IDs in events](claudine/docs/topics/flow-control/lifecycle.md#process-ids-in-events).
Trigger files are `kind: schema-trigger`; a top-level `match:` list
is AND and `group:` is OR. `registration/blast-radius.yaml` is the one additive member (`registration-mode: additive`): it never identifies Claudine, layers under any host, and, as a template payload, is recorded `null` in the shipped artifact (`shipped.rs::prepare_registered`) so registration prepares it from text. A discovered trigger that fails to load (envelope,
payload, or import) is skipped with Darkmatter's `InvalidTriggerFinding` and
the valid ones still apply; `discover_schema_owner` records it in
`InvocationContext::trigger_findings()` (`composition/schema/findings.rs`)
before the authored `$schema` resolves (one `pre_validate_schema` call
discovers once and shares the loaded triggers between its cleanup and verdict
preparations, matching each pass's current values; every other entry point
— standalone cleanup, status, `load_effective_schema` — discovers on its own), so every preliminary check carries it,
and the CLI prints one `[schema_validation]` warning per trigger per
invocation, ahead of any unrelated error. It is never a `CompositionError`; a
`$schema` naming a trigger is still `SchemaLoad`. Every
recovery verdict, refusal route, `blocked`-vs-`failure` choice, and hop budget
is decided by `darkmatter::lifecycle::policy` (`SubjectKind` carries the
document/root-sequence/sequence/group differences); a driver calls it and maps
refusals through `CompositionError::from_lifecycle_refusal`. Pre-launch checks
run through `composition/preflight/checks.rs` (`claudine_preflight()`,
`sequence_preflight()`): a `BeforeRun` failure fires no event, an `InRun`
failure is a preflight failure. The one-implementation guards,
`lib/tests/l1/lifecycle_one_implementation_guard.rs` (library source) and
`cli/tests/l1/lifecycle_one_implementation_guard.rs` (CLI source), share the
scan in `lib/tests/common/lifecycle_ownership_scan.rs` and fail on a Claudine
definition of a Darkmatter-owned lifecycle item, a `MAX_PROXY_HOPS`
comparison, a refusal or parser-twin error built outside its one mapping, or an
unreviewed seam `impl` or registration; a new adapter adds an allowlist entry,
with its reason, to the guard that scans its file. `lib/tests/l1/located_diagnostic_guard.rs` and
`cli/tests/l1/located_diagnostic_guard.rs` account for every place that builds
a located diagnostic (Darkmatter's shared scan, see the `darkmatter` skill's
`testing.md`): a new one keeps its captured site or gets a `NoSite` entry with
its reason, and the accepted file-only refusals (initialized reread, nested
sequence source command, `_loop_*` read, lifecycle `shell` blacklist, unknown
lifecycle verb) are `LinkOnly` entries. `lib/tests/l1/lifecycle_lift_ready_guard.rs` still
reads the moved slice, so the caller injects the effect catalog
(`LifecycleParseOptions`). Loop values are the host-declared `loop` global
(`loop.count`, …), supplied to Darkmatter main compose through
`ComposeOptions::with_host_globals`; `fm.loop` is the loop configuration.
`retry.with` shares `proxy.with`'s evaluation (Darkmatter `executor.rs::resolve_with_overlay`)
and travels as `StackControl::Retry.overlay` into
`HarnessPromptState.pending_retry_overlay`; `prompt.rs::retry_overlay` layers
it over the inputs a handoff captured (retry wins a shared key; an invocation
setter still beats it, `PrepareOptions::retry_supplies`). The retried
attempt's preflight read only looks at it and `materialize_harness_prompt`
consumes it, so it applies to exactly one transition; resume and proxy
adoption clear it.

**Authored lifecycle flags.** The schema stage fills `no_error: false` (and
`edit.create_new: false`) everywhere an action can sit, so the completed
frontmatter is parsed with its authored counterpart
(`LifecycleParseOptions::authored_values`): a flag counts only where the
author wrote it non-null, so a filled one is never a second placement, never
gives `set` a flag, and never makes an empty stack/item/body non-empty.
Claudine's authored source is `prepare.rs::authored_lifecycle_values` (source
frontmatter plus retry overlay and layered overrides); sequence task
`side_effect:`/`setup:`/`teardown:` stacks parse as authored (`None`). A
`null` flag is omitted everywhere (`start: { no_error: null }` is an empty
stack), except on `set`, which refuses any authored flag. Flags read through
Darkmatter's `literal_flag` (boolean or Boolean-like text; never a number or
template). Conditionals declare `no_error: literal(false)` in
`schemas/{action,lifecycle}.yaml` so the closed arms accept the filled flag;
an authored one there is still refused by schema validation, which runs the
parser's placement rules on the authored value (Darkmatter's
`bound_operands.rs`, `parse.rs::placement_rule`). `post_shell_validate` judges
the completed frontmatter with `EffectiveSchema::validate_completed(…,
authored_lifecycle_values)`, and the completion verdict with `Value::Null`
(nothing authored); a bare `validate(&Value)` judges its input as authored, so
never hand it a completed lifecycle. Tests:
`lib/tests/l1/claudine_schemas.rs::{single_action_placement_rules_are_judged_alike_by_schema_and_parser, *_in_every_family}`.
`loop` is a deferred lifecycle key (`PreparedComposition::deferred_lifecycle_keys
== ["loop"]`): the schema stage judges it but inserts nothing, and an unwritten
gate `no_error` reads `false` from the parser. Tests:
`composition/lifecycle/tests/grammar.rs::no_error_must_be_a_boolean_in_both_homes`,
`prepare/service/tests.rs::a_loop_document_prepares_as_authored_and_an_invalid_loop_flag_is_refused`.

**Launch judges by use, not by mode.** `schema::SchemaUse` decides the phase:
`Prompt` (`compose`, `inline-compose`, sequence prompt and body steps, the
dry-run `prompt_inputs`) judges at `SchemaPhase::Launch` through Darkmatter's
`validate_prompt_launch`, so a non-eager `required` property may be absent, and
a `null` the document wrote for it (`schema::document_owned_keys`: no caller
layer replaces it, and not a literal `null` inherited state also holds; once
composed, only a key `value_winners` credits to the document, since
Darkmatter's `merge_underlay` records an inherited `null` over the document's
`null` as the caller's) is a placeholder, both `Deferred`; a
supplied value, a caller's `null` included, is judged by its type
(`defaults_tests.rs::launch::a_supplied_null_or_wrong_type_is_judged_by_type_at_launch`).
`Container` (a sequence or group owner's own inputs,
`preflight/inputs.rs::check_stored_owner`, `sequence::document::prepare_sequence_document_values`)
keeps the unphased verdict, and only there is a required top-level `null`
promoted to `MissingProperties` (`classify.rs::promote_null_required_to_missing`).
Regressions: `lib/tests/l1/prompt_launch_contract.rs`.
A deferred property is judged before `start` by Darkmatter's passive
`lifecycle::prompt_completion::analyze_completion` (no action, expression,
or read runs; exact-token `mentions_property` silences an inline warning).
Callers: the per-attempt `composition::admission::PromptAdmission::check`
(CLI `harness_orch/loop_control.rs::admit_prompt_phase`; a certain `compose`
miss is `CompositionError::RequiredProperty` → `blocked`,
`output/required-property`), the sequence barrier
`SequenceCheck::completion_refusal` over `check_sequence_tree` with
`CompletionCheck::Findings` (`sequence/preflight/completion.rs`, CLI
`wrap/sequence/mod.rs::completion_barrier` → root `blocked`; an earlier
writer it cannot list, `Reach::unknown`, makes every later occurrence
non-decisive: a `shell:` task, a hook holding Darkmatter's
`lifecycle::writes_unknown_files`, a root `initialize` rewrite with
unknown keys, a body step whose text may run a command; occurrences are
explicit prompts, root body steps, and nested body steps, judged against
the call `Loader::record_body_call` keeps per step in check mode and the
document `Walk::body_source` finds; a root `sequence:` whole reference
adds its document's events as container facts, `ReferencedRoot`; a
literal, unguarded, non-`no_error` `prep`/`proxy` at the top of the root's
`start`, a nested sequence's `initialize`/`start`, or a prompt's own
`initialize`/`start` that its route reaches (`entry_handoffs`' walk: an
earlier `stop` ends its event, an earlier non-returning control its route,
a `when: "true"` branch counts as written, any other guard makes it
`RouteReach::Maybe`, never decisive) is judged as the Markdown prompt it calls,
`CheckedTask::handoffs`/`SequenceCheck::root_handoffs`, read through
`resolve_proxy_target` and `NestedSources`, with `with:` keys and the
caller's possible keys pending, and each target's own entry-stack calls
followed by the same rules (`completion.rs::Walk::handoff`: cycle guard on
the chain, `MAX_HANDOFF_CHAIN`, a `start` link certain only when the target's
own check is clean); an occurrence's still-pending own `initialize` (and the
root's, only while `SequenceCheckRequest::root_initialize_ran` is false: the
dry run; the live barrier and failed-run report pass true) is read by the
same walk, `initialize_route`; keys that `initialize` rewrites into the
occurrence's own file (`Walk::own_initialize_rewrites`, through
`initializer_writes::writes_to_document`; unknown keys make it
non-decisive) are pending, since a prompt task whose document authors
`initialize` defers its verdict to the stabilized reread
(`task_run.rs::runs_own_initialize` → `jit.rs::compose_step_selecting`
with `SchemaStage::DeferToStabilizedReread`; the dry run's
`tasks.rs::written_before_called` adds `initialized::own_rewrites`), which the shared
`InvocationKnowledge::Run` analysis takes as settled: `Never` leaves no
finding, `Maybe` only possible ones (also the dry run's direct
`previewed_completion`); handoff targets are judged against their own prepared
schema in both `CompletionCheck` modes, and the dry run reports them in
`document_check/inputs.rs::handoff_rows`; the CLI walks a graph
whose only candidate is such a call through
`PreflightGraph::has_entry_handoff`; the
barrier runs again on a retried root attempt), and the dry
run's `document_check/inputs.rs::completion_rows`. Every surface places a
finding at `RequiredPropertyFinding::declaration` (Darkmatter's
`DeclarationSite`: root-union arm, referenced file and its arm): a live
refusal is enriched with the attempt's text before `capture_user_event`
(`frontmatter_block_spec` highlights `DeclarationSite::dotted`), a warning
goes through `CompositionError::required_property_record`, and
`RequiredProperty` is an `is_document_failure`, so `compose` prints its
captured, located records. Regressions:
`cli/tests/l1/required_property_{runtime,sequence,dry_run}.rs`. User-facing
contract: `claudine/docs/topics/composition.md` ("When a required property is due").
Defaults fill missing or `null` values whether or not the property is required
(`PropertyState::Defaulted`).

**One loop for every primitive.** `looping/frame.rs::LoopFrame` is the
nearest-loop frame, allocated before `initialize` (which reads pass 1's
values): cap precedence override > authored > 100, `is_last` is `count ==
max` only, and `decide` reads the condition before classifying the cap
(`LoopDecision::{Complete, Continue, Exhausted}`); actions stage only on
`Continue`. `record_pass` runs before a pass's terminal event (that event,
`finalize`, the gate, and the condition read the pass's own typed result:
text, sequence slice array, group dictionary), and `retry_pass` restores the
previous result for a retried attempt. The document engine
(`execute_loop_with_lifecycle`) and the containers (`sequence/task/sequence.rs`,
`group.rs`, CLI `wrap/sequence/container.rs::RootRun`) share it; containers
run `looping/container.rs::finish_container_pass` after `Finished { failed:
false }` and `ContainerRunner::begin_next_pass`. A looping container's retry
restores `PassCheckpoint` (mutations and outputs at pass entry); a
non-looping one keeps its old rule. Loop-level fail-fast is gone (no
`CLAUDINE_FAIL_FAST` read): a failed pass ends the loop before its gate.
Gate/condition/action failures are `LifecycleLoopGateFailed`/
`LoopEvaluationFailed`/`LoopActionWriteRefused` with the pass. A `prompt:`
task whose document declares `loop:` runs through
`prepare_and_run_active_document` (`task_run.rs::run_looping_document`), and
`PromptTaskRequest.loop_values`/`StepComposeContext.loop_values` carry an
enclosing container's `loop.*` into non-looping documents.

**Document-loop read boundary.** `compose/prep.rs::build_and_run_loop` keeps
one `RetainedLoopSource { source, approvals }` (CLI-private,
`wrap/harness_orch/types.rs`): eager pass 1 that owns the verdict retains the
caller-resolved source, a staged pass 1 its post-`initialize` reread, and a
delegated pass 1 (proxy target without `initialize`) consumes
`SingleCompositionOutcome::stabilized_source`, set only by successful
attempt-1 stabilization in `loop_control.rs`; never reload the root after the
provider returns. Every later ordinary pass is one arm: fresh `DocumentEpoch`,
caller/proxy inputs reapplied with the startup approvals, template audit,
`CompositionKind::prepare_staged` with `DocumentEntryReason::LoopIteration` +
`SchemaStage::SkipLaunchVerdict` (defaults applied, schema attached,
`schema_verdict_deferred == false`), lifecycle audit; a missing retention is
`LoopIterationFailed`. The root need not exist (`prepare_harness_plan_phase`
skips its existence check only for `Compose` + `LoopIteration`). A later
inline pass baselines on the live file bytes (`prepare_inline_on`), prompt
still from the retained source. Retry/resume read disk, audit lifecycle
shells under the frozen policy, and install before the harness plan parse
(`install_recovery_preparation`). Every route installs actions and context
together through `staged_boot::install_prepared_lifecycle` (ledger kept, one
`Lifecycle` consumer); the gate reads the attempt's
`HarnessPromptState::pass_preparation` (`LoopPassPreparation`). A sequence
`prompt:` task reads its document per invocation through the same path.
Tests: `cli/tests/l1/loop_startup_source.rs`, `overlay_layering.rs`
(`stabilized_*`), `prepare/service/tests.rs::loop_iteration_skips_the_launch_verdict_without_deferring_it`.
User docs: [Looping → What each pass reads](topics/flow-control/looping.md#what-each-pass-reads),
[Composition → Which read a loop keeps](topics/composition.md#which-read-a-loop-keeps).

**`break`, `prep`, dry run.** A `break` records `LoopBreak { reason, code }`
in its nearest loop's `LoopBreakSlot` (`LoopAmbient.breaks`, shared by every
page whose innermost loop it is; `LoopFrame::pending_break`) and ends its
event like `stop`; outside every loop it is `LifecycleBreakWithoutLoop`.
Containers stop starting children while the slot is pending, `defuse()` the
guard, run `finalize` once, publish partial results; the owner ends with
`ContainerPassEnd::Broken`/`LoopExecutionResult::broken`. Group legs get
`with_isolated_breaks()` and the fold forwards the first succeeded leg's
break in declaration order; a failure or retry `discard()`s it. The code is
the exit status only for the root loop (`RootRun::broken_exit_code`;
`prep.rs` when `step_scope` is `None`). `PromptRunOutcome.withheld` keeps an
unlaunched document out of `seq.outputs`. `prep` is a returning action
(Darkmatter `executor.rs::run_prep`, via `LifecycleHost::prep`) through the thread-installed
`lifecycle::prep::PrepRunner` (`install`, `inherit` for group workers, call
chain `enter_call`, one cycle domain with proxies); the CLI runner
(`commands/prep_target.rs`, installed by compose/inline-compose/sequence)
re-enters `run_composition_inner`/`run_sequence_target` in process with the
call's captured inputs (`SharedComposeArgs::handed`). A failed call is `LifecyclePrepFailed` (a dispatch
failure `no_error` tolerates). Not built: `kind: group` targets and static
approval inventory of `prep` targets.
**Dry run.** `--dry-run` on compose/inline-compose/sequence is the passive
document check in `cli/src/commands/document_check/`; no other dry-run path
exists for them (the old sequence and compose previews, their seam, and
`--dry-run-shell` are gone; `--dry-run-shell` is declared hidden only so
`main.rs::dispatch` can refuse it with `DRY_RUN_SHELL_REMOVED`, exit 2, with or
without `--dry-run`). Provider wrappers keep their own `--dry-run`
(`wrap/mod.rs`, `output::log_dry_run`). `dispatch` runs the check (unless
help) right after the `--output` refusal, before tracing, telemetry,
`request::darkmatter_config()`, migration, registration refresh, and
`ensure_config_exists`; `--json` (`SharedComposeArgs`, clap `requires =
"dry_run"`) selects one envelope on stdout, else the human report on stderr
then previews on stdout. The human report is Darkmatter's
`FindingReport::render_human` (`document_check/outcome.rs`): each finding is a
`DiagnosticEntry` log entry, the one `md` uses (see the `darkmatter` skill's
`errors.md`), under its subject heading, and `not checked` stays a grouped
one-line row after the entries. The check exits `0` for a clean or informational
report, `1` for warnings only, and `2` for errors or invalid CLI usage.
Configuration is read with `dispatch::loader::load_claudine_config_passive` (YAML, else the
legacy `config.json` projected by `json_conversion::project_legacy`, else
defaults with a note; never writes, converts, or backs up); a load error is a
root finding and the check continues on defaults. Invocation-wide
prerequisites are one root row each, reported by `Check::report_configuration`
after the root is read (so the subject names it, never "command line"): the
Claudine load error, the Darkmatter config (`darkmatter_config_for` the
root's context: a load error, or in `Purpose::DryRun` the captured
`ConfigSnapshot::policy()` error, so `network: aswk` is an error for a local
prompt), a failed launch discovery (`lifecycle_mutation_root`), and a
duration flag the real routes refuse before reading the document
(`SharedComposeArgs::invalid_duration_flag`, `dry_run_duration_flags.rs`). Their
`(file, line, column)` are `config_rows`; `push_error_in` drops a later
`dm.config.*` record at one of them (or in a file Claudine's load reported;
a Darkmatter `ConfigProblem::reference_target` naming Claudine's file is not
reported twice) and returns the held id, so a task's preview is
`not checked (the configuration does not load)` (`blocked_reason`). A
refusal whose text holds the invalid verdict's error gets `related` to it
(`relate_to_permissions`; Darkmatter flattens the typed cause to text).
Skipped triggers (`report_trigger_findings`, from `trigger_findings()`) and
the retired-guardrails warning (`RETIRED_GUARDRAILS_STAGE`, `path` = the
file) are root rows too; an unreadable launch directory or failed
`request::initialize` is `run_unprepared`'s one `system/file/not-readable` row
(`main.rs::unprepared_dry_run`). Tests:
`cli/tests/l1/dry_run_invocation_prerequisites.rs`. Provider findings come from
the real selectors: `wrap/sequence/providers.rs::select_traced` for sequence
sites (`SelectionSite.consulted` lists every enclosing document, so the trace
names one with no `agent`) and `wrap/composition/target.rs::decide_target`
(`TargetDecision::{Chosen, Picker, Refused}`) for compose; each pushes a
`wrap/selection_trace.rs` link in the branch that consults a source, and the
check sends `SelectionTrace::facts()` (values through `mask_secrets`) as the
`agent/*` event's typed `consulted` list, which the template renders;
`lines()` remains the legacy record's notes. The check's own codes (`composition.provider_*`,
`no_executable`, `model_required`, …) are rows of
`lib/src/diagnostics/registry.rs`. The forwarded provider tail is judged by
the launch's own `provider_tail_report::SwitchContext::check`
(`selection.rs::check_provider_tail`), which returns
`CompositionError::ProviderTailMismatch` for every launch site. The built-in
blacklist is judged without running anything by
`composition/preflight.rs::blacklist_refusals` (the same
`check_builtin_blacklist`/`check_template_blacklist` approval uses): the
walk's `Loader::judge_blacklist` over the graph's commands and template
candidates, `document_shell_blacklist` over a prompt's discovered body and
lifecycle commands (frontmatter `$(…)` stays `shell/failed`, `shell/malformed`, `shell/not-approved/non-interactive`, `shell/not-approved/rejected`, `shell/timed-out`), and
`lifecycle_blacklist_refusals` over the prepared lifecycle. The pre-run
probe of a looping root binds no `loop` in both runs
(`preview.rs::prepare_unlooped`). A wrapper that only adds where its cause failed
(`SequenceTaskPromptLaunch`, `LoopIterationFailed`, `LifecyclePrepFailed`,
`PreFlightShellAuditFailed`, `SequenceTaskTimeoutInvalid`,
`LoopEvaluationFailed`, and `SequenceShellFailed` when its cause is
`SequenceShellCause::Refused`, built by `preflight::shell_approval_refusal`,
the mapping pre-flight's `audit_failure` uses) takes its cause's registered code and detail through
`error/render/mod.rs::carried_identity`; add a new such wrapper there
(tests: `error/tests.rs::every_location_wrapper_speaks_with_its_cause`,
`cli/tests/l1/lifecycle_wrapper_identity.rs`). Ahead of that, any variant
whose cause chain holds an unknown `current` member read takes
`expression/unknown` with `detail.path`, decided only by
`error/render/mod.rs::unknown_current_member_in` (Darkmatter's
`expression::unknown_current_member_at` per link, plus `LoopExpressionCause`
and `TaskGuardFailure`); a bare evaluation error at the lifecycle envelope
gets the same snapshot from `DiagnosticSnapshot::select`. Never add a
per-site arm for it (tests: `error/tests.rs::every_wrapper_of_an_unknown_current_member_keeps_its_code_and_path`,
`cli/tests/l1/unknown_member_identity.rs`, one row per site). Tests:
`cli/tests/l1/dry_run_launch_refusals.rs`. It reads the tree through the library's
recovering walk, `composition::check_sequence_tree`
(`sequence/preflight/check.rs`), and reports each `CheckedTask` as its own
subject in `document_check/tasks.rs` into a
`darkmatter::findings::FindingSink`. The tree records independent root
authoring failures before deciding the shape of its list. For a malformed
whole referenced list the same authoring checks run in the subject that
read the reference. An unread task walk links to the list failure.
It previews each prompt through the
canonical preparer (`prepare_direct` / `prepare_inline`, so the inline
baseline rehearsal and lifecycle refusals are the real ones) with
`PrepareOptions.passive = Some(PassiveSession)`; `canonical_compose_options`
turns that into Darkmatter's `with_passive_session` (no command, shell probe,
packet, provider query, approval, or cache), and the inline guardrails are
read with `guardrails::load_guardrails_passively` (never created).
The root step and its probes use the invocation's authored mode. Explicit
prompts and nested bodies carry `CheckedTask::prompt_mode` from
`PreflightGraph::prompt_mode`, the live task request's lookup. An explicit
registration anywhere in the graph can put a shared body document in inline
mode. The same registration decides parallel write-back claims on the
frozen legs. Shell and control rereads use the previously checked plan.
The launch environment comes from the live builders, per pass:
`passive_prepare_options(task, session, launch)` inserts
`Check::launch_env` into the prepared context when `launch`, by
`PromptTask::launch` (`LaunchStage::Direct` →
`install_agent_env_for_composition`;
`RootStep`/`Probe(identity)` → `wrap/sequence::root_step_env`; `Task` →
`wrap/sequence::task_env`, plus a looping document's `OPERATION`), from
the identity `check_provider_and_model` recorded in `Check::identities`
(a probe takes its step's). A target chosen only at launch declares
`env.AGENT`/`env.MODEL`/`ctx.agent`/`ctx.model` `defer_written`. Passes
before any selection bind nothing: a sequence's early `reference_rows`,
`blacklist_rows`, and the `Discovery` arm of `later_state_rows`, which
also runs when the prompt reads `env`/`ctx` (`composition::reads_root`).
A root's own owner failure is dropped when it prepares with the identity
deferred (`root_verdict_awaits_launch`), since live leaves it to Phase 1c
(`Check::root_verdict_deferred`). Tests:
`cli/tests/l1/dry_run_launch_identity.rs`.
Every pass of one check shares one observation of each source: `Check::session()`
is `Check::observations.sharing_observations()` (Darkmatter's
`PassiveObservations`: one `load_data` memo and one remote runtime per fetch
policy), used by the input check, `reference_rows`, both preview
preparations, and the walk (`SequenceCheckRequest::session`); a failed
verdict's classification session reads through it too
(`composition::slot_session_observing`). Local files are observed once
too: `PassiveObservations::local_reads()` (a `simplified_schema::resolve::buffers::SharedReads`)
is put in force on the check's thread by `document_check::run` and on the
walk's by `passive_scope::enter`, and Darkmatter reads through it in every
passive composition; Claudine's readers call `composition::read_local_source`/
`read_local_text` (the root and prompt loads in `resolve.rs`, the graph's
`capture_source` and `load_prompt`, whose one read is both the captured
bytes and the parse, `data.rs::load_document`, `NestedSources`, `keys.rs`,
`tasks.rs::locate_in`), and `Markdown::try_from` reads through the scope in
force. A real run holds no scope, so its reads and freshness checks
(`sources_unchanged`, `PreparedDeclaration::current`) are unchanged. The
walk reads each prompt once
(`preflight::PromptMemo`, shared by both discovery passes and the walk,
check-only) and hands it over as `SequenceCheck::prompts`, which
`tasks.rs::load_document` consults before reading (other documents are read
once per check, `Check::loaded`). `Work::CompositionSourceRead` counts each
open `read_local_source` makes (a shared hit is none). Effective schemas are
prepared once per distinct input for the whole check too: Darkmatter's
`DarkmatterSchemas::site_schema_with_override` consults a
`schemas/preparation_memo.rs` memo carried by the `SharedReads` in force
(`SharedReads::memo`, only under `buffers::shared_reads_alone`), keyed by the
`$schema` value, document path/folder, context, caller origins, baseline,
matched registered/root triggers, and checked against the xxHash of every
schema file the preparation read; a template preparation (slot session) is
never kept, and verdicts stay per occurrence (`Work::EffectivePreparation`/
`EffectivePreparationReuse`; seam `CLAUDINE_TEST_SCHEMA_PREPARATIONS`,
`dry_run_shared_observations.rs::one_preparation_per_schema`;
`darkmatter/lib/tests/l1/shared_schema_preparation.rs`). Tests:
`cli/tests/l1/dry_run_shared_observations.rs` (requests per URL, repeats
counted; `one_open_per_source` counts opens through the `test-fixtures`
seam `CLAUDINE_TEST_SOURCE_OPENS`, `composition/source_open_log.rs`),
`check_tree.rs::a_prompt_two_tasks_compose_is_read_once_and_handed_to_the_check`,
`distinct_prompts_are_each_opened_once`,
`referenced_data_documents_are_opened_once_for_each_occurrence_count`
(`simplified_schema::work_counters::source_opens`).
`document_check/preview.rs` turns each `session.deferrals()` entry into a
`not checked` row and marks the construct in the human preview
(`[not evaluated in a dry run]`); `ComposedBodyEmpty` becomes
`body/empty`. Chained composition uses `EmptyBodyCause::phrase`
and `hint(composition::prompt_body())`. Error remedies have one source,
`CompositionError::remedy()`:
- the sequence hint;
- `InlinePromptDirectiveFailed::remedy`, which the translator fills from
  Darkmatter's `remedy()`;
- `RemovedGrammar`;
- the hint of a wrapped Darkmatter failure.

That one source feeds the block, including the catch-all, and every dry-run
row. Reference findings name `ExecutableField::construct()`. Inline preparation carries `InlinePromptInput`, so the live
block, step failure, and passive check name the winning input and label
excluded block lines relative to the extracted prompt. A generic empty
result asks for prompt text in the winning inline value. The passive check
can locate an evaluated task overlay at its `with.prompt` supplier. A sequence
body task with an authored `prologue` or `epilogue` reaches the reference
walk and preview even with a blank body. The composer decides emptiness
after reading the sections and defers that verdict if a section read is
unavailable. A caller setter or the root's `initialize` can supply a
section (an `initialize` one defers the preview); a step's own data is
`seq.*` and adds none. A nested body task
uses the prompt runner's Markdown reader even in a YAML invocation. See
`cli/tests/l1/dry_run_body_sections.rs`. The input
check (`tasks.rs::prompt_inputs`) prepares passively too. The walk itself
holds a `PassiveSession` for its thread (`composition/passive_scope.rs`,
entered by `check_sequence_tree`), which `document_expression_resolution_context`
and `canonical_compose_options` attach, so source expressions, `::template(…)`,
formal `template:` defaults, `with:` values, and owner preparation refuse an
effectful function (`has_alias`, `ping`, …); `CompositionError::deferral_reason`
turns that failure into a `not checked` row (`RootList::Deferred` for the root
list). Tests: `cli/tests/l1/dry_run_source_effects.rs`. A `with:` entry failing with an
expression defect (`check::fails_whatever_it_reads`) that reads no
runtime-written key, `env`, `ctx`, or turn-late file, on an unguarded task,
is a `CheckedTask` failure (`note_defective_with`). A prompt task's
`with:` reaches the preview as `CheckedTask::with_evaluated` (data, beneath
the setters), recorded by `Loader::note_prepared_with` from the walk's own
`record_prompt_reference`; `with_late` keys (including a `with:` value whose
own evaluation deferred, read from a `PassiveSession::recording_scope`
opened around it, never from the session's deduplicated list, which holds a
repeated expression's deferral once) are not input-checked
and are declared absent in the preview. The preview and input check also
read launch-time values as launch-time: `SequenceCheck::runtime_written` is
`Loader::runtime_written_keys` (the rule `defer_runtime_written` uses), and
`check_sequence_tree` moves a `with:` value whose step-view closure
(`providers::with_value_scope`, recorded per task by `note_prepared_with`)
reaches one into `with_late`. `tasks.rs::written_before` adds
`LAUNCH_TIME_SEQ_MEMBERS` (`seq.outputs` except for a first step outside a
loop, `seq.run_id`); `preview.rs::preview_session` declares each with
Darkmatter's `PassiveSession::defer_written` (`DeferralReason::WrittenAtLaunch`;
a read of it or below it is unavailable whatever it holds, and a schema
problem with it is a `DeferredConstruct::SchemaCheck` deferral), plus `loop`
inside a looping container (`Check::looping`, placeholder `loop_values`) or
a loop document. Inside a group (`CheckedTask::in_group`: the graph's
`PromptReference::in_group`, else an enclosing `group:` frame; a nested
sequence in a leg included) `written_before` adds the whole `group` root,
so the input check and both previews defer it, and
`passive_prepare_options` binds an empty placeholder `lifecycle_group` so
the host global is in scope; outside every group a read stays
`claudine.outside-group` (`cli/tests/l1/dry_run_group_scope.rs`).
`reference_rows` uses `preflight_session` without them,
and clears `sequence_binding`, `loop_values`, and `lifecycle_group`, since a real run's
preflight resolves inclusions first, with no step position, loop pass, or
group bound (its compose options declare no `seq` global): giving the walk the
step's overlay made `seq.index == 2 ? 'a' : 'missing'` pass a walk the real
run refuses. The same holds for the two passes that compose a prompt before
any task (`PromptTask::earlier`, `preview.rs::later_state_rows`): a `prompt:`
task's approval discovery is `composition::discover_prompt_document` (shared
with `resolve_graph_shell_approvals`) over the CLI's
`wrap/sequence::approval_compose_request` made passive, with the walk's
`CheckedTask::reference`. That request layers `ApprovalValues` (the setters,
then the runtime writes made before approval, kept in
`RootRun::approval_values` for retries) over the task's `with:`, as the
task's turn does; the walk drops a `with:` entry a caller value replaces from
the reference's late keys. Every layer that adds a runtime write names it
(`runtime_set_supplier`), and `RetryOverlay::supplier` names a `retry.with`
apart from a `proxy.with`. Supplier operation identity is typed separately
from that wording, and each layer has its own Darkmatter `SupplySite`: a
command-line setter is `Setter` (`setter`), a task's `with:` is `With`
(`with`), a runtime `set` is `LifecycleSet` (`lifecycle_set`, from
`runtime_set_supplier`), and a `proxy.with` or `retry.with` is
`LifecycleAction` (`lifecycle_action`, naming the action and key).
`Supplier::with_origin` independently marks CLI setters `Caller` and authored
runtime setters / task / proxy / retry inputs `Author`.
`LayeredOverrides::apply_to` retains that metadata; schema events read the operation as
`detail.via`, and a supplier's proven source wins over the displaced value's
location. Never recover the operation by matching a supplier noun.
`body_prompt_path` picks the invocation for top-level
body steps, including whole-file task lists, and the enclosing document
for nested bodies. Row locations and list-owner validation still use
the authored list. A root body step's Phase 1c probe is the preview
with only the root `initialize` keys and `seq.run_id` deferred. The probe
is per position: `tasks.rs::probe_root` probes every top-level step, past
one that refuses (the live run stops there; no position reads another's);
a root body step's position is its preview's, and every other position
(any explicit executable) is probed there with the step's `seq`: the
root's `reference_rows` run once, then `preview.rs::probe` runs
`discover_document_shell` and the composition with
`PromptTask::allow_empty_body` (live `compose_step(…, executable.is_some())`)
and `allow_missing_transclusions` when the walk refused, so an independent
error beside a missing inclusion is a row, keeping no preview; rows go to
the root subject, each error/warning carrying a `related` note naming its
step (`RootPositions::position`, plans of two or more steps). Never gate it
on a plan-wide "some step composes the root" test. A cause a root body
preview already reported (same code, location, message) is not a second
root row: `Check::push_row`/`not_checked` consult `RootPositions::reported`
while `probing`; the sink holds a repeated static cause once. The
authored retired-sequence scan collects distinct reads with their file and
property or body position. Its report identity also matches a later
interpolation only when Darkmatter proves that origin. The grammar and an
owner's schema share a shape verdict at the same authored property and
occurrence, leaving other schema problems visible. The runtime scan and
grammar still stop at their first refusal. Skipped for
`Advisory` and an empty plan; a failed root owner verdict still walks the
root's inclusions and leaves `not checked: composition` related to the
owner row, and a root body step or `prompt:` task under a failed owner
still runs its `reference_rows` (none under a configuration that does not
load, `Check::configuration_blocks`). Approval discovery's refusal
(`preview.rs::approval_rows`) never stops a composition, in the probe or
the preview, and is made even when the preview fails
(`dry_run_root_probe.rs`, `dry_run_root_independent.rs`). Either runs
when the preview deferred a `WrittenAtLaunch` read; discovery also runs when
`composition::reads_sequence_late_root` (Darkmatter's
`static_access_reads`/`static_callback_reads` over frontmatter values, body
spans, and `::map`/`::filter` headers) finds a `seq`/`loop`/`group` read,
since it binds none, so a static `seq.index + 1` in frontmatter fails there
while the preview composes it. A prompt reading no host root gets no extra
pass (`reads_sequence_late_root` also counts any inclusion, whose reads it
cannot see). Its refusal is the row (exit 2), while the preview's own
deferral rows stay. `compose`/`inline-compose` (`EarlierCheck::Approval`)
and a root body step (`Probe`) also make, unconditionally, the approval
discovery `approve_document_shell` makes, through
`composition::discover_document_shell` (same request and text, schema
verdict deferred since the route drops invalid optionals first; shared
`preflight::discover_document_surface` error mapping): it refuses a shape
discovery cannot approve whatever the value (`collect.rs`'s
`detect_unevaluated_dependency_shape`/`detect_dynamic_command_shape`: a
target or `::shell` built from a shell probe, lazy `current`, pending
`$(…)`, or a key reading one; a caller override makes it observable, so a
`with:` value is only unknown). Its refusal suppresses the preview's
`warning_rows` (the run never composes). Tests:
`cli/tests/l1/dry_run_discovery_shapes.rs`. A standalone
document's own `initialize` `set` writes reach its composition only when it
loops (every pass layers the run's state over the document and setters):
`RootInitialize::composed_with_run_state` then treats the assigned keys as
rewrites that outrank setters; without a loop compose/inline-compose declare
none. `assigned_schema_rows` leaves a schema-declared assigned key `not
checked`. In a sequence `Check::session()`
(`after_root_initialize`) declares every key the root's `set` assigns
`defer_written` for every pass, the pre-flight inclusion walk included,
except that a pass composing a called prompt (`task_session`,
`turn_session`) skips a key `Check::root_write_reaches` finds decided
below the write (a setter, `with:`, the prompt's own value, or an inherited
value another document wrote; `SequenceCheck::written_beyond_root_entry`
keeps a key something other than the root's `initialize`/`start` also
writes in `PromptTask::written`, and a root `start` write is judged by the
same rule there). The walk applies it to a called document's rows' `with:`
values: `Loader::root_writes_decided` (installed with the step view in
`seed_steps` and a nested call) names the keys that document decides, a
`with:` value is evaluated under Darkmatter's
`PassiveSession::lifting_written` of them, and `check_sequence_tree` drops
them from the slot's runtime-written set before moving a value to
`with_late`. A real
run's report builds its walk with `CallerInputLayers::invocation` set to
the captured setters (`RunState::caller`), as `phase1c` does. What
the root's `initialize` writes is derived once, in
`document_check/initialized.rs::RootInitialize` (`pending` in a dry run,
`ran()` for a real run's preflight report, which reads the written values as
its own); `cli/tests/l1/document_check_initialize_guard.rs` keeps every other
check file from reading the stack, and `initialize_state_matrix.rs` pairs each
dry route with its real run. A frontmatter verb whose target
is the root itself (`composition::initializer_writes::writes_to_document`
over `created_files`, a templated target counting when its `pattern`
matches) is `Check::root_initialize`'s rewrites: its `CreatedFile::properties` become
`PromptTask::written` for compose/inline-compose and join the `written`
set templated destinations resolve against; unknown keys
(`merge_frontmatter` of a value) make `rewrites_unknown_keys` leave inputs
and preview `not checked` and every templated destination a pattern.
Structural fields read by name from the loaded root, bypassing the
expression session, get the same rule through Darkmatter's
`PassiveSession::declare_rewritten_field(document, Some(key) | None, reason)`
(declared by `declare_initialized_files` for compose/inline-compose only;
shared like file declarations): `deferred_section` makes a rewritten
`prologue`/`epilogue` name no target in the transclusion engine, preflight
collect, and reference graph (a `Transclusion` deferral);
`prepare.rs::rewritten_prompt` makes `document_for_mode` generate an empty
inline body (no caller `prompt`), records a `FrontmatterValue` deferral for
`prompt`, and skips `ComposedBodyEmpty`; `reference_rows` turns the walk's
issues into one `not checked: transclusion` row when `ignore_invalid` is
rewritten; the launch settings a run reads from its prepared document (`interactive`,
`timeout`, `step_timeout`, `timeout_warn`, `step_timeout_warn`) are judged
after the preview by `document_check/launch.rs::check_launch`, from
`LaunchValues` the preview recorded from its `PreparedComposition`
(`selection_hints.interactive`, `effective_frontmatter`, so interpolation,
schema defaults, `with:` and setters count), else from the authored values
(a templated one late); a key is late (`LaunchValues::late`) for a
`with_late` value, a self-rewrite (`rewritten_field`, compose/inline-compose
only; a sequence task keeps its loaded values), a `PromptTask::written` key,
or a `FrontmatterValue`/`SchemaCheck` deferral naming it, and is held out of
every verdict. `selection.rs::session_interactivity` decides the session as
`SharedComposeArgs::resolve_session_interactivity` over the prepared hint (a
late `interactive`, flags not deciding, is `AtLaunch`, leaving the model
requirement and the interactive-session refusals `not checked`, since
`build_execution_request` reads the reread's hints). Every Claudine control
(a top-level key whose winning declaration is the registered Claudine
layer, `composition::is_launch_control`: `mode`, `exit_expressions`,
`guard_settings`, `description`, the lifecycle events, the timeouts, …) is
judged by `composition::launch_control_refusal(prepared, authored, judged)`,
the post-shell verdict's `validate_completed` over the source frontmatter
under `with:`/setters as authored: the composition stage never judges one
(no registration in its schema; events excluded) and a passive preparation
skips the post-shell pass, so this is exactly the gap; one row per refused
key, located at the problem's path (`pointer_property`). A late control
beyond the timeouts with no deferral row gets `not checked: launch control
`key``. When preview fails, `composition::authored_launch_controls` uses
the launch's stored-value validator and the shared passive observations.
It supplies settled defaults to the same launch checks, retains independent
control refusals with their caller layers, and reports unresolved controls
as unchecked. A sequence owner that already refused the same document keeps
its own verdict. Then
`wrap/runaway_guard.rs::frontmatter_guard_layer` (the live
guards' frontmatter reader: `patterns: []`, unknown `scope` agent, a regex
that does not compile, `config/invalid-value`) judges each known
`exit_expressions`/`guard_settings` the schema accepted, and
`claudine::harness::check_harness_durations` checks each known, schema-accepted
timeout and locates each refusal at its key. It shares field and relationship
validation with the live harness plan parser. The parsed hard durations feed
`interactivity::interactive_timeout_conflict` independently of any other
duration refusal. The live pipeline uses the same field parsing through
`frontmatter_timeout_duration`. A flag or `CLAUDINE_TIMEOUT`/`CLAUDINE_STEP_TIMEOUT`
still proves a conflict beside a late frontmatter timeout. Those refusals (`agent/unsupported`,
`session/conflict`) come from
`wrap/composition/interactivity.rs`, which the executor calls too
(`dry_run_interactive_session.rs`, `dry_run_launch_values.rs`); `-i` beside
`--timeout`/`--step-timeout` is a clap conflict. Both take a
`LaunchDocument` (prompt path plus who layered a key over it:
`caller_supplier` live, `Check::layered_supplier` in the dry run) and fill
the variants' typed `SettingOrigin` (`error/site.rs`: `Document` key at its
located line/column via `SettingOrigin::document_key`, else `Supplied`);
`ModelRequired` (`CompositionError::model_required`) carries the document
`agent` that chose the provider. The live model stage reads a nonempty
`MODEL` value from its environment plan once and hands the same verdict to
retry. Live and dry checks use `wrap::flags::has_forwarded_model` for native
switch values. Empty CLI and frontmatter strings contribute no model. An
empty winning document `model` (`''`, `[]`, `['']`) still replaced the
inherited one: neither `prepare.rs::apply_model_input` nor
`preflight/providers.rs::predict_key` reopens the inherited model for it
(`lifecycle_handoff_state.rs::empty_model_launch!`). A caller setter's
`agent` (`null`, `[]`, a name) also outranks a runtime `set` in prediction
(`apply_agent_evidence`, `defer_runtime_written`;
`sequence_task_providers.rs::setter_over_a_runtime_agent!`).
These four launch refusals render through
`error/render/launch.rs` (never the catch-all), and the block's hint and the
dry row's are one `CompositionError::launch_remedy` (tests:
`error/tests.rs::launch_refusals`, `cli/tests/l1/launch_refusal_blocks.rs`).
A sequence task's refusal is printed under its step-failure line as the same
block plus the task trail and prompt (`launch_block_in_task(LaunchTask)`;
`task_run.rs::WrapperPromptRunner::launch_failure` records it keyed by the
task diagnostic's `err.message`, a root body step renders it in `iterate.rs`;
`launch_refusal_blocks.rs::sequence_tasks`). A selection hint of the wrong
type (`yolo`, `interactive`, `model`, `agent`) is one dry row, the one live
reaches first: `selection.rs::launch_schema_refusal` runs the launch's
`pre_validate_schema_for_mode` (passive slots, `passive_slot_session`) for a
literal value (compose without setters or `initialize`; a task's barrier with
`with:`), else the hint's own refusal; `Check::hint_refused` drops the
preview's refusal of the composed value (`dry_run_launch_values.rs::raw_hints`).
`Check::read_config` also judges the user file alone when a repository
config exists, as the runaway guards read it (`configuration_guards`).
`agent`, `model`, `$schema`, and the sequence root's `sequence:` are
decided before `initialize` and keep the original verdict
(`dry_run_task_turn_writes.rs`, R6-F3 cases). A
sequence root body keeps its Phase 1c refusal. Files are different: the root's
`initialize` (the document's own for compose/inline-compose) runs before
any read, so `document_check/mod.rs::declare_initialized_files` (called
after the setters are merged) lists its `ensure_file`/`append_line`/
`append_jsonl` writes (`darkmatter::lifecycle::created_files`, literal and
`template: true` operands; `CreatedFile::change()` is
`InitializerChange::CreatesIfAbsent` or `CreatesOrAppends`). A literal
resolves with `CreatedFile::target`, a template through
`prewarm::resolve_initializer_template` (root frontmatter under the
setters; no call, `ctx`/`env`, `set`-written key, or `{{`/`$(` value) then
`target_as`, all under `lifecycle_mutation_root` (a target the effect refuses
as outside it is not declared); each is
`PassiveSession::declare_initializer_write(path, change, reason)`. An
unresolvable template is `declare_unresolved_write(CreatedFile::pattern(…))`:
its literal text with wildcards, the whole mutation root when it starts
with a span (an unresolved append then defers content of every existing
file there). The passes that compose before any task (`approval_rows`/`later_state_rows`:
approval discovery through Darkmatter's `compose_preflight`, the Phase 1c
probe) read the same unknown values as deferred: `compose_preflight` sets
aside a directive or `prologue`/`epilogue` naming one, and
`prepare.rs::section_deferred` keeps a passive composition whose section
was set aside from being `ComposedBodyEmpty`. Readers share one rule on the
session: `initializer_changes(path)` (content: an absent file it may
create, or an existing one an append targets → `ChangedAtLaunch`),
`created_file`/`created_among` (existence: absent only; an existing file
always exists), `changes_listing(folders, matches)` (a `find_files`
listing). Darkmatter's transclusion engine (`::file`/`::code`,
prologue/epilogue, on a miss via `created_before_read` and on a hit via
`initializer_changes`), pre-flight collect
(`transclusion::changed_before_read`), the reference graph
(`load_inclusion`), reference validation, `load_data`, `load_markdown`
(`frontmatter`, `try_frontmatter`, `markdown_title`, `markdown_body_empty`,
`validate_schema`'s document), `validate_schema`'s schema files and imports
(`observed.read`/`searched`), `file_exists`, `find_files`; Claudine's
sequence `Loader` (`source.rs::created_reference` on a miss,
`changed_reference` on a hit in `resolve_reference` and the root list,
`CheckState.pending_created` → `CheckFailure.pending`, `RootList::Deferred`)
and `inputs.rs::schema_created_later` for `$schema` (asked before the input
check and the preview prepare). A prompt's own `initialize` never counts,
and earlier tasks never count before any task (they run after
pre-flight). At a later task's turn they do: the walk's
`CheckState::turn` is a `PassiveSession::forking_declarations` fork of its
session, into which `check.rs::note_task_writes` declares each walked
`side_effect:`, `prompt:` document lifecycle write, and group/nested
sequence completion event (`CONTAINER_COMPLETION`: outcome, `loop` gate,
`cancelled`, `finalize`), while `note_container_entry_writes` declares a
container's `initialize`/`start` (`CONTAINER_ENTRY`, called beside
`prepare_container_events` in `load_sequence_children` and `load_group`,
so every child and leg sees them) and the root's `start` (`walk_plan`; the
root `initialize` is the invocation's own declaration)
(`initializer_writes::declare_writes`: literal targets, templated ones as
patterns, with affected frontmatter keys); `CheckState::push` hands each task a copy as
`CheckedTask::turn_writes`, so a later write never reaches an earlier
task. `record_prompt_reference` evaluates each `with:` value again under it
and moves one whose own recording scope defers to `with_late` (the
`PromptReference`, which approval discovery reads, keeps it; a value whose
initial evaluation deferred, under a root `initialize` write, is in its
`deferred_with`). Provider prediction reads a document `agent`/`model`
the same way (`providers::Evaluator`'s `Ok(None)` is decided at launch),
and a preparation's `dry_run_deferred_schema`/`section_deferred` read its
own scope (`prepare.rs::preparation_record`). Tests:
`preflight/tests/check_tree.rs::{repeated_binding_cases, repeated_agent_cases}`,
`dry_run_task_turn_writes.rs::{after_a_task_write, after_a_root_initialize_write, a_repeated_agent_*}`. The CLI's `Check::turn_session` reads
it for `prompt_inputs`, `schema_created_later`, the preview and its retry,
and the nested body step's `reference_rows`. The invocation and explicit
prompt files also have an early reference walk, and a preview with an early
reference refusal uses the invocation's session. The reference-only walk
publishes Darkmatter's section deferrals when an unread invocation list
or a refused owner prevents a preview. The body eligibility gate
considers a section rewrite or body append only if it can reach that read.
Group legs see only earlier legs, and a loop's next pass is
not modelled. Tests: `cli/tests/l1/dry_run_task_turn_writes.rs`. Tests:
`cli/tests/l1/dry_run_initialized_files.rs`,
`darkmatter/lib/tests/l1/lifecycle_created_files.rs`. Tests:
`cli/tests/l1/dry_run_later_state.rs`,
`preflight/tests/check_tree.rs::a_with_value_reading_a_runtime_write_*`.
A missing input never gates the rest:
the preview session declares each missing name with Darkmatter's
`PassiveSession::defer_absent` (`DeferralReason::MissingInput`), so a read of
it stays as written (marked `[missing input]`, no `not checked` row) and the
schema stage does not report it again; the input check
(`tasks.rs::prompt_inputs`, judged as the prompt launch judges it, so a
completion-only `required` may stay absent in either mode) is the one finding. A
prompt or body whose owner misses an input (`waiting_prompts`,
`owner_missing`, `root_absent`) previews with the owner's names absent and
does not report them again. `check_sequence_tree` reruns discovery with every
owner's missing names absent in its scope session, so an owner's derived
value is deferred instead of computed from nothing. A preview that fails is
retried once with `PrepareOptions::allow_missing_transclusions` (dry run
only), so the text beside a missing inclusion is still previewed, and the
retry's own other failure is a finding too. Both success branches project
the preparation through the one `preview.rs::warning_rows` (deferrals,
warnings, prompt), so a tolerated child's warning survives the retry; the
retry's warning for the inclusion it left out carries the same finding
identity as the walk's row for that occurrence (`WalkedReferences::holds`),
so it is not a second row. An inline prompt's
unplaced opener uses the known file and target. The reference walk and
tolerated inclusion warnings each publish one row per occurrence. Tests:
`cli/tests/l1/dry_run_missing_inputs.rs`, `dry_run_recovered_warnings.rs`. Inclusion references never
depend on the preview: `preview.rs::reference_rows` runs
`composition::unresolved_inclusions` (the canonical request with
`for_reference_check`, no call check, deferred schema verdict, and
`PageBlocks` disabled, so condition-blind like the real pre-flight walk;
transclusion-kind errors only; an issue is dropped when the copy that writes
it tolerates invalid references, read from Darkmatter's
`ReferenceReportDocument::tolerates_invalid_references`, which the graph sets
with composition's own `transclusion::ignores_invalid` on the prepared copy,
so a child's `ignore_invalid` (own or passed down) decides for its
inclusions; an inline prompt's generated body is given the source path)
before preparing. `prepare.rs::document_for_mode` names the source file's
text as the generated document's frontmatter (Darkmatter's
`Markdown::with_frontmatter_authored_in`), so an inline `prologue:`/`epilogue:`
failure is the section's, at its authored value, in the walk and the
preparation alike, and and `reported_by_walk` keeps the preview's own failure on
the same reference (code, reference, resolved target, line when both have
one) from being a second row (a `::toc-linking` chain no alternative of which
resolves, whose approval-discovery error carries no reference details, is
matched typed through `CompositionError::toc_linking_failure` and
`TocLinkingError::unresolved_targets`: its first alternative, file, and line;
an inline prompt's `InlinePromptDirectiveFailed` keeps that cause in `cause`). A preview error naming no file is
given the prompt's (`push_error_in`), so Darkmatter's `FindingSink` holds it
once beside the input check's located copy (a file-only finding equal to one
located in that file is that finding). A directive or `prologue`/`epilogue`
whose target reads a deferred value (Darkmatter: `PassiveSession::deferred_span_in`/
`deferred_reference`, set aside by `transclusion::parse_directives_deferring`
in the transclusion phase and the reference graph) is a
`DeferredConstruct::Transclusion` deferral: left as written, one mark, and a
`not checked` row even for a missing input. Tests:
`cli/tests/l1/dry_run_independent_references.rs`.
A `::map`/`::filter` whose gate, source, callback, or option meets an
unavailable value is one `DeferredConstruct::Collection` deferral (`authored`
is the whole region): `check_name` gives "`::map`/`::filter` collection",
`marked` marks its opening line, and a missing-input reason only marks it,
as for a `::block` condition. Tests: `cli/tests/l1/dry_run_collection_deferrals.rs`
(every option site, direct/inline/sequence-inline effectful callbacks).
The walk is the real preflight `Loader` with `check: Some(CheckState)`:
`check_task` records a task before its children and turns its failure into a
record instead of an early return. `CheckedTask` distinguishes the refusal
that stopped admission from other findings and records whether the walk
reached a container's children. A standalone task supplies its unique
terminal executable as soon as its kind and field are known. The CLI uses
those facts to describe passive work or link unchecked checks to their
blocker. Lists normalize through
`normalize_plan_recovering_at` / `formal::render_formal_plan` with `FormalRender::recover` /
`source::plan_referenced_sequence_recovering` (an unreadable item keeps its
authored position); an inline group's legs are judged one by one with
`grammar::validate_task_grammar_shallow`; `resolve_reference` takes the
`ExecutableField` so a no-match becomes a `findings::reference` finding
(`source::reference_finding`, through Darkmatter's `check_document` with an
admit-all callback: `file-read` governs only schema slots; the real-run
resolvers `resolve_composition_source_in_context` and
`commands/sequence.rs::resolve_sequence_source` use its `resolve_document`,
and `recover_operation_file`'s same-name suggestions are Darkmatter's
`basename_matches` with `walker::name_passes_filters`); discovery runs
`InputDiscoveryOptions::recovering()`, which skips what it cannot read. A
check-mode root property is `sequence[i]` (the authored key), a real run's
stays `tasks[i]`. A root with no `sequence` key is
`CompositionError::SequenceUndefined` (`sequence/missing`) in
both: the real run raises it from `phase1c.rs`'s plan, the check records it as
a root failure and reads no task (`RootList::Unread`), except a YAML
`kind: sequence` root with the retired `list:` rows key, which both refuse
with Darkmatter's shared `misplaced_rows_key` finding (`sequence::retired_list_shape`;
`list/invalid-type`, `list/missing`, `list/unknown` at `/list`, reason `wrong_rows_key`). The root authoring pass in `check.rs` makes the refusals
`commands/sequence.rs` makes before any list is read (declaration setters,
root grammar, lifecycle, removed `seq.*` reads), so a `$( … )` root list
still reports them. With an unavailable list, input discovery prepares only
the loaded owners (`RootDiscovery::OwnersOnly`): the invocation and its whole-list
reference if already loaded, never an offset selection. The CLI walks the
invocation's known inclusions under the captured policy without assigning
a task position or composing a preview. After the graph walk
each prompt task's document is judged by `validate_lifecycle_literals`, the
per-document half of `PreflightGraph::validate_prompt_lifecycle_literals`. A real run never sets `check`, so its fail-fast order and
errors are unchanged (`cli/tests/l1/sequence_preflight_baselines.rs` pins
them). Missing inputs are one `parameters/missing` row per value,
graded by `tasks.rs::missing_input_severity` (Rule 10's cohort) with the
configuration's `prompt_for_missing`. A file the real command would ask the
caller to choose (`document_check/choice.rs`: the root picker, through
`operation_file::{attempts_autocomplete, picker_can_ask,
candidate_references}`, and the `compose`/`inline-compose` supplied
eager-file chooser, through `schema_interactive::supplied_file_candidates`)
is a `parameters/ambiguous` warning where it would ask and find
files, else the route's refusal; a sequence root's supplied file is always
its refusal. The `test-fixtures` seam `CLAUDINE_TEST_DRY_RUN_TERMINAL`
(`stdin,stderr`) injects the terminal the check grades against
(`cli/tests/l1/dry_run_file_choices.rs`, a code fixture's `terminal.txt`). Tests: `cli/tests/l1/dry_run_check.rs`,
`lib/src/composition/sequence/preflight/tests/check_tree.rs`, fixtures
`cli/tests/fixtures/check/`.

**Document report projection and delivery.** `composition::report_diagnostics`
(`failure.rs`, `warning.rs`) builds the same Darkmatter finding records for
real document commands and dry-run collection. `ReportContext` carries facts
the caller already proved: document, task trail, authored source/excerpt,
related declaration, and supplied prompt source. Mapping follows presentation
wrappers and prefers a typed Darkmatter cause's specific records; it does not
change `select_effective_diagnostic`, handler `err.*`, check ordering, filters,
or data envelopes. Missing inputs and prompt failures stay Claudine-owned;
optional drops use `parameters/invalid-type`, `parameters/invalid-value`, `parameters/malformed-path`, `parameters/missing`, `parameters/missing-file`, `parameters/removed`, `parameters/unknown`, `system/file/not-readable`. `authored_value_sites`
uses a preparation's already-loaded source, never a render-time read, and
captures the whole dropped property (`CapturedSite::frontmatter_property` /
`data_property`): the location is the value when it starts on the key's
line, else the key, and a mapping, list, or block scalar marks every line.
`emit_dropped_optional_warnings` gets `None` only for the reread after an
`initialize` (the text may have been rewritten), which names the file alone;
`document_check/preview.rs::dropped_row` locates the dry run's row the same
way.

`cli/src/output/error_walker.rs::emit_document_failure` owns real
`compose`/`inline-compose`/`sequence` document delivery. It draws
`DiagnosticEntry` through `emit_document_entries` using
`log::stderr_terminal`; an already-emitted context preserves the typed cause
and suppresses the outer duplicate. Early lifecycle evaluation failures use
the same entries before `failure`/`finalize`, and their existing emitted
wrapper survives. Warnings from `composition_warning_diagnostics`,
`trigger_warning_diagnostic`, and `dropped_optional_diagnostic` use the same
helper, respecting existing `--silent`, ordering, and trigger-once behavior.
Provider/runtime, model-required and interactive-session controls,
configuration, usage, approval, and standalone-wrapper failures keep their
own blocks. Source-aware enrichment uses
`CompositionError::enrich_supplied_frontmatter_from_source` (or
`enrich_frontmatter`): `FrontmatterExcerpt` retains the document identity,
the source it read, and per property the primary line and the `CapturedSite`
established during capture (`property_site`; `site_at_line` for a record
that proved only a line), so `failure_diagnostics` hands the template the
site with its neighboring lines and never one line cut from them. An authored
inline-compose `sequence` conflict is anchored at `sequence`
(`FrontmatterHighlight::Properties { anchor }`); a supplied one captures no
site. A lifecycle `err.location` reads the same located record
(`CompositionError::located_user_event_occurrence`, set in
`staged_boot.rs::route_stabilized_failure` and `loop_control.rs`). A schema
problem about an undeclared or removed key is reported at the object that
owns it, so every lookup keys on `error::offending_pointer(problem)` (path
plus `offending_property`): `frontmatter_block_spec`,
`capture_validation_properties`, `property_site`/`property_line` callers.
Never key one on `problem.path` alone. Tests:
`cli/tests/l1/authored_site_context.rs`. The dry run's locator
(`document_check/mod.rs::task_error_source`) publishes a mapping refused
for a key it lacks (`lacks_required_key`: a group with no `tasks`, a `loop`
with no condition) at the property that holds it, any other located
refusal at its value, and a missing input at its inline `$schema.<name>`
declaration when the check holds that file's text (`locate_held_path`),
else the file alone. A sequence `loop:` refusal stops the real run in
`commands/sequence.rs` (and the root's cap template in
`wrap/sequence::root_loop_frame`) before the preflight report, so those
call sites place it with `CompositionError::locate_loop_refusal`
(`FrontmatterExcerpt::capture_token`: the key for `ConditionMissing` and
`UnknownKey`, else the value; a `CapturedSite::data_text` caret in a data
file, `authored_text` in Markdown frontmatter; none under a setter-supplied
top-level key). `failure_diagnostics` takes a column only from a site's
caret. Tests: `cli/tests/l1/missing_key_sites.rs`,
`loop_refusal_sites.rs` (one case per loop rule, live and dry). The other
refusals that stop a real run before that report are placed the same way,
each from text the caller already holds and never under a supplied key:
`locate_sequence_refusal` (the early stops in `commands/sequence.rs`; a
carried `SequenceSite` position gets its excerpt, an unpositioned variant is
found by key or value), `locate_removed_read`
(`prepare.rs::reject_removed_sequence_reads_in_source` and the sequence
command; a body position is used only when the loaded body line matches the
held text), and `locate_refused_command` (`prepare.rs::approve_document_shell`, which
`compose/prep.rs`, the staged boot, the harness reread, and a root body
step's probe in `wrap/sequence/jit.rs` all go through; blacklist, no-approver,
and declined refusals of a frontmatter property). A sequence task's prompt
document is audited by the graph, not that function, so
`wrap/sequence/mod.rs::approve_preflight_graph` calls
`PreflightGraph::locate_refused_prompt_command`, which adds the `with` and call
keys of every task referencing the document to the caller's supplied keys. A retired read found while a
task's document renders is captured in `lifecycle/bindings.rs` from its
`SourceRef::OnDiskSpan` context. `typed_failure_diagnostic` reads a
`RemovedGrammar` site as it does a `SequenceSite`. A wrapper's excerpt is
read only on the document-failure route (`is_document_failure`); the outer
renderer's `selected_occurrence` answers from the inner error, so a located
refusal must be a document failure to show its lines
(`SequenceInteractiveRejected` is one, placed at its key). The exceptions
are the no-approver and declined refusals of a frontmatter command, which are
not document failures: `diagnostics/user_events.rs::located_approval_refusal`
answers from the outermost wrapper, also for a `SequenceShellFailed` whose
cause is such a refusal (a root's `sequence: "$( … )"`, placed at its value by
the shell runner in `commands/sequence.rs` through `locate_sequence_refusal`). A refused harness duration is not a `CompositionError`
at all: `HarnessError::InvalidTimeout.site` carries its capture, set by
`harness::locate_timeout_refusal` in `wrap/composition/runner.rs` from a
fresh read, and in `harness_orch/loop_control.rs::prepare_harness_plan_phase`
(a proxy target, retry, resume) from `AttemptDocument::authored`, the text and
supplied keys of the read that attempt composed (kept only when the text
writes the refused string under an unsupplied key). `from_harness_error`
publishes it with `EventOccurrence::new_with_source` and pins the location, so
`SequenceTaskPromptLaunch`'s file-only placement does not replace it. A task's
own `timeout:` (`SequenceTaskTimeoutInvalid`, raised in
`sequence/task/mod.rs::command_timeout`) is placed by
`CompositionError::locate_task_timeout` from `PreflightGraph::captured_text`
at `PreflightTask::field_location("timeout")`, only for a literal value. Tests: `cli/tests/l1/authored_site_context.rs`. Raw-text
capture alone
cannot prove the document of a prompt-property error. Existing wrappers keep
their original source when another document enriches the error. The mapper
never attaches a wrapper's retained line to a different typed source file.
A classified entry shows source only where its code's template places
`::code`, cut from the site captured with the occurrence: the site's lines
marked, unmarked neighboring lines, the problem highlighted (`^` under it
without color), and no line numbers
(`cli/tests/l1/contextual_errors.rs::a_refused_command_in_a_wrapper_harness_shows_its_marked_line_and_neighbors`).
A record whose producer captured no site shows its file name alone; it has no
automatic one-line excerpt and no frontmatter appendix. Only an unclassified
`DiagnosticEntry` keeps the one-line excerpt. No entry prints a line or
column: they are in the JSON record, and a test checks the marked line with
`common::{marks, marks_in, placed}`. Every entry reaches stderr through
`output/error_walker.rs::deliver_entries`, the one place that writes its
blank line.
Supplied/inserted/transformed positions borrow no document excerpt;
`display` metadata remains outside serialization and finding identity.

**Real-run preflight report.** A real `claudine sequence` that fails before
`start` (`root.started` false in `wrap/sequence/mod.rs::execute_sequence`)
keeps its typed error and wraps it, at that one point, as
`CompositionError::CheckFailed { report, cause }` when
`document_check::preflight_failure_report` (the passive check, `Purpose::Failure`,
over the caller's values plus every runtime write; errors and warnings only)
finds anything. The wrapper is `Semantic` and every facet, `Display`, severity,
`variant`, and `diagnostic_source` come from `render::checked_diagnostic(cause)`
(the cause's own selection), so `err.*`, snapshots, and `finalize` see exactly
the old failure; `error_walker::emit_document_failure` prints the report once
in place of the block (`render_preflight_report`, last line "The run stopped
at: …", left out when an entry's message already is the cause's or its suffix
after `…: `; the same `render_human` entries as the dry run). Entries must say
what the replaced block said: a missing input
carries its schema description, and a selection failure the typed
`SequenceTaskProviderProblem::remedy()` the block also shows. On the first attempt whose preflight passes, `preflight_advisories`
(`Purpose::Advisory`: walk and schema-key checks only; no selection, inputs, or
preview) prints its warnings once before task one unless `--silent`. Tests:
`cli/tests/l1/sequence_preflight_baselines.rs` (`boundaries::*` is the mapping
guard, one case per boundary), `lib/src/composition/error/tests.rs::check_failed`.
The scope guards (`error_guards/sequence_scope.rs`, allowlist
`sequence-scope-allow.toml`: site, noun, catch-all, own arm; only
`outside-scope` entries, never a `Sequence…` variant) and the code snapshot guard
(`dry_run_check::codes`) are listed in [Error Architecture](topics/error-architecture.md#the-lossy-boundary-audit).
Every `Sequence…` variant carries `site: Box<SequenceSite>` (`error/site.rs`:
optional file, property, task, and a parser-proven `position`, 1-based line
and column in the file's frame, set by `sequence/data.rs::at_offset` for YAML,
JSON/JSON5, and JSONL load failures; `None` stays file-only) or
`source_path` + `property`; display wrappers (`WithFrontmatter`,
`LifecycleEvaluationAlreadyEmitted`, `CheckFailed`) are peeled by
`CompositionError::presented()`, which `sequence_site`, `resolution_failure`,
the hint, and `document_check::push_error` all read. A preflight
`TaskSite::row` names the data file and row that wrote a selected data-file
row (`SequenceSource::data_row`), and `TaskSite::authored()` is the location
every `locate_in` call uses; a deep layer
raises an unlocated site and the first caller that knows it calls
`CompositionError::locate_sequence` (innermost wins; `referenced_as` fills the
construct noun). Selected-row schema keys use `SourceOperator::source_field`,
like the task field locator and descendant walk, to reach an intact
child key under the supplying operand. The report's parser reconciliation
uses that authored owner and the task occurrence. For near-miss advice,
`keys.rs::selected_key_rows` checks the original object and the template's
structured selectors against both the old and proposed key.
A referenced file's failure is `SequenceReferenceResolution`,
`SequenceSourceRead`, or `SequenceSourceParse` (with its parse stage); each
variant has its own arm in `render/sequence.rs`, and its passive-check row
carries the same hint. Wording changes keep the old facets
(`cli/tests/l1/sequence_error_blocks.rs`). The dry-run preview reports the
preparation's `warnings` (a tolerated transclusion failure) as warning rows
(`document_check/preview.rs`). A schema problem takes its route's severity
from the real classifier, never a second one: where the real route drops an
invalid optional (`compose`, `inline-compose`, a root step composing the root,
`PromptTask::drops_invalid_optionals`), the preview runs
`composition::drop_invalid_optionals` then `prepare_passive_with_schema` (the
composition-stage `translate_schema_failure`, no post-shell pass; a refusal
keeps the composition's located error, narrowed by
`translate::refusal_beside_optionals` to the invalid required problems when
an invalid optional sits beside them, which becomes the drop the run makes
once the required value is fixed), and `check_sequence` runs the root's
`drop_invalid_optionals` as `commands/sequence.rs` does; each drop is one
`parameters/invalid-type`, `parameters/invalid-value`, `parameters/malformed-path`, `parameters/missing`, `parameters/missing-file`, `parameters/removed`, `parameters/unknown`, `system/file/not-readable` warning per `(document, property)`
(`DroppedOptional::message`, the run's own warning; dry run only, never in a
preflight failure report). `commands/compose::authored_prompt` judges the
invocation document's original `prompt:` before a scrub can hide an invalid
type. Dry run reconciles the resulting declaration finding with schema
refusals at that same field, while checking independent schema and section
inputs. Inline-compose checks for its sequence mismatch before that shape
check. A `prompt:` task, or a nested or referenced body
step, stays strict, since the real run's barrier
(`task_run.rs::validate` → `validate_document_shell_late_values`) refuses before
its JIT pre-validation could drop. Tests:
`cli/tests/l1/dry_run_dropped_optionals.rs`.

**Loop configuration.** Every owner's `loop:` parses through
`looping/config.rs`: `resolve_loop_config` for a document,
`parse_loop_block(value, LoopOwner, &LoopLocation)` for a group or sequence
(controls plus the gate, via `lifecycle::parse_loop_gate`). Errors are located
`LoopInvalid { source_path, property, message }` with `property` rooted at the
block (`tasks[2].loop.max`); `loop.fail_fast` is `RemovedGrammar`;
`on_rate_limit` is document-only (`LoopRateLimitPolicyNotAccepted`). A
templated `max` stays in `LoopConfig::max_template` until
`resolve_templated_loop_max` resolves it once (the engine refuses an
unresolved one). `check_loop_config_keys` runs before the launch's schema
verdict so key typos get the loop parser's did-you-mean.

The `claudine` executable intercepts Playa scheduler/delegate modes and the
biscuit-speaks preparation-helper mode before normal CLI bootstrap, so queued
audio is serialized and survives the requesting Claudine process.

Outbound messages and desktop notifications are **not** fire-and-forget. Each
send is registered with `messaging::delivery::track`, and every ordinary CLI
exit goes through `cli/src/shutdown.rs::finish`, which drains them (10 s, or
less under `handle`'s deadline) and warns about any whose delivery is unknown
without changing the exit code. Never add a bare spawn in `lib/src/messaging/`
or a direct `process::exit` in `cli/src`: guard tests fail on both. See
[Messaging](topics/messaging.md#delivery-tracking).

Every home read in `lib/src` and `cli/src` is `biscuit_file::home_dir()`,
written qualified (`HOME` on POSIX, `USERPROFILE` on native Windows, relative →
`None`); never `dirs::home_dir` or `std::env::home_dir`. Request-scoped policy
code takes a captured home (`PolicyContext::with_home_dir`,
`SensitivePathChecker::home_dir()`) instead of re-reading. A canonical path that
is returned, stored (MCP state keys, overlay `Entry.source`), rendered, or put in
a URL comes from `biscuit_file::canonicalize_simplified`. `tests/l1/path_lookup_guard.rs`
in lib and cli fails on any other direct home or canonicalize call, and a new
home read also needs its `context_construction_guard.rs` allowance. Because
`CliProcessFixture` sets `HOME` and `USERPROFILE`, user-tier and
`~/.claudine` fixtures run on Windows too: do not gate them `cfg(unix)` for the
home.

Every lifecycle `EffectEngine` in `cli/src` takes its mutation root from
`claudine::invocation_context::lifecycle_mutation_root(invocation, context)`,
never `launch_scope().local_root()` directly: it refuses a retained
failed launch discovery (`CompositionError::LaunchRepositoryUnreadable`,
`system/file/not-readable`) so the launch-directory fallback is used only after a
successful observation of no working tree. A direct wrapper's memory-file
harness (empty lifecycle) passes `None`. Tests:
`invocation_context::tests::lifecycle_mutation_root_*`,
`cli/tests/l1/lifecycle_mutation_root.rs` (one row per host family).

A lifecycle action failure that no error return carries is shown through
`claudine::composition::lifecycle::report`, never an ad hoc `emit_warn`:
`warn_tolerated_action_error` for a document event other than
`initialize`/`start` and for every loop gate (`run_loop_gate`, shared by all
four looping owners), `report_container_failure` for the root sequence's
recorded failures (`RootRun::report_recorded`, skipping the error its producer
already reported) and a step's `TaskOutcome.secondary_errors`. Both report
the complete `err.message` (`LifecycleErrorInfo::msg`), which is never shortened
(run, step, and setup errors read it too). Tests:
`cli/tests/l1/lifecycle_refusal_reports.rs`,
`lib/src/composition/looping/engine/tests/gate_action_errors.rs`.

Every Claudine composition of a document starts from
`composition::compose_options_with_context` (canonical preparation, the
system prompt, the passthrough harness seed, sequence approval discovery):
it switches on Darkmatter's remote transclusion, as `md compose` does, so
the captured `network` permission alone decides whether a `::file`/`::code`/
`prologue`/`epilogue` URL is fetched. A bare `ComposeOptions::new_with_context`
leaves those targets failing even under `network: allow`. Tests:
`lib/tests/l1/network_transclusion.rs` (loopback responder). A dry run's
remote reads under each `network` setting (`allow` fetches, `ask` is one
`NetworkNeedsApproval` not-checked row with no request, `deny` the real
refusal) are pinned per reader in `cli/tests/l1/dry_run_network_approval.rs`;
`prepare.rs::dry_run_deferred_schema` keeps a slot template the dry run
deferred from being judged again as the typed cause classification.
A real run's pre-launch schema check resolves a `$schema` template through
`composition::launch_slot_session` (the invocation's config snapshot plus the
CLI's terminal approval handler, `wrap::launch_slot_session`), and hands that
session to the first run's preparation through `PrepareOptions::slot_session`
(compose, inline-compose, and a sequence step's JIT compose; a later loop pass
resolves afresh). A slot refusal is the typed cause classification with the
slot's code in `detail.slot_code`; its `slots` field keeps Darkmatter's typed,
located record of each failed slot, which the dry run's `push_error_in`
reports in its place. Tests: `cli/tests/l1/launch_network_slots.rs`.
A sequence run makes one launch session per run (`wrap/sequence/mod.rs`,
kept by a retry through `PreflightGraph::slot_session`) and hands it to
`InputDiscoveryOptions`/`SequenceSourceOptions::with_slot_session`;
`NestedSources` carries it to the graph walk and nested rereads, so a list
`$state`/`$schema` slot read is asked once. `source.rs::list_failure` turns
a refused list slot into the same `SchemaSlotFailed`. Without a session (a
dry run, a library caller) Darkmatter's non-asking session decides, and a
dry run defers. Tests: `lib/tests/l1/sequence_list_parity.rs`.
**One row per cause.** The dry run's passes (walk, input check, preview and
retry, owner verdict) each can meet one cause; ownership is fixed: a schema
validation verdict is the preview's (located problems), a `$schema` that
cannot be prepared (`SchemaLoad`/`SchemaParse`/`SchemaSlotFailed`) the input
check's (`Check::schema_reported`; `error_source` locates it at `$schema`),
an inclusion the walk's, and a sequence document's own failed verdict its
owner row: a body step composing that document (`check_prompt_task`) is
`not checked: preview`. Tests: `cli/tests/l1/dry_run_one_row_per_cause.rs`.
The owner's schema row excludes child failures the sequence graph already
proved at the same authored path and owner occurrence (`child_grammar` and
`push_owner_failure`). The remaining violations supply its location and
the launch checks' set of refused fields. A group list's built-in minimum
matches the graph's minimum of one leg. The `loop.max` rejection matches
the shipped cap union's type, minimum, or interpolation rule from
`ValidationEvidence::UnionScalarRejections`. Stronger authored bounds and
separate patterns keep their own verdict. The root probe and body preview
reuse the covered owner evidence, as does the launch schema check. Tests:
`cli/tests/l1/dry_run_root_independent.rs` and `cli/tests/l1/dry_run_loop_caps.rs`.

Audio tests must remain silent: real playback uses explicit zero volume and
recognizable test speech with a pinned provider/voice. A fake agent does not
suppress lifecycle audio. Tests of literal shipped prompts should set child-only
`PLAYA_DRY_RUN=1` and a private spool, then assert no audio was published.
Publication-only library/CLI tests share `test_toolkit::LockedAudioSpool` to
remove pending work under `queue.lock` before releasing the scheduler lock,
including unwinding. See `claudine/docs/topics/testing.md` for the fixture
boundaries.

The **10 providers** above are the compiled `Provider` enum (`PROVIDER_COUNT = 10`); the research roster (`claudine/docs/providers.yaml`) is currently in sync with it (Kilo, Pi, and Antigravity graduated through the Phase H provider ladder, 2026-07-08). The roster is designed to run *ahead* of the enum during onboarding (a new entry is active-but-unwired until its variant lands) and carries `skip_research: true` for keep-identity-but-pause deprecations. Roo Code support was removed in 2026-07; major provider version changes enter the roster as new entries rather than mutating existing ones. The provider-metadata automation — research-driven metadata, codegen, signal catalog, the model ground-truth catalog, and the unified dispatch guard — is complete; read [Provider metadata](topics/provider-metadata.md) before extending provider metadata by hand. Each `lib/src/provider/<slug>/data.rs` is GENERATED by `claudine-gen` (in `claudine/gen`, using shared vocab from the leaf `claudine/catalog-types` crate) from roster + facts + research + overrides (regenerate with `claudine providers generate`; drift-checked in CI) — only `behavior.rs` is hand-written. A single site-level drift guard (`claudine-cli/tests/l1/dispatch_inventory.rs`) prevents new decentralized `match Provider` dispatch from regrowing across **both** `lib/src` and `cli/src`.

The package follows the monorepo `lib` + `cli` split: library crate `claudine`, CLI crate `claudine-cli` (binary `claudine`). A third sub-crate, `claudine-contract` (`claudine/contract`), implements `biscuit_contract::inference::InferenceAdapter` by running a provider as a single non-interactive, **tool-free, filesystem-isolated** session and returning its final assistant text — letting deterministic consumers (Reaper, Darkmatter) delegate to an agentic CLI via `Arc<dyn InferenceAdapter>` without depending on `claudine` directly. It depends on `claudine` (lib) but **not** `claudine-cli`. v1 enables Claude and Codex; other providers are reported `Unsupported`. See `claudine/contract/README.md` for the provider support matrix and security posture, and the `biscuit-contract` skill for the contract itself.

Alongside these, `claudine/rendezvous/` is a first-class package-area family of **three crates** backing `claudine dashboard` and the (unwired) lifecycle `defer` scheduler, in a `core → {daemon, client}` shape: `rendezvous-core` (leaf — protobuf/gRPC stubs, identity, signed envelopes, sync wire framing, and the typed `LocalEndpoint`), `rendezvous-daemon` (the long-running service: gRPC over the platform's local endpoint, the `redb → Loro → DuckDB` session-log pipeline, register store, QUIC sync engine), and `rendezvous-client` (the portable `connect(&LocalEndpoint)` plus a thin gRPC test client). Both leaf crates depend on `rendezvous-core`, never on each other. Its area justfile (`cd claudine/rendezvous`) now carries the full canonical recipe set, each iterating all three crates: `build`, `check`, `sanity`, `test`, `doctest`, `coverage`, `lint`/`lint-fix`, `install`, plus reasoned "not applicable" stubs for `test-l2`, `test-l3`, `test-browser`, `bench` and `fuzz`. `test-real` is not a stub — it is the only route to `rendezvous-daemon::peer_discovery`'s two `real_*` mDNS identities, which every other recipe's tier filter excludes.

Ordinary local L1 leaves `claudine-cli/daemon-tests`,
`claudine-cli/terminal-tests`, and both contract/CLI `real-tests` disabled.
Required-feature targets keep DuckDB, L2/L3 integration binaries, and live
provider targets out of that compile graph. CI enables daemon and terminal
features; explicit tier recipes enable the corresponding local targets.

Run `just test`, `just lint`, and `just check-tier-coverage claudine`
sequentially. The tier audit uses `nextest list` with default features and can
overwrite the fixture-enabled `claudine` binary just as lint-transport can.
Concurrent listing can remove diagnostic snapshot seams while CLI tests run.

**The L1 spawn contract.** An L1 test obtains a `claudine` command from
`CliProcessFixture` in `claudine/cli/tests/common/mod.rs` — `command()` for the
hermetic default, `command_builder()` when it needs a named escape. The default
pins `current_dir` to the fixture `cwd`, points the home variables at the
fixture home, sets `CLAUDINE_RENDEZVOUS_REPORT=false` and `NO_COLOR=1`, silences
lifecycle audio with a child-local `PLAYA_DRY_RUN=1` plus a private
`PLAYA_SPOOL_DIR` (assert `fixture.audio_spool()` is still absent after running a
shipped prompt), and composes `PATH` as the fixture `bin` plus a minimal system set (`/usr/bin:/bin`;
`%SystemRoot%\System32` on Windows) — enough for the `sh`/`cmd`/`git` claudine
itself spawns by bare name, and short of every prefix an agentic CLI installs
into. Three escapes exist, each requiring a call-site comment: `fake_only_path()`
(nothing but the fixture stubs), `host_path()` (the old `augmented_path`), and
`ambient_context(dir)` (launch CWD pinned to a repository the test built inside
its own workspace — the rusty-biscuit checkout can never be inherited).
The two `PLAYA_*` defaults are not cosmetic: a lifecycle audio effect makes
claudine re-exec *itself* as playa's detached spool worker, which outlives the
command that enqueued the job, so without them an L1 test that composes such a
prompt leaks two `claudine` processes per run and plays a sound on the host.
`detached_audio.rs`, whose subject is that worker, is the one file that opts
back in.
To assert the exact child argv or the composed prompt (providers read it on
stdin), install a recording stub provider with `common::launch_recorder`
(`install`/`launches`/`prompts`, Unix-only) rather than writing another one.
A test that only asks whether, or how often, the provider launched must stay
portable: copy `bin_exe!("claudine-fake-goose")` to `goose{EXE_SUFFIX}` in the
fixture `bin` and set `PROVIDER_MARKER` (one line per launch; gate the module
`#[cfg(feature = "test-fixtures")]`, as `launch_trigger_schemas.rs` does), and
prove effects with a portable action (`ensure_file`, `append_line`), not a
shell `touch`.
A test whose subject *is* the running child — a signal, a deadline, a streaming
read, `CREATE_NEW_PROCESS_GROUP`, an `expectrl` session — uses `command_std()`
(or `command_builder()…build_std()`), which is the same policy on a
`std::process::Command`; `apply_policy_to(&mut cmd)` applies it to a command the
fixture did not build, for the one shape where claudine is a grandchild of a
shell. `claudine/cli/tests/l1/spawn_site_guard.rs` enforces it: a raw
`assert_cmd::Command::cargo_bin("claudine")` or a `claudine_bin()` shell-out
outside the builder fails the suite unless its file carries a reasoned
`SPAWN_ALLOWLIST` entry, and an entry matching no live site fails too. **That
list is empty** — every L1 binary goes through the builder — so any raw spawn is
now simply a failure. The same guard requires a test file that builds an emulator session
(`TmuxHarness`, `WezTermHarness`, …) to be named `level2_`/`level3_`; a
`real_` file is exempt, since `just test` already excludes it, so a
real-provider test may drive its provider's TUI in tmux
(`real/real_pi_interactive_startup.rs`, `real/real_native_interactive_startup.rs`). Running
the binary from the ambient CWD is both a cost (the 35-member workspace walk,
20–77 s per test on WSL2) and a correctness hazard (the checkout's git state and
root `system-prompt.md`, the developer's `$HOME`, the host's real provider
binaries). See the `rust-testing` skill's `spawning-binaries.md`.

Structured stdout cleanup now carries `ProcessResult.completion_observation`:
separate bounded 256 KiB answer/raw prefixes, coherent atomic reader/settlement
operations, and separate output-worker queue/active-delivery observations.
`RunScope::freeze` closes publication and moves buffers before projection;
late readers cannot mutate the frozen copy or dispatch into another run.
Claude output and Codex agent messages publish original text through
`SemanticEventSink::on_response_text` before their Reasoning callbacks; sink
wrappers must forward this nonblocking observation without treating it as a
verdict. The `test-fixtures` build alone supports fixed completion-stall
scenario directories and the compiled fake completion provider. Stdout
settlement selects `claudine_completion_delayed` for native exit 0
without a verdict, `exit_failure` for native failure, and `interrupted` for
exit 130; reader timeouts remain subordinate warnings. Published answer/session
data survives a native failure. Typed completion-delay diagnostics and populated
lifecycle transport remain planned: the frozen execution observation is not
yet a populated session diagnostic or author-visible `err.detail`. Do not
publish a runnable retained-response recovery example until that transport
and its sequence policy tests land. Direct structured wrappers project semantic
failure/native exit 0 to caller exit 1 while retaining native evidence.
The diagnostic field contract still awaits the author's CPU ruling. See
[Timeouts](topics/timeouts.md#completion-observations-and-retained-prefixes).

The **local control plane** is platform-native and per stable OS user: a Unix-domain socket on macOS/Linux/WSL, a Windows named pipe on native Windows, qualified by the effective UID or process-token SID from `sniff::os::current_user_id()` — never a username. One portable `spawn_local_server` binds it to a transport-neutral daemon built exactly once. Read `claudine/docs/rendezvous/local-ipc.md` before changing endpoint, daemon-boot, or connector behavior; see [architecture.md](architecture.md) → Rendezvous Package-Area Family for the crate roles, the local-IPC rules, and the `SessionLogManager` module boundary.

**Where to look next:**

- For library internals (module structure, key types, provider adapters, dispatch, stream parsing) → [architecture.md](architecture.md)
- For full per-command documentation → [cli-reference.md](cli-reference.md)
- For when/why a feature changed → [timeline.md](timeline.md)
- For a specific subsystem → the deep topic docs under [Reference Documents](#reference-documents)

## Container preflight and approval

`composition/sequence/preflight/` owns the transitive walk (not the CLI).
`containers.rs` prepares container event shells with the same site policy as
primitive tasks; terminal event placeholders require templates. The graph's
`root_lifecycle` is installed on the root guard after the audit. Lifecycle
clones share settled authorization; a reread graph is settled only against the
original invocation's approval, never by prompting. Root retries pass the same
closed membership into graph approval; rebuilding the graph cannot reopen approval,
and the retry runs the first attempt's graph (`RootRun::graph`); its approval walk is
`reread_preflight_graph_with_invocation` (`refresh = true`: nested rows read as
authored, so a `$state` edited on disk never retypes frozen rows). Nested preparation
(`prepare_nested_sequence`/`prepare_nested_group`) rereads container events and
`variables` but keeps the frozen node's children and order; an unchanged source
is parsed once per invocation (`PreflightGraph::nested_sources`, compared by text), and so is each referenced
group/catalog/task/sequence file, shared by `Arc` rather than cloned per reference. A group start rereads only
its own files (`PreflightGroup::sources`) to decide whether to re-prepare. Preserve normalized exact
command keys, including multiple shell-value commands. Catalog cycle identity
includes the selected group name, so distinct entries in one catalog are legal;
diagnostics retain each entry as `catalog#name`. First position propagates to
all legs of a first group and only the first child of a first sequence.

Parallel write-back candidates keep graph traversal order. A nested body
step's inline mode needs a prompt occurrence admitted by the graph. Input
discovery can read prompts before the enclosing task is admitted. If the
live graph stops with an earlier candidate awaiting registration, passive
graph recovery can confirm the target from later admitted occurrences.
The original walk supplies the candidates and the first graph refusal.

## Container grammar boundary

Markdown sequences run their document action for each state. The authored
admission and state-key checks live in `sequence/states.rs`. Source role is
chosen separately from file format in `sequence/source.rs`: whole
`kind: sequence` documents and unkinded `sequence:` wrappers preserve
executable dispatch, while selections read projected state rows. A YAML
`prompt:` or `sequence:` call into Markdown carries the captured child
document and its action mode through `PreflightSequence`. The format 4
manifest's `markdown-sequence-states` descriptor is generated from the
task-key and diagnostic catalogs. The passive planner retains authored
findings if the same list's values are deferred, and gives one checked task
identity to all errors on the same row. It classifies whole references
before marking root initializer values unavailable to row planning, so a
legacy whole workflow can still preview its tasks with supplied inputs.
`CompositionError::sequence_state_finding`
is shared by recovery and CLI reporting. The editor consumes the descriptor
through `HostView` and the existing guarded local observation worker. It
publishes the same payload on the referring key and the observed token
when both buffers are open, and discards the observation on input changes.

There are eight executables (`ExecutableField::ALL`). `compose:` and
`inline-compose:` are Markdown-only `prompt:` arms with a forced mode. Their
targets, and `prompt:`'s, are plain file references
(`grammar::plain_target`; a top-level `->`/`::` is
`sequence/not-allowed`). The loader checks the target with
`composition::classify_document` (non-null key presence on the target's
authored frontmatter; a mismatch is `sequence/invalid-type`).
The authored-form option table comes from the `$key-advice-scope` in
`registration/sequence.yaml`, read by `reserved::allows_task_option` for
steps, group legs, and `kind: task` files before option values are checked.
After target classification, input discovery and graph preparation both
call `reject_prompt_sequence_options` to reject explicit `operation` or
`flow` on `prompt:` calls that resolve to a Markdown or data sequence.
Group defaults for these options apply only to legs that run composition
documents. A forbidden option is `sequence/not-allowed`.
`default-values` is a sequence declaration (`SEQUENCE_DECLARATION_KEYS`).
The shared validator (`grammar::validate_default_values`) refuses a
non-mapping value as `sequence/invalid-type` (`default_values_not_mapping`)
and a reserved key inside it as `sequence/not-allowed`
(`default_values_reserved_key`). The shipped schemas type the property
`null | object`, so a list or scalar can also fail a schema check that runs
first, as `parameters/invalid-type` (`type_mismatch`): a directly composed
prompt reports only that (at `/default-values`), and sequence pre-flight
reports both for a task row (root finding at `/sequence/N/default-values`).
`null` passes the schema, so it is always the validator's. Handoff targets
and task prompts are judged by the validator before any schema verdict.

Sequence tasks accept an exclusive `sequence:` list or file reference. At
a Markdown owner's `sequence:` source, `is_list_document` recognizes a
whole local `kind: list` YAML file and `plan_list_document` renders its states
under the owner's prepared values. A whole `kind: sequence` or unkinded
`sequence:` wrapper takes the legacy executable route, with its own values
and events. A selector always reads foreign data. The source role controls
whether those rows declare states or executable tasks. Executable dispatch
to a whole list is `sequence/not-allowed`, including a group
catalog reference. The fixture corpus exercises executable tasks as whole
YAML files and keeps Markdown trigger, completion, state, and refusal
controls on the Markdown route. Inside a Claudine run `load_data`
of a `kind: sequence` file returns rendered rows whatever is installed:
`composition::compose_options_with_context` puts `claudine_hosts()` on
`ComposeOptions::with_list_hosts` as a deferred `lists::ListHosts` (list
kinds only, no host selection or schema layer; `with_registered_hosts`
would also select a host for options without host globals). It must stay
deferred: preparing the compiled profile eagerly cost every spawned
`claudine` process about 0.25 s (and pushed
`level1_provider_overlay_home::every_refused_provider_and_reason_fails_before_the_provider_is_spawned`
from 2.8 s to 5.3 s). `md`/DMLS render it only with an installed format 4
bundle. Test: `lib/tests/l1/conemu_roster.rs`. User docs:
[Sequences → Reading a whole file](topics/flow-control/sequences.md#reading-a-whole-file-list-sequence-document-or-data),
[`claudine registrations` → Upgrading](claudine/docs/cli/registrations.md#upgrading-an-installation-to-format-4). Inline list tasks alone accept container lifecycle
keys. Nested inline and referenced sequences execute recursively; group legs
may themselves be containers. Groups reject `execution:` (concurrency is implicit), require
unique nonempty leg names, reject reserved variables `legs`, `succeeded`,
`failed`, `cancelled`, and retain boolean `fail_fast` only on group objects.
Task `setup:`/`teardown:`/`execution:`/`fail_fast:`, group `execution:`, and
the root `fail_fast:` are removed grammar, declared `removed(<replacement>)`
in the shipped schemas (`sequence.yaml`'s `task-fields` and `group`,
`sequence-document.yaml`, `formal-sequence-file.yaml`); the parser reads
each replacement from there through `composition/sequence/removed.rs`
(`RemovedOwner`, `refuse_removed`, `removed_key`), never a hand list, and
keeps its typed `RemovedGrammar` at the boundary where it always refused the
key (a guard allowlists `removed.rs::removed_key_at` as the ParserTwin). A
step `task` is open with `$advise-unknown-keys: [agent, model]`; a group leg
is the closed `leg`. Both inherit `$key-advice-scope` from `task-fields`.
Simplified Schema uses it for open advice and closed unknown-key hints.
Its `list-defaults` entry reads `template:` from the direct inline list
owner, so a template-provided executable participates in key placement.
`sequence::reserved` reads the same prepared table for task option placement
and the parser's fallback suggestions. The scope reads a step's executable
and options from its own inline list's template when the row omits them.
Prompt input and provider advice use the graph's resolved task file, when
present, to name the object that owns the input overlay.
`task-file.yaml`, `group-file.yaml`, and `group-catalog-file.yaml` register
YAML kinds. Their corresponding `*-document.yaml` triggers apply the same
types in `sequence.yaml` to Markdown frontmatter. The task, group, and catalog
kinds select their own trigger even when they author a `prompt:` or `sequence:`.
The passive sequence reports judge whole documents from the
walk's observed parse (`SequenceCheck::document`), including a successful
root reference and JSON/JSON5. The key collector assigns shared verdicts
to the deepest reached task at their authored pointer, or to its referring
task when that task loaded the whole object or selected catalog entry.
A raw or offset selection uses the shared step declaration on its effective
row. Its authored row and parsed operator establish which keys can receive
an edit. A computed source has no authored row. The same key verdict covers
the parser's refusal at the authored file and key path, including an aggregate
schema refusal whose structured details describe only those keys. Task rows, `not checked` included
(`Check::not_checked`, Darkmatter's `FindingSink::not_checked_within`), carry
the occurrence's trail. `tests/fixtures/schema_keys/` is shared with DMLS's
`claudine_schema_key_parity.rs` and the CLI's
`dry_run_schema_key_occurrences.rs`. Sequence declarations live in `composition/sequence/declarations.rs`:
a root's `$state`/`template` and an inline container task's
`$schema`/`$state`/`template` are judged by key presence (null included) for
placement (only beside that owner's inline `sequence: [ … ]`; never on a
group object) and shape before any row is read, so an empty list still
fails. A root `$schema` is the document schema, never a declaration.
Every authored inline list (YAML root or Markdown frontmatter, and every
inline container) renders through `formal::render_formal_plan` with a
`FormalOwner` (declaring path, list property, owner values) and a
`FormalRender` (request context, optional captured `ComposeContext`,
`recover`): Claudine's own row refusals first (`authored_row_refusal`: null,
wrong type, retired key, name type, missing name, reserved state key, kept
with their Claudine codes), then Darkmatter's `PreparedList` under the
registered `sequence` policy (`formal::sequence_policy`, from
`registration::sequence_list_rendering`), with ordered template defaults,
`$state` (`list/invalid-type`, `list/invalid-value`/`list/malformed`, `schema/cycle`, `schema/malformed`, `schema/missing-file`, `schema/unknown`), the run's
`sequence_id` as a validation field (formal routes only:
`source.rs::plan_list_document`, the whole `kind: list` route, lays no run
field over `$state`, so it judges what `load_data` judges), and the
declaring document's isolated keys hidden from the template; the completed rows go to
`normalize::plan_rendered_rows`. A recovering render numbers structurally
valid rows before a `$state` failure is pruned, and keeps authored ordinals.
`preflight/inputs.rs` learns one row's executable through
`formal::fill_template_default` (Darkmatter's `PreparedList::fill_default`).
`PreparedSequenceSchema` remains only for an inline container's `$schema`
check. Template expressions resolve from the declaring file. Composition reads the view
`resolve.rs::composition_view`/`without_formal_sequence_keys` (root
`$state`/`template` and inline containers' `$schema`/`$state`/`template`
dropped, applied by the preparation service too); declaration readers use
`reload_authored_source`. Owner values come from
`sequence/document.rs::prepare_sequence_document_values` (frontmatter only,
shells disabled, body unread, judged through `schema::PrepareMode::Values`)
when `SequenceSourceOptions::with_compose_context` is set and the template
has a string default; otherwise authored values under the setters. They
travel as `document::OwnerValues` (values plus the preparation's
`CallerFileOrigins`, from Darkmatter's `ComposeReport::caller_file_origins`,
via `PreparedComposition::caller_file_origins`); `DocumentFrontmatter::caller_file_origins`
lets `formal.rs::resolution` and `source.rs::plan_list_document` install them
with `ResolutionContext::with_caller_file_origins`, so a template's failed
read of a caller `file(…)` value names the caller's spelling (the value is
already the caller's absolute path). The dry run's root `kind: list`
reference reads the root's prepared values too (`check.rs`, via
`list_caller_values`). A root `sequence:` source that references a whole
sequence document fills its template from the roster's authored values,
invocation setters, and root `initialize` writes. Research fleets pass
`research_prompt` to their shared rosters through that hook. A child call
folds its caller's live values and `with:` into the child's template inputs,
subject to the same isolation rule as an inline child. A whole-document
reference sets `SequencePlan::document_scope`; `declaring_path` supplies the
rows' reference context (`Loader::walk_plan`, `inputs.rs::walk_referenced`).
A data selection has no document scope and uses the consuming sequence's.
A prompt task's `with:` files resolve from `PromptReference::with_origin`
in passive approval and `PromptTaskRequest::with_origin_path` in the step
barrier and the run (`task_run.rs::task_caller_records`). A container-start
reread (`prepare_nested_{sequence,group}`) resolves through the task's
`InvocationContext`, as the launch walk did. The preflight `Loader` normalizes every
inline nested list through the same pipeline
(`formal::render_formal_plan`: the task's own `template`/`$state`,
and the prepared values of its owner, `Loader::owner_template_values`: the
invoking document or the whole referenced document the walk is inside,
taken from discovery's `InputOwner::values` after discovery, else prepared
once per owner, and only for a string template; never the step view
`step_frontmatter`, whose authored values miss defaults and derived values) and prepares an inline container's `$schema` into
`PreflightSequence::inline_schema` (a check only: never a document schema,
input, or provider hint). `AuthoredTask` keeps a selected row's data-file
address through inline descendants and deferred calls while preserving the
consumer's resolution scope. An expression-derived executable row retains
its evaluated value in the plan. Sequence and group preparation and inline
admission use the recorded origin to recover the task. Group freshness includes the
data file, and selected `$schema` diagnostics point into that file. Prepared
`$schema` checks are cached in `NestedSources` by authored location and
resolution source, invalidated by declaration or schema-file bytes;
`$state` is prepared by the renderer on each render
(`Work::SequenceSchemaPrepare` counts both). A nested reread (`prepare_nested_sequence`,
`load_sequence_with(…, refresh = true)`) rejudges declarations, the check, and
events, discovers commands from the reread rows as authored (no template, no
`$state`), and keeps the frozen plan and steps. `Loader::refresh` carries that
reading to every container the reread loads, at any depth, and
`prepare_nested_group` sets it too, so an edited `$state` deep in a reread
file never retypes frozen rows (`cli/tests/l1/sequence_frozen_graph.rs`). Document inputs are found
before the graph by `preflight/inputs.rs::discover_sequence_inputs`
(`SequenceInputInventory`: owners root/root-reference/nested with their
`Document` missing entries and prepared values, prompts, inline containers,
template references left pending by a missing input), which reuses the
`Loader`'s reference and cycle machinery; a non-root owner (and `owner_values`
with `SequenceSourceOptions::with_invocation`) prepares under its own derived
context (`Loader::source_context_for`, swapped in by
`PrepareOptions::resolving_document_from`), so its authored file values resolve
from its folder while setters keep the caller's origin; `build_preflight_graph_after_discovery`
reuses its parses (and takes the real `CallerInputLayers`). The CLI builds no
plan before `initialize`: `commands/sequence.rs` judges root declarations and
inline item grammar, allocates the token (`normalize::allocate_sequence_id`),
and hands `RootSequence` to `execute_sequence`; the first attempt's
`phase1c::prepare_root_plan` discovers (setters plus `initialize` writes),
collects with a shared `asked` set (progress-bounded, Phase 1c too), fills
the plan (`with_sequence_id`), and `RootRun::{plan, collected_overrides}`
keep it for retries. Discovery runs `leaving_verdicts()`: an owner's own
non-missing preparation failure is recorded (`failed_owners`, each a
`FailedOwner` with its error), not raised, so
graph, provider, and Phase 1c errors keep their order (the dry run reports each
as `SequenceCheck::owner_failures`, at the root or at the `sequence:` task that
reached it, and leaves that owner's tasks' inputs and preview `not checked`); the root's is left to
Phase 1c, any other's (or an empty root's) is raised by `recheck_owners`
after provider selection. The root's own missing inputs are left to Phase 1c
(step headings) unless another owner is missing, a reference is pending, or
the root is empty. Phase 1c's per-step probes compose against the root's
`RuntimeState` snapshot (its `initialize` writes), as
the first step does at its turn, so an `initialize` write satisfies a
required root input on every route. An inline container's `$schema` is judged in
`TaskExecution::run_validated` (`task/sequence.rs::admit_inline_container`)
against the folded child inputs after `when:` and before the run opens,
against the declaration as the file reads then
(`preflight::reread_inline_check`: the task's own declarations only, through
the `NestedSources` declaration cache; children and approval stay frozen),
and again at each `start` reread (including the first, after `initialize`);
a refusal at admission is an unstarted failure (no container event runs), one at a `start` reread blocks the started
container. User docs:
[Sequences → Sequence documents](topics/flow-control/sequences.md#sequence-documents-schema-state-and-template).
Inline and referenced children both seed their own live frontmatter from
the folded caller inputs (`task/sequence.rs::sequence_values`), which only
the sender's isolation filtered (`build_child_inputs`); the child's own
`isolated` markers govern what it sends on. Events, guards, descendants,
and loop controls see that scope. Runtime writes still publish upward.
A whole referenced document also prepares its authored values via
`PreflightGraph::prepare_whole_document` (the current file through the
`NestedSources` memo, with context derived by `document::owner_resolution`).
Before `initialize` the verdict is deferred; at
each `start` reread (nested, leg, task file, loop pass, retry, container
proxy) the document's `$schema` judges, and a refusal blocks the started
container. A root `sequence: child.yaml` is judged
at each root step after the step composes
(`cli/.../iterate.rs::judge_referenced_root_document`): the step's
preparation of the root is the sender of a `build_child_inputs` call, and
the document prepares under those complete layers (`adopting` keeps the
step's approvals and environment, and the loop values stay), with only the
writes its own rows made and the step's `seq` overlay laid over them. `run_sequence_steps` holds
`RuntimeState::isolate_mutations` across the rows of such a reference, so
the root's earlier writes are inherited state beneath the document's own
values (the root's own step composition still reads them), and dropping
the isolation publishes the rows' writes upward, as a nested call's does.
The prepared values are the state the step's row runs in (`run_step_task`'s
`referenced`) and what its `when:` reads (`root_step_guard` after the
judgment, no overrides), never the invoking root's. Pre-flight seeds such
rows from the reference's layers alone (`Loader::seed_steps`: the root's
`caller_setters`, which carry its writes, lie only over its own rows). A
container proxy's `start` reread (`prepare_nested_sequence`, task origin ==
frozen whole document) reads its target as a reference to itself, so the
target's root `$schema` stays its document schema, never an inline check.
A directly run root's events read prepared values too (CLI
`sequence/mod.rs::root_event_values`, verdict withheld): before
`initialize` under the setters, and at each `start` again with collected
values and runtime writes as data (`RootRun::refresh_event_values` layers
them into the live cell). Preflight shell early binding reads each owner's
prepared values (`Loader::prepared_view` → `layer_prepared_values`:
`Loader::prepared_owner_values`, shared with `owner_template_values`, over
the authored view; a templated key the preparation changed takes its
prepared value unless it reads, transitively, a late root, `env`, the
target identity (`ctx.agent`/`ctx.model`, `shape::first_target_identity_root`,
so a `with:` hint through it stays circular), a `$(…)` key, `agent`/`model`,
or a key some `set` writes, in which case it stays
authored and joins the view's late keys, so its command is a template) for the root
events, the root steps' seed (`seed_steps`; a root `sequence: child.yaml`
seeds from the child, and `owner_schema` types its rows by the child's
`$schema`, as `Loader::shell_schema_owner` names it on every walk), and a
referenced document's events and children. Each replaced key's authored
value travels with its view (`Loader::step_authored`/`seed_authored`,
installed, swapped, and restored beside `step_frontmatter`/`step_seed`;
a root step drops the keys its reserved overlay sets), so provider
prediction follows a `with:` read through the whole authored chain. Tests: lib
`task/tests/referenced_owner_schema.rs` (proxy target cases included),
`preflight/tests/prepared_shell_values.rs` (routes × builders), CLI
`sequence_referenced_state.rs` (routes, controls, empty, loop, prepared
values, direct/root-reference/nested agreement). Graph root rows are still located `tasks[i]`; the inventory
uses the authored `sequence[i]`. Every value route refuses a
declaration write through `reserved::declaration_written_by` (root of a
dotted path): setters (`commands/sequence.rs`), `with:`, template keys, and
runtime `set`, which only a sequence cell refuses
(`RuntimeState::{new_sequence,from_sequence_snapshot}`; `new`/`from_snapshot`
stay permissive for ordinary documents, so a group branch must use the
sequence constructor). Container `loop:` (group object, sequence-document root, inline
nested sequence task) is validated by `sequence/grammar.rs::container_loop`
and frozen on `PreflightSequence`/`PreflightGroup.loop_config`
(`PreflightLoop`, config plus location; the gate goes into the container's
`loop` stack so preflight approves its shells); the root's is parsed by the
CLI (`root_loop_frame`). Task `when:` (beside an executable only; a body
step's is `WhenMisplaced`) is evaluated at the task's turn by
`sequence::task::evaluate_task_guard` (read-only, task-setup scope): nested
children and legs in `TaskExecution::run_guarded` (a leg in its worker,
against the group-start member state), a root step in
`iterate.rs::run_one_step` before it composes (`task_run.rs::root_step_guard`,
then `run_admitted`). False is `TaskOutcome.skipped` (null result, nothing
published); a raising guard is `TaskWhenEvaluationFailed`. Sequence-root
`when:` and `loop` on any other task are permanent errors. JSON-family sources reject duplicate keys in
`sequence/data.rs` (`DuplicateScan`) before the `serde_json::Value` conversion. The CLI rejects `--fail-fast` before source loading, keeps explicit
provider `--` tails opaque, and no longer injects `CLAUDINE_FAIL_FAST`.
`cancelled` is a cleanup-only lifecycle event. Presence, including `[]` or
`{}`, opts running group legs into sibling-failure cancellation; null is
invalid. Ctrl-C interrupts every running primitive regardless of opt-in.
Cancellation stops admission and settles descendants before owner cleanup;
an opted-in container cancels all descendants. Entered-but-not-started scopes
still clean up with shells disabled; unadmitted legs record cancelled without
events. Run `cancelled` then `finalize` exactly once before lexical restoration,
never `failure` recovery. `stop` ends only the cancellation stack. Recovery in
the following finalize raises the typed cancellation-recovery error without
launching work; cleanup errors stay secondary and preserve cancellation/130.
Loop initialization checks cancellation before catch controls, and cancelled
iterations terminate before handoffs, loop gates, or mutations. Timeouts remain failures; cleanup timeouts remain cleanup errors. Root sequence
Ctrl-C exits 130 on every OS; native Windows provider status `0xC000013A` is
normalized to 130. See [Sequences → Cancellation](topics/flow-control/sequences.md#cancellation).
Sibling cancellation uses `composition.cancelled` with `err.detail.group`,
`leg`, and the original structured failure under `cause`. Group worker threads
explicitly inherit `lifecycle::cancellation::CancellationToken` scopes. Keep
terminal execution on `LifecycleRunGuard::run_event_stack`: its cleanup scope
allows terminal actions to finish after cancellation while preserving repeat
interrupt grace. Task shells and lifecycle shell exact/template dispatch own
their process trees through Sniff's `sniff::process::ProcessTree`
([process trees](../../../sniff/docs/topics/process-trees.md)). On Unix a
lifecycle command also takes the terminal's foreground through
`sniff::process::ForegroundHandoff` (`task/shell.rs::run_owned_lifecycle_command`),
or an inherited-terminal child in a group of its own is stopped by
`SIGTTIN`/`SIGTTOU` forever (a nested `claudine compose` from
`shell: just commit` hung this way). A foreground command's `SIGINT` end or
exit 130 marks the run interrupted, and `StackExecutionContext::stops_on_interrupt`
then ends `initialize`/`start`/`loop` before their next action. A second
concurrent lifecycle command fails before spawn (`WouldBlock` →
`ShellRunError::Spawn`), and `settle_lifecycle_command` lets a restore failure
fail only an exit-0 command. Without the foreground, SIGINT is `-1` and 130 an
ordinary code. Regressions: `cli/tests/l1/level1_lifecycle_shell_terminal_pty.rs`,
`task/shell/lifecycle_tests.rs`, `lifecycle/executor/tests/interrupt_stops.rs`.
Container events use
`lifecycle::runtime::ContainerRunner` and `LifecycleRunGuard`; root initialize
precedes static preflight, nested preparation is just in time. Retry preserves
mutations and clears child results, with no finalize until the final attempt.
Native sequence arrays and group dictionaries publish only after finalize.
Atomic failed groups withhold all leg mutations; tolerant groups merge failed
leg mutations in declaration order. Body-only steps mask source lifecycle keys
through data overrides so canonical rereads do not fire container events again. Internal legacy task-stage tests
construct preflight models directly; they do not authorize old YAML syntax.
The canonical shipped trigger schemas live in `claudine/registration/`, not
Darkmatter's docs tree. In process they are Claudine's registered host:
`composition/schema/bundle.rs::claudine_hosts()` (one `OnceLock` per process)
verifies the compiled format 4 inventory with Darkmatter's
`VerifiedSnapshot::from_embedded` and loads it with
`registration::load_embedded_deferred` (`bundle::compiled_profile`: the YAML
kinds are served at their first lookup from the shipped artifact by
`shipped::registered_kind`, prepared from text only when it is refused, and the
declared-type check is not run per process; publishing does not verify the
compiled inventory again either;
`claudine_schemas_embedded.rs::the_compiled_profile_defers_nothing_that_refuses`
proves the compiled inventory against the eager load), and `discover_schema_owner` passes it through
`with_claudine_registration` before root trigger discovery, so registered
payloads (root unions included, `inline-composition.yaml`) form the lowest
trigger layer and every schema-root trigger, a same-name disk copy included,
layers above it. A malformed disk `composition.yaml` is skipped with a
warning and hides nothing registered (`claudine_schemas_embedded.rs`,
`launch_trigger_schemas.rs`). Registered origins are
`TriggerSource::Embedded { bundle: "claudine", name: "schemas/<file>" }`
(never call the disk-only `RegisteredTrigger::path()`), and
`is_claudine_owned` means the winning origin is a trigger of the registered
`claudine` host layer, compiled in or installed. The registered payloads, the
host catalog, and the YAML kinds are served prepared from the checked-in
`claudine/lib/generated/shipped.json` (`composition/schema/shipped.rs`,
prepared over Simplified Schema's and Darkmatter's artifacts;
`shipped::registered_payload` feeds `profile_of_with`, `claudine_globals()` is
a registry view). Shared named types are pooled once
(`typed_definitions`, `json_schema_definitions`, digest-keyed) and records
list digests; registered reads both pools, kinds the JSON pool, globals
none, so a damaged pool entry falls back only its readers, while a missing
pool member refuses the whole artifact (layout:
`simplified-schema/docs/topics/shipped-artifacts.md#pooled-definitions`).
A refused artifact or section falls back to preparing the
text; an edited inventory (`bundle::profile_of`, tests) is always prepared
from its own text. After editing `claudine/registration/` (or a lower artifact
changes), run the root `just shipped-schemas`;
`shipped_artifacts::shipped_artifact_is_fresh` fails with that command, and a
code-only change to preparation bumps `shipped::PREPARATION_REVISION`. Do not
replace a shipped trigger with a reduced schema in a test to speed it up:
preparation is precompiled, and a reduced registration only stops the test
checking the shipped schemas. Edit the inventory only when a custom
definition is the subject. Action shapes are Darkmatter's: `action.yaml`'s
categories and bundles, the `cancelled-*` types, and `loop`'s loose verbs are
mappings whose values reference per-verb types `@darkmatter:lifecycle` (a
reserved reference that resolves from Darkmatter's embedded partials, so the
bundle stays self-contained); `claudine/lib/tests/l1/claudine_schema_parity.rs`
derives event/action parity from `claudine_registry()`. `shared.yaml::common-attributes`
(extended by `composition.yaml` and both `inline-composition.yaml` arms)
declares `composed`/`failed` as `null` with descriptions naming `start`/`blocked`. See [Sequences](topics/flow-control/sequences.md).
Every Claudine control is `isolated` except `agent` and `model`
(`sequence_schema.rs::every_claudine_control_is_isolated_but_agent_and_model`
asserts isolated = declared − those two − removed `fail_fast` for every
document class). Mark a scalar in `shared.yaml`/`linking.yaml`; mark a union
library type (`hash`, `allowed-tools`, `tools`, `skills`, `compatibility`,
`argument-hint`) at its use site (`tools(isolated)@./linking.yaml`), never in
its definition: an arm carrying a marker makes the type unshareable, so it
stops being stored once in `$defs`. Co-matching triggers must agree on a
key's marker or the registered-host merge reports `integration/conflict`,
so `title`/`description`/`metadata` are isolated in the shared layer and not
redeclared by `sequence-document.yaml`. `shared.yaml` declares
`default-values: object(isolated)`, and `formal-sequence-file.yaml` extends
`common-attributes`.
`composition.yaml` and `inline-composition.yaml` are mutually exclusive:
inline matches `kind: inline-compose` or a non-null `prompt`/`sections` with
no `sequence`/`kind: sequence`, and composition repeats that condition under
`none:`. Inline's payload is a registered root union (`prompt` arm,
`sections` arm, each `null`-only for the other); `sections` is
schema-validated only, and the inline launch then reports
`PromptPropertyMissing` (running sections is not built). A registered root
union has no editor shape, so DMLS completion/hover sees nothing from it.
The sequence trigger is `sequence-document.yaml` (matches `kind: sequence` or
any non-null `sequence`; payload `sequence` (required), `template`, `$state`,
`kind`, `replace`, `tags`, `draft`, and the removed root `fail_fast`, reported by name with its replacement), and it is
the only declaration of `sequence`: `composition.yaml` does not declare it
but selects on it, so a sequence document gets the whole main contract. The
shared Darkmatter events `initialize`, `cancelled`, and `finalize` never
select a Claudine trigger alone (the selected one still types them), so a probe
of their Claudine types adds a Claudine key (`claudine_schemas.rs::CLAUDINE_SELECTOR`,
`agent: claude`). There is no identify-only trigger: every inventory trigger
identifies, and together they identify the nine keys
`sequence`/`start`/`blocked`/`success`/`failure`/`loop`/`prompt`/`agent`/`model`
plus `sections`, `kind: inline-compose`, and `kind: sequence`
(`lib/tests/l1/claudine_identification.rs`). The
container types live in `registration/sequence.yaml`, not `lifecycle-events.yaml`.
The lifecycle families (`branch-stack`/`item`/`conditional`, `initialize-*`,
`cancelled-*`, literal `then`/`else` keys) and the containers (`task`
reached from `sequence:` items and `group` `tasks:` legs) are recursive
named types, which the resolver stores once in `$defs`: every container
event is typed with its family (`initialize` shell-free, `cancelled` `stop`
only) and `loop` with the shared `loop` type, at every depth. A structured
named type with two or more authored uses (`expression`, `loop`, the
categories, the verb short forms) is also stored once and referenced; a
type with one authored site is still expanded wherever that site expands,
and a union named as a union arm (`entry` inside `item`) is always copied
so the arm list stays flat, which copies the bundles (one authored site
each, inside `entry`) into both `stack` and `item`. Never unroll a family by hand
again (the typed unroll measured 11 MB). The schema encodes no
conditional-depth limit: depth 6 is schema-valid and parser-invalid.
`claudine_schemas_embedded.rs::embedded_trigger_payloads_resolve_within_one_megabyte`
pins the payload under a fixed 1,000,000-byte limit (cases `composition.yaml`,
`sequence-document.yaml`, and both; sizes measured when the limit was set
were 572/569/768 kB under the old trigger names, plus 25% headroom)
and asserts the families by `DefKey`, never by `$defs` key; criterion-10
container cells are `lib/tests/l1/container_schema_recursion.rs` over the
`tests/fixtures/sequence-schema/containers-depth4-*.yaml` controls (see
[Schemas](topics/schemas.md#sequence-containers)). A group is closed but a
union with a file reference, so `execution`/`max_paralel` are reported at
`/…/group` as unknown keys by name (SimplifiedSchema names a key every
type-applicable union arm rejects; a key another arm declares is never
called stray); a `sequence`, task `prompt`,
or `group` reference is `string(no-coerce)`, so `sequence: 42` or
`prompt: true` is a schema error, as the parser's refusal is. So are the
top-level texts whose runtime reader refuses a non-string (`prompt`,
`agent`/`model` and their list items, the four timeouts, `exit_expressions`
`pattern`/`patterns`/`scope`); a text the runtime reads leniently (`title`,
`description`, `argv`, a task `timeout`) stays a converting `string`
([Schemas → Text that must be written as text](topics/schemas.md#text-that-must-be-written-as-text)).

## Call inputs and provider evidence

Every call (a root's whole `sequence:` reference, a nested referenced or
inline sequence, a prompt task, a lifecycle `proxy` or `prep`) builds the
called document's inputs with
`composition/child_inputs.rs::build_child_inputs(sender, call, invocation)`;
never add a second path. The builder takes a `DocumentInputSnapshot` (the
sender's live values, the source of each value it did not write, its isolated
keys, and its declared and received fallbacks), the call's `CallInputs`
(`with:`, call defaults, the writing file's context), and the
`InvocationInputLayers`. It reads no receiving document and opens no file.
User docs and the precedence diagram:
[Flow Control Reference → What a called document receives](topics/flow-control/flow-control-reference.md#what-a-called-document-receives).

`sequence/caller_values.rs::Sender` is the sequence side of that call:
`Sender::snapshot` takes the scope's live state and `Sender::call` returns the
layers. A scope that has only state, not a preparation report, builds its
snapshot with `DocumentInputSnapshot::of_state` from the layers it received
and its own document's authored frontmatter (`Sender::authored`; for a task,
`PreflightTask::sender_authored`, recorded by the walk from `Loader::owner`):
setter/`with:` keys take their supplier, authored leaves the scope's own
context, leaves it left to its sender (at every depth of a mapping both
write) the received `ValueSources`, and the rest a fallback. Never infer a
supplier by comparing values; runtime writes are recorded afterwards with
`with_runtime_write`, equal or not (`RuntimeState::hand_off` tracks handed
keys, not values; a container loop action records every key it writes;
`LoopIterationContext::produced` marks run-produced keys as data).
`whole_reference_layers` and `Loader::whole_reference_call` make a root
reference a call like any other.

The result is a `CallerInputLayers`, applied in this order by the called
document's preparation:

1. invocation setters (`value_tiers` names them `SourceTier::Invocation`). A
   `null` setter is carried like any other and clears the key, as a `null`
   `with:` value does, leaving the fallbacks;
2. the call's `with:` (`SourceTier::Input`), each replacing its whole key;
3. the document's own frontmatter;
4. `inherited` (`InheritedInputs`: values plus Darkmatter `ValueSources`),
   merged beneath the frontmatter by Darkmatter through
   `PrepareOptions::inherited` and `ComposeOptions::with_inherited_frontmatter`;
5. `data_defaults`, then the document's own `default-values` and schema
   defaults.

Only the sender's schemas isolate a key; a called document's own `isolated`
marker governs what it sends on. A value the sender took from `default-values`
travels as a fallback, never as live state. `CallerInputLayers::invocation`
holds the setters as the command captured them once a root's runtime write has
replaced one in the root's own view (`RootPlanRequest::layers`), so a called
document still receives the setter. A reader that needs a called document's
values without composing it uses `CallerInputLayers::folded_values` (or
`PromptCallInputs::folded_values`); the merge inside is Darkmatter's
`inherit_beneath`. A list with no frontmatter is its sender's lexical scope and
reads the sender's resolved value for a setter-supplied key. Every
value-bearing transport prints keys only in `Debug`.

Each consumer that judged a document from its frontmatter plus overrides must
also read `inherited`: provider prediction (`preflight/providers.rs`,
`HintLayers::inherited`), schema pre-validation
(`schema::pre_validate_layered_for_mode`), the passive preview
(`document_check/preview.rs::passive_prepare_options`), and the CLI step path
(`StepScope`, `StepComposeContext`, `PromptTaskRequest` carry `inherited` and
`value_tiers` beside `data_defaults`).

**Lifecycle handoffs.** A `proxy` or `prep` captures its inputs where the
directive fires, through `lifecycle/executor.rs::CallCapture`
(`StackExecutionContext::call_capture`, `proxy_request`; the harness's
`MaterializedHarnessPrompt::proxy_request`). The sender is the context's
`CallSender` (`from_prepared`, `from_bootstrap`, a loop's `LoopSeed::sender`,
a loop gate's pass sender `LoopIterationOutput::sender`, a root sequence's
`sequence::document::root_call_sender`, a nested sequence's events, gate, and
children `task/sequence.rs::own_sender`, a group's `TaskExecution::scope_sender`;
the last three share `caller_values::Sender::call_sender`), plus the runtime
cell's own `set` writes and whatever the live frontmatter cell holds beyond
the event's frontmatter. A context with no sender (a task's own `side_effect:`
stack, which admits no directive; passthrough wrappers; the row guard) falls
back to the event's frontmatter under the registered contract's isolation and
no setter; give a new production context that can make a call a sender
(`cli/tests/l1/container_prep_state.rs`). Darkmatter's `PrepRequest::frontmatter` is the running
stack's working state, so a `set` before a `prep` in the same stack is
captured.

The one `Arc<CallerInputLayers>` rides `EvaluatedProxyRequest::inputs` →
`ProxyHandoff::inputs` → the target's preparation
(`CallerInputLayers::adopting` in `coordinator.rs::repoint_prompt_state`,
`compose/prep.rs::HandedInputs` for the command loop, a sequence step, and a
root sequence's `run_proxy`) and `PrepCall::inputs` →
`SharedComposeArgs::handed`. A target's frontmatter is never edited. A
sequence a `prep` calls reads the handed state through
`CallerInputLayers::called_with` (`RootPlanRequest::handed`,
`RootEventInputs::handed`, `StepComposeContext`) and `Loader::seed_steps`.
Requests and handoffs compare by `Arc` identity.

A runtime cell outlives a proxy (a step's cell, a harness prompt state), so
adoption calls `RuntimeState::hand_off`: the source's writes stay in the cell
for its owner, reach the target as inherited state, and `own_snapshot` /
`own_mutations_with_sources` stop layering them over the target. A nested
sequence's or a group's container `proxy` captures its inputs like a `prep`
from the same event (`stack.call_capture().child_inputs("proxy", …)` in the
`Proxy` arms of `task/sequence.rs` and `task/group.rs`) and
`run_container_proxy` hands those layers unchanged to the prompt target
(`prompt_request_from`) or the approved sequence (`run_sequence_with(…,
Some(handed))`, whose `start` rereads reuse them); it never rebuilds a sender
from the cloned task (`cli/tests/l1/container_proxy_state.rs`).

`retry.with` is the only overlay left (`types.rs::RetryOverlay`,
`PrepareOptions::retry_overlay`). It ranks above a call's `with:` and below
invocation setters and runtime writes (`PrepareOptions::overrides_with_retry`),
and `CallSender::without_attempt_values` keeps it out of the state a handoff
from the retried attempt passes.

**File bindings.** A selected `file` value shows its repository-relative
spelling as plain JSON, and its identity (selected absolute path plus
selecting context) travels beside it as Darkmatter's `FileValueBindings`,
keyed by value path; never re-derive an identity from the text. Claudine
seeds every lifecycle working state with the prepared report's
`file_values` (`PreparedComposition::file_values`,
`SequenceDocumentPreparation::file_values`, `OwnerValues::file_values`)
through `SharedFrontmatter::with_bindings`, so a file operand in an event
(`absolute(spec)`, a file action, a `proxy`/`prep` target) opens the
selected file. Bindings cross a call through
`DocumentInputSnapshot::with_file_values` (the sender's live values),
`CallInputs::with_file_values` (a whole-value `with:` copy),
`CallerInputRecord::with_file_values` (`RetryOverlay::input_record`, so a
fresh read keeps the entry), and `LayeredOverrides::insert_bound` for a
runtime write that copied a file whole, surfaced to preparation as
`PrepareOptions::override_files`. A plain write replaces the binding, so a
string that merely equals a spelling has none. Within a sequence the
carriers are: `run_step_task`/`root_step_guard` take the referenced root's
`OwnerValues` (values and files); `CallerInputLayers::folded_files` is the
binding twin of `folded_values` (inline lists, container `prep`/whole-value
sets, preflight `selection_scope`); `caller_values::Sender::call_sender`
takes a bound `SharedFrontmatter`; preflight's `LayeredView` and
`step_frontmatter`/`step_seed` are bound views; `sequence_values_with_writes`
binds runtime writes from `RuntimeState::mutation_files`;
`resolve_graph_shell_approvals` stamps with the passive compose report's
`file_values`; preflight evaluates a task's `with:` tracked
(`reapproval::compose_approval_value_tracked`,
`resolve_target_value_tracked`) into `PreparedWith::evaluated_files`, which
every `Sender::call` of the graph walk (`record_prompt_reference` callers,
`load_sequence_with`, `load_markdown_sequence`) and input discovery's
`inputs.rs::call_layers` pass on, so a nested child's exact shell stamp names
the caller's file; the loop engine's `bound_view` keeps a sender binding only for
keys whose value is unchanged. Darkmatter's evaluator reads a file operand's
binding from the `ResolutionContext`, not from the state, so every
`EvaluationSession`/`SubtreeCompose` over a bound state also passes
`resolution.with_file_values(state.data().bindings())`
(`reapproval::compose_approval_value`, `templates.rs`, late values,
`containers.rs::prepare_shell_call`), and `SharedFrontmatter`'s
`DocumentFrontmatter::file_values` feeds `LoopExpressionLookup` and the
sequence lookup. User
docs: [Composition → Spelling and identity](claudine/docs/topics/composition.md#spelling-and-identity).
Tests: `cli/tests/l1/{file_value_contract,with_file_provenance,compose_caller_file_provenance}.rs`.

A preparation's sender isolation is `child_inputs::sender_authority`: the
report's keys joined with `schema::document_isolated_keys`, because a
document with no assembled schema reports only Darkmatter's baseline and
would pass its lifecycle stacks to a target.

`sequence/grammar.rs` validates `default-values:` on sequence roots and
eligible tasks before preparation. A written fallback declaration must be a
mapping. Null entries inside it supply no fallback for their keys. A prompt
document's own declaration meets the same `validate_default_values` in
`prepare.rs::admitted_default_values` (every canonical preparation stage;
a sequence-class document is left to the grammar, so a dry run reports it
once), and `Loader::predict_provider` refuses it at pre-flight, so a prompt
task never reads a malformed one as no fallback.
The task grammar also rejects reserved `with:` keys before a task is
prepared, using `sequence/not-allowed`.

`Loader::load_task` classifies static targets. A `DeferredTarget` retains
its authored executable and active file ancestry until execution resolves it
from the task’s authoring document. The resulting graph goes through the
same shell admission as a static graph before any child starts. Root
source loading uses the existing data readers and keeps the original text.
When the loader creates caller file records for a task, it derives the
authoring context from the invocation. Its repository root and the task's
source must use the same path spelling for lexical containment.

`sequence/preflight/providers.rs` predicts hints from the folded values.
The enclosing initializers and prior sequential `side_effect.set.agent`
can cover a missing hint. Copy that evidence at container entry and restore
it on exit. The CLI uses that prediction for headless admission and the
interactive review. See [Choosing providers](claudine/docs/cli/sequence.md#choosing-providers).

`ProviderPrediction` records which authored expressions select each hint.
Follow `with:` dependencies in the caller’s scope and document expressions
in the callee’s scope. Keep `agent` and `model` dependencies independent.
`jit::compose_step_selecting` checks the target on a frontmatter-only read
and again before rendering the body. It carries the resolved identity into
`CallerInputLayers.env_overrides` for retries and reports spawned attempts
from `LaunchLog`. Review rows map back by `TaskIdentity`.

## Lexical sequence bindings

`lifecycle/bindings/containers.rs` owns fixture-testable `SequenceBinding`,
`GroupBinding`, and named leg outcomes. `seq`, `group`, and `loop` shadow
complete roots. `seq` replaces generated frontmatter overlays; authored
`fm.seq`/`fm.group`/`fm.loop` remain ordinary data. `LayeredOverrides` carries
its `sequence_value` separately, and `PrepareOptions`/`CallerInputLayers`
retain `sequence_binding` across rereads and proxy adoption. Never flatten
that channel back into setters or live frontmatter. `RuntimeSnapshot.seq`
contains the active position; `sequence_value()` adds current committed
outputs. The loop's condition and lifecycle gate read that same cell.

`bindings/rename.rs` rejects parsed legacy root reads (including bracket
access and both condition branches), preserving authored/supplied properties
by presence, including null. Composition host globals retain a typed renamed
root fallback for reads introduced by transclusion; Darkmatter's explicit
`with_document_fallbacks` lets the reading child declare its own property.
`seq` string presentation uses the existing name-coercion keys for `seq`,
`seq.previous`, and `seq.next`; typed expression evaluation retains objects.
Sequence task templates defer `seq`/`group`/`loop`, including the first task.
Container runners use complete lexical roots for their own events and restore
the enclosing roots on exit. `RuntimeState::replace_sequence_scope` swaps
position and outputs while keeping mutations and returns the replaced pair, so
a nested sequence moves the enclosing outputs out and back instead of copying
them; group workers clone the snapshot so in-memory writes and proxy ancestry
remain isolated across branches. A leg's branch (`task/group/branch.rs::LegBranch`)
is built from the group-start seed only at admission and dropped before its
worker admits the next leg; `work_counters::Gauge::RuntimeStateBranch` (live
and peak) and the `test-fixtures` seam `CLAUDINE_TEST_GROUP_BRANCHES` pin
peak ≤ cap (`sequence/task/tests/branch_admission.rs`,
`cli/tests/l1/group_branch_lifetime.rs`). Read runtime state through the narrow
projections (`mutations`, `mutation_keys`, `mutations_and_outputs`,
`mutations_and_output_count`, `outputs_from`, `sequence_scope`); a full
`snapshot()` is only for seeding a branch or `layered_set_overrides`.
`Work::RuntimeSnapshot`/`RuntimeOutputsCopy` pin this
(`sequence/task/tests/runtime_projections.rs`). Dotted `hook.<path>`
(`dispatch/expression.rs::hook_member`) and loop-condition `loop.<member>`
(`LoopAmbient::member_named`) resolve the member without building the whole
root; only a bare `hook`/`loop` read materializes it
(`HookPayloadMaterialize`/`LoopAmbientMaterialize`). Lifecycle, body, and
frontmatter `loop.*` reads do the same through Darkmatter's member-aware
`RuntimeBinding::members` (`EnclosingLoop::binding`, used by
`runtime_bindings_enclosed` and `composition_host_globals`); bracket access
builds the whole root once per session. `LoopAmbient.last_output` is an
`Arc<Value>`, so the `'static` binding clones the ambient without copying it.

## Structured shell authorization

**Shell permissions** come only from Darkmatter's captured configuration:
`ShellApprovalOptions::permissions` is a `harness::CapturedPermissions`
(`Policy(Arc<PermissionPolicy>)`, `Invalid(ConfigError)`, or `Absent` for a
library caller that captured none), built per source document with
`CapturedPermissions::for_source(invocation, context)` (the invocation's
`darkmatter_config_for`, so each repository gets its own HEAD ∧ working-copy
layers) or `for_prepared`/`resolve` where only a prepared `ComposeContext`
exists. There is no policy root, whitelist/blacklist file, or directory
fallback. `harness/shell.rs` decides in `md`'s order: built-in blacklist
(before recorded set, cache, or rules) → a recorded set
(`ShellApprovalOptions::closed_approvals`) authorizes only its normalized
exact keys and refuses a miss before rules, cache, or handler → `Invalid` fails with
`HarnessError::ShellPermissionsInvalid` (`config/invalid-value`) → a `!` match asks
(the request carries `exclusion`) → `ShellPermissions::preapproves` per
segment → cache → handler. "Always allow" saves through
`config::permissions::persist::save_user_approval` and into
`ShellApprovalOptions::run_rules` (the rest of the run); a `NotSaved` keeps the
approval and warns `system/file/not-writable`. There is no permanent deny. A
template fill meets `check_filled_chain` then
`filled_template_needs_approval` against the exclusions of the graph's
recorded permissions (sequence) or `StackExecutionContext::shell_exclusions`
(lifecycle). Parity with `md` is pinned by `lib/tests/l1/shell_permission_parity.rs`.

**YOLO is not a shell input.** `--yolo`/`-y`, `CLAUDINE_YOLO`, and effective
frontmatter `yolo` reach only provider launch
(`EffectiveSelectionHints::yolo_enabled`, `CompositionExecutionRequest::provider_yolo`);
no approval option, policy, or handler reads them, and there is no automatic
allow handler. Every shell site builds ordinary options with the real
`shell_options.rs::prompt_handler` (stdin and stderr terminals). The only
YOLO-aware step is diagnostic: at a launch boundary that knows the request,
`shell_options.rs::mark_provider_bypass(requested, options, error)` calls
`CompositionError::with_provider_bypass_requested` (`composition/error/user_events.rs`)
when `options.closed_approvals` is `None`, which adds
`provider_bypass_requested: true` to an exact `shell/not-approved/non-interactive`
+ `approval_required` occurrence (declared in
`darkmatter/user-events/shell/not-approved/event.md`, producer contract
`claudine.provider_bypass_refusal`). Known-graph, root-source, closed, and
pre-run probe refusals stay unmarked. Tests: `cli/tests/l1/yolo_shell_approval.rs`
and `dry_run_launch_identity.rs` (live and dry `env.YOLO` parity).

Document, lifecycle and sequence shells share Darkmatter's typed template
filler. An exact approval fixes resolved bytes; a template approval permits
only the authored shape. Never authorize newly filled bytes to bridge modes.
Sequence graph discovery alone grants no execution: `resolve_graph_shell_approvals`
records the audited `ShellPreApprovals` on `PreflightGraph`, including referenced
prompt lifecycle stacks through passive frontmatter-only preparation; task dispatch
checks membership before filling. Later tasks retain authored text, never
interim interpolated shell strings. Byte-eligible shell candidates retain their
`authored_command` even when template grammar fails: authored program holes
withdraw prefix approval, and `prompt_resolved_site` rejects unoffered grants.
Lifecycle resolution preserves that authored text across repeated resolution.
`task/templates.rs` installs approved
lifecycle stack sites and fills primary commands against current runtime
mutations. A prompt task's passive barrier and JIT composition share the
same document epoch (`PromptTaskRequest::document_epoch`), so context capture
and epoch accounting stay coherent. Referenced prompt lifecycle `shell` and whole-value `set` sites retain
`PrepareOptions::deferred_shell_roots` and lexical `lifecycle_group`; the passive
`validate_document_shell_late_values` probe returns their condition-blind lifecycle
for approval before start. `DocumentShellValues` keys freeze their late holes
for JIT preparation as well as document directives. Deferred holes use the step-entry snapshot
before start; ordinary holes read at command entry. `TaskShellRunner::run_structured` refuses by
default; `SystemTaskShell` shares the existing owned-tree process epilogue
with exact execution. Whole-chain policy and direct-target validation precede
the first spawn. Shared redirection targets identify original destinations:
`2>&1 > /dev/null` retains stderr on original stdout; never collapse it to
stderr's own capture channel. Native `native_task_` and `native_lifecycle_`
CLI regressions prove routing and downstream output on every OS. See [Pre-flight Checks](topics/pre-flight-checks.md).

**Which `$schema` types a sequence shell placeholder.** One rule for the
launch walk, the dry run, and every nested reread: the sequence document the
command is written in. `Loader::shell_schema_owner` holds that document's
canonical path, separately from `Loader::owner` (which follows prepared values
and can switch to a data path). It is set where a walk enters a whole sequence
document (root, a root `sequence:` reference, a referenced YAML or Markdown
document), kept through inline lists, inline groups, their events, and rows
selected as data (`./rows.yaml -> rows`), and cleared around a `kind: task`
file, a group file, and a catalog group, whose holes are `string`. Each
`PreflightTask` stores it (`shell_schema_owner`) and `restore_task_owner` puts
it back on every reread, so a reread projects the same shape the audit
approved; never derive the owner from the reread's own source path.
`Loader::owner_schema` prepares each owner once per walk (`owner_schemas`,
absent and failed lookups included) and serves both `prepare_site` and the
guard path. `prepare_owner_schema` records the owner and every schema file it
read in the captured sources, so `PreflightGroup::sources` and
`PreflightGraph::sources_unchanged` see a schema-only edit and the group fast
path cannot keep a stale shape. An inline container's `$schema` stays an
admission and isolation check (`prepared_task_schema`) and types no command.
Pinned by the `shell_schema_owner_` tests (`preflight/tests/prepared_shell_values.rs`,
`preflight/tests/check_tree.rs`, `task/tests/referenced_owner_schema.rs`,
`task/tests/group_freshness.rs`, `cli/tests/l1/sequence_shell_templates.rs`).
Author-facing rule: [Pre-flight Checks](topics/pre-flight-checks.md) → "Which
document types a placeholder".

Sequence shell-site static analysis (`SequencePreflight::prepare_site`) parses each
placeholder occurrence once into Darkmatter's `PreparedInterpolation` (raw view for
approval diagnostics, target identity, fallback holes and presence; command view
for grammar, typing and late roots), drops it on return, and stores it nowhere.
Exact count is steps x holes x 6 (`preflight/tests/scaling.rs`). The text entry
points remain for paths that bypass `prepare_site`; do not add a text reparse
inside it.

Static presence decisions read Darkmatter's shared `TypeScope`.
`lib/tests/l1/type_scope_ownership_guard.rs` fails when a
`TypeScope::unguarded`, `DeclaredTypes::new`, `assume_at`, or presence lookup
appears outside its reasoned allowlist entry, or when an entry is stale. It also
fails when preflight refuses a `MissingValue` without asking `placeholder_guard`,
and on an unreviewed `Expr::Variable(`/`SpannedExprKind::Variable(` match:
which roots and paths an expression reads comes from Darkmatter's
`static_access_reads`/`static_variable_reads`, filtered by Claudine's names.
Claudine registers no host expression function. Adding one means a
`function(...)` catalog in `claudine/schemas/`, a Rust registration through
Darkmatter's `expression::host::HostFunctions` installed at startup, and its
generated `<stem>.facts.json` with a freshness test. Until all of that is
wired, `lib/tests/l1/host_catalog.rs::claudine_ships_no_host_function_catalog_and_no_facts_artifact`
fails (see `darkmatter/docs/topics/host-functions.md`; user docs:
[Schemas → What Claudine adds to expression checking](topics/schemas.md#what-claudine-adds-to-expression-checking)).
DMLS types Claudine lifecycle stacks (its events, renames, per-event `err`,
and verbs such as `say`/`retry`/`proxy`) from the generated
`claudine/lib/generated/globals.lifecycle.json`
(`composition::lifecycle::lifecycle_artifact()`, versioned by the namespace
files' `catalog_hash`; `inventory::LIFECYCLE_ARTIFACT` embeds it for
publication; it also lists every `diagnostics::CODES` row with its `detail`
as `errors`, which DMLS completes and checks `err.code`/`err.detail` from):
after changing `claudine_registry()`, `claudine_parse_options`,
a namespace file, the Playa effect catalog, or a diagnostic code or its
`detail`, run the root
`just shipped-schemas` (the generator's `--lifecycle-output` stages it and
`check_lifecycle_artifact` loads it before anything is replaced);
`host_catalog.rs::lifecycle_artifact` fails while it is stale and proves the
rebuilt registry equals `claudine_registry()`.
**Registration inventory** (`composition/inventory.rs`, `lib/build.rs`):
`claudine/registration/` is compiled in by `build.rs`, which walks it with
`inventory/walk.rs` (std + `serde_yaml_ng` only, `#[path]`-included by the
build script) and fails the build listing every nonportable name, non-`.yaml`
file, symlink/junction, case collision, non-UTF-8 text, or an envelope the
shared structural member admission refuses (`simplified-schema/lib/src/member_envelope.rs`,
`#[path]`-included by `build.rs`, `super::member_envelope` in `walk.rs`;
the same check Darkmatter's registration classifies members with). `inventory::members()` is the sorted table (`InventoryMember {path,
text, kind, name}`; `bundle_path()` is `schemas/<path>`), `bundle_sources()`
the embedded `<claudine>` bundle and `bundle_context()` its one detached
context. `bundle.rs`'s registered profile, `shipped.rs::sources()`, the namespace catalog
(`globals.rs`), the YAML kinds (`shipped::formal_sequence_kind()`), and the
publisher (`registration::RegistrationInventory::claudine()`) all derive from it; `tests/l1/registration_inventory.rs`
proves the table equals a fresh walk. A YAML file declaring `kind: sequence`
with an inline list is judged against `formal_sequence_kind()` in
`sequence/mod.rs::resolve_sequence_plan_with`, after the formal parser
accepts it (its errors are more precise), as `SchemaValidation`.
A new host site adds an entry with its reason. Runtime `is_null` checks are not
restricted. The guard/site conformance matrix is
`composition/lifecycle/executor/tests/scope_site_conformance.rs` plus its
sequence sibling in `sequence/preflight/tests.rs`. A guard fact is pre-flight
evidence only: it never crosses an event, loop pass, retry, resume, or proxy
handoff, and the live value is always checked again at the command. User docs:
[Lifecycle → What a guard proves](topics/flow-control/lifecycle.md#what-a-guard-proves-to-the-actions-it-selects)
and [Sequences → Task guards](topics/flow-control/sequences.md#task-guards-when).

Launch pre-validation (`composition/schema/mod.rs::is_composition_independent`)
sets a problem aside for composition only through Darkmatter's
`schemas::awaits_rendering`: the value at the problem's own path holds a
template the schema did not accept as `deferred` (`ValidationReport::deferred`),
and the problem is not an unknown or missing key on a collection. A literal
mistake beside a template therefore fails launch, and so does a malformed
template (`expression::is_malformed_template`), which no rendering can
settle. A file verdict on a string inside an object a caller supplied
(`schema::is_nested_caller_file_verdict`) is left to composition too, and never
drops that object: this validator judges from the document's folder, and only
composition's projection judges it from the caller's. Claudine's `action.yaml` categories, bundles, and `loop` keys select
Darkmatter's generated per-verb forms (`<verb>-short`/`-long@darkmatter:lifecycle`;
a bundle of several verbs, and `loop-bundle`, short only; a category, and
`loop-single`, short or long). A category is a single-action dictionary
(`uncounted-keys: [when, no_error]` keeps `when`/`no_error` out of its
one-verb count), so each family's `entry` (category | bundle) types root,
`then`/`else`, and list-item dictionaries alike; only `item` adds the
conditional, so a root/body dictionary holding `then` is a schema error
(every cycle runs `branch-stack` → `item[]` → conditional → `then`/`else`,
and the acyclic `entry` is inlined at each reference). A stack root
(`stack`, `initialize-stack`, `cancelled-stack`) is the body's arms plus
`call-action` (one call written as a string, judged by the parser's call
check), written inline at each event and stored in no `$defs` entry; a
list item also takes a call, a `then`/`else` body (`*-branch-stack`) does
not. `loop` is
`loop-bundle | loop-single`; the schema leaves `when` beside a root/body
dictionary's actions to the parser, as a bundle's `when` always was. `claudine_schemas.rs::single_action_*`
judge every family × position by schema and parser; `claudine_schemas.rs::generated_verb_keys_equal_the_darkmatter_catalogs`
pins each reference against `LifecycleSchemaProjection::shipped()`, and the
parser itself does not type-check literal operands (a wrong-typed literal is
S-reject, P-accept, R-reject). Schema validation binds each generated verb
value through the verb's runtime registration (Darkmatter's `operands(...)`
marker), so `number: [pear, 7]` passes and `length: [true]` fails at launch,
in DMLS, and in `md schema validate` alike; a generated verb's operand holding
a `{{ … }}` span that fails to parse (`ensure_file: "{{ 1 + }}"`) is a
positioned `malformed template` problem there too, even for a text parameter.
The hand-written verb types carry the same marker, so every string the parser
reads as a template (`say` text, directive strings, `shell`, `set` values but
a `$( … )` one, `with:` values) reports a malformed span the same way
(`lifecycle::template_operands`). Side-effect operands are bound to their typed
signatures at event time, before the effect engine runs; a binding failure
is an evaluation failure that `no_error` does not suppress. Optional and
nullable are independent: an omitted optional operand is fine, an explicit
`null` only where the parameter type admits it (`ping: ["127.0.0.1", null]`
is a schema error; `set_frontmatter: [f, k, null]` is not). A catalog
signature change is regenerated with `just -f darkmatter/justfile
regen-lifecycle-schema` (only the `# BEGIN/END GENERATED` regions of
Darkmatter's `lifecycle.yaml`; never hand-edit them); a new or removed verb
also needs its key in `action.yaml` and `lifecycle.yaml`'s `loop` keys. User
docs: [Schemas → Generated verbs](topics/schemas.md#generated-verbs-have-typed-arguments).

Darkmatter's design-time call check rejects any composed prompt (compose,
inline-compose, sequence task) whose authored call is proven wrong, before
any expression or shell runs, including dead branches. Claudine adds no rule:
the rejection is Darkmatter's `MarkdownError` carrying
`ExpressionError::CallCheck` (`rejected_call()`). Lifecycle `when:`
predicates and action operands get the same verdict, each typed at its site
under the enclosing `when:` items (a `set` ends the fact; no fact crosses an
event), from `darkmatter::lifecycle::reject_incompatible_calls`, which `prepare.rs` calls
right after the launch schema resolves (`lifecycle::reject_incompatible_calls`,
error twin `CompositionError::LifecycleCallRejected`, whose
`lifecycle_call_diagnostic()` keeps Darkmatter's located shared record); on success it returns
the stacks' category 3 and always-false warnings, located in
`source.original_text`, which lead `PreparedComposition.warnings`. Expressions are typed
by every schema layer (`DeclaredTypes::for_schema`), and Claudine's globals
by its host catalog, which `claudine_registry()` registers
(`register_global_catalog`); sequence preflight sites add
`with_global_catalog(claudine_globals())`. A container's stacks (inline or
referenced sequence, group, task, catalog, called Markdown sequence) are
checked during sequence preflight through
`lifecycle::reject_incompatible_container_calls` (Darkmatter's
`reject_incompatible_calls_at` with the owner's `LifecycleCallSite`), so a
rejection is located in the file that wrote the handler; a new container
loader must pass its owner. A shipped prompt or fixture
that trips it holds a real bug, so fix the call; never work around the check.
The function catalog (`darkmatter/registration/partials/functions.yaml`, read
through `expression_function_catalog()`) and the argument categories are
Darkmatter's library; `claudine context --expressions` renders that catalog
and states no conversion rule. DMLS shows the same verdict while editing
(`expression/arguments/ambiguous`, `expression/arguments/invalid-type`, `expression/arguments/missing`, `expression/arguments/too-many`), plus `expression/arguments/ambiguous`, `expression/arguments/invalid-type`, `expression/arguments/missing`, `expression/arguments/too-many`
warnings that `[expressions] strict` widens and `expression/arguments/invalid-value`
warnings (a malformed literal `file_exists` reference, which composition
reports too); see the darkmatter skill's `dmls.md`. `is_file_type` is a
generated lifecycle verb, so `action.yaml` and `lifecycle.yaml` carry its
`-short`/`-long@darkmatter:lifecycle` references like every other verb.

Late roots are `seq`, `loop`, and `group`; sequence and container terminal
event shells participate in the same closed graph audit. Both group schedulers
validate all members before member start, retaining `LateValues`, prompt
`DocumentShellValues`, epoch/context, and lexical group scope through dispatch.
First-task commands with known values support exact or shape approval; terminal
event placeholders require templates. Membership is checked before filling and
before policy evaluation, so nothing (a configured prefix, a handler, or
YOLO) can authorize a command introduced by a reread after execution begins;
`admit_deferred_graph` always passes the run's recorded approvals. The shell runtime rejection chain omits rejected
values; earlier document schema validation can disclose them. Approval is
separate from result caching: current membership, validators, the built-in
blacklist, the `!` entries, and direct targets still apply.

## Initialization shell boundary

Loop initialization uses the full bootstrap frontmatter separately from the
control-variable seed. Share its live state with catch handlers and retain
`set` writes in the invocation RuntimeState for subsequent preparations.
Mapping `set` destinations absent from the pre-write snapshot are known null
bindings; this permits copying an optional value before resetting it. Existing
values still win over those null defaults, and any other absent property reads
as `null`.

`initialize` runs before preflight and is shell-free. Reject shell actions and
`set` values written as a whole-value `$( … )` even in dead branches
(`parse.rs::runs_a_shell`), and reject bootstrap frontmatter `$(...)` expansion; approval
flags, permissions, caches, and handlers cannot grant an exception. Non-shell
effects keep their existing restrictions. Early blocked/failure/finalize chains
cannot execute shells either, including catch evaluation-error routes, and
`no_error` cannot suppress the prohibition. The shared runtime permits lifecycle
shells only from `start`, after preflight, and proxy adoption resets that boundary.
Keep parser rejection and the runtime backstop together (`DisabledShellRunner`
refuses `run`, `run_values`, and `run_structured` alike, and its
`ensure_permitted` answers before a template site reads any placeholder).

## Library Module Map

The `claudine` library's modules and what each owns are in
[module-map.md](module-map.md).

## Implementation phase driver

`prompts/_implement/implement-plan.md` runs one phase per loop pass through
its own lifecycle, not a Claudine command. A phase advances when its agent
exits successfully: `success` writes the next `phase` to the plan, then stages
and commits the work. `failure` retries a transient provider error, and
`stop-before-phase` in the plan ends the loop cleanly before a held phase.
There is no journal: the plan's `phase` is the only progress record. Its tests
are opt-in (`just test-prompts`); ordinary regression tests use the frozen
routing fixture.
The Goose profile delivers large headless prompts through
`--instructions -` and counts UTF-16 units and argument escaping before
choosing argv delivery.

## CLI Commands

The `claudine` binary provides interactive setup, hook inspection, event handling, shared-resource management, MCP management, log reporting, provider wrapping, and Markdown composition. Output flows through a structured logging system that separates pipeable data (stdout) from status messages (stderr), formatted with biscuit-terminal components. Provider names accept fuzzy matching (exact → prefix → contains), so `cl` resolves to `claude`. Full reference: [cli-reference.md](cli-reference.md).

Composition and wrapper help (`-h`/`--help` anywhere before the first `--`)
is selected from the original argv in `main.rs::run` by `argv::select_help`,
before normalization, the ownership passes, the `--output` refusal, and
configuration loading; composition help is rendered from the same clap model
normal parsing builds (`build_cli_command`), wrapper help by
`print_wrapper_help`. Help before the command is the grouped overview, help
after `--` is the provider's; other subcommands use clap's injected help. See
[CLI Pre-Parsing](topics/cli-pre-parsing.md#composition-help-is-selected-first).

Every command group and the cross-cutting behaviors (schema validation,
`match()` completion walks, retry/resume, shell pre-flight, dry run, protect)
are in [cli-commands.md](cli-commands.md); read it before changing a
command or one of those behaviors.

## MCP Support

Claudine stores normalized MCP data in `~/.claudine/mcp/catalog.json`, `~/.claudine/mcp/defaults.json`, and `~/.claudine/mcp/provider-state.json`, with optional repo defaults in `<repo>/.claudine/mcp.json` (repo defaults replace user defaults).

Provider rollout:

- **Import and sync:** Claude, Codex, Gemini, OpenCode
- **Runtime wrapper injection:** Codex, Gemini, OpenCode, Kilo
- **No MCP support yet:** Goose, Kimi, Qwen

Wrapper behavior: `--mcp` launches with effective defaults; `--use id-or-alias[,...]` adds explicit servers and enables MCP mode. Codex/Gemini inject into a per-launch provider overlay under `~/.claudine/overlays`, selected through `CODEX_HOME`/`GEMINI_CLI_HOME` — never by changing `HOME`, so nested tools keep the user's identity; Codex keeps SQLite state at its pre-overlay native `sqlite_home`/`CODEX_SQLITE_HOME`/`CODEX_HOME` destination so database and WAL/SHM files are never linked into the overlay. OpenCode and Kilo use `OPENCODE_CONFIG_CONTENT` and `KILO_CONFIG_CONTENT`. Claude, Goose, Kimi, and Qwen wrappers direct users to `claudine mcp export <provider> --apply` instead. Read [MCP Catalog](topics/mcp-catalog.md) and [MCP Mode](topics/mcp-mode.md) before changing MCP behavior.

## Reference Documents

### Skill docs (in this directory)

- [Architecture](architecture.md) — module structure, event matrix, key types, provider adapters, dispatch, stream parsing, composition, linking, exit codes
- [CLI Reference](cli-reference.md) — full per-command documentation, flags, output system, exit codes, file locations, env vars
- [Change Timeline](timeline.md) — condensed history of significant features and refactors
- [Supported Platforms](supported-platforms.md)
- [Unified Hook/Event Model](unified-hooks.md)
- [Supported Actions](hook-actions.md)
- [Linking Strategy](linking-strategy.md)
- [Non-Portable Assets](non-portable-assets.md) — summary; full reference in [topics/non-portable-assets.md](topics/non-portable-assets.md)
- [PolicyEngine](policy-engine.md) — summary; full reference in [topics/policy-engine.md](topics/policy-engine.md)
- [Validations and Handlers → Lifecycle Stacks](validations-and-handlers.md) — the retired validation/handler DSL and its lifecycle-stack replacement
- [OpenCode Event Sources](opencode-event-sources.md) — Dual-Source Contract, stderr promotion table, watchdog interaction
- [Research Contracts and Fleets](research-contracts.md) — the contract standard, the two gates, `just research`, the schema grammar's limits, and the traps found running fleets

### Claudine topic docs

`topics/` is a symlink to `claudine/docs/topics/`, so these are the
authoritative docs, not copies. Edit them there; never add a skill-local copy
of a topic doc.

- [Error Architecture](topics/error-architecture.md) — the `Diagnostic`/`BlockError` pair, the discovery seam, effective-diagnostic selection and the `Semantic`/`Transparent` role contract, the snapshot boundary, typed-wrapper rules, and the lossy-boundary audit
- [Configuration](topics/configuration.md) — the YAML `~/.claudine/config.yaml` and `{repo-root}/.claudine/config.yaml`, validated against `claudine/registration/claudine-config.yaml`, and the automatic conversion of a legacy JSON5 `config.json`
- [Composition](topics/composition.md) — `compose`, `inline-compose`, `sequence`, lifecycle stacks, provider selection
- [Schemas](topics/schemas.md) — the `claudine/registration/` folder (its file kinds, the composition and document-kind triggers, the inline `prompt`/`sections` union and what it validates), the authored vs published layout, setup order, hand edits and recovery, event/action-type permissions, what only the parser checks, the registered layer below disk triggers, and DMLS's registration-only use for diagnostics, completion, and hover; the strict launch policy is in [Composition](topics/composition.md#claudines-trigger-schemas-in-the-launch-verdict)
- [Lifecycle](topics/flow-control/lifecycle.md) — Claudine as a host of Darkmatter's lifecycle (renames, registrations, how failures route, the `finalize` exceptions), the seven events, the list/dictionary stack grammar with `when`/`then`/`else`, action forms, `err`/`timing`/`current` globals, validation errors. The host-neutral model (Darkmatter's five events, host registration, the `md` host, recovery modes) is `darkmatter/docs/topics/lifecycle/index.md` and `error-handling.md`
- [Flow Control](topics/flow-control/flow-control.md) and [Flow Control Reference](topics/flow-control/flow-control-reference.md) — the `stop`/`skip`/`error`/`retry`/`resume`/`proxy`/`defer` directives, per-event runtime limits, retry/resume re-entry, `proxy` handoffs, `with:` inputs, and the precedence diagram for what a called document receives
- [Timeouts](topics/timeouts.md) — the two timeout rules, four env vars, precedence, termination path, the post-exit stream-reader wait (`stream_reader_timeout`), the single output worker that keeps a blocked terminal from stalling the parser or the wrapper (`wrap/output_worker.rs`; run output is a queued frame, and once a run creates the worker every diagnostic — `crate::log`, signal notices, `--perf`, tracing, the panic hook, the library's `render::console` lines — is one too, through `crate::terminal_gate::write`; signal handlers never write the terminal), exit reasons, and the three runaway content guards
- [Signal Handling](topics/signal-handling.md) — user Ctrl+C vs wrapper-driven SIGTERM/SIGKILL, the unified wait loop, termination labels (`Aborted`/`Interrupted`/`TimedOut`), non-interactive ladder, Windows parity
- [System Prompt](topics/system-prompt.md) — launch-context discovery, `--append`/`--replace`, Darkmatter preparation, per-provider delivery
- [MCP Catalog](topics/mcp-catalog.md) and [MCP Mode](topics/mcp-mode.md)
- [Blast Radius](topics/blast-radius.md) — `claudine blast-radius` and `select-tests`: options, the human view, what needs a person, the slice plan, exits; the report's data shape is Darkmatter's `darkmatter/docs/topics/blast-radius-report.md`
- [Protect Service](topics/protect-service.md) — deny catalog, scan surfaces, rule groups, merge semantics, dispatch integration
- [Messaging](topics/messaging.md) — outbound routes (Discord/Slack/Signal/WhatsApp), the config-TUI route manager, webhook redaction invariants, the desktop-notification boundary
- [Traces and Logging](topics/traces-and-logging.md), [Log Reporting](topics/log-reporting.md)
- [CLI Pre-Parsing](topics/cli-pre-parsing.md) — argv normalization pipeline; rule-by-rule reference in [argv-normalization.md](topics/argv-normalization.md)
- [Shell Completions](topics/completions/shell-completions.md) — dynamic completion engine, per-mode pipelines, shared `@`/`&`/`^`/implicit file-reference resolution, and completion after the file through type-aware ownership (`composition::owner_of_last_argument`; nothing for the agent's words, never a prompt)

Research fleet entrypoints (`docs/research/<topic>/_fleet.md`) are sequence
coordinators. Shared formal task rosters add a prompt executable to each
canonical provider/runner row; parity tests keep their data and order aligned.
Per-row `_research.md` documents own freshness checks and success validation.
See [Research Contracts](research-contracts.md) before changing this workflow.

## Selection and model forwarding

Composition projects provider and model flags through caller inputs in
`compose/setters.rs`. Data sequence flags update the root fallbacks.
The selection graph keeps explicit model records through runtime writes and
clears them at a call with `with.model: null`. An invocation model setter
outranks `with.model`, `null` included; without one, an immediate
`with.model` is `ModelInput::With` (`TaskWith`) for that target only and
reaches the next call as inherited state. Use the resolved target's
model reason through preparation and harness replays. `ctx.model` uses
Darkmatter's explicit model identity. The child `MODEL` comes from the
actual argv. `provider/default_model/` predicts Tier 6 from the
invocation's passive config lookup. Forward it after overlay
materialization when native config is hidden or the provider needs a
model non-interactively.
Dry-run findings map to 0 for informational or clean, 1 for warnings, and
2 for errors.

## Research on Agentic CLI Platforms

Cross-provider summaries, per-provider hooks research, ACP support, and the
schema-enforced topic fleets are indexed in
[research-index.md](research-index.md).

Sequence diagnostics share per-source positions in `cli/src/commands/document_check/positions.rs`. A located position keeps its authored site for the report (`proved`, filled at `finish` by `(file, line, column)`): `located_in` marks from the located byte through the end of the property's value, `retain_schema_keys` keeps each key verdict's property (YAML, JSON, JSON5, and JSONL rows in the row's own file), and `carried_position` keeps a position another layer proved, from the line that layer cut (`SequenceSite::captured`, set by `sequence/data.rs::at_offset` for a parser that alone held the text) or from text the check already holds (`held_line`); none of them reads a file. Formal and selected reports use the same YAML projection and JSON-family index. Fallback YAML diagnostics use the lexical block locator and the same projection for exact flow tokens. Preserve the admitted YAML or Markdown frame. Headings and host trails use the graph's authored row address. Leaf trails and source lookups share the typed path through the row, operator operand, or template, and a separate task file keeps its own field after the referencing occurrence. Computed rows carry the list declaration and have no token lookup. Plan addresses and identities still drive the graph and selection. Direct formal YAML strict violations pass through owner and child reconciliation before publication.


## Classified execution occurrences

Public delivery uses classified occurrences; legacy snapshots remain for
persistence and existing wire consumers. `CompositionError::user_event_occurrence()` and
`attach_user_event()` preserve typed document occurrences and collected-check
selection. `DroppedOptional` keeps the problem's code and typed operands, not
only its message, so type, constraint, key, and file failures stay distinct:
`property` is the discarded top-level value (the identity the dedupe and
authored-site lookups use), and `pointer`, `offending_properties`,
`suggestion`, `replacement`, `keyword`, and `file_reference` describe the
member that failed. Every drop is built by
`composition/schema/translate.rs::dropped_optional`; add an operand there and
in `dropped_optional_diagnostic`, never at one drop site.
`diagnostics::user_events::{selected,from_claudine_error,from_harness_error,from_signal,from_runtime_kind}`
classifies typed sources; never classify their message text. `ObservedSignal`
captures an equality-neutral, serialization-skipped attachment at observation;
carry it through live/final delivery instead of projecting the signal again.
`darkmatter::user_events::migration::CROSSWALK` records exact selector expansion
for cutover and routine-record exclusions. The snapshot adapter accepts a single exact replacement or a retained typed
discriminator; ambiguous catch-alls remain unclassified. Never infer a category
from prose.
See `darkmatter/docs/errors/user-events.md` for detail and inheritance contracts.

## Classified public failures

Public user entries, machine diagnostic slots and lifecycle `err` share
Darkmatter's captured `UserEvent`. Use slash-separated `code`, derived `type`,
`subtype` and optional `kind`, prepared `title`/`message`, `location`,
`disposition` and UTC `at`/optional `retry_at`. `trail`, `related` and object
`detail` are always present. Cause is one level and narrows independently.
Do not re-create an occurrence at live/final boundaries. Keep
`DiagnosticSnapshot` for persistence and existing wire consumers.
Human user entries use `LogEntry` with timestamps and existing stream routes.
The lifecycle artifact publishes active catalog codes and detail names.
See `claudine/docs/topics/error-architecture.md` and
`darkmatter/docs/errors/user-events.md` for transport and selector migration.

**Give each failure a specific code.** Before adding or changing an error, read
[Errors Are for Document Authors](../darkmatter/errors.md#errors-are-for-document-authors)
in the `darkmatter` skill; it governs Claudine's errors too.

**The template writes the message.** Every classified code's title,
explanation, and remedy come from its Markdown template under
`darkmatter/user-events/<code…>/event.md`; Claudine's producers send typed
facts in `detail` and never a sentence, `hint`, or `notes`. Consequences for
this crate:

- To reword a message, edit the template, not a `CompositionError`
  `Display` or a `render/` block (those serve the native library renderer
  only).
- `err.message` and the report record's `message` are the template's prose
  alone: no source excerpt and no `::code` line. Tests that assert wording
  assert the template's text; tests that assert behavior read `err.code`
  and `err.detail`.
- A literal "The message for this event could not be prepared." means a
  producer sent a fact the selected template does not declare (or the wrong
  type). Fix the producer or the template; the fallback keeps severity,
  time, cause, the delivery claim, and the run's own result.
- Display lines Claudine still adds after capture go through
  `EventOccurrence::with_evidence` (`output/error_report.rs`: provider and
  exit code; `from_lifecycle_error`: the lifecycle phase;
  `RestoredDiagnostic::with_context`). Keep them neutral context; an
  explanation or remedy belongs in the template.
- Adding a fact: producer, template `$schema.detail`, a read in the body or
  a `detail-usage` entry, the producer's entry in Darkmatter's
  `producer_contracts.rs` with its proof test, then
  `just user-event-catalog --write` in `darkmatter/` and root
  `just shipped-schemas` (refreshes `lib/generated/globals.lifecycle.json`).
  The Darkmatter repo skill's `user-events.md` has the full checklist.

Every occurrence Claudine delivers is `app: claudine`:
`diagnostics::user_events::attributed` (Darkmatter's `with_app`) runs in
`capture`, `selected`, `user_event_occurrence`, the lifecycle context and
bindings, and the default emitter. It keeps the delivery claim, so attribute
the existing occurrence; never rebuild one to change `app`. A changed `app`
is a new prepared view, so a carrier attributes once when it stores the
occurrence (`CapturedOccurrence::new`, `RestoredDiagnostic`, the CLI's
`capture_cli_error`, a preparation's `warnings` via `attributed_warnings`),
and every later selection shares that `Arc`. The dry run's `--json`
envelope attributes each finding as it serializes (`outcome.rs`).

Lifecycle refusals send typed facts only (`reason` token, `property`,
`action`, `event`, `certain`); the template writes the words.
`classification` picks `lifecycle/not-allowed/shell` for a
`LifecycleActionPlacement` of `shell` at `initialize` (direct or overlay)
and `lifecycle/not-allowed/resume` for `LifecycleResumeIncompatible
{ source_path, changed }`. `SessionCompatibilityKey::incompatibilities`
returns `SessionCompatibilityChange { property, before?, after? }` in field
order then `extra` keys; only the eight plain settings publish values
(`mask_secrets`), while `system_prompt`, `mcp_servers`, `overlay`, and
`extra:<key>` publish the token alone. The status block's labels come from
`SessionCompatibilityProperty::label`, not the template. Claudine's supplied
paths are indexed under `claudine.composition_error` in Darkmatter's
`producer_contracts.rs` and proven by
`composition::error::execution_user_events::lifecycle_refusals`; change both
with the producer.

**Resume launch contract.** A resume re-sends the opener's injected settings
the session does not keep, per `WrapperProfile::resume_settings`
(`wrap/resume.rs::assemble_resume_args`; `Replay::{Retained, AfterTail,
BeforeToken, UnlessRecorded, Unsupported}`). Every option a profile's
producers inject must be listed there, or it is read as a switch and dropped
on resume (the lost-`--yolo` defect); environment and config-overlay
delivery needs no entry. `Replay::Unsupported` raises
`UnsupportedResumeSettings`, routed as
`CompositionError::LifecycleResumeSettingUnsupported` →
`lifecycle/not-allowed/resume-setting` (`provider`, `settings` names only).
The compatibility check (`session_key.rs`) runs first, so a changed setting
is always `lifecycle/not-allowed/resume`. Both refusals go through
`route_resume_refusal`, which runs `failure`/`finalize` but dispatches no
directive from them. Per-provider table:
[Composition — What a resumed session keeps](topics/composition.md#what-a-resumed-session-keeps).

**Recovery delays and task causes.** `retry`/`resume` `delay` is validated
by Darkmatter (`lifecycle/invalid-value/duration`, `LifecycleInvalidDuration`)
at preparation for literals and at handler evaluation for computed values;
the wait itself is `loop_control/recovery_wait.rs` (see
[architecture.md](architecture.md)). A sequence prompt task's unsuccessful
exit is `SequenceTaskPromptFailed` (`agent/exited`) carrying the document's
`failed_exit_cause` (`wrap/composition/mod.rs::failed_exit_cause`) as
`err.cause`; typed launch, preparation, and authored errors stay unwrapped
(`SequenceTaskPromptLaunch`). See
[Error Architecture](topics/error-architecture.md#rules-for-a-typed-wrapper)
and [Flow Control Reference](topics/flow-control/flow-control-reference.md#waiting-before-the-next-attempt).

The same rule holds for `parameters/*`, `schema/*`, `list/*`,
`frontmatter/malformed`, `config/*`, and `integration/*` (strict templates;
`reason` is a snake_case token, never `error.to_string()`). Claudine's
producers, indexed in `producer_contracts.rs`:

- `claudine.diagnostics` (`output/error_report.rs` view runs
  `check_occurrence`): `invalid_model` sends `via`
  (`environment`/`config`/`caller`) plus `variable` or `file`;
  `argument_rejected` sends `forwarded` and `line_shown` booleans.
- `claudine.parameter_facts`, `claudine.report_diagnostics`,
  `claudine.cli_arguments`, `claudine.document_check`: parameter facts.
  `CompositionError::InvalidReference` (`invalid_reference`) also sends
  `failure` (`resolution_failure_name` of its source's class).
- `claudine.document_facts`: `frontmatter/malformed`
  (`source_yaml_syntax`) and `schema/*`; a root `DuplicateKey` omits
  `property`.
- `claudine.claudine_error` / `claudine.config_problem`
  (`diagnostics/user_events.rs`): one token per `ClaudineError` /
  config-problem kind. A `ConfigProblemKind::Syntax` with
  `ConfigProblem::parser_message` is `config/malformed` `yaml_syntax` and
  quotes it as `parser_message` (`.json` stays `json5_parse`; without a
  parser message it is `syntax`). Untyped `ConfigValidation(String)` and the
  protect/policy refusals quote their string as `description`, the one
  prose exception; `config/missing-file` (`config_not_found`) keeps `file`.
- `claudine.document_check_config`: the dry run passes Darkmatter's config
  tokens through and replaces its old prose `hint` with
  `real_run: refuses_permission | refuses_file`.
- `claudine.composition_error_config`: `loop_max_iterations_zero`,
  `loop_max_iterations_not_integer` (`config/invalid-value`, `name:
  CLAUDINE_MAX_ITERATIONS`, masked `value`); when the record has no file,
  `LoopMaxIterationsEnvInvalid::source_path` (the looping document) becomes
  its location.

The runtime families (`agent/*`, `session/*`, `shell/*`, `system/*`,
`internal/bug`) send typed facts too, never prose:
`diagnostics/user_events/runtime_facts.rs` (`owns`, `admitted`) keeps only the
members of a run summary's or snapshot's bag that an `agent/*`, `session/*`,
or `system/*` template declares. `admitted` is a hand-kept allowlist, one
match arm per template with each fact's name and shape (`Text`, `Texts`,
`Number`, `Flag`); it is not derived from the template, so a fact added to
or removed from one of those templates must be added to or removed from its
arm in the same change (`tests::agent_session_proofs` and
`tests::runtime_proofs` drive every code with a full bag). The composition
fact modules `agent_facts` and `system_facts` (hooked in
`attach_classified`) answer each `CompositionError` wrapper. `reason` is the signal kind, runtime label,
persisted code, or variant token (`invariant` on `internal/bug`), and outside
text travels only as a named quotation such as `provider_message` or
`os_error`.


## Classified lifecycle delivery

`LifecycleEmitter::emit_user_event` delivers a captured event, with a default
timed stderr entry. Custom emitters can override that route. Claim terminal
delivery only when writing to the terminal; passive views stay repeatable.
`CompositionError::LifecycleActionFailed` retains the original lifecycle event,
snapshot, and typed cause across CLI returns. Shell audit outcomes retain the
first typed failed command for handlers while reporting every failure in order.

Captured errors delegate their diagnostic role to the inner error, including
transparent already-emitted wrappers. `UnresolvedFileReference` retains the
original `ValidationProblem` across interactive downgrade; preserve its typed
locating path without duplicating it as a property. Completion entry evidence
uses retained schema status and problem records, never new file reads. Dropped
optional evidence includes the known source, stage and dropped consequence.
Markdown row refusals promote typed document/source/action/row/name into their
canonical detail; list contributing files use `detail.file`.
CLI ownership refusals and `ChildEnvironmentError` use caller parameter or
command classifications rather than an internal fallback. Terminal lifecycle
scope is evidence added to the captured occurrence; step delivery reuses that
occurrence and its shared delivery claim.

CLI duration parsing uses `compose::parse_duration_flag` and retains
`DurationFlagError` through real and passive routes; its caller classification
has option/value and no document location. Harness frontmatter keeps its own
parameter classification. `wrap::flags::RetiredCompositionFlag` retains the
retired switch and replacement, projecting `parameters/removed`. Do not turn
these known refusals into untyped reports or infer caller provenance from the
harness's internal synthetic path.
