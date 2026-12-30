---
name: darkmatter
description: Expert guidance for the Darkmatter Rust library, `md` CLI, and DMLS language server. Use when composing or rendering Markdown, working with frontmatter, expressions, schemas, file references, remote content, hashing, browser or terminal output, or extending Darkmatter's CLI and editor integrations.
---

# Darkmatter

Darkmatter is the monorepo's Markdown composition, schema, expression, and
rendering system. The package area contains the `darkmatter` library,
`darkmatter-cli` binary (`md`), `dmls` language server, and `zed-dmls`
extension.

## Non-negotiable boundaries

- Capture one request-scoped composition context. Pass the same
  `FileResolutionContext`, repository observation, remote policy, cache state,
  identity, and meta-schema controls through `ComposeOptions`; never recapture
  CWD or repository state in a downstream resolver. The one exception is
  source admission: a source whose nearest Git checkout (its closest `.git`
  directory or file, never containment under a known root) is a repository
  the request's context does not name is discovered once per request
  (`SourceRepositories`) and carried as `SourceDerivation::OwnRepository`;
  see [requests.md](requests.md).
- Resolve file-like values through `biscuit_file::FileReference`. Preserve its
  source context, explicit-vs-implicit syntax, and typed errors.
- Read the home only through `biscuit_file::home_dir()` (`RequestSnapshot::from_process`
  is the one production site; tests build expectations with it too). A canonical
  path that leaves a private comparison (link targets, cache and preflight keys,
  `referenced_files`, diagnostics) comes from `biscuit_file::canonicalize_simplified`;
  `path_lookup_guard.rs` in lib and cli rejects any unlisted raw `canonicalize`.
- Treat composition as effectful and validation as passive. Schema parsing,
  trigger matching, completion, hover, and validation must not perform I/O,
  execute expressions, fetch remotes, or mutate documents.
- Keep network access deny-all by default. Route every allowed remote read or
  write through `biscuit_file::FetchPolicy`: exact-host consent, or the
  configured `network: allow` projected by `config::network::NetworkPermission`
  (`FetchPolicy::allow_all()`, never a wildcard host). An invalid
  `permissions` block (`NetworkPermission::Invalid`) refuses every URL with
  its configuration error before any per-run host or approval is consulted.
  `network: ask` (`NetworkPermission::Ask`, `requires_approval()`) projects
  like `deny` into the `FetchPolicy`; a host the run did not allow is
  `RemoteFetchRuntime::needs_approval`, which composition never asks for:
  `check_allowed` returns `RemoteReadError::ApprovalRequired`,
  `fetch_remote_text` `RemoteTextError::NeedsApproval` (passive:
  `DeferralReason::NetworkNeedsApproval`, else `FileRefFailure::RemoteNeedsApproval`),
  transclusion `TransclusionError::RemoteNeedsApproval` (dry run:
  `engine.rs::defer_unapproved_fetch`, a `DeferredConstruct::Transclusion`).
  Only the slot gate asks under `ask`; under `deny` it refuses a captured
  session's URL with `GateRefusal::NetworkDenied` (`schema/not-approved/rejected`).
  Tests: `lib/tests/l1/network_approval.rs`, `network_permission.rs`.
  A refusal's remedy wording comes from `config::network::network_remedy()`
  (`NetworkRemedy::PerRunHost`, `md`'s `--allow host=HOST`, by default; a host
  without that flag installs `NetworkRemedy::Setting` once at startup, as
  Claudine's `main.rs` does); never hard-code the flag in a shared message.
  A `network_denied` / `slot_network_denied` `schema/not-approved` event
  sends `NetworkRemedy::token()` as `detail.remedy` (`per_run_host` |
  `setting`; `document_schema.rs::admission_detail`,
  `report_diagnostics/document_events.rs`), and the template words the
  `--allow host=HOST` clause only for `per_run_host`.
- Keep schema `{{ … }}` slots passive by default. Only an explicit resolution
  through a `SlotSession` (`DarkmatterSchemas::resolve_template`) evaluates
  them, after every slot is admitted; nothing ever validates against a
  template or a placeholder. Every slot read passes the grant gate before the
  file is opened or the shared memo consulted, and grants come only from the
  captured `permissions.file-read` and this run's approvals; repository or
  workspace content never grants. See [schema.md](schema.md), "Schema templates".
- Render terminal output with `TerminalRenderable` components. The browser tier
  is headless and must use browser-protocol input, never host focus or OS input.
- Preserve source spans and typed diagnostic provenance through parsing,
  composition, schema validation, and DMLS projection.

## Choose the owning surface

Documentation under `docs/` becomes the authority when implementation lands;
it never links to a specification or feature/fix design. Preserve documented
file locations; an unimplemented grammar is not a reason to move schema
definitions away from their references or replace them with placeholders.

| Work | Start with |
|---|---|
| Compose APIs, stages, expressions, file resolution, cache | [compose.md](compose.md) |
| SimplifiedSchema, triggers, validation, meta-types | [schema.md](schema.md) |
| Composition requests, contexts, glob consumers | [requests.md](requests.md) |
| Remote reads and the transport cache | [remote-cache.md](remote-cache.md) |
| `md` file arguments and CLI conventions | [cli.md](cli.md) |
| Expression grammar, inserted text, warnings | [expressions.md](expressions.md) |
| `load_data`, data contracts, `data/*` classifications, read set | [expressions.md](expressions.md#load_data-data-files), [requests.md](requests.md#data-runtime-and-read-set) |
| Lifecycle grammar, executor, run accounting, request/reply `Run` | [lifecycle.md](lifecycle.md) |
| Test fixtures, source guards, parity matrix | [testing.md](testing.md) |
| Public modules and extracted library surfaces | [library-surfaces.md](library-surfaces.md) |
| DMLS architecture, protocol behavior, and rollout history | [dmls.md](dmls.md) |
| Render tree, style lowering, disclosure blocks, code blocks | [rendering.md](rendering.md) |
| User-event producers, templates, reports, and selectors | [user-events.md](./user-events.md) |
| Terminal rendering options | [terminal.md](terminal.md) |
| Frontmatter model, shared views, literal tokens, in-place leaf edits, plain-YAML edits (`yaml_edit`) | [frontmatter.md](frontmatter.md) |
| `.darkmatter.yaml` schema, `ConfigSnapshot` loading, locked config writes | [library-surfaces.md](library-surfaces.md), `docs/topics/configuration.md` |
| Permission policy: `config::permissions::PermissionPolicy` (built once per `ConfigSnapshot` from the user layer plus the repository's `HEAD` and working-copy layers; an exclusion in any layer wins, otherwise user allows or both repository layers allow; `network` the most restrictive layer, `deny` > `ask` > `allow`), saving an "always allow" entry (`config::permissions::persist::save_user_approval`, user scope only, through `ConfigTransaction`) | `docs/topics/permissions.md` |
| Host registration: `darkmatter-host` manifests (format 3 or 4 (`manifest::HOST_MANIFEST_FORMAT_VERSIONS`; the same seven closed fields `kind`/`format_version`/`host`/`version`/`files`/`lifecycle`/`digests`, no `functions`; `VerifiedSnapshot::format_version()` keeps the admitted one and the revision includes it); format 4 alone lets a `kind: yaml-schema` member declare `list-rendering` (`member_envelope::ListRendering`, five required fields, shape checked by the shared member admission at that format), and `registration::member_kind` then checks against the prepared `$schema` that the definition claims exactly one kind and declares `rows-property` with a list arm (lowered JSON: `properties`, `allOf`/`anyOf`/`oneOf`, local `#/$defs/` refs); loaded lists are `RegisteredList { source, kind, rendering }` in `RegisteredHostProfile::list_kinds()`, indexed per request by `RegisteredHosts::list_kind(&RegisteredSource)` (pair it with `YamlContract::registered()`, so a higher-tier definition shadows it) and `list_kind_names()`; tests `registered_list_kinds.rs`, fixtures `Bundle::with_format`; `config::registration::manifest::read` checks the integer `format_version` before the contract and refuses 1, 2, or 5 and later as `ManifestRefusal::Unsupported` → `SnapshotRefusal::unsupported_format`, `unsupported host registration format version <n>; update Darkmatter and the host tool, then republish the registration`; an expression catalog's facts companion is derived, never listed, by `manifest::companion_spelling` over `host::facts_artifact_path` (last `.yaml`/`.yml` → `.facts.json`) and must be in `digests`, which must equal members ∪ companions; the manifest is verified into a digest-checked `bundle::VerifiedSnapshot` by one `attempt` shared by `bundle::load_snapshot`/`load_snapshot_with` (whose reader seam lets tests swap bytes between reads), `from_embedded`, and `verify_read`, in the order explicit members' digests → lenient `kind` classification → derive companions → exact digest set → companion bytes, every possible companion probed first so it is a watch candidate; `VerifiedSnapshot::companions()` (`BundleCompanion { catalog, facts }`) and `members()`, companions in the revision; `bundle::admit_manifest` applies the same envelope, digest-map, and lexical member-path admission without reading members, for a publisher deciding what its previous manifest lets it retire (it alone also admits a well-formed format 2 manifest through `manifest::read_for_cleanup`; `AdmittedManifest::format_version()`); `bundle::admit_installed_manifest` is the same admission with the installed reader's confined member resolution (a `../<bundle-dir>/…` re-entry is the in-bundle member, an escape is refused), for a diagnostic that reads the members itself (`claudine doctor`); `bundle::verify_read` (the same admission and digest checks over bytes a caller already read, nothing probed, shared `attempt` with `load_snapshot_with`) plus `registration::load_verified` (the `register` loader's `profile_of`) let a diagnostic learn whether a bundle loads without a `register` entry; `LoadedRegistrations::reprepared` prepares a load's profiles again from the verified snapshots they hold, reading no manifest or member, for a second view of one release (DMLS's hover projection under `with_legacy_sharing`); `config::registration::load_manifest` classifies each member by `kind` (trigger, `yaml-schema`, `namespace-schema`, types-only library, `expression-schema`; `kind: mutation-schema` refused at `kind` with `member_envelope::MUTATION_REFUSAL`, `host-defined actions are not supported`) through the shared closed-envelope check `simplified_schema::member_envelope` (also Claudine's build check; a refused namespace, or a member refused before its kind is known, skips catalog and lifecycle preparation) and prepares it from verified bytes inside `simplified_schema::resolve::bundle::with`, then checks every `types` declaration, used or not, with `simplified_schema::resolve::check_declared_types` under the same scope (`registration::declared_types`; a namespace's before the catalog is used); `registration::namespaces::prepare_catalog` builds the `GlobalCatalog` and the lifecycle `catalog_hash` (its duplicate-name and second-`current`-extension checks read every file whose envelope parsed, a locally refused one included, and a built-in `current` member is refused only as built in); each expression catalog loads once per installed revision through `registration::load_functions` (`HostFunctionCatalog::load` + `HostFunctions::analysis_only_at` over its companion, any incomplete function refusing the host) into `HostFunctionSet { bundle_path, catalog, facts, functions }`, and `name_collisions` refuses a later case-folded canonical name or alias across one host's catalogs (an incomplete catalog's names included) (bundle-path order; another host may reuse it) with the earlier claim in `RegistrationDiagnostic::related` (`RegistrationRelated`, also carrying a catalog failure's `HostCatalogError::related()`); there is no process-wide host function cache or schema-root catalog discovery, and the selected profile's sets are entered (`HostFunctions::enter`) only for its documents (CLI `compose.rs`, DMLS `providers/dsl.rs`), an evaluated call failing `host function <name>() requires the host runtime`; every trigger identifies (no `identify` field) and must pass `admit_identifying_trigger`, except an additive one (`registration-mode: additive`, `RegisteredTrigger::is_additive`, `identifying: None`), which `load_trigger` instead refuses for a payload key `md` owns (`RegistrationReason::AdditiveOwnedKey`, `additive_owned_key`), which `RegisteredHosts::identify` never selects a host with and collects from every agreed claim as `Selected::additive` (`AdditiveMember`), and which `DarkmatterSchemas::{resolve_trigger_layers, pending_templates_for, isolated_keys_for, preparation_key}` (through `registered_parts`) layer lowest, a template resolved without the keys any higher layer declares (`additive_discards`), counted by `SchemaLayers::additive` (Claudine's `is_claudine_owned` skips them); tests `lib/tests/l1/additive_triggers.rs`; registered YAML kinds are indexed by `RegisteredHosts::yaml_kinds()` and are the lowest tier of `prepare_yaml_contract` (`select_with_registered`; `YamlContract::registered()`), used by `md schema validate` and DMLS, whose contract key folds in the installed registrations' version), `config::registration` profiles, host selection (`RegisteredHosts`, `select` → `Selected{selection, matched}`, `HostSelection::{Registered, Ambiguous, Md}`; no schema-root host discovery remains), the registered trigger layer (`config::registration::merge::check` compares every pair of matched payloads (a narrowing's descriptions and rules at the union alternative and element/list level they govern, `merge::arms`, never pooled across alternatives; direction and rule pairing share `merge::covers` over resolved alternatives; a list stays one property alternative and compares item alternatives by coverage, with list and item rules kept separate, so a mixed list never narrows separate homogeneous lists) into one checked layer or a boxed `SchemaError::HostTriggerConflict`, code `schema/conflict` (reason `host_trigger_conflict`), whose `first_name`/`second_name` `TriggerConflict::into_error` fills from the profile's matched triggers; the event sends them as `triggers: [{file, name?}, {file, name?}]` so the template names each `name (path)`; `RegisteredHostProfile::checked_layer` memoizes static results per sorted matched set, a template payload resolves whole and bypasses it; the passive `DarkmatterSchemas::registered_trace` (`md schema triggers`) runs it over the matched concrete payloads only and reports `RegisteredTrace::conflict`, which fails that command; registered payloads may be one root union, `PayloadForm::ObjectOrUnion`, merged by `merged_trigger_schema`'s `merge_around_union`: lower layers go under each arm and every higher layer (root triggers, the document) over each arm through `merge_baseline`, so higher keys and root rules (`closed`) win in every arm, and a document root union yields the cross product, host arms major; the editor sees the union through `CheckedPayload::union_arms` (pruned like `shape`): `EffectiveSchema::trigger_shapes` holds every arm's merged view (`simplified_schema::root_union_property_shape`, shared declarations as written) and `property_shape`/`declared_property_shape` narrow it to the arms the frontmatter admits (`trigger_unions`, matched by `Arc` identity); a phase projection (`simplified_schema::phase::merge_with_effective`) merges an object document into every arm of such a union and a union document's arm `k % m` into effective arm `k`; a host can also register a bundle compiled into it (`bundle::VerifiedSnapshot::from_embedded`, `registration::load_embedded`, virtual root `<host>`, `TriggerSource::Embedded` provenance, duplicate check by embedded identity plus payload digest), which Claudine's in-process selection uses through `registration::load_embedded_deferred`: the same load, except the `kind: yaml-schema` members are prepared together at the first lookup of the profile's kinds (`RegisteredHostProfile::yaml_kinds`/`list_kinds`; `RegisteredHosts` builds its kind index, `yaml_kinds`/`list_kind_names`/`list_kind`, at the first of those calls for every profile) and no member's declared types are checked until `RegisteredHostProfile::deferred_refusals()`, which is empty exactly when `load_embedded` loads the snapshot and which the host must prove empty for its compiled bytes (a kind that does not prepare panics at its first lookup); the eager and deferred paths share `registration::yaml_kind` and `declared_types`, installed bundles and `reprepared` are always eager, and `embedded_registration.rs::a_deferred_load_*` pins the parity; `report_diagnostics::schema_error_diagnostics` is the record), every refusal located before it becomes a warning (`registration/locate.rs`: the most specific file and field of a typed `SchemaError`, a reference site through `simplified_schema::yaml_documents::declaration_segments` (union arms and the writing section kept), including the declaration a file-reference failure (`Unresolved`, `NoMatch`, `RemoteUnsupported`, `BundleBoundary`, `BareNameSiblingExists`, `InvalidExample`, `TriggerSchemaReferenced`) carries as `SchemaError::reference_site()`, recorded by the resolver where it first read the reference, and the declaration that named a listed file refused for its role (`NotASchemaDocument` with `NotSchemaReason::is_role()`, `UnsupportedJsonDialect`, `ReferenceCycle`/`ReferenceDepthExceeded`, and `TriggerPayloadCycle` after `refused_trigger_file`), attached by `SchemaError::refused_at` at the two load boundaries (`resolve_reference_in_context`, `ImportEngine::resolve_namespace`); a content refusal of the target stays in that file; the locator never searches text for a reference, and one with no site is file-level, a grammar failure at `locate_carrier_definition_failure`'s token, an importer's refusal moved to the imported member with `imported by` in the message, the member and each importer shown as `name (bundle path)` when its verified text declares a valid `name` (`registration::member_label` over `simplified_schema::member_envelope::declared_name`, the one lenient label rule ordinary discovery and Claudine's build share; never for a YAML kind, namespace, or a refusal before the bundle verifies; the embedded loader carries it as `SnapshotRefusal::label`) (a reference an imported file wrote arrives wrapped in `ReferencedSchema` naming it), a non-UTF-8 member at its manifest entry; both artifact readers record a typed `host::artifact::ReasonSite` as they judge (JSON pointer segments, or the strict parser's own line and column), the lifecycle reader on each `host_profile::Refusal` and the facts reader in `analysis_only_sited`; no reason is ever read back for its site, so a new lifecycle reader refusal names its field through `Refusal::at`/`at_key`; `md` prints a run notice with a proven line, or a captured occurrence, as a log entry through `output::emit_document_entries`; `output::notice_text` words the rest and names files only), `md compose` of a foreign document (`ComposeOptions::with_selected_host`, `RegisteredHostProfile::analysis_globals`, `md_host::{shared_event_keys, execution_projection, foreign_deferred_keys}`), `dm.host.*` codes, a host's setup adding its own `register` entry (`config::init::register_manifest`, deduplicated by `config::registration::manifest_identity`; `replace_manifest_registration` for a moved manifest, matching a missing old file through `registration::manifest_location_identity`, the old-manifest match public as `registration::entry_names_location` so a diagnostic (`claudine doctor`) reports exactly the entries the writer removes; `replace_manifest_registration_existing` is the same edit for a repair that never creates the file and refuses a changed one; `replace_manifest_refusal` dry-runs that planned edit with `TargetChange::edit_refusal` before the manifest is published (a missing manifest identified by location), so a host can report an inline `register` list or root it cannot edit in place before changing anything; `init::check_referenced_permissions` judges another program's would-be text as a `permissions` reference target; Claudine publishes with `claudine::composition::registration` first), DMLS's per-document host view (`dmls/src/overlay/hosts.rs`, see [dmls.md](dmls.md)) | `docs/topics/host-registration.md` |
| Repository blast-radius report (`blast_radius/`: `report.rs` holds the serializable version 1 `BlastRadiusReport` and its `normalize` order; `mod.rs` holds `BlastRadiusOptions` (default base `ChangedBase::DefaultBranch`, depth 2, `document_roots: None` = default roots, `Some(vec![])` = none), `BlastRadiusRequest`, the fatal `BlastRadiusError` with `blast-radius/*` codes and snake_case reason enums, the `BlastRadiusProvider` trait, `blast_radius_with`, which normalizes a provider's report, and `blast_radius()` over `InProcessProvider` (Sniff discovery, `tree_hugger::blast_radius::repository_facts`, configured cache or `uncached()`, or `with_cache`/`with_observer` (the expression function's), admit-all observer by default, `change_error` maps `ChangeRequestError`, launch directory from the nearest `justfile` whose `test` recipe calls `_test_all`/`_test_local_all`); `brackets.rs::assemble` is the pure facts → `changes`/`brackets`/`coverage` mapping (full-run set, candidates merged per selector and source, seam triggers, one bracket 3 entry per consumer); `findings.rs` builds the classified `blast-radius/*` records: `entry_diagnostic` for an authored entry, `error_diagnostic`, `symbol_error_diagnostic`, `listing_invalid_diagnostic`); `symbols.rs` is the symbol index behind `get_symbols`/`find_symbol`/`get_public_symbols` (`NameQuery` (a `globset` name glob, allowlisted in `glob_implementation_guard.rs`), `FileSelection`, two separate operations on `SymbolIndex`: `refresh`, the only one that lists directories and reads sources (claim, gated walk, per-file extraction through `SymbolCache`, then one atomic scope publication; a capture refused any file publishes under a separate `restricted` scope name with the refused files' earlier rows carried over, and a canceled one publishes nothing), and `published`, which answers from the last publication alone (`SymbolCache::stored_scope`; an ungated reader only from the complete one, a gated one from the newer of both), `public_names`; `SymbolReading` (policy + published generation) chooses it: `ResolutionContext::symbol_reading`, default `AnalyzeMissing`, where `get_symbols`/`find_symbol` refresh once per request and `get_public_symbols` takes a publication verified within `ADVISORY_AGE` (one hour); forced stored-only (`published` only) under `ctx.editor`, set for a slot by `SlotSession::with_symbol_reading`; `SymbolRefresh::run(&cancel)` is the off-request `refresh` every stored-only answer queues on the memo (`RefreshOutcome::published` says whether a later answer may differ), an answer from a publication observes its roots as unhashed `Listing`s and each admitted file as `ObservationKind::Indexed` (grant-checked like a read, never re-hashed), taken with `DataRuntime::take_symbol_refreshes` (DMLS's symbol worker, [dmls.md](dmls.md#schema-slots))); the expression functions live in `markdown/compose/expression/functions/blast_radius.rs` (`blast_radius` is `SlotClass::Rejected` and a passive session defers it as `DeferralReason::RepositoryComparison`; the symbol functions read as `ReadKind::Listing`; failures are `ExpressionError::BlastRadius { code, detail }`, placed under their `blast-radius/*` code by `document_events.rs::expression_placement`; checkout and scope = `DocumentScope` (the document context's repository root, package, area; in a schema slot the **validated document's**, bound by `SlotSession` through `SlotEvaluator::with_document_scope` into `ResolutionContext::document_scope` and folded into `slots/cache.rs::resolution_key`, while a `path#name` glob and every other function keep the defining schema's context); a request-local single-flight `SymbolMemo` on `DataRuntime` keyed by checkout, selection, read authority (`ReadGate::authority`: a slot gate's run grants id + approval revision + reading context, so every slot and document of one command shares a scope's index), reading (policy and published generation), and memo generation, re-admitted and re-observed on every use; an additive registered payload whose every slot fills a `suggest(...)` list and that a pass cannot resolve (no session, passive/pins-only, a read nobody granted) layers with no suggestions (`schemas/mod.rs::additive_layer` → `PendingSchema::without_suggestions`, `simplified_schema::slots::advises_only`), counted by `SchemaLayers::withheld`; a slot defined in a file outside the request's tree (an installed host member under the home) reads from the trusted external derivation (`slots/evaluator.rs::slot_context`); tests `slots/scope_tests.rs`, `lib/tests/l1/additive_triggers.rs::an_unresolved_additive_suggestion_*`; tests `functions/blast_radius_tests.rs`, `lib/tests/l1/blast_radius_functions.rs`); `documents.rs` is the documents stage (`inspect_documents` over a `DocumentScan`: default or explicit roots, one `Capture` per scan serving changed paths from `RepositoryFacts::current_reads` and admitting every other probe and listing through the `LocalReadObserver` first, per-directory `ignore` walks so admission precedes each listing, inferred `link`/`transclusion`/`code_span` reasons, the `blast-radius` frontmatter list judged against current and base name views from uncached Tree Hugger extraction, a Rust module entry covering its separate files and `api::run` resolving through `RepositoryFacts::rust_module_routes` on each side (`Modules::{covers, qualifies}`; a `path#Name` name is in-file only), findings only through `entry_diagnostic`) and `transcluding_documents` (the reverse static `::file` closure for test reads; chain shaped like Tree Hugger's `Transclusion`); both read documents through `markdown::reference::passive` (`graph.rs`: `PassiveGraph` over a caller byte source, whole-document offsets, static local `::file` edges and links only, one node map per scan); the only resolution context is `documents.rs::checkout_context_in` (no home, no environment; `checkout_context` anchors it at the root); tests `blast_radius/documents_tests.rs` (git2 fixtures) and `graph.rs::passive_tests`; links `tree-hugger` with the Core grammar tier only; tests `lib/tests/l1/blast_radius_report.rs` (its `RecordingProvider` double counts provider calls), `lib/tests/l1/blast_radius_events.rs`, `lib/tests/l1/blast_radius_brackets.rs` (git2 workspace fixtures) | `docs/topics/blast-radius-report.md`, `tree-hugger/docs/grammar-tiers.md` |
| Permission-widening comparison for CI (`config::widening`: `compare_revisions`, `WideningInputs` from `.github/ci/permission-inputs.json`, the `permission_widening` example the trusted CI job builds from the base commit, whose `--render` mode composes `.github/ci/permission-report.md` into the pull-request comment; commits read through `sniff`'s `committed_tree_at`, never checked out; resolution reuses `load::committed_layer`/`typed_block`, so a loader change is a checker-input change) | `docs/topics/configuration.md` ("The Cloned-Repository Risk"), repo `docs/topics/ci-cd.md` ("Permission-change report") |
| Authored lists (`kind: list`, host list kinds): `markdown/lists/` — `declaration.rs` (`ListSource` pointers, `ListDeclaration::{from_document, from_parts}`, `structural_findings` collecting every raw finding in source order; `misplaced_rows_key`, the one check for a host list's rows written under `list:` (`list/invalid-type`, `list/missing`, `list/unknown` at `/list`, reason `wrong_rows_key`, both edits in the message; whole-YAML drops the definition's missing rows-property problem for it; Claudine's direct `kind: sequence` run and dry run call it too); one set of row/template/schema-carrier checks behind a `Report` callback, `&mut Err` for the live first failure; each inline `$state`/`$schema` mapping or reference, and each union arm, is parsed by `site::definition_failure` and refused at the rejected field, so whole-YAML drops the definition's generic carrier problem), `site.rs` (`resolution_site`: a resolver failure inside a schema file the declaration names is located in that file from the texts `DataRuntime::observe_schema_preparation` returns (pointer via `declaration_segments`, position only from that text), the list's reference kept as `ListError::reference()`, published by `report_diagnostics::list_record` as `related` and by Claudine's `list_error` with `SequenceSite::position`; an unfollowable reference stays at its inline site; tests `lib/tests/l1/list_declaration_sites.rs`), `policy.rs` (`RowKeyPolicy::{builtin, from_rendering}`: generated keys always reserved, execution keys left out of the `$state` view), `ids.rs` (the one dasherize/ID allocator, also Claudine's and the `dasherize` expression function's, `functions/strings.rs`), `authority.rs` (`ListAuthority` on `ResolutionContext.lists`: registered hosts for every request regardless of host selection, or the deferred `ListHosts` of `ComposeOptions::with_list_hosts` (list kinds only, loaded at the first candidate kind; Claudine's compiled registration) which take precedence (`ComposeOptions::list_authority`, `SlotSession::with_registered_hosts`), the active-source trail, `enter` → `list/cycle` before `list/runaway` at `MAX_ACTIVE_LISTS` = 8), `render.rs` (`PreparedList::prepare` once per render: enters the list, derives the list's context (`ListAuthority::source_context`: the list file admitted like a transcluded child through the request's `SourceRepositories` memo (`ComposeOptions.source_repositories`), so a list in another checkout gets `SourceDerivation::OwnRepository`, one outside every tree `TrustedExternal`; cwd = list dir, caller-file provenance cleared, same gates/budget/data runtime; `recognized_list`'s kind registry uses the same context; tests `lib/tests/l1/list_foreign_checkout.rs`), parses template strings, resolves `$state`/`$schema` through `DataRuntime::observe_schema_preparation` (slot gate + observations), then refuses a `$schema` whose resolved root is not one object (`non_object_root`: `SchemaRoot::Union`, or for a JSON Schema target a root `anyOf`/`oneOf` or non-object `type`; never the lowered `type` alone) at `/$schema` before the caller check (tests `lib/tests/l1/list_requirement_shapes.rs`); templates resolve through the active slot session inside a slot, else `ResolutionContext::slot_session` (the compose builders copy `ComposeOptions.slot_session`; hosts call `with_slot_session`), else `render::request_slot_session` (`SlotSession::for_context` of the caller's context, `ReferenceCheck` + shared observations in a dry run); `render::slot_outcome` turns a gate refusal into `ExpressionError::SlotReadRefused` (`report_diagnostics::expression_code` gives it `host::refusal_code`) and a dry run's unresolved template into `Unavailable`, never `list/malformed`, `schema/cycle`, `schema/malformed`, `schema/missing-file`, `schema/unknown` (tests `lib/tests/l1/list_schema_slots.rs`); `render`/`render_recovering` over a `ListCaller` (caller lookup, isolated keys, document); `RowLookup` gives globals/locals/namespaces precedence, then row fields and not-yet-filled template keys, then the caller); while `lists.is_rendering()` `evaluate_function::admit_list_call` refuses `SlotClass::Rejected` calls before arguments; `ListFailure::Expression` keeps deferral, editor-pending, slot-refusal, and iteration-limit errors in their own channel, bare (`render::channel_outcome` unwraps any callback wrapper, so consumers match the top-level variant; tests `lists/tests.rs::a_callback_wrapped_*`). A running `buffers::guarded` guard now also judges every schema-file candidate before `select.rs` probes it. `load_data` (`data/load.rs::recognized_list`/`render_list`, after the parse memo, never the bind memo) renders a local YAML `kind: list` or a registered list kind `select_with_registered` gives to its registered definition, deciding over every tier on every path (slot and editor reads too): `discover_kinds` builds the list context's `KindRegistry` under `gate_schema_reads` (a refused definition refuses the read), cached per scope as `authority::KindDiscovery` with its observations (root listings, absent roots included, definition files hashed, import probes), which every consulting read replays into the read set and the editor's watches; the evaluator lends it the caller's lookup through `functions::call_function_with_caller` (only `load_data` reads it), isolated keys come lazily from `ComposeOptions.list_isolated_keys` (`IsolatedKeys`), a failure is `ExpressionError::List(ListLoadError)` (projected by `report_diagnostics::list_record`; `ListError::find_in` sees through it), and `LoadOrigin`/`ContractMismatch` carry `list: Option<Arc<RenderedList>>` so `locate::rendered_source_path` places `as` and destination failures in the list source. Whole-YAML validation: `prepare_yaml_contract` records `YamlContract::list_kind()` (built-in when the shipped `LIST_SCHEMA_PATH` definition is selected, `Registered` only through `registered()` + `RegisteredHosts::list_kind`), and `YamlContract::validate` adds `structural_findings` over the original values as `YamlValidation::list_findings` (located by `list_finding_range`/`list_finding_position`: a refused key's key, a missing value's parent mapping, else the value), drops a generic problem whose subject pointers all carry a finding (but drops instead a `Reserved` finding at a pointer a schema `RemovedKey` problem names, so a retired key keeps its replacement hint), and marks the report invalid; `md schema validate` appends them to `problems` with native `dm.list.*` codes and native detail, DMLS publishes each under its classified code with the finished event in `data.user_event` (`diagnostics/yaml_document.rs::list_diagnostics`); tests `lib/tests/l1/list_yaml_validation.rs`. Editor typing: `shape.rs` (`rows_shape`/`row_shape`, declaration-only and conservative: fixed generated/`name` types, template, execution, and inline `$state` keys `unknown` and optional, closed only for a closed inline `$state` arm, one alternative per root-union arm; `ListFacts` = erased call → rows `Shape`), consumed by `DeclaredTypes::with_list_facts` (`call_check.rs::expression_type` uses a fact only for an uncontracted call, before the observed-value call shape; an explicit `as` wins) and `ComposeOptions::with_list_facts` (threaded into `call_precheck::check_document`, not an identity input). Under an editor observation (`ctx.editor`) `load_data` never renders a recognized list: it stops with `PendingReason::ListRows` after `editor_reads::note_list_rows`, and the evaluator records `CallValues::list_rows` (→ `ObservedCall::list_rows`) only for a literal file with no or `null` contract (`expression/mod.rs::declaration_typed_call`); the observation uses the session's `list_authority()`; tests `lib/tests/l1/list_row_shapes.rs`, `slots/observe_tests.rs::a_list_read_is_typed_by_its_declaration_and_never_rendered` | `darkmatter/docs/topics/list-documents.md` (authoring, rendering, failures, host kinds), `darkmatter/docs/topics/loading-data.md` (the call, `as`, error table, editor typing) |
| Log entries (`DiagnosticEntry`) and error block conventions | [errors.md](errors.md) |
| `md clean`/DMLS formatting rules and frontmatter repair | [cleanup.md](cleanup.md) |
| Document comparison | [comparison.md](comparison.md) |
| Module layout | [structure.md](structure.md) |
| Parser details | [pulldown-cmark.md](pulldown-cmark.md) |
| Frontmatter ecosystem comparison | [frontmatter-crates.md](frontmatter-crates.md) |

Load only the topic needed for the task. For the SimplifiedSchema language
itself (grammar, named types, conversion, `SimplifiedSchema`/`Prepared`
validation, layering), load the `simplified-schema` skill
([SKILL.md](../simplified-schema/SKILL.md)). For render-tree implementation work,
also load the `renderable` skill; for terminal components, load
`biscuit-terminal`; for file-reference or JSON/YAML/TOML conversion work, load
`biscuit-file`.

The installed format 4 Markdown sequence descriptor is consumed in DMLS
`overlay/sequence_states.rs`. Markdown uses `HostView` and the slot worker,
and a whole YAML dispatch uses the installed descriptor during contract
preparation. `SlotSession::observe_local_documents` applies the editor
read gate and budget and records source/probe dependencies. Diagnose the
observed token in its source buffer and relate it to the referring key.
Read the source again through the worker whenever either revision changes.
Literal row sources retain observation through offsets and `map`, `name`, or
`template` operators. A template changes only the name: inspect the other row
keys without evaluating its expression, and keep that computed name unavailable.

## Composition authority

`ComposeRequest` is the request authority: `ComposeOptions` (remote
configuration, cache root and policy, compose identity, baseline/meta-schema
controls, rendering options) plus the one required `FileResolutionContext`
built from a `RequestSnapshot`. A source-derived file reference must resolve
against a context derived from that one. User-facing docs:
`darkmatter/docs/topics/compose-requests.md` (API, builder, Mermaid),
`topics/file-referencing.md` (forms and tree rule), and
`errors/file-reference-failures.md` (the `failure:` row and data field), and
`errors/composition-problems.md` (stopping rules, authored positions).

The root compose pipeline is ordered: the passive call check (a proven-bad
call in any branch rejects the document before anything runs); frontmatter
interpolation pass 1;
schema validation and coercion; frontmatter shell expansion; frontmatter
interpolation pass 2; literal replacement; conditional page blocks and
`::map`/`::filter` regions (one structural traversal, callbacks finish before
body stages); body interpolation; shell directives and blocks; link resolution; concurrent
transclusion; inline cleanup and optional reflow; root-only link
normalization. Keep this order stable. One interleaving: a body read-side call
(`remote::calls_read_side_function`) after the first command site is left in
`BodyProvenance::pending` and evaluated by the shell stages once no unrun
command precedes it (see compose.md "Reads after a command"). Whole-value `{{ ... }}` and `$(...)`
values are executable state: they must resolve or fail, never leak as literal
syntax. Demand-driven context capture must observe only referenced `ctx.*`
groups.

Every entry point that resolves file references takes a `ComposeRequest`
(`ComposeRequest::prepare(options, &RequestSnapshot)` or
`ComposeRequest::with_context`). The context is required, never `Option`;
only binaries call `RequestSnapshot::from_process()`, and magic roots enter
only through `RequestSnapshot::with_magic_root*`. `match()`, `find_files()`,
and `::file-links <glob>` are `GlobReference`s judged or listed in the
document's (or the caller's origin) context, never the process directory.
Read [requests.md](requests.md) before touching a request, a context view,
a validator's context, or a glob consumer.

A host that calls one document from another (Claudine's sequence tasks,
`proxy`, `prep`) hands the caller's state in through
`ComposeOptions::with_inherited_frontmatter(values, ValueSources)`: it merges
beneath the child's own frontmatter through `util::merge_underlay`, the same
child-first merge transclusion uses, so a host never merges a parent itself.
The host filters isolated keys before the call (the sender's set, e.g.
`ComposeReport::isolated_keys()`); an inherited string keeps its supplier's
file context, and `ComposeReport::value_winners()` names who supplied each
value (`SourceTier::Inherited`). Details in [compose.md](compose.md); the
shared rule is `darkmatter/docs/topics/frontmatter-recursion.md`.

`::map` and `::filter` share one executor (`compose/collection_blocks/`); read
the "Map and filter" section of [compose.md](compose.md) before touching it.

Read [compose.md](compose.md) before changing a stage, expression function,
context property, cache key, transclusion directive, or file-resolution path.

## Schema authority

Darkmatter uses the SimplifiedSchema language (the `simplified-schema` crate),
compiled to Draft 2020-12 JSON Schema.
`DarkmatterSchemas` owns baseline merging and validator caching. The standalone
classifier is `parse_standalone_schema_document`; it recognizes an informal
`$schema` document (optional `types`, `description`, `categories`), a `kind: schema`
document with `$schema` and/or `types`, or a `kind: yaml-schema` (a YAML
document kind, never a `$schema` target or import source: `SelectedByKind`),
and admits each against the library's compiled envelope definitions. The two
callable catalogs (`kind: expression-schema`, `kind: mutation-schema`;
`StandaloneSchemaEnvelope::is_callable_catalog`) are admitted strictly, are
never a `$schema` target, import source, or `schema_files.rs` resolution
(`NotSchemaReason::CallableCatalog`), and report callable failures as
`SchemaError::CallableCatalog { path, message, span, related, fault }` (`fault` the `CatalogFault` rule token and callable name its event sends; code
`schema/invalid-type`) from the one Darkmatter catalog reader that
registration, `md schema validate`, and DMLS share (`library-surfaces.md`). A `$schema` target must export
`$schema` (YAML) or be a JSON object declaring Draft 2020-12; anything else is
`NotASchemaDocument`/`UnsupportedJsonDialect`/`InvalidJsonSchema`, while a
`types`-only file still serves `Name@file` imports. A loader refusal of a
trigger file (`NotSchemaReason::TriggerEnvelope`) is reported as
`TriggerSchemaReferenced`/`TriggerPayloadCycle`
(`triggers::assemble::refused_trigger_file` returns the path and the
declaration site; pass the site on, `trigger_schema_referenced(path, site)`).
A whole `.yaml`/`.yml` document is validated by
`DarkmatterSchemas::validate_yaml_document` (claimed `kind` > root `$schema` >
none, no baseline or triggers) over a per-context `KindRegistry`; read
[schema.md](schema.md#whole-yaml-documents) first.
DMLS routes the four configuration paths (`.darkmatter.yaml`,
`.claudine/config.yaml` under the captured home or repo root, by
`PathIdentity`) before that selection: `dmls/src/config_contracts.rs`
resolves the scope type (`config::schema::resolve_host_config_type`; Claudine's
schema is `include_str!`'d, never the claudine crate) and
`DarkmatterSchemas::prepare_configuration_contract` makes a
`Route::Configuration` contract whose `kind`/`$schema` are data.
Ownership: the `simplified-schema` crate owns all six shipped definitions
(`simplified-schema/schemas/{schema,yaml-schema,schema-trigger,namespace-schema,expression-schema,mutation-schema}.yaml`),
envelope admission, triggers (`simplified_schema::triggers`), schema roots
(`roots`), `EmbeddedSchemaBundle` (`embedded`), and the YAML loader,
`KindRegistry`, selection, and kind checks (`yaml_documents`); edit those
there (load the `simplified-schema` skill). Darkmatter supplies its
`ShippedSources` and prepared shipped definitions (`schemas::kind_host()`,
`shipped_sources()`), adapts the selected schema into an `EffectiveSchema`
and `ValidationReport` (`YamlContract`, `YamlValidation`, `Route`), and
re-exports nothing it moved. A registry is built per call (or once per folder/worker and
passed with `with_kind_registry`); it never fails as a whole, and a
duplicate, reserved, or broken claim is a `KindSelection` error only for a
document whose `kind` it could affect. A YAML file is never Markdown: a
fenced `---`…`---` file is two documents and fails to load.

Schema key findings: a `ValidationProblem` may carry `hint` (a removed
key's replacement or an unknown key's did-you-mean); `ValidationReport::key_advice`
holds `parameters/unknown` advice, located like problems and never part
of the verdict. `EffectiveSchema` supplies Simplified Schema the authored
object for spelling advice and the effective value for validation.
Compose reports advice as a warning
(`ComposeWarning::schema_key_advice`, subject `WarningSubject::SchemaKey`,
record from `report_diagnostics::key_advice_diagnostic`); DMLS chains it
after `problems` in `diagnostics/frontmatter.rs` and appends the hint to the
message (`problem_message`); `md schema validate` writes `hint` and a
`hint:` row. `md clean`'s suggestion uses `simplified_schema::validation::suggest`.
The `parameters/*` user event never carries that `hint`: the problem's typed
evidence (`ValidationEvidence::NearMissKey`, a removed key's replacement)
reaches `detail.suggestions` / `detail.replacement`, and the template writes
the sentence.

Important contracts:

- A missing key and `null` are the same value. `required` means only "the
  key is written" (or a default supplies it); null admission never cancels
  it, and a written `null` is then judged by the type. A `default(...)` fills
  a missing or `null` value, required or not, in the composed copy only:
  `data_copy` withdraws applied defaults so `md set` never writes one, and
  composition never synthesizes `null` keys for declared but unwritten
  properties. One shared presence calculation decides this for every
  consumer; see [schema.md](schema.md#composition-and-validation).
- `alphanumeric` options are type identity (canonical, never merged or
  widened); `shell` is a passive `darkmatter-shell` format, never parsed or
  run. See [schema.md](schema.md#core-types-unknown-null-alphanumeric-shell).
- Validation keeps source positions, origin information, typed problem codes,
  pending values, and file-reference diagnostics.
  `FileReferenceDiagnostic::resolution_failure()` gives the biscuit-file
  class; the diagnostic is re-derived in the validator's own request context.
- Eager `file(eager)` values may normalize only on successful composition;
  validation-only APIs remain read-only.
- `literal(value)` preserves YAML scalar typing and lowers to JSON Schema
  `const`; quoted and native YAML forms are observably different.
- `expression`, `yaml`, and `json` are passive content formats. They parse or
  coerce but never execute.
- One coercion engine (`simplified_schema::coercion`) converts frontmatter and binds function arguments; numbers enter only through `simplified_schema::numeric` as exact
  `f64`s. See [schema.md](schema.md#conversion-engine) and
  [expressions.md](expressions.md).
- The SimplifiedSchema language lives in the `simplified-schema` crate (no
  Markdown dependency): the AST and grammar (`simplified_schema::simplified`,
  `SchemaRoot` is the parsed `$schema` enum), resolution, conversion,
  validators, formats, `SchemaError`, `ValidationProblem`, the numeric model,
  `coercion`, `MappingOrders`, and the expression syntax. Import those from
  `simplified_schema` (every consumer crate depends on it directly);
  `darkmatter::markdown::schemas` no longer re-exports them. Darkmatter keeps
  only `markdown::{span, literal_token}` and the expression items its
  composition API names (`compose::expression::{Expr, Lexer, parse, …}`).
  Edit the language in `simplified-schema/lib/src/`. What stays in Darkmatter:
  `DarkmatterSchemas`/`EffectiveSchema`, the baseline, trigger layering into
  the effective schema, the YAML adapter (`schemas::yaml_documents`:
  `YamlContract`, `YamlValidation`, `kind_host`, `shipped_kind_registry`), the
  shipped catalog (`embedded::SHIPPED_SOURCES`, which `schemas::resolve` and
  the `schemas::triggers::{scan, scan_with_embedded, scan_with_source,
  prepare_trigger_bundle}` wrappers pass to the library so
  `Name@darkmatter:<stem>` resolves), pending classification
  (`coerce::nested_templates`), `ProblemPositions`, and completion over an
  `EffectiveSchema`. Work counters for moved code (including
  `TriggerDiscovery`, `PayloadMergeCheck`, `PayloadCompileCheck`,
  `YamlKindCheck`) are recorded by the library and folded into
  `darkmatter::work_counters::snapshot()`/`threads()`.
- The library's standalone object is `simplified_schema::SimplifiedSchema`
  (content and file factories, strict/soft validation, atomic layering, type
  queries, export; `simplified-schema/docs/topics/schema-object.md`).
  Darkmatter's own validation entry points do not route through it: the
  effective schema merges the already lowered baseline, trigger, and
  document layers with the same `merge_baseline` the object's `layer_under`
  uses (memoized by `Arc` identity), and
  `darkmatter/lib/tests/l1/effective_schema_layering.rs` pins the two
  equal.
  `compose::repository_scope_catalog` re-exports the library's projection,
  the same one its raw-path factories capture with: edit it there.
- `type-definition` and `schema` meta-types delegate to the same passive
  parsers used by authoring and DMLS.
- Trigger matching is schema-based and passive. A schema-trigger document is a
  kinded document and must retain its root `kind` declaration.
- Triggers and bare-name `$schema` lookup use the five schema roots of the
  **document's** context (`simplified_schema::roots::SchemaRoots::for_document`):
  `SCHEMAS_DIR` (the folder itself, from `ctx.env()`), package, package area,
  `base_dir()`, `~/schemas`. Never walk ancestors or read the process
  environment for them. Every bare-name consumer (`$schema`, `Name@file`,
  `example(file)`, trigger payloads) selects through
  `simplified_schema::resolve::select_schema_file`; never add another copy.
  Root lookup never depends on triggers: `DarkmatterSchemas` takes its roots
  from the installed trigger registry or, without one,
  `with_schema_root_lookup()`; `prepare_schemas`, `md clean`, and
  `md schema validate` install it for a repository document whenever
  triggers are off (the reference/graph commands, `--disable schema-triggers`).
  Whether to search the roots at all (trigger discovery and bare lookup) is
  decided from the **source document's** context
  (`options.source_file_resolution_context().repository_root()`, the context
  `DarkmatterSchemas` is built with), never from the enclosing request: a
  `~`-opened child or link target outside Git refuses bare names and gets no
  root triggers even under a repository parent, while one whose nearest
  `.git` (directory or file, so a checkout nested in the launch tree too) is
  a second Git checkout searches that checkout's roots (its context was
  derived there at admission, `SourceDerivation::OwnRepository`) and never
  the launch checkout's.
  DMLS keeps its own workspace-boundary rule. `$path` patterns are `GlobReference`s; see
  [schema.md](schema.md#schema-roots-and-path-triggers).
- The runtime baseline is compiled in with its imports (Content Policy's
  `EDITOR_SCHEMA` types `content_policy`) and is the default for compose,
  `md schema validate`, and DMLS; see [schema.md](schema.md#runtime-baseline).
  Its prepared form (catalog, baseline, `darkmatter:` named types, kind
  definitions, function and effects catalogs) loads from the checked-in
  `lib/generated/shipped.json` (`markdown::schemas::shipped`; each payload
  member is a section decoded on first read, so `md compose` decodes only
  the catalog and baseline; a refused artifact or section falls back per item
  to text; `Registry::check_all` forces every section; wire version 2,
  `shipped::PREPARATION_REVISION` 6, compact `PropertyAtom` fields). A host's trigger
  bundle can carry prepared payloads (`EmbeddedSchemaBundle::with_prepared`,
  `simplified_schema::triggers::prepared`): served after filename selection, only when the
  bundle's name and every file's text match, skipping the payload
  merge/compile checks (`Work::PayloadMergeCheck`/`PayloadCompileCheck`). After editing `darkmatter/registration/`
  or the code that prepares it, run `just shipped-schemas` from the root
  (bump `shipped::PREPARATION_REVISION` for code-only changes). That runs
  `scripts/shipped_schemas.py`, which regenerates Simplified Schema's,
  Darkmatter's, and Claudine's artifacts together (Claudine's is prepared
  over this one, so it goes stale too) and replaces none unless all three
  generate and each generator accepts its candidate over the lower
  candidates published with it. Another package's file whose behavior changes a higher
  artifact's bytes (a source text, or code that parses, lowers, encodes, or
  digests it, such as `simplified-schema`'s `validate.rs` or biscuit-hash's
  xxHash) must be spelled in that owner's `shipped_artifact_is_fresh` and
  listed in its `source-inputs`, for Darkmatter and Claudine alike.

- Validators are cached by typed identity: an effective schema is keyed by
  the `LayeredIdentity` of its ordered layers (baseline, triggers, document,
  then any phase projection), built from digests the shipped artifacts store
  (`BaselineRecord`/`PayloadRecord::digest`), so the merged schema is never
  serialized for its key; untracked transforms take the canonical route. A
  new post-merge transformation must extend the identity or fall back to it,
  and a change to what a merge or projection produces bumps
  `MERGE_ALGORITHM_REVISION`/`PROJECTION_REVISION` in `simplified-schema`;
  see [schema.md](schema.md) ("Validator identities").

Read [schema.md](schema.md) for imports, recursive named types (`$defs`,
`TypeExpr::Ref`), unions, pattern dictionaries, suggestions, triggers, and
DMLS schema behavior.

Darkmatter's six globals are one `kind: namespace-schema` file each in
`darkmatter/registration/` (what Darkmatter ships, compiled in);
`darkmatter/schemas/` holds only this repository's own triggers. The built-in
baseline is the resolved `fm`. A hand-written aggregate catalog acts
as globals only when registered explicitly; a document `$schema` naming one
just gets its entries as optional properties; see
[schema.md](schema.md#authored-global-catalog).

## Remote and cache safety

HTTP(S) composition covers `::file`, `::code`, and read-side expression
arguments where a remote runtime is present; rendered links are never fetched,
and frontmatter interpolation and `$()` fail loudly on a URL. Reads are
deny-all until `--allow host=HOST` or a configured `network: allow`; only transport artifacts (raw HTTP bodies) may
persist under a cache root; `Cache-Control` outranks every freshness flag;
host policy is checked before the cache is read. Read
[remote-cache.md](remote-cache.md) before changing any of this.

## Rendering authority

All public Markdown rendering folds through the render tree. Darkmatter builds
one context-aware `renderable::Document`, then performs one target fold.
Component policy is lowered during construction; do not add a post-fold HTML or
terminal decoration pass.

`DarkmatterPage` is only a viewport/page-frame assembler and never inspects or
mutates component content. Browser tests are headless (no window activation or
host input) and assert DOM, computed style, accessibility state, or geometry;
browser HTML and CSS come from the same lowered values, never string repair.

Read [rendering.md](rendering.md) before changing style precedence, code-block
themes, disclosure blocks, browser safety, or the render-tree fold.

## CLI orientation

The binary is `md`: `render`, `compose`, `clean`, `toc`, `delta`, `schema
validate|detect|about|triggers`, `hash`, `get|set|rm` (frontmatter), `edit`,
`code-block`, `graph`, `validate refs`, and `init` (configuration setup; see
[cli.md](cli.md#md-init)). Users' contract:
`docs/cli/output-and-width.md` and `docs/cli/data-contracts.md`.

Checks are relaxed or tightened only through three verbs: `--allow <id|all>`
(a recovery, or `host=HOST`), `--deny <id|all>` (make diagnostics blocking),
and `--disable <id>` (stop a feature; no `all`). `cli/src/args/policy.rs` is
the one registry of identifiers, commands, and help; on `md compose`,
`--deny` lowers to the library's `compose::policy::BlockingPolicy`. The legacy per-flag spellings are
usage errors (`main.rs::REMOVED_FLAGS`); see `docs/cli/policy.md`. The
pipeline's call precheck consults the policy per document, before its
expressions run (`MarkdownError::BlockedDiagnostics`; a child's is fatal,
never a tolerated transclusion failure); the pre-flight walk's warnings
(a skipped child's invalid trigger) are judged before any command is
approved: by `compose_preflight_approvals*` (`pipeline::stop_if_warnings_blocked`,
before policy files or the handler) and by `validate_pre_approved` before
membership, at the root and `as_markdown` gates; a runtime warning is checked by
`pipeline::stop_if_blocked` before each body stage, after transclusion
`when=` preparation, between `::shell` commands, and before frontmatter
shell expansion, and within a stage before each further expression
(`pipeline::blocking_guard` through the rewriters' `BeforeEval`, for body
and frontmatter interpolation and directive targets) or condition
(`pipeline::ReportWatch`, for `::block` and `when=`), judging only what is
new since the last check (undeclared reads only once state and schema are
final, through `unknown_identifiers::pending_warnings`; never in discovery
passes); a nested `as_markdown` child's stop is restored on the caller
(`NestedComposeSlot::take_blocked`), even when `||` absorbed the call;
the last stages' warnings are checked by the CLI before writing. A new coded warning adds its
code to `COMPOSE_DIAGNOSTIC_CODES`; a new recovery adds a registry entry
naming the codes it governs. The reference check (`compose.rs::check_references`, shared by the
direct and lifecycle routes, and like the combined report's entry points taking
`compose/initialized.rs::Initialized`, the one post-`initialize` request: `after_initialize`
installs the stack's `set` values as data once, at the start of the lifecycle host's
preparation; `initialized_state_guard.rs` keeps the host off its bootstrap request) lets a `missing-*` allowance recover an issue
only when `ReferenceIssue::is_missing_target` (failure class `NoMatch`) holds;
an invalid, unreadable, or malformed link, image, or inclusion target always
refuses, whatever the kind's allowance. In the library, every walk that
resolves an inclusion ahead of or inside composition (pre-flight body and
`prologue`/`epilogue` lookups, the engine's body and section lookups, and its
repeated-copy check `scoped_resolution`) decides whether an unresolved target
is removed through the one `transclusion::skips_unresolved(options, markdown,
&err)`: any failure when the writing document tolerates invalid references
(request `ignore_invalid_references`, else its own frontmatter
`ignore_invalid`, else the context's `IGNORE_INVALID`), else only an absence
(`NoMatch`) under the missing-transclusion recovery; never add a walker that
resolves an inclusion without it. A repeated copy pre-flight did not discover
and composition does not remove fails with its own resolution error, as the
written directive does. The CLI reference check does not read
`ignore_invalid`: an absent or invalid inclusion target still needs its
`--allow` or refuses there.

A finding carries a non-serialized identity (`findings/identity.rs`:
`FindingKey` = occurrence (document, `Slot` (`Authored`/`Inserted` offset,
`Section(SectionKey)` for a supplied or unplaced `prologue`/`epilogue`,
`Line`, `Unplaced`), enclosing inclusion slots, ordinal) plus a typed
`Cause`), set where the traversal meets the construct: the graph's
`ReferenceTrailStep` (`authored_offset`, `section`) for a reference issue
(`reference_issue_diagnostics`), composition's `RecoveredInclusion` (site,
`section`, `supplied_slot`, enclosing steps) for a recovered inclusion's
warning (`warning_diagnostics`). `FindingKey::for_reference` canonicalizes
local absolute source paths in occurrences and enclosing slots so traversals
agree through symbolic links. The standalone `FindingKey::of_reference` uses
supplied paths without filesystem reads. A supplied section is the including
document's section slot even when the warning displays the supplier's
proven position (`InclusionSite::supplied_slot`). A failed child hands its
kept warnings (`PipelineRuntime::clone_for_included_child` /
`adopt_failed_warnings`) and the ones its policy stop carries
(`MarkdownError::place_carried_warnings`) the same enclosing step a
successful child's get, so a failed run's report merges them too. Batch projections number the ordinal
(`number_occurrences`), so the k-th occurrence of one key from the check
pairs with the k-th from composition. `Diagnostic::identity` is not part of
equality; `FindingSink::push` merges by key when both sides carry one
(fill-don't-replace: a missing hint, location, notes, or details is filled,
never replaced), else by rendered equality. Every classified reference record a projection
returns carries an identity (`error_diagnostics` and
`Diagnostic::identified_by_reference` give a located one
`FindingKey::of_reference`; `inclusion_target_sites.rs` guards it). Every `md` report route goes through a sink:
`ReportSink` holds one (`number_rendered` keys unidentified rows per batch),
the success and failure routes drop a warning the reference report holds with
`compose.rs::drop_held_by_references`, and the combined report pushes with
`push_all`. Never add a matcher beside the sink; give the producer's record
its identity instead. Tests: `lib/tests/l1/findings.rs` (sink),
`inclusion_target_sites.rs`, `cli/tests/l1/finding_identity_matrix.rs`.

Every other command leaf goes through `cli/src/output/command.rs::CommandRun`:
`CommandRun::begin` (target, `--width`, default width, `DataShape`), build a
`CommandValue` (`markdown::output::command`: the data struct, a `Document` for
the generic folds, optional terminal, Markdown, and HTML overrides), then
`run.finish(result)`; a leaf working on one document calls
`run.set_document` so a failure with no file of its own still names it. A handler returns `Completed::success` or
`Completed::failure` (a report that is the deliverable), or `Err` (no result),
which `finish` turns into a payload for a data output and leaves to `main` for a
formatted one. `DataShape` adds the run status: `Typed` always, `Object` only
when a run needs it, `Bare` as `{ outcome, diagnostics, value }` for a value whose
fields are the user's (`md get`, `md schema detect`). `md clean`'s own
`diagnostics` keep their meaning, so its run-level ones are `run_diagnostics`. A
document command calls `.exact_markdown()` and `commands/render.rs::document_value`,
keeping its text's bytes and page-rendering everything else. An override reads
only the `OutputOptions` it is given (`Terminal::from_output_options`), never the
host: it also serves `plain`. A component that paints regardless of its terminal
(`DeltaReport`, a status block) needs `strip_escape_codes` when
`terminal_profile.degrades_to_plain()`, and `output::stderr_text` on stderr.
A new leaf adds a row to `args/output.rs::COMMAND_LEAVES`, a schema file under
`cli/schemas/output/`, and conformance tests in `cli/tests/l1/output_commands.rs`
that spell the schema path inside each `#[test]`;
`every_leaf_has_a_schema_file_and_a_conformance_test` fails otherwise. A schema's
named types are closed, unlike its root object, so a type must list every field.
The output schema's diagnostic type covers classified events and routine
records. `Diagnostic::trail` is the stored iteration and inclusion context.
With a captured event, serialization uses its ordered `trail`, including
on `md validate refs` and `md graph --validate`.
`reference_issue_legacy_diagnostic` retains its internal fields and reuses
the same occurrence and resolver evidence as compose. Legacy projections
of `iteration_path` and `included_via` apply only to records without a
captured occurrence. `with_trail` puts a host's frames
outside the ones a record already has. `DocumentEnvelope.read_set` is always an
array; `ReportSink::reads_from(&DataRuntime)` reads the command's runtime when
the envelope is written, so every exit carries it without per-path pushes.
A schema root is an object: a scalar result is judged under `value`.

Link titles are JSON5 objects or plain text (`docs/topics/hyperlinking.md`); a
leftover `key=value` title is plain text with a warning until `md clean`
migrates it (`cleanup::link_titles`, see [cleanup.md](cleanup.md)). Image titles
keep their own syntax (`render/image_ref.rs`). Titles
(`link/malformed`, `link/deprecated`) are
interpreted only by
`renderable::output::link_metadata::parse_link_title`, which reports a neutral
notice; `compose::policy::link_title_code` gives its code. `Link` stores the notice
(`title_notice`) and never prints. Composition reports them from
`compose::link_title_warnings`, keyed by the link's authored start: once before
anything runs (so a failed run keeps them and `--deny` stops first) and once
after the inline stages (a link a stage wrote). `md render`, which does not
compose, reads `Markdown::link_title_warnings` before cleanup and names the
same codes through `RENDER_DIAGNOSTIC_CODES`.

When a reference stop has company, `md compose` prints a combined
`FindingReport` instead (`cli/src/commands/compose/combined.rs`): after a
`ReferenceCheck::Refused` (`after_refusal`), a pre-flight inclusion stop
(`after_inclusion_stop`), or a call/schema `Err` from the check itself
(`after_check_failure`, retried with `ComposeOptions::without_call_check`), it
runs one passive dry-run composition for the call, schema, and empty-body
checks, and uses the combined report only when one of them contributes a
finding or a not-checked row (a passive composition failing for another
reason, such as `{{ 3 / 0 }}`, leaves the empty body not checked); otherwise
the reference report prints unchanged. Every stop lists the reference
report's reported warnings (`is_reported_warning`) beside its refusals, in
report order; `after_inclusion_stop` takes `warnings_delivered` because a
data output already holds the passed check's own (`sink.references`).
Validated reference occurrences enter through `Collector::references`.
Additional checks enter through `Collector::push_all` or `not_checked`,
which mark the report as contributed.
The reference gate returns the selected issue alongside its report. A combined
report retains the stopping check's attachment separately from row order. The
lifecycle host suppresses repeat delivery by shared capture identity, so a
cleanup action can publish a distinct failure with identical prose.
A body that composes empty adds `body/empty` (`empty_body_warning`).
Both structural traversals prove complete exclusion only when every
top-level region was excluded and no other authored body text remains.
`ComposeWarning::from_finding` delegates terminal details to the same finding
the data report uses. `md compose` and `md render` show warnings as log
entries (`DiagnosticEntry`, see `errors.md`) built from
`report_diagnostics::warning_diagnostics`; Claudine's real and dry document
commands reuse those records through `composition::report_diagnostics`.
`terminal_markup` (location via `finding_details`, plus the hint) remains a
legacy caller API. Text-only and legacy warnings keep their prepared terminal
message.
`EmptyBodyCause::classify_composed` uses that document-local proof and the
section evidence from `ComposeReport`. Prospective checks distinguish unread
transclusions from known exclusions. A generic rendered-empty hint suggests
adding body or section text because this cause carries no narrower evidence.
In a passive dry run the schema never judges a value the session deferred
(`schema_validation.rs`, `PassiveSession::deferred_value`), and sets aside a
problem with a top-level value a host declared written at launch
(`PassiveSession::defer_written`, `written_value`; a top-level name or member
path such as `seq.outputs`), recording a `DeferredConstruct::SchemaCheck`
deferral. A read is deferred by what it selects, never by its spelling:
the evaluator's `select_node` (`expression/mod.rs`) builds the selected
path of every `Variable`/`MemberAccess`/`Index`/`Paren` chain, computed keys
resolved (`seq['out' + 'puts']` selects `seq.outputs`), and checks it with
`passive::check_selected`, the same `check_value` rule `check_read` applies
to a dotted variable; `caller_file_selection` does the same for a caller
file argument. An explicit `fm.<name>` read whose bare `<name>` resolves to
a host global (`reads_shadowed_property`) is the document's property, not
the written global member. Never add a deferral check keyed on a node's
syntactic shape. A file a host declares written
(`PassiveSession::declare_initializer_write(path, InitializerChange, reason)`,
`defer_created` for `CreatesIfAbsent`; `declare_unresolved_write(WritePattern)`
for a destination the host cannot resolve; from `lifecycle::created_files` +
`CreatedFile::target`/`target_as`/`pattern`, which drop a target outside the
mutation root) is matched by identity (`passive.rs::created`:
nearest existing ancestor's `FileIdentity` plus the remaining names, folded
to lowercase only where the volume opens a case-swapped ancestor name), a
pattern by text. The write kinds come from each
`EffectDescriptor::file_change` (`lifecycle::file_change`; never list verbs
by hand): `InitializerChange::{CreatesIfAbsent, CreatesOrAppends,
ChangesExisting}` (the frontmatter verbs rewrite an existing file and create
none), and two declarations of one destination or one pattern `combine`.
Readers ask one rule: `initializer_changes(path)` for
content (absent and may be created, or existing and appended or
frontmatter-rewritten → `ChangedAtLaunch`; `ensure_file` leaves an existing
file alone),
`created_among(probed_paths)` for a miss (`transclusion::created_before_read`
in the engine and pre-flight collect, `reference/validate.rs`,
`expression/functions/fs.rs::created_before_read` for `file_exists`/
frontmatter readers and `load_data`; an existing file always exists), and
`changes_listing` for `find_files` and `::file-links`
(`file_links::changes_at_launch`); `::toc-linking` asks
`toc_linking::changed_at_launch` (engine, graph, and pre-flight collect); a hit is checked in the engine,
`transclusion::changed_before_read` (pre-flight collect), the graph's
`load_inclusion`, `load_markdown`, `load_data`, and `validate_schema`'s
`observed.read`/`searched` schema files. Deferrals record
`CreatedAtLaunch`/`ChangedAtLaunch`. Tests: `lib/tests/l1/lifecycle_created_files.rs`. Tests: `lib/tests/l1/passive_compose.rs::a_written_member_*`,
`a_collection_callback_reads_*`.
The collection traversal (`collection_blocks/engine.rs`) turns an
unavailable gate, source, callback, or option into `Halt::Unavailable`,
never `expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/unknown`: `collection()` rewinds the
`ExpansionWriter` to its mark, records one `DeferredConstruct::Collection`
(`authored` = region text) and copies the region with `copy_inert`, whose
runs `inline/collection_blocks.rs` adds to `body.data` so later stages read
it as data; a page block's unavailable gate there is a `BlockCondition`
whose body is still expanded. A transclusion `when=` that is unavailable
is a `Transclusion` deferral (`transclusion/engine.rs`). `md`'s
`combined::without_deferred` drops a `Collection` region before the
empty-body verdict. Tests: `passive_compose.rs::every_collection_option_*`,
`a_collection_*`, `a_transclusion_condition_*`.
A `::file`/`::code` line holding a `{{ … }}` span the session left as written
names no target. For section reads, the pipeline projects authored command
dependencies through effective frontmatter, setter provenance, interpolation,
and inherited state (`pending_section_targets`). The reference graph skips
these targets. The approval walk returns
`transclude/not-ready` at the authored section entry.
The passive composer records a transclusion deferral for the entry and keeps
literal list or expression data even when it spells another key's skipped
command. All three use `parse_frontmatter_refs_observing` to leave a
host-declared section rewrite unread. Tests:
`lib/tests/l1/inclusion_target_sites.rs` and
`lib/tests/l1/lifecycle_created_files.rs::a_section_rewritten_in_the_document_itself_names_no_target`.
Every section read deferral carries the section's key, including a remote
read pending network approval (`transclusion/engine.rs::defer_unapproved_fetch`).
This lets a host keep prompt emptiness unproven when the section contributes
no text to the passive composition. Tests: `lib/tests/l1/network_approval.rs`.

The reference report is `reference/validate.rs::ValidationReportView`
(`reference/report.rs`), a `CommandOutput` adapter that keeps the data form
(`ValidationReportData`) and delegates every rendering to
`findings::ReferencePresentation` (`findings/presentation/reference.rs`). The
render tree and its layout helpers (`LinkStyle`, `rows_table`, `PathDisplay`,
`markup`/`dim`) live in `findings/presentation/`, shared with
`FindingReport::presentation()` (`FindingPresentation`, the generic subject →
glyph-row tree, still used for Markdown/HTML); on a terminal every finding is
a `findings::DiagnosticEntry` log entry. `FindingReport::render_human` draws
entries under bold subject headings and keeps the grouped not-checked rows and
tally; Claudine's `composition::report_diagnostics` maps its real and dry
document-command findings to these same entries without changing typed
lifecycle selection. `ReferencePresentation::render_terminal` draws entries under the
inclusion group headings, with `ReferenceRecords::Standalone` (default) or
`Compose` choosing the record (`ValidationReportView::with_records`).
Excerpts, display notes, and CLI routing (`document_failure_records`,
`emit_document_entries`, `StderrEntries`) are in `errors.md`. `ReferenceValidationReport`
keeps `documents` (one entry per inclusion, depth-first, empty documents
included) so grouping by `(source, included_via)` and the document count never
infer scope from issues; neither `documents` nor `references` is serialized, and
the issue's captured event reports proven authored coordinates in
`location` and inclusions in `trail`. `ReferenceOrigin::line` and `span` stay
prepared coordinates for graph walkers. `origin.authored` provides the
authored projection.
`as_prose()` is the Markdown/HTML document (a table);
`render_terminal` draws the same groups as entries. Rows name files without a
line or column: terminal links are bare `file://` URIs, and Markdown and HTML
links keep a `#heading`. Compose and `md graph --validate` show errors
(compose prints nothing when there are none), `md validate refs` shows all
severities. Reasons and constructs live only in
`ReferenceIssueCode::reason_phrase` and `ReferenceSyntax::construct_phrase`.
HTML discovery (`reference/html.rs`) reads one Markdown HTML node as any number of
elements with `scan_elements`, and `LineMap` carries each back to the source past
line breaks and container prefixes; never classify an HTML node line by line.
`visit_html_elements` walks a document's HTML nodes in order, so a raw-text element
split across nodes is one element, and every reader drops what starts in its
`inert_ranges`; never decide inertness in one consumer. A reader of several
tag kinds calls `extract_html_groups` once (`GRAPH_CLASSIFIERS`,
`COMPOSE_CLASSIFIERS`; groups come back in request order) and passes the
returned ranges to `extract_markdown_{links,images}_with_inert`; the two
composition link stages each scan, because the text changes between them.
Nodes come from pulldown-cmark (`collect_html_nodes`), one scan per reader and
none without a `<` (`Work::HtmlReferenceParse`). Block ends come from event
offsets, never from joined event text, which omits container prefixes. When the
parser runs a raw-text block, in any container, past its CommonMark end
(`raw_block_end`), the scan parses the whole document again from an
equal-length copy that ends the block there (`end_block_at_closer`); node text
always comes from the original. See `docs/cli/validate.md#html-and-css-references`.

`md compose` accepts its Markdown default and the data family; `md render` both
families, defaulting to `terminal`, which is byte-identical to `plain` off a
color TTY. A data output of either prints one envelope (`file`, `outcome`,
`document`, `diagnostics`, `summary`, optional `perf`, `lifecycle_output`;
`markdown::output::command::DocumentEnvelope`; schemas in
`cli/schemas/output/`) for every parsed invocation, and stderr stays empty: no
`-v`, tracing, prompt, or lifecycle line reaches it. Lifecycle output there is
collected per step; in Markdown mode all of it, `stdout:` included, goes to
stderr, because stdout holds only the deliverable. Exit 0 succeeded, 1 ran and
failed (including a refused reference), 2 usage only; handlers return
`ReportedExit`, and only `main` exits. `cli/src/output/mod.rs` resolves target
and width (`OutputEnvironment`; a test passes one to spoof a stream) and owns
stderr (`stderr_terminal`, `stderr_report`: its own TTY and columns, unlimited
off a terminal, whatever `--width` says). `cli/src/artifact.rs::ProcessOpener`
is the `--show` seam: `MD_DRY_RUN` never launches, and `MD_DRY_RUN=fail` is a
host with no default app. The CLI only collects
(`cli/src/output/report.rs::ReportSink`); every code and record comes from
`compose::report_diagnostics` (`warning_diagnostic`, `error_diagnostics`,
`lifecycle_failure_diagnostics`), and a CLI-worded shell failure keeps its
typed diagnostics through `ClassifiedFailure`. `Markdown::compose_with_warnings`
returns a failure with the warnings reported before it (`PipelineRuntime`'s
failed-document stash); a failed pre-flight walk leaves its failed document's
warnings for `ComposeOptions::take_preflight_failure_warnings` (with the
triggers of the siblings walked before it, each trigger once), as does any
policy error `compose_preflight_approvals*` raises after a successful walk;
a successful one returns them in `ComposePreflightApprovals::warnings`; the
in-pipeline pre-approval gate (`validate_pre_approved`) adds its walk's
triggers to the composition report; and a
lifecycle call rejection carries its earlier warnings (`earlier_warnings`);
a failing document keeps the triggers its `as_markdown` children and gate
found (`NestedCompose::finish` → `PipelineRuntime::record_failed_triggers`).
`md compose`'s reference check is passive: its graph preparation runs no
`::shell` (`prepare_content` never re-enables an operation the request
disabled), and `ComposeOptions::for_reference_check` defers what only
composition can judge (values waiting on a frontmatter command, including an
inclusion whose own or enclosing `when=` or collection selection
(`GuardRegion::selections`: predicate, `filter=`, `while=`, `until=`) reads
one, `graph.rs::reads_pending_guard` via `candidate::reads_pending_callback`,
and a `::map`/`::filter` whose source reads one, left inert by
`Execution::with_pending_outputs`; an expression
it cannot finish, a failing `when=`, an inclusion whose parser fails, an
included file that exists but cannot be loaded: composition rejects or
tolerates them). Every other graph build (`md validate refs`, `md graph`, the
library's graph, local query, and validation APIs) fails with composition's
typed error on an inclusion parse error (`reference/graph.rs::parsed_inclusions`),
an unloadable included file (`ReferenceAnalysisRuntime::load_inclusion`; a
`::toc-linking` target's headings are read raw, as composition reads them, and a selected file that cannot be read is `transclusion::read_failure_at` at the directive's `InclusionSite` in both, as a child load is),
and a failing `when=` (evaluated through `conditions::ConditionSite`, as the
transclusion stage does), and on a target its directive's admission rule
refuses: `transclusion::admit_local_target`/`admit_url_target`, the
resolver's own passive checks, applied to a `::file`/`prologue`/`epilogue`
child before it is opened (`graph.rs::admits_markdown_child`) and to `::code`
and `::url` records in `validate.rs` before the kind branches and the remote
batch (a `::url` record is always `RemoteUrl`; the local query is a lookup
and admits nothing); never let a reference reader turn a failure into an
absent inclusion. A `path#fragment` link into a file that cannot be loaded is
the `UnreadableTarget` issue, and a link or image target that is no valid
file reference (`[x](@)`) the `InvalidReference` issue at the link, never a
`ReferenceError`. A check that still fails (`check_references` returns
`Result`) is a composition failure with status 1, reported through
`error_diagnostics`; its graph build leaves its warnings for
`take_preflight_failure_warnings`. A `Diagnostic`'s `source.line`/`column` are
`Option` (null when no authored position is proven, never a placeholder), a
record that knows only its file keeps the file, a typed error with no file takes
the composed document (`report_diagnostics::with_document_fallback`, applied by
`ReportSink`), a warning's file is stamped from `ComposeReport::document`, and
only `ComposeWarning::location` (never `line_number`, a current-body count) is
published. A missing required property (`parameters/missing`) is never
published at the validator's position, which is the mapping that lacks the
key (the frontmatter's first line at the root):
`report_diagnostics::missing_property_site` places it at the document's own
inline `$schema` declaration, else at the authored property whose mapping
lacks it, else at the file alone, with a line and no column
(`cli/tests/l1/compose_report_diagnostics.rs::schema_missing_*`). `DiagnosticSource::inserted` marks a construct that wrote the
text for display. The event carries resolver evidence as flat facts its
template declares (`reference`, `construct`, `failure`, and on
`transclude/*`, `link/*`, `image/*` also `base`, `resolved`, `searched`,
`suggestions`; `parameters/*` and `schema/*` take `reference`, `failure`,
and `resolution`); no template declares a nested `reference_details`. Its
`trail` carries inclusions. Skipped-trigger
warnings found by a pass that runs ahead of the delivering report (reference
validation via `ReferenceValidationReport::trigger_warnings`, which prepares
each transcluded child in its own context; the lifecycle call check via
`effective_schema_for`; the lifecycle bootstrap; the `--shell` walk via
`ComposePreflightReport::warnings`; the shell-approval walk via
`ComposePreflightApprovals::warnings`) are held in
`compose.rs::PendingTriggerWarnings`: merged once into the first report or
failure, or delivered by any exit that never composes.
The call precheck orders findings by authored position and keeps the prefix
before a rejection. Never print to stdout or stderr on a data-output path.

Every source-file argument opens through `cli/src/io::open_argument`:
`FileReference` grammar first, resolved in the launch context, with the
document context derived from the opening reference. Read [cli.md](cli.md)
before adding a route that reads a file argument or changing CLI style
layers.

## Testing and verification

Use the package-area recipes in `darkmatter/`: `just build`, `just test`,
`just lint`.

Use `just test-l2` only for real-terminal behavior and `just test-browser` for
headless browser behavior. Parser, schema, prompt, template, or configuration
changes require both a passive shipped-artifact corpus test and an end-to-end
test through the normal invocation path. Persisted values require a repeated
read/write/read round trip.

Expression grammar, inserted-text, failure-policy, undeclared-property,
undeclared-member, host-binding, and
warning-identity rules are in [expressions.md](expressions.md); read it
before changing the lexer, an evaluation surface, or a warning family.
Fixture rules (`CliProcessFixture`, `git init` for repositories), the
source-scan guards (context construction, glob implementation, spawn sites,
semantic results), and the entry-point parity matrix (including the glob
rows) are in [testing.md](testing.md); read it before writing an `md`
integration test, adding a file-resolving entry point, or touching a guard's
allowlist.

Do not run workspace-wide Cargo gates for a Darkmatter-only change; when a
public type or behavior changes, find consumers (Claudine) with Sniff/GitNexus.

A host with one retained source can use `DarkmatterSchemas::validate_with_source_positions` for Markdown frontmatter or `validate_loaded_yaml_document` after admitting an existing YAML parse.


## Preserve classified evidence at public boundaries

Finish a captured occurrence once and reuse it for policy selection, lifecycle,
and presentation. Evidence-only refinements share an `Arc<OnceLock<_>>` even
before any reader prepares the message; cloning an empty cell by value loses
that guarantee. Actual fact changes start a new prepared view. A tolerated warning can carry its original typed failure even
before a report reader asks for it; `BlockingPolicy::blocks_warning` projects
that shared record before checking an exact selector. Diagnostic display builders
refresh placement/evidence, preserving an already finished message when facts do
not change. `document_schema::trigger_finding` retains a trigger's authored name;
registration adds its typed member and label before publication. List records
send a `ListReason` token, the rows-key `suggestion`, and (requirement and
state only) `validator_message`; the `list/*` templates write the
explanation. CLI readers of
already captured file bytes use `Markdown::from_read_source`, so parse failures
retain the path without reading the file a second time.


The gallery golden is `darkmatter/lib/tests/fixtures/user_event_gallery.md`;
`just user-event-catalog --write` regenerates it after successful catalog
validation. Feature galleries are review snapshots, never compiled test inputs.

DMLS plain Markdown snapshots retain occurrences in `OpenDocument::events`;
frontmatter uses `FrontmatterAnalysis`. Both flow through
`DocumentContext::user_event`, so code actions can retain strict diagnostic-data
equality. Never remove observation time from that comparison to conceal a newly
captured occurrence. Schema semantic regions do not receive Markdown link checks.
Token event hovers retain expression/type help after the classified entry;
a contained authoring range keeps its existing help.

`Diagnostic::with_note` and `with_display_note` add context to the
`Diagnostic` only. They never reach a classified occurrence:
`user_events::document::attach_with_origin` copies no `hint`, `notes`, or
`reference_details` into `detail` (no template declares them), and
`document::evidence` clears display notes, so a classified `LogEntry` shows
neither. Both calls still `refresh` the occurrence and retain its
observation/cause/delivery identity. To tell the reader more, send a typed
fact and write the sentence in the code's template
([user-events.md](./user-events.md)). For list declarations classified by a typed schema
cause, keep that cause's token and operands (notably `reference`); a list
reason enum alone loses the schema reference in lifecycle messages.
