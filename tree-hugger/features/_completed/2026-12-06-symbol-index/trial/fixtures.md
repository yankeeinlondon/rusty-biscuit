# Control fixtures and expected outcomes

Disposable trial record for the symbol index design. It fixes, before any
timing, what each control fixture must produce, so that the trial's index,
its file-only upkeep and an uncached resolution are each judged against the
same written answers.

## Where they live

The sources, the one-edit variants and the expected outcomes are data in
`tree-hugger/lib/src/symbol_index_trial/{fixtures,expected}.rs`. The trial
writes them into a temporary directory, never into the checkout:

```sh
target/release/examples/symbol_index_trial fixtures /tmp/symbol-index-trial/fixtures
```

That writes one directory per fixture plus `expected.json`. This page is
rendered from that file.

## What is checked today, and what is a design answer

| Expectation | Source of truth now | Checked by |
| --- | --- | --- |
| Declarations: path, qualified name, kind, authored `struct`, start line, `docblocked` | today's extractor (`Capability::Metrics`, `Documentation`) | `rust_variants_match_todays_declarations_links_and_coverage`, `ownerless_and_python_controls_match_todays_declarations_links_and_coverage` |
| Proven links: site, owner, target, evidence kind, tier, route | today's package search (`package_references`, every declaration a seed, depth 1) | same two tests |
| Name-only leads (the candidates a store keeps out of its proven links) | today's package search | same two tests |
| Limited coverage regions and reasons | today's occurrences (`Capability::Occurrences`) | same two tests |
| ID stability under a span shift; IDs differ but declarations match in a second checkout | today's extractor | `span_shift_keeps_ids_and_a_second_checkout_changes_only_ids` |
| Each variant is exactly one edit | the fixture definitions | `every_variant_differs_from_the_control_by_one_edit` |
| Selections (`name`, path-qualified, `kinds`, `docblocked`, `commented`, `depends_on`, `dependants`) | the design's selector contract | `selections_follow_from_the_observed_graph` evaluates each over today's declarations and links plus the written aliases and `commented` flags |
| Public suggestions, their order and the omitted ambiguous spellings | the design | `suggestions_identify_one_target_in_ranked_order` checks each spelling selects only its target and the ranking |
| `commented`, aliases as qualifications, upkeep, public-route limits | the design only | the Phase 2 harness and the production stages |

A test failure in the first group means today's behavior moved and the
expectation must be revisited; in the second, that the written answer and
the selector contract disagree.

## Conventions

Paths are package-relative and lines 1-based; a declaration's line is the
start of its declaration span, which excludes its doc comment. `depends_on:
X` returns declarations that use `X`; `dependants: X` returns declarations
`X` uses. An ownerless site stays evidence but matches no declaration. A
name glob matches the in-file qualified name (`*` also crosses `::`), and a
proven alias is an additional qualification of its declaring record. Variants
below list only what differs from `rust-control`; an unlisted fact equals
the control's.

### `rust-control`

Edit: none

Upkeep: `none`. IDs match the control: True. Shares analyses with the control: True.

| Declaration | Kind | Line | struct | docblocked | commented |
| --- | --- | --- | --- | --- | --- |
| `src/alpha.rs#parse` | Function | 2 |  | True | True |
| `src/alpha.rs#parse::input` | Parameter | 2 |  | False | False |
| `src/beta.rs#parse` | Function | 1 |  | False | False |
| `src/beta.rs#parse::input` | Parameter | 1 |  | False | False |
| `src/caller.rs#run` | Function | 3 |  | False | False |
| `src/caller.rs#run::input` | Parameter | 3 |  | False | False |
| `src/caller.rs#run::total` | Variable | 4 |  | False | False |
| `src/caller.rs#run_text` | Function | 8 |  | False | False |
| `src/caller.rs#run_text::input` | Parameter | 8 |  | False | False |
| `src/generated.rs#make_parser` | Macro | 1 |  | False | False |
| `src/lib.rs#alpha` | Module | 1 |  | False | False |
| `src/lib.rs#beta` | Module | 2 |  | False | False |
| `src/lib.rs#forward` | Module | 3 |  | False | False |
| `src/lib.rs#caller` | Module | 4 |  | False | False |
| `src/lib.rs#generated` | Module | 5 |  | False | False |
| `src/lib.rs#shapes` | Module | 6 |  | False | False |
| `src/shapes.rs#Kind` | Enum | 2 |  | True | True |
| `src/shapes.rs#Kind::Round` | EnumVariant | 3 |  | False | False |
| `src/shapes.rs#Kind::Square` | EnumVariant | 4 |  | False | False |
| `src/shapes.rs#Plain` | Type | 7 | yes | False | False |
| `src/shapes.rs#Plain::size` | Field | 8 |  | False | False |
| `src/shapes.rs#Measure` | Trait | 11 |  | False | False |
| `src/shapes.rs#Measure::size` | Method | 12 |  | False | False |
| `src/shapes.rs#Measure::size::self` | Parameter | 12 |  | False | False |
| `src/shapes.rs#Weigh` | Trait | 15 |  | False | False |
| `src/shapes.rs#Weigh::size` | Method | 16 |  | False | False |
| `src/shapes.rs#Weigh::size::self` | Parameter | 16 |  | False | False |
| `src/shapes.rs#Plain::size` | Method | 20 |  | False | False |
| `src/shapes.rs#Plain::size::self` | Parameter | 20 |  | False | False |

| Site | Owner | Target | Evidence | Tier | Route |
| --- | --- | --- | --- | --- | --- |
| `src/alpha.rs:3` `input` | `parse` | `src/alpha.rs#parse::input` (Parameter) | usage | established | — |
| `src/beta.rs:2` `input` | `parse` | `src/beta.rs#parse::input` (Parameter) | usage | established | — |
| `src/caller.rs:4` `input` | `run` | `src/caller.rs#run::input` (Parameter) | usage | established | — |
| `src/caller.rs:4` `parse` | `run` | `src/alpha.rs#parse` (Function) | call | resolved | import src/caller.rs:1 |
| `src/caller.rs:5` `total` | `run` | `src/caller.rs#run::total` (Variable) | usage | established | — |
| `src/caller.rs:9` `crate::parse_text` | `run_text` | `src/alpha.rs#parse` (Function) | call | resolved | reexport src/lib.rs:8 |
| `src/caller.rs:9` `input` | `run_text` | `src/caller.rs#run_text::input` (Parameter) | usage | established | — |
| `src/generated.rs:9` `make_parser` | ownerless | `src/generated.rs#make_parser` (Macro) | usage | established | — |
| `src/shapes.rs:19` `Measure` | `Plain` | `src/shapes.rs#Measure` (Trait) | implements | established | — |
| `src/shapes.rs:19` `Plain` | ownerless | `src/shapes.rs#Plain` (Type) | usage | established | — |
| `src/shapes.rs:21` `self.size` | `Plain::size` | `src/shapes.rs#Plain::size` (Field) | usage | established | — |

Name-only leads (candidates, never proven links): `src/generated.rs:3` `input` → `src/alpha.rs#parse::input`; `src/generated.rs:3` `input` → `src/beta.rs#parse::input`; `src/generated.rs:3` `input` → `src/caller.rs#run::input`; `src/generated.rs:3` `input` → `src/caller.rs#run_text::input`; `src/generated.rs:4` `alpha` → `src/lib.rs#alpha`; `src/generated.rs:4` `input` → `src/alpha.rs#parse::input`; `src/generated.rs:4` `input` → `src/beta.rs#parse::input`; `src/generated.rs:4` `input` → `src/caller.rs#run::input`; `src/generated.rs:4` `input` → `src/caller.rs#run_text::input`; `src/generated.rs:4` `parse` → `src/alpha.rs#parse`; `src/generated.rs:4` `parse` → `src/beta.rs#parse`

Coverage limits: `src/alpha.rs:2` parse indirect_dispatch (dependants of `parse` (the receiver call `input.len()`)); `src/beta.rs:1` parse indirect_dispatch (dependants of `parse` (the receiver call `input.len()`)); `src/generated.rs:1` file-level unexpanded_macro (links from the expansion and the public routes of `generated`)

Proven aliases: `parse_text` → `src/alpha.rs#parse` via reexport src/lib.rs:8; `reparse` → `src/alpha.rs#parse` via reexport src/lib.rs:9 → reexport src/forward.rs:1

Public suggestions, in order: `Kind`, `Plain`, `parse_text`, `reparse`, `run`, `run_text`, `Measure`, `Weigh`, `caller`, `generated`, `shapes`, `shapes::Kind::Round`, `shapes::Kind::Square`, `shapes::Measure::size`, `shapes::Weigh::size`

Public-route coverage limits: `generated` (unexpanded_macro)

| Selection | Matches |
| --- | --- |
| name `parse` | `src/alpha.rs#parse`, `src/beta.rs#parse` |
| name `parse_text` | `src/alpha.rs#parse` |
| name `src/beta.rs#parse` | `src/beta.rs#parse` |
| name `src/*.rs#run*` | `src/caller.rs#run`, `src/caller.rs#run::input`, `src/caller.rs#run::total`, `src/caller.rs#run_text`, `src/caller.rs#run_text::input` |
| name `missing` | verified empty |
| name `*`; depends_on `src/alpha.rs#parse` | `src/caller.rs#run`, `src/caller.rs#run_text` |
| name `*`; depends_on `parse` | `src/caller.rs#run`, `src/caller.rs#run_text` |
| name `*`; dependants `run` | `src/alpha.rs#parse`, `src/caller.rs#run::input`, `src/caller.rs#run::total` |
| name `*`; depends_on `Measure` | `src/shapes.rs#Plain` |
| name `*`; depends_on `Weigh` | verified empty |
| name `*`; kinds struct, Enum; docblocked false | `src/shapes.rs#Plain` |
| name `*`; kinds Function; commented true | `src/alpha.rs#parse` |


### `rust-span-shift`

Edit: src/alpha.rs: a blank line inserted above `parse`

Upkeep: `package-rebuild: the edit is outside an ordinary callable body; the first fast path admits body edits only`. IDs match the control: True. Shares analyses with the control: True.

- declarations adds `{"authored_struct": false, "commented": true, "docblocked": true, "kind": "Function", "line": 3, "path": "src/alpha.rs", "qualified_name": "parse"}`
- declarations adds `{"authored_struct": false, "commented": false, "docblocked": false, "kind": "Parameter", "line": 3, "path": "src/alpha.rs", "qualified_name": "parse::input"}`
- declarations drops `{"authored_struct": false, "commented": true, "docblocked": true, "kind": "Function", "line": 2, "path": "src/alpha.rs", "qualified_name": "parse"}`
- declarations drops `{"authored_struct": false, "commented": false, "docblocked": false, "kind": "Parameter", "line": 2, "path": "src/alpha.rs", "qualified_name": "parse::input"}`
- links adds `{"kind": "usage", "line": 4, "owner": "parse", "route": [], "source": "src/alpha.rs", "target": "parse::input", "target_kind": "Parameter", "target_path": "src/alpha.rs", "tier": "established", "written": "input"}`
- links drops `{"kind": "usage", "line": 3, "owner": "parse", "route": [], "source": "src/alpha.rs", "target": "parse::input", "target_kind": "Parameter", "target_path": "src/alpha.rs", "tier": "established", "written": "input"}`
- limits adds `{"affects": "dependants of `parse` (the receiver call `input.len()`)", "line": 3, "owner": "parse", "path": "src/alpha.rs", "reasons": ["indirect_dispatch"]}`
- limits drops `{"affects": "dependants of `parse` (the receiver call `input.len()`)", "line": 2, "owner": "parse", "path": "src/alpha.rs", "reasons": ["indirect_dispatch"]}`

### `rust-body-edit`

Edit: src/caller.rs: `total + 1` becomes `total + 2` in `run`

Upkeep: `file-only: src/caller.rs`. IDs match the control: True. Shares analyses with the control: True.

Every declaration, link, lead, limit, alias, suggestion and selection equals the control's.

### `rust-alias-retarget`

Edit: src/lib.rs: `pub use alpha::parse as parse_text` becomes `pub use beta::parse as parse_text`

Upkeep: `package-rebuild: a re-export changed: a binding in another file (caller.rs) moves to another declaration`. IDs match the control: True. Shares analyses with the control: True.

- links adds `{"kind": "call", "line": 9, "owner": "run_text", "route": [{"kind": "reexport", "line": 8, "path": "src/lib.rs"}], "source": "src/caller.rs", "target": "parse", "target_kind": "Function", "target_path": "src/beta.rs", "tier": "resolved", "written": "crate::parse_text"}`
- links drops `{"kind": "call", "line": 9, "owner": "run_text", "route": [{"kind": "reexport", "line": 8, "path": "src/lib.rs"}], "source": "src/caller.rs", "target": "parse", "target_kind": "Function", "target_path": "src/alpha.rs", "tier": "resolved", "written": "crate::parse_text"}`
- aliases adds `{"route": [{"kind": "reexport", "line": 8, "path": "src/lib.rs"}], "spelling": "parse_text", "target": "parse", "target_path": "src/beta.rs"}`
- aliases drops `{"route": [{"kind": "reexport", "line": 8, "path": "src/lib.rs"}], "spelling": "parse_text", "target": "parse", "target_path": "src/alpha.rs"}`
- suggestions adds `{"spelling": "parse_text", "target": "parse", "target_path": "src/beta.rs"}`
- suggestions drops `{"spelling": "parse_text", "target": "parse", "target_path": "src/alpha.rs"}`
- selections adds `{"commented": null, "dependants": [], "depends_on": [], "docblocked": null, "kinds": [], "matches": [["src/beta.rs", "parse"]], "name": "parse_text"}`
- selections adds `{"commented": null, "dependants": [], "depends_on": ["src/alpha.rs#parse"], "docblocked": null, "kinds": [], "matches": [["src/caller.rs", "run"]], "name": "*"}`
- selections drops `{"commented": null, "dependants": [], "depends_on": [], "docblocked": null, "kinds": [], "matches": [["src/alpha.rs", "parse"]], "name": "parse_text"}`
- selections drops `{"commented": null, "dependants": [], "depends_on": ["src/alpha.rs#parse"], "docblocked": null, "kinds": [], "matches": [["src/caller.rs", "run"], ["src/caller.rs", "run_text"]], "name": "*"}`

### `rust-trait-change`

Edit: src/shapes.rs: `impl Measure for Plain` becomes `impl Weigh for Plain`

Upkeep: `package-rebuild: an impl header changed`. IDs match the control: True. Shares analyses with the control: True.

- links adds `{"kind": "implements", "line": 19, "owner": "Plain", "route": [], "source": "src/shapes.rs", "target": "Weigh", "target_kind": "Trait", "target_path": "src/shapes.rs", "tier": "established", "written": "Weigh"}`
- links drops `{"kind": "implements", "line": 19, "owner": "Plain", "route": [], "source": "src/shapes.rs", "target": "Measure", "target_kind": "Trait", "target_path": "src/shapes.rs", "tier": "established", "written": "Measure"}`
- selections adds `{"commented": null, "dependants": [], "depends_on": ["Measure"], "docblocked": null, "kinds": [], "matches": [], "name": "*"}`
- selections adds `{"commented": null, "dependants": [], "depends_on": ["Weigh"], "docblocked": null, "kinds": [], "matches": [["src/shapes.rs", "Plain"]], "name": "*"}`
- selections drops `{"commented": null, "dependants": [], "depends_on": ["Measure"], "docblocked": null, "kinds": [], "matches": [["src/shapes.rs", "Plain"]], "name": "*"}`
- selections drops `{"commented": null, "dependants": [], "depends_on": ["Weigh"], "docblocked": null, "kinds": [], "matches": [], "name": "*"}`

### `rust-macro-input`

Edit: src/generated.rs: `make_parser!(parse_generated)` becomes `make_parser!(parse_made)`

Upkeep: `package-rebuild: an opaque item macro's input changed`. IDs match the control: True. Shares analyses with the control: True.

Every declaration, link, lead, limit, alias, suggestion and selection equals the control's.

### `rust-edition-change`

Edit: Cargo.toml: `edition = "2021"` becomes `edition = "2024"`

Upkeep: `package-rebuild: a captured manifest input changed with identical source bytes`. IDs match the control: True. Shares analyses with the control: True.

Every declaration, link, lead, limit, alias, suggestion and selection equals the control's.

### `rust-second-worktree`

Edit: none: the control's bytes at another checkout root

Upkeep: `none`. IDs match the control: False. Shares analyses with the control: True.

Every declaration, link, lead, limit, alias, suggestion and selection equals the control's.

### `rust-ownerless`

Edit: none

Upkeep: `none`. IDs match the control: True. Shares analyses with the control: True.

| Declaration | Kind | Line | struct | docblocked | commented |
| --- | --- | --- | --- | --- | --- |
| `src/inner.rs#Kid` | Type | 1 | yes | False | False |
| `src/inner.rs#Kid::x` | Field | 1 |  | False | False |
| `src/inner.rs#Kid::make` | Method | 3 |  | False | False |
| `src/inner.rs#Kid::area` | Method | 4 |  | False | False |
| `src/inner.rs#Kid::area::self` | Parameter | 4 |  | False | False |
| `src/inner.rs#Shape` | Trait | 7 |  | True | True |
| `src/inner.rs#Pick` | Type | 8 | yes | False | False |
| `src/lib.rs#inner` | Module | 1 |  | False | False |
| `src/lib.rs#user` | Module | 1 |  | False | False |
| `src/user.rs#Local` | Type | 2 | yes | False | False |
| `src/user.rs#run` | Function | 3 |  | False | False |

| Site | Owner | Target | Evidence | Tier | Route |
| --- | --- | --- | --- | --- | --- |
| `src/inner.rs:2` `Kid` | ownerless | `src/inner.rs#Kid` (Type) | usage | established | — |
| `src/inner.rs:3` `Self { x` | `Kid::make` | `src/inner.rs#Kid::x` (Field) | usage | established | — |
| `src/user.rs:7` `Pick` | `run` | `src/inner.rs#Pick` (Type) | usage | resolved | glob src/user.rs:6 |
| `src/user.rs:7` `Shape` | ownerless | `src/inner.rs#Shape` (Trait) | implements | resolved | glob src/user.rs:6 |

| Selection | Matches |
| --- | --- |
| name `*`; depends_on `Shape` | verified empty |
| name `*`; depends_on `src/inner.rs#Pick` | `src/user.rs#run` |


### `python-control`

Edit: none

Upkeep: `none`. IDs match the control: True. Shares analyses with the control: True.

| Declaration | Kind | Line | struct | docblocked | commented |
| --- | --- | --- | --- | --- | --- |
| `comments.py#documented` | Function | 1 |  | True | True |
| `comments.py#adjacent` | Function | 7 |  | False | True |
| `comments.py#detached` | Function | 13 |  | False | False |
| `comments.py#trailing` | Function | 17 |  | False | False |
| `comments.py#after_body` | Function | 20 |  | False | False |

Coverage limits: `comments.py:1` file-level unsupported_language (links from the region); `comments.py:1` documented unsupported_language (links from the region); `comments.py:7` adjacent unsupported_language (links from the region); `comments.py:13` detached unsupported_language (links from the region); `comments.py:17` trailing unsupported_language (links from the region); `comments.py:20` after_body unsupported_language (links from the region)

| Selection | Matches |
| --- | --- |
| name `*`; commented true | `comments.py#documented`, `comments.py#adjacent` |
| name `*`; commented false | `comments.py#detached`, `comments.py#trailing`, `comments.py#after_body` |
| name `*`; docblocked true | `comments.py#documented` |


