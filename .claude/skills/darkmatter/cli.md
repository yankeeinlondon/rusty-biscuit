# `md` File Arguments and CLI Conventions

Detail behind the "CLI orientation" section of [SKILL.md](SKILL.md).

`args::RenderOptions` defines the arguments shared by top-level default
rendering (`Cli::render`, flattened) and `Command::Render`. Its fields have no
clap defaults, so `RenderOptions::has_explicit_arguments` sees every supplied
one; `commands::validate_subcommand_usage` rejects any root render argument
(setters included) before a subcommand with exit 2, and
`args::render::tests` enumerates the clap definition so a new field without a
root representative fails. Shared controls (`--width`, `-v`, `--debug`,
`--magic-root`, `--completions`) are not render arguments and keep their own
placement: `--magic-root` and `--completions` are root-only (not clap globals).
`cli/tests/l1/render_alias_parity.rs` proves both spellings parse, prepare,
and print alike, and `every_root_argument_is_classified` fails on a root
argument that is not placed as render, shared, or root-only. After the help, version, and
completion actions, `Cli::command_or_render` returns the explicit command or a
clone of the root options; nothing is combined, and the root has no
non-render behavior (`md list-themes` is a command leaf). Both forms
enter `commands::render::dispatch_render(options, cli, request,
&OutputEnvironment)`, which builds `args::PreparedRenderOptions` (classified
input/setters, `--style` references, and resolved policy; `cli` supplies
only the shared `--width` and `-v`), resolves the output once, handles no input (`environment.stdin_is_terminal`:
root help on stderr or one data failure value, exit 1), and calls
`run_render(&PreparedRenderOptions, &ResolvedOutput, &MdRequest)`, which never
sees `Cli`. Keep render argument definitions and preparation shared,
including `--indent`.

`Render::run` prepares the style before cleanup and before any output:
`render_style::prepare_render_style` merges `document_style_layer` (the
document's `style:`, positions shifted to document lines) under the CLI
layers. A source target (Markdown, data) never reads the document's style,
so only its denied warnings stop it, while CLI layers are checked on every
target. Trigger findings from the schema selection go to the sink or stderr;
`--deny style` also blocks body inline-rule styles, and `--deny <code>` a
single warning code. Page builders (`render::terminal_page`,
`artifact::html_page`, `render::apply_presentation`) take a
`PagePresentation { style: &PreparedStyle, features, mermaid }` and
`PageInputs`, never `Cli`; the terminal is `Terminal::from_output_options`.
`commands/render.rs::document_value` (clean, set) uses `render::document_style`,
the document layer alone with no CLI override.

`cli/src/render_style.rs` turns those `--style` references and setters into
`darkmatter::style::StyleLayer`s (one per file in order, then all setters as
one final layer) and prints nothing:
`prepare_cli_style_inputs` selects the Markdown document's schema once
(`commands/schema/validate.rs::select_document_schema`, the same passive
selection completion's `effective_document_schema` uses), reads each file
through the library's `parse_local_document` (the `load_data` readers), and
`CliStyleInputs::prepare` wraps a `StylePreparationError` in a
`ClassifiedFailure` with prepared events such as `parameters/invalid-value`
or `style/unknown`. The event's `location` names the style file when proven.
A caller setter omits `location`. Those
failures are `ClassifiedFailure::located` (`located_from` keeps the wrapped
chain, so a `DocumentArgumentError` still renders): `ReportSink::failure` and
`CommandRun::finish` skip `with_document_fallback` for them, so the run's
document is never stamped onto a style-file or setter record. Tests:
`cli/tests/l1/render_style_files.rs`, `cli/tests/l1/render_dispatch.rs`.

Render completion: `args::path_completion::complete_render_word` (the `ARGS`
completer) asks `path_candidates` with `PathCommand::Render`, which offers
only `style` and its descendants as setters (`style.` → `style.page.`, values
after `=`); a word after `--` completes files only, and `--style` completes
JSON/JSON5/YAML/YML/TOML files (`complete_style_files`). It opens only the
input document, never a `--style` file.

Render positionals are two clap fields: `args` (before `--`) and
`literal_args` (`last = true`, only after `--`), so the terminator survives
parsing without scanning argv. `args::classify_render_args` is the one
classifier: a Unicode word whose text before its first `=` is `style` or
starts with `style.` is a `RawStyleSetter` (split once); every other word,
and every `literal_args` word, is the input, kept as a native `OsString`.
Root help uses its own `help_template` and hides the flattened render fields
with root-only `mut_arg`; never hide them in `RenderOptions`, since
`md render --help` lists them all. `--code-block` exists only on
`schema about`.

Every source-file argument opens through `cli/src/io::open_argument` (or
`resolve_file_path` for a context of its own): parse with `FileReference`
first, so a bare `@`/`&`/`^` or `!x.md` is `InvalidReference` even when that
literal file exists (`./@` names it), then resolve in the launch context, and
derive the document context from the returned opening reference
(`OpenedArgument::document_context`). Never join an argument onto the launch
directory, canonicalize or probe the raw text, or fall back from a parse error
to a plain path. Route-specific rules: `code-block` without a flag reads a
file only for one line of reference syntax that resolves; `hash` takes the
first candidate that exists as a file or directory
(`darkmatter::markdown::fs::resolve_entry_in_context`, built on the
resolver's own `resolve_detailed` walk, so an earlier file beats a later
directory and an earlier `Io` probe fails; `find_files` and DMLS's
later-buffer fallback follow the same rule); `edit` creates a miss at its
first candidate; `schema triggers` fails a document outside every repository
with `DocumentOutsideRepository` (`missing-context`). A reader that interprets
references *inside* the opened document passes that document context, never
the launch context: `schema detect`, `schema validate`, and `schema triggers`
canonicalize the opened path (`canonicalize_simplified`) and call
`request.document_context(Some(opened.reference()), &canonical)`, and detection
uses `detect_schema_with_contexts` (library detection is passive and turns a
context that does not admit the document into `string`). User contract:
`darkmatter/docs/cli/index.md#every-file-argument-uses-this-grammar`.

`schema validate` routes an argument as a whole YAML document when its
**resolved** path ends in `.yaml`/`.yml` (ASCII case-insensitive; an
unopened argument by its spelling). A preflight opens every argument first
and raises a usage error (exit 2) for assignments or `--schema` with any YAML input; the
baseline is loaded only when some input is not YAML. The YAML route
(`validate.rs::validate_yaml`) loads with `simplified_schema::yaml_documents::LoadedYamlDocument::load` (failure
→ `FileOutcome::YamlLoadError`, record `error: "yaml_parse"` with
`line`/`column`, the column in characters via `config::load::line_column`) and validates with `validate_loaded_yaml_document` (error →
record `error: "schema"`; `NoSchema` → the Markdown no-schema record); every
failure exits 1, and the record's `error` tells them apart. A `KindCheck`
problem's `kind` is `kind_check`. Wiring tests:
`cli/tests/l1/schema_validate_yaml.rs`; the matrices stay in-process in lib.
A YAML file with Markdown `---` fences is two documents and fails to load; a
leading `---` alone is a document marker. A root-`$schema` file with no
`kind` (an informal schema file) is judged as data against its own
`$schema`, so such a file can fail here, and DMLS reports the same failure.

A Markdown argument the registered `claudine` host runs as an agent prompt
(`validate_one`: `registered_prompt_mode(&api.registered_selection_for(&md))`,
so never under `--disable schema-triggers`) is judged by
`DarkmatterSchemas::validate_prompt_summarized` instead of
`validate_summarized`. Default `PromptView::Run` (`authored` = stored
top-level keys minus assigned ones, the host-parsed lifecycle, the mode):
`caller_inputs` become `parameters/missing` and `findings` become
`output/required-property` records in `FileOutcome::Validated::prompt_warnings`
(terminal: yellow bullets after the row, pass or fail; data: appended to the
record's `warnings` as serialized classified `Diagnostic`s); they never fail
the file. `--composed` (`ValidateOptions::composed`) selects
`PromptView::Composed` (stored values at `SchemaPhase::Completion`, no
lifecycle read). `run_validate` preflights `--composed` + assignments with
`recognized_prompt` over every opened non-YAML argument and, if any is a
prompt, refuses before validating: `composed_setter_refusals` (one
`parameters/invalid-value`, reason `composed_setter`, per assignment), exit 2
in both families. Other documents ignore `--composed`. Tests:
`cli/tests/l1/required_property_schema_validate.rs`; user docs:
`darkmatter/docs/topics/schemas/schema-validation.md#validating-a-claudine-prompt`.

A custom baseline path (`schema validate --schema`, `BASELINE_SCHEMA`, and
`compose --baseline-schema`) is a launch-context file argument too, resolved
with `resolve_file_path`; it never falls back when it fails. The compose
loader attaches typed schema/file events with the baseline's own path and
parse position. `schema validate` retains a failed argument's typed resolver
cause inside `SchemaError::Baseline`, so a missing file remains
`schema/missing-file` rather than a generic malformed schema. Baseline selection order is in [schema.md](schema.md#runtime-baseline).

Presentation is style, never a flag: the old root presentation flags and
`md render --max-width` are removed (clap's unknown-argument error, never a
`REMOVED_FLAGS` entry), and `render::apply_presentation` applies only the
prepared effective style (`darkmatter::style::apply_prepared_style`); the
library has no claim or override-mask API. `args::cli::tests::removed_render_flags_are_unknown_arguments`
lists every removed spelling, and
`the_root_declares_only_shared_controls_besides_render_options` makes a new
root argument a deliberate decision. Keep parsing in
`cli/src/args`, command execution in `cli/src/commands`, and output in shared
renderable components.

`--feature` (`args::Feature`, a render option: root form or `render`, never both) is
lowered in one place, `render::apply_features`, for both HTML and terminal
output (`render::terminal_page` mirrors `html_page`, so tests drive the real
lowering in-process). Names: `embed-mermaid-font`, the three shared Mermaid
fallback names (mapped onto `biscuit_visualized::components::MermaidFallbackFeature`
by `Feature::mermaid_fallback()` and folded into
`DarkmatterPage::with_mermaid_fallback_policy`; inert without `--mermaid`), and
`no-mermaid-rendering` (lowers to `MermaidMode::Text`, beating `--mermaid`
and `embed-mermaid-font`). `--mermaid` itself selects `MermaidMode::Automatic`.
Convention: the `cli` skill; user docs: `darkmatter/docs/cli/render.md#features`.

## Property paths and setters

`md get`, `md set`, `md rm`, and `md compose` setters name a value with
`simplified_schema::PropertyPath`, which is the only parser of that grammar
(`only_property_path_splits_a_path_in_the_commands` and its library twin scan for
another). User docs: `docs/cli/index.md#property-paths` and `#command-line-values`.
`md schema validate`'s `key=value` assignments are a separate, older grammar
(`commands/schema/assignment.rs`), not `PropertyPath`.

- A malformed path is a `clap` usage error (exit 2) before the document is read;
  everything else goes through `CommandRun::finish` (exit 1).
- `compose::setters::classify_token` decides setter or input path, for execution
  and completion alike. A token whose key misses the setter grammar is a path, so
  `a..b=1` fails as a second input rather than as a bad setter.
- Values: `SetterValue::parse`, then `bind` through
  `schemas::completion::declared_shape`, which reads the baseline the request
  selected. `md set` and setters share both.
- Setters stay a raw ordered plan (`ComposeOptions::with_setters`, `SetterPlan`),
  bound per document by `apply_setter_plan` right after schemas are prepared, so
  they reach transcluded children and a child's own schema reads them.

## Shell completion of property paths

`COMPLETE=<shell> md -- <words>` is the entry point; `CompleteEnv` answers and
exits before `main` captures its request. `cli/src/completion_shells.rs` owns the
shell side and `cli/src/args/path_completion.rs` the value completers.

- `recover_words()` is the one reader of the line. A completer receives only the
  current word; the engine and the completers both see the recovered words.
- Bash splits at `=` and `:` from version 4 on. `x=<Tab>` has `=` as the current
  word with an empty `$2`; bash 3.2 keeps `x=ce` whole. A reply replaces only the
  last piece, so `bash_reply` strips through the typed `=` or `:` and escapes it.
- `CompleteEnv` removes `COMPLETE` before completers run, so the adapter records
  the word form in a static rather than reading the variable.
- The bash and zsh scripts are the built-in ones with text edits, which
  `every_registration_edit_applies` pins against a `clap_complete` upgrade.
- Elvish and PowerShell keep the built-in adapters. Elvish's Tab is modal (typing
  filters its list until Enter accepts), and it needs its editor module, so its
  L1 script test supplies a stand-in namespace. PowerShell's real Tab test runs in
  ConPTY on native Windows, reading the line through a PSReadLine key handler.
  `print_completions`' PowerShell line removes the `md` alias of `mkdir`.
- Passive and silent: every failure means fewer candidates. `completion_overlay`
  drops only the setter composition would refuse, where `SetterPlan::new` fails
  the whole plan. A misplaced test document therefore does not fail loudly: it
  falls back to the baseline, and `CliProcessFixture::write_file` is relative to
  the workspace, not `cwd()`.

## Schema slot sessions and prompts

Each `md` invocation that can validate against a schema template builds
exactly one `SlotSession` and passes it to every pass:

- `md compose`: `commands/compose.rs::with_command_slot_session` after
  pre-flight (run-only answers from `ComposePreflightApprovals::slot_grants`;
  the approval handler only on an interactive, formatted run).
- `md graph`, `md validate refs`: `with_reference_check_slot_session`
  (`SessionMode::ReferenceCheck`: the captured `permissions` and this run's
  approvals, never asks;
  an unapproved template is deferred, not failed).
- `md schema validate`, `md clean`: `SlotSession::for_context` plus one batched
  `DarkmatterSchemas::approve_slot_reads` per document before it resolves.
  A schema *file* argument resolves too (there is no passive template mode
  and no `slots` count): after its shape check passes,
  `commands/schema/validate.rs::resolve_schema_file` asks one batch
  (`schema_file_templates` → `approve_template_reads`) and then calls the
  library's `resolve_schema_file`, which resolves the export and every
  slot-bearing named type; a refused or failed resolution is `error: slots`
  (exit 1), any other resolver error `error: schema`. A template type's
  returned imports are computed targets, asked when the slot evaluates.

The terminal prompt is `cli/src/approval.rs::approve_slot_reads_with_io` (testable
over any `BufRead`/`Write`; ended input is deny-for-run). A data output never
asks: an unapproved read is `schema/not-approved/non-interactive` with
`grants_needed`, and `md schema validate` reports the file as `error: slots`
(exit 1). Pre-approval is the request's captured `permissions.file-read`;
the prompt offers allow-for-run, "always allow" a file (saved to the user's
`permissions.file-read`), and deny-for-run.

## `md init`

`commands/init.rs` is a thin `CommandRun` leaf (`DataShape::typed`, schema
`cli/schemas/output/init.yaml`) over `darkmatter::config::init::init`, which
plans every scope first (`config_path` refuses a missing home or repository
before any read), observes each file with the loader's own judgment
(`load::observe_file`, `load::follow_on_disk` for a reference's target),
adds only missing top-level settings at their schema defaults, and commits
all scopes in one `ConfigTransaction` validated by `check_config_text`.
`--inline` alone replaces a reference (with the target's authored block, or
schema defaults plus an `InitNotice`). `main` calls
`MdRequest::report_config_notices_for_init`, which switches the user load to
`ConfigLoadMode::Setup` (every other command's `MigrateLegacy` load creates a
missing user file and reports `dm.config.created`; `Setup` leaves it for
init's transaction, so a failed init writes nothing) and drops
`dm.config.missing`; setup errors become `ClassifiedFailure::located`
records (`config/invalid-value`/`reference` for an invalid file,
`system/file/not-writable` otherwise). Claudine's handshake reuses `observe`,
`setup_change`, `commit_checked`, and `TargetChange::published_last` (the
reference is replaced after Claudine's block lands). User docs:
`docs/cli/init.md`, `docs/topics/configuration.md#setting-up-md-init`.
