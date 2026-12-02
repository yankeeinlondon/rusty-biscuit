//! The input robustness matrix for Claudine's schema bundle installed as a
//! registration (`2026-10-21-claudine-schemas`, plan "Input robustness
//! matrix" and the implementation log's finalized table).
//!
//! Each column is one load-bearing field of a bundle file; each row is one
//! malformed shape of it. A cell starts from the column's reduced shipped
//! bundle (the edited file, the triggers that judge the column's probes, the
//! libraries they import, and the namespace files), makes one edit to that
//! field, writes the bundle in one syntax (block YAML, or JSON syntax inside
//! the same `.yaml` files), and asserts the public result: the registration
//! or payload resolution fails visibly, or a pair of probe documents gets
//! the stated verdicts or trigger selections. Each column in each syntax is a
//! module holding one test per cell (the unedited control of the reduced
//! bundle and each shape), so a cell's discovery and validation cost is its
//! own test's, and the table's growth adds tests rather than time to one;
//! `matrix_tests_cover_the_table` keeps the generated tests equal to the
//! table. A refused edit is refused by every trigger that imports the edited
//! file, each preparing it again, so the reduction keeps the triggers no
//! probe reads out of every cell; `full_bundle_controls_*` judge every
//! column's probes once more against the whole shipped bundle, so the
//! reduction cannot change a control verdict unnoticed.
//! `claudine_schemas_embedded.rs` walks the same table with the edited
//! bundle loaded from its bytes, as the in-process launch loads its compiled
//! registration.

use biscuit_file::Yaml;
use claudine::composition::schema::bundle::CLAUDINE_TRIGGER_FILES;
use serde_json::{Map, Value, json};

use crate::claudine_schemas::{BundleFile, Discovered, SchemaRepo, shipped_bundle};

/// Where a cell's bundle is loaded from. A bundle that does not register
/// is refused whole, by a message naming a trigger file (whose payload
/// imports the libraries) or the edited file itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Origin {
    /// Published into the fixture home and loaded through a `register`
    /// entry ([`SchemaRepo::discover_installed`]).
    Installed,
    /// Loaded from its bytes, as the in-process launch loads its compiled
    /// registration ([`SchemaRepo::discover`]).
    Embedded,
}

/// The syntax a cell's bundle is written in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Syntax {
    /// Block YAML. The unedited control is the shipped text itself.
    Yaml,
    /// JSON syntax on one line, still in the `.yaml` files.
    Json,
}

/// The malformed shapes, in table order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Shape {
    Absent,
    Null,
    WrongTypeWhole,
    WrongTypeOneElement,
    WrongTypeEveryElement,
    Empty,
    Duplicate,
    Trailing,
}

const SHAPES: [Shape; 8] = [
    Shape::Absent,
    Shape::Null,
    Shape::WrongTypeWhole,
    Shape::WrongTypeOneElement,
    Shape::WrongTypeEveryElement,
    Shape::Empty,
    Shape::Duplicate,
    Shape::Trailing,
];

/// What a cell must observe.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Outcome {
    /// The edited bundle does not register, or payload resolution fails
    /// visibly; nothing is validated.
    Error,
    /// The bundle loads; the positive and violating probes are valid (`true`)
    /// or invalid (`false`).
    Verdicts(bool, bool),
    /// The bundle loads; the positive and violating probes select the
    /// column's trigger (`true`) or not (`false`).
    Selects(bool, bool),
}

use Outcome::{Error, Selects, Verdicts};

/// The control verdicts: the positive probe is valid, the violating one not.
const CONTROL: Outcome = Verdicts(true, false);

/// One load-bearing field: the file it lives in, the JSON pointer of the
/// value the shapes are applied to, its probes, and its outcome per shape.
struct Column {
    name: &'static str,
    file: &'static str,
    pointer: &'static str,
    /// The positive and violating probe documents' frontmatter.
    probes: (&'static str, &'static str),
    /// The triggers whose payloads judge the probes. A cell's bundle holds
    /// them, `file`, and the libraries they import ([`reduced`]).
    triggers: &'static [&'static str],
    /// Probes judge trigger selection (of this file's trigger) rather than
    /// validity.
    selection: bool,
    outcomes: [Outcome; 8],
}

/// The probes select `composition.yaml`: they write `start` or `agent`.
const COMPOSITION: &[&str] = &["composition.yaml"];
/// The probes select `inline-composition.yaml`: they write `prompt` and no
/// `sequence`.
const INLINE: &[&str] = &["inline-composition.yaml"];

const ACTION_PROBES: (&str, &str) = ("start: [{ info: hi }]", "start: [{ inf0: hi }]");
const LIFECYCLE_PROBES: (&str, &str) = (
    "start: [{ when: \"a\", then: [{ when: \"b\", then: [{ when: \"c\", then: [stop] }] }] }]",
    // `agent` selects composition.yaml; `initialize` alone is shared with md.
    "agent: claude\ninitialize: [{ shell: x }]",
);

/// The field no longer constrains the probes: both are valid.
const UNCONSTRAINED: Outcome = Verdicts(true, true);

/// `null` defines the `null` type (implementation-log ruling R2): it loads,
/// and rejects every non-null probe value.
const NULL_REJECTS_BOTH: Outcome = Verdicts(false, false);

/// Every mapping-valued export: a missing export, a non-definition, one or
/// every invalid property definition, a duplicated key, and broken syntax
/// fail visibly. `null` defines the `null` type and `{}` an empty closed
/// object, so both load; the probes then pass through the other arms.
const MAPPING_EXPORT: [Outcome; 8] = [Error, CONTROL, Error, Error, Error, CONTROL, Error, Error];

/// The table. Where a cell differs from the plan's generic outcome, the
/// implementation log records why.
const COLUMNS: &[Column] = &[
    // Library envelope, through `action.yaml`.
    Column {
        name: "library_kind",
        file: "action.yaml",
        pointer: "/kind",
        probes: ACTION_PROBES,
        triggers: COMPOSITION,
        selection: false,
        outcomes: [Error; 8],
    },
    Column {
        name: "library_types",
        file: "action.yaml",
        pointer: "/types",
        probes: ACTION_PROBES,
        triggers: COMPOSITION,
        selection: false,
        outcomes: [Error; 8],
    },
    // Every `action.yaml` export.
    Column {
        name: "action_communicate",
        file: "action.yaml",
        pointer: "/types/communicate",
        probes: ACTION_PROBES,
        triggers: COMPOSITION,
        selection: false,
        outcomes: MAPPING_EXPORT,
    },
    Column {
        name: "action_flow",
        file: "action.yaml",
        pointer: "/types/flow",
        probes: ACTION_PROBES,
        triggers: COMPOSITION,
        selection: false,
        outcomes: MAPPING_EXPORT,
    },
    Column {
        name: "action_shell",
        file: "action.yaml",
        pointer: "/types/shell",
        probes: ACTION_PROBES,
        triggers: COMPOSITION,
        selection: false,
        outcomes: MAPPING_EXPORT,
    },
    Column {
        name: "action_expression",
        file: "action.yaml",
        pointer: "/types/expression",
        probes: ACTION_PROBES,
        triggers: COMPOSITION,
        selection: false,
        outcomes: MAPPING_EXPORT,
    },
    Column {
        name: "action_bundle",
        file: "action.yaml",
        pointer: "/types/bundle",
        probes: ACTION_PROBES,
        triggers: COMPOSITION,
        selection: false,
        outcomes: MAPPING_EXPORT,
    },
    Column {
        name: "action_initialize_bundle",
        file: "action.yaml",
        pointer: "/types/initialize-bundle",
        probes: ACTION_PROBES,
        triggers: COMPOSITION,
        selection: false,
        outcomes: MAPPING_EXPORT,
    },
    // Every `lifecycle-events.yaml` export.
    Column {
        name: "lifecycle_stack",
        file: "lifecycle-events.yaml",
        pointer: "/types/stack",
        probes: LIFECYCLE_PROBES,
        triggers: COMPOSITION,
        selection: false,
        outcomes: [Error, NULL_REJECTS_BOTH, Error, Error, Error, Error, Error, Error],
    },
    // `initialize-stack: null` rejects the violating `initialize` list, while
    // the positive probe's `start` stack does not use it.
    Column {
        name: "lifecycle_initialize_stack",
        file: "lifecycle-events.yaml",
        pointer: "/types/initialize-stack",
        probes: LIFECYCLE_PROBES,
        triggers: COMPOSITION,
        selection: false,
        outcomes: [Error, CONTROL, Error, Error, Error, Error, Error, Error],
    },
    // `loop` is a union of `loop-bundle` and `loop-single`; the probes'
    // loop is typed by the bundle arm, the mapping this column edits.
    Column {
        name: "lifecycle_loop",
        file: "lifecycle-events.yaml",
        pointer: "/types/loop-bundle",
        probes: LIFECYCLE_PROBES,
        triggers: COMPOSITION,
        selection: false,
        outcomes: MAPPING_EXPORT,
    },
    // A `linking.yaml` export.
    Column {
        name: "linking_user_invocable",
        file: "linking.yaml",
        pointer: "/types/user-invocable",
        probes: ("prompt: x\nallowed-tools: [Read]\nuser-invocable: true", "prompt: x\nuser-invocable: [1]"),
        triggers: INLINE,
        selection: false,
        outcomes: [Error, NULL_REJECTS_BOTH, Error, Error, Error, Error, Error, Error],
    },
    // Trigger envelope, through `composition.yaml`. A registered member is
    // classified by its `kind`, so one that is absent, empty, or not
    // `schema-trigger` refuses the registration like any other defect.
    Column {
        name: "trigger_kind",
        file: "composition.yaml",
        pointer: "/kind",
        probes: ACTION_PROBES,
        triggers: COMPOSITION,
        selection: false,
        outcomes: [Error; 8],
    },
    Column {
        name: "trigger_match",
        file: "composition.yaml",
        pointer: "/match",
        probes: ACTION_PROBES,
        triggers: COMPOSITION,
        selection: false,
        outcomes: [Error; 8],
    },
    // An absent payload leaves a matcher-only trigger that layers nothing.
    Column {
        name: "trigger_payload",
        file: "composition.yaml",
        pointer: "/$schema",
        probes: ACTION_PROBES,
        triggers: COMPOSITION,
        selection: false,
        // A null payload is an absent one: a matcher-only trigger. An empty
        // payload is refused: omit it, or write `null`, for a matcher-only
        // trigger.
        outcomes: [UNCONSTRAINED, UNCONSTRAINED, Error, Error, Error, Error, Error, Error],
    },
    // A trigger condition operand: the `start: string(required)` alternative,
    // after `kind: sequence` and the five `sequence` alternatives.
    Column {
        name: "trigger_condition_operand",
        file: "composition.yaml",
        pointer: "/match/all/2/group/6/start",
        probes: ("start: hi", "start: null"),
        triggers: COMPOSITION,
        selection: true,
        outcomes: [Error; 8],
    },
    // A trigger combinator: inline-compose's `none:` child. Absent leaves an
    // empty `{}` condition inside `all:`, which the match grammar rejects.
    Column {
        name: "trigger_combinator",
        file: "inline-composition.yaml",
        pointer: "/match/all/1/none",
        probes: ("prompt: x", "prompt: x\nsequence: 42"),
        triggers: INLINE,
        selection: true,
        outcomes: [Error; 8],
    },
    // A payload property definition. Removing it only removes the
    // constraint; an explicit `{}` payload is likewise an empty mergeable
    // payload. `prompt` is the one property `composition.yaml` declares beside
    // its `$extends`, and only a sequence document selects it with a prompt.
    Column {
        name: "payload_property",
        file: "composition.yaml",
        pointer: "/$schema/prompt",
        probes: ("sequence: [a]\nprompt: hi", "sequence: [a]\nprompt: [1]"),
        triggers: &["composition.yaml", "sequence-document.yaml"],
        selection: false,
        outcomes: [UNCONSTRAINED, NULL_REJECTS_BOTH, Error, Error, Error, Error, Error, Error],
    },
];

/// A key whose line a duplicate cell rewrites into a repeat of the edited
/// key, after serialization.
const DUPLICATE_MARK: &str = "__duplicate_mark__";

/// The parent of `pointer` and its last segment.
fn split_pointer(pointer: &str) -> (&str, String) {
    let (parent, last) = pointer.rsplit_once('/').expect("a pointer below the root");
    (parent, last.replace("~1", "/").replace("~0", "~"))
}

/// Applies `shape` to the value at `pointer` in `document`. Returns the key
/// to repeat for a duplicate cell. A trailing cell edits nothing here; its
/// garbage is appended to the serialized text.
fn edit(document: &mut Value, pointer: &str, shape: Shape) -> Option<(String, Value)> {
    let (parent_pointer, key) = split_pointer(pointer);
    let parent = document.pointer_mut(parent_pointer).expect("the column's parent exists");
    let target = match parent {
        Value::Object(map) => map.get(&key).cloned().expect("the column's field exists"),
        Value::Array(items) => items[key.parse::<usize>().expect("an index")].clone(),
        _ => panic!("{pointer} has a scalar parent"),
    };
    let replacement = match shape {
        Shape::Absent => {
            match parent {
                Value::Object(map) => {
                    map.remove(&key);
                }
                Value::Array(items) => {
                    items.remove(key.parse::<usize>().expect("an index"));
                }
                _ => unreachable!(),
            }
            return None;
        }
        Shape::Null => Value::Null,
        Shape::WrongTypeWhole => json!(42),
        Shape::WrongTypeOneElement => wrong_elements(&target, false),
        Shape::WrongTypeEveryElement => wrong_elements(&target, true),
        Shape::Empty => match target {
            Value::Object(_) => json!({}),
            Value::Array(_) => json!([]),
            _ => json!(""),
        },
        Shape::Duplicate => {
            // A repeated key sits beside the original; a list element has
            // no key, so the list's own key is repeated instead.
            return match parent {
                Value::Object(map) => {
                    map.insert(DUPLICATE_MARK.to_string(), Value::Null);
                    Some((key, target))
                }
                Value::Array(_) => {
                    let (grandparent, list_key) = split_pointer(parent_pointer);
                    let list = document.pointer(parent_pointer).expect("list").clone();
                    let holder = document.pointer_mut(grandparent).expect("holder");
                    holder
                        .as_object_mut()
                        .expect("a list held by a mapping")
                        .insert(DUPLICATE_MARK.to_string(), Value::Null);
                    Some((list_key, list))
                }
                _ => unreachable!(),
            };
        }
        Shape::Trailing => return None,
    };
    match parent {
        Value::Object(map) => {
            map.insert(key, replacement);
        }
        Value::Array(items) => items[key.parse::<usize>().expect("an index")] = replacement,
        _ => unreachable!(),
    }
    None
}

/// The value with one (or every) element replaced by `42`: a mapping's
/// property values, a list's items, or, for a scalar, a list holding the
/// scalar beside `42` (or two numbers).
fn wrong_elements(target: &Value, every: bool) -> Value {
    match target {
        Value::Object(map) => {
            // `$`-keys such as `$constraints` are not definitions.
            let first = map.keys().find(|key| !key.starts_with('$')).cloned();
            let mut edited = Map::new();
            for (key, value) in map {
                let wrong = !key.starts_with('$') && (every || Some(key) == first.as_ref());
                edited.insert(key.clone(), if wrong { json!(42) } else { value.clone() });
            }
            Value::Object(edited)
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .enumerate()
                .map(|(index, item)| if every || index == 0 { json!(42) } else { item.clone() })
                .collect(),
        ),
        scalar if every => {
            let _ = scalar;
            json!([42, 43])
        }
        scalar => json!([scalar, 42]),
    }
}

/// A JSON value as block YAML: mappings and lists in block style, scalars as
/// JSON (which YAML reads as double-quoted strings, numbers, booleans, and
/// null), and empty collections as `{}` and `[]`.
fn block_yaml(value: &Value, indent: usize, out: &mut String) {
    let pad = " ".repeat(indent);
    match value {
        Value::Object(map) if !map.is_empty() => {
            for (key, item) in map {
                out.push_str(&format!("{pad}{}:", serde_json::to_string(key).expect("key")));
                nested_yaml(item, indent, out);
            }
        }
        Value::Array(items) if !items.is_empty() => {
            for item in items {
                out.push_str(&format!("{pad}-"));
                nested_yaml(item, indent, out);
            }
        }
        scalar => out.push_str(&format!("{pad}{}\n", serde_json::to_string(scalar).expect("scalar"))),
    }
}

fn nested_yaml(value: &Value, indent: usize, out: &mut String) {
    match value {
        Value::Object(map) if !map.is_empty() => {
            out.push('\n');
            block_yaml(value, indent + 4, out);
        }
        Value::Array(items) if !items.is_empty() => {
            out.push('\n');
            block_yaml(value, indent + 4, out);
        }
        scalar => out.push_str(&format!(" {}\n", serde_json::to_string(scalar).expect("scalar"))),
    }
}

/// Serializes `document`, replacing the duplicate marker with a repeat of
/// `duplicate`'s key, and appending garbage for a trailing cell.
fn serialize(document: &Value, syntax: Syntax, duplicate: Option<&(String, Value)>, trailing: bool) -> String {
    let mut text = match syntax {
        Syntax::Yaml => {
            let mut out = String::new();
            block_yaml(document, 0, &mut out);
            out
        }
        // One line: Darkmatter's strict schema-source locator cannot project
        // spans through a multi-line flow collection, so pretty-printed JSON
        // fails to load (recorded in the implementation log).
        Syntax::Json => serde_json::to_string(document).expect("json"),
    };
    if let Some((key, value)) = duplicate {
        let mark = serde_json::to_string(DUPLICATE_MARK).expect("mark");
        let repeated = format!(
            "{}: {}",
            serde_json::to_string(key).expect("key"),
            serde_json::to_string(value).expect("value")
        );
        let marked = match syntax {
            Syntax::Yaml => format!("{mark}: null"),
            Syntax::Json => format!("{mark}:null"),
        };
        assert!(text.contains(&marked), "the duplicate marker was serialized: {text}");
        text = text.replacen(&marked, &repeated, 1);
    }
    if trailing {
        text.push_str(match syntax {
            Syntax::Yaml => "\n]] trailing garbage [[\n",
            Syntax::Json => "\n} trailing garbage\n",
        });
    }
    text
}

/// The shipped bundle with its trigger and library files in `syntax`,
/// unedited: block YAML is the shipped text itself, and JSON syntax is that
/// text's value as JSON. The other members (the namespace files, which the
/// lifecycle artifact's catalog hash covers, and the YAML kinds) keep their
/// shipped text: no column edits them.
fn bundle_in(shipped: &[BundleFile], syntax: Syntax) -> Vec<BundleFile> {
    shipped
        .iter()
        .map(|(name, text)| {
            let text = match syntax {
                Syntax::Json if is_matrix_file(name) => serialize(&as_json(text), Syntax::Json, None, false),
                Syntax::Yaml | Syntax::Json => text.clone(),
            };
            (*name, text)
        })
        .collect()
}

/// Whether the bundle file `name` is a trigger or a types-only library: the
/// files the table's columns live in.
fn is_matrix_file(name: &str) -> bool {
    use claudine::composition::inventory::{MemberKind, member};
    member(name).is_some_and(|member| matches!(member.kind, MemberKind::Trigger | MemberKind::Library))
}

fn as_json(text: &str) -> Value {
    Yaml::from_str(text).expect("shipped YAML").as_json().expect("JSON-compatible")
}

/// The bundle's registration from `origin`, or `None` when it is refused.
fn discover_from(bundle: &[BundleFile], edited: &str, origin: Origin) -> (SchemaRepo, Option<Discovered>) {
    let repo = SchemaRepo::new(bundle);
    let discovered = match origin {
        Origin::Installed => repo.discover_installed(),
        Origin::Embedded => repo.discover(),
    };
    match discovered {
        Ok(discovered) => (repo, Some(discovered)),
        Err(refusal) => {
            let position = manifest_position(bundle, edited);
            assert!(
                CLAUDINE_TRIGGER_FILES.iter().any(|file| refusal.contains(file))
                    || refusal.contains(edited)
                    || refusal.contains(&position),
                "the refusal names a trigger or the edited {edited} ({position}): {refusal}"
            );
            (repo, None)
        }
    }
}

/// The manifest position (`files[2]`) of the bundle file `name`, which an
/// installed registration's refusal names in place of the member path.
fn manifest_position(bundle: &[BundleFile], name: &str) -> String {
    let inventory = crate::claudine_schemas::inventory_of(bundle);
    let manifest = std::str::from_utf8(inventory.manifest().bytes()).expect("a UTF-8 manifest");
    let files = as_json(manifest)["files"].as_array().expect("the manifest lists its files").clone();
    let index = files
        .iter()
        .position(|entry| serde_json::to_string(entry).expect("an entry").contains(&format!("schemas/{name}")))
        .unwrap_or_else(|| panic!("the manifest lists schemas/{name}"));
    format!("files[{index}]")
}

/// The outcome of one bundle, through public discovery and validation.
fn observe(bundle: &[BundleFile], column: &Column, origin: Origin) -> Outcome {
    let (repo, discovered) = discover_from(bundle, column.file, origin);
    let Some(discovered) = discovered else {
        return Error;
    };
    judge_probes(bundle, &repo, &discovered, column)
}

/// The verdicts or selections of `column`'s probes under a loaded bundle.
fn judge_probes(bundle: &[BundleFile], repo: &SchemaRepo, discovered: &Discovered, column: &Column) -> Outcome {
    // A reduced bundle may hold neither trigger; no envelope then matches it.
    let claudine = text_of(bundle, "composition.yaml").unwrap_or_default();
    let inline = text_of(bundle, "inline-composition.yaml").unwrap_or_default();
    let mut results = [false; 2];
    for (index, probe) in [column.probes.0, column.probes.1].into_iter().enumerate() {
        let path = repo.write_document(&format!("{}-probe-{index}.md", column.name), &format!("---\n{probe}\n---\n"));
        let Ok(judged) = discovered.judge(&path, claudine, inline) else {
            return Error;
        };
        results[index] = if column.selection {
            if column.file == "inline-composition.yaml" { judged.inline } else { judged.claudine }
        } else {
            judged.report.valid
        };
    }
    if column.selection { Selects(results[0], results[1]) } else { Verdicts(results[0], results[1]) }
}

fn text_of<'a>(bundle: &'a [BundleFile], name: &str) -> Option<&'a str> {
    bundle.iter().find(|(file, _)| *file == name).map(|(_, text)| text.as_str())
}

/// `shipped` reduced to what `column`'s cells read: its file, its
/// [`Column::triggers`], every library they import (`Name@./file.yaml`),
/// directly or through another library, and the namespace files, which the
/// lifecycle artifact's catalog hash covers. The YAML kinds are left out: no
/// probe is a YAML document, and each imports libraries of its own.
fn reduced(shipped: &[BundleFile], column: &Column) -> Vec<BundleFile> {
    let mut kept: Vec<&str> = Vec::new();
    let mut pending: Vec<&str> = column.triggers.iter().copied().chain([column.file]).collect();
    while let Some(name) = pending.pop() {
        if kept.contains(&name) {
            continue;
        }
        let text = text_of(shipped, name).unwrap_or_else(|| panic!("{} reads {name}, a shipped file", column.name));
        pending.extend(imports(text).filter_map(|import| shipped.iter().map(|(file, _)| *file).find(|file| *file == import)));
        kept.push(name);
    }
    shipped.iter().filter(|(name, _)| kept.contains(name) || is_namespace(name)).cloned().collect()
}

fn is_namespace(name: &str) -> bool {
    use claudine::composition::inventory::{MemberKind, member};
    member(name).is_some_and(|member| member.kind == MemberKind::Namespace)
}

/// The bundle files `text` imports from beside itself.
fn imports(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("@./").filter_map(|(at, _)| {
        let rest = &text[at + 3..];
        let name = &rest[..rest.find(".yaml")? + ".yaml".len()];
        name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.').then_some(name)
    })
}

/// Every column's name, in table order.
pub(crate) fn column_names() -> Vec<&'static str> {
    COLUMNS.iter().map(|column| column.name).collect()
}

fn column(column_name: &str) -> &'static Column {
    COLUMNS.iter().find(|column| column.name == column_name).expect("a table column")
}

/// One column's unedited control in one syntax, with the column's reduced
/// bundle ([`reduced`]) read from `origin`: the reduction keeps every member
/// the probes' verdicts need. Both origins share the table: no cell's outcome
/// depends on where the bundle is read from.
pub(crate) fn walk_control(column_name: &str, syntax: Syntax, shipped: &[BundleFile], origin: Origin) {
    let column = column(column_name);
    let observed = observe(&bundle_in(&reduced(shipped, column), syntax), column, origin);
    assert_eq!(observed, expected_control(column), "{column_name} ({syntax:?}, {origin:?}): control");
}

/// A trigger may reject the shipped probe values only through the payload,
/// so the control of a selection column is a selection pair.
fn expected_control(column: &Column) -> Outcome {
    if column.selection { Selects(true, false) } else { CONTROL }
}

/// Every column's control in one syntax, judged once against the whole
/// shipped bundle read from `origin`: the end-to-end control of the reduced
/// bundles the cells use.
pub(crate) fn walk_full_bundle_controls(syntax: Syntax, shipped: &[BundleFile], origin: Origin) {
    let bundle = bundle_in(shipped, syntax);
    let (repo, discovered) = discover_from(&bundle, "composition.yaml", origin);
    let discovered = discovered.unwrap_or_else(|| panic!("the shipped bundle loads ({syntax:?}, {origin:?})"));
    for column in COLUMNS {
        let observed = judge_probes(&bundle, &repo, &discovered, column);
        assert_eq!(observed, expected_control(column), "{} ({syntax:?}, {origin:?}): full-bundle control", column.name);
    }
}

/// One column's `shape` cell in one syntax, with the bundle read from
/// `origin`: the column's unedited reduced bundle with that one edit.
pub(crate) fn walk_shape(column_name: &str, syntax: Syntax, shape: Shape, shipped: &[BundleFile], origin: Origin) {
    let column = column(column_name);
    let index = SHAPES.iter().position(|table_shape| *table_shape == shape).expect("a table shape");
    let expected = column.outcomes[index];
    let control = bundle_in(&reduced(shipped, column), syntax);
    let mut document = as_json(text_of(shipped, column.file).expect("the column's file"));
    let duplicate = edit(&mut document, column.pointer, shape);
    let edited = serialize(&document, syntax, duplicate.as_ref(), shape == Shape::Trailing);
    let bundle: Vec<BundleFile> = control
        .into_iter()
        .map(|(name, text)| (name, if name == column.file { edited.clone() } else { text }))
        .collect();
    assert_eq!(observe(&bundle, column, origin), expected, "{column_name} ({syntax:?}, {origin:?}): {shape:?}");
}

/// The body of one column's module in one syntax read from one origin: a
/// `control` test, one test per shape, and `CELLS`, the shapes it tests in
/// order, which the table's coverage guards compare with [`SHAPES`].
macro_rules! matrix_cells {
    ($column:literal, $syntax:ident, $origin:ident) => {
        #[test]
        fn control() {
            $crate::claudine_schemas_matrix::walk_control(
                $column,
                $crate::claudine_schemas_matrix::Syntax::$syntax,
                &$crate::claudine_schemas::shipped_bundle!(),
                $crate::claudine_schemas_matrix::Origin::$origin,
            );
        }

        $crate::claudine_schemas_matrix::matrix_cells!(@shapes $column, $syntax, $origin;
            absent => Absent,
            null => Null,
            wrong_type_whole => WrongTypeWhole,
            wrong_type_one_element => WrongTypeOneElement,
            wrong_type_every_element => WrongTypeEveryElement,
            empty => Empty,
            duplicate => Duplicate,
            trailing => Trailing,
        );
    };
    (@shapes $column:literal, $syntax:ident, $origin:ident; $($test:ident => $shape:ident,)*) => {
        $(
            #[test]
            fn $test() {
                $crate::claudine_schemas_matrix::walk_shape(
                    $column,
                    $crate::claudine_schemas_matrix::Syntax::$syntax,
                    $crate::claudine_schemas_matrix::Shape::$shape,
                    &$crate::claudine_schemas::shipped_bundle!(),
                    $crate::claudine_schemas_matrix::Origin::$origin,
                );
            }
        )*

        pub(super) const CELLS: &[$crate::claudine_schemas_matrix::Shape] =
            &[$($crate::claudine_schemas_matrix::Shape::$shape),*];
    };
}
pub(crate) use matrix_cells;

/// Every shape list in `cells`, one per generated module, is the table's.
pub(crate) fn assert_cells_are_the_shapes(cells: &[&[Shape]]) {
    for module_cells in cells {
        assert_eq!(*module_cells, &SHAPES[..], "one test per shape, in table order");
    }
}

macro_rules! matrix_tests {
    ($($test:ident => ($column:literal, $syntax:ident);)*) => {
        $(
            mod $test {
                $crate::claudine_schemas_matrix::matrix_cells!($column, $syntax, Installed);
            }
        )*

        /// Every generated module, as `(column, syntax)`.
        const GENERATED: &[(&str, Syntax)] = &[$(($column, Syntax::$syntax)),*];

        /// Every generated module's shape cells.
        const GENERATED_CELLS: &[&[Shape]] = &[$($test::CELLS),*];
    };
}

matrix_tests! {
    yaml_library_kind => ("library_kind", Yaml);
    yaml_library_types => ("library_types", Yaml);
    yaml_action_communicate => ("action_communicate", Yaml);
    yaml_action_flow => ("action_flow", Yaml);
    yaml_action_shell => ("action_shell", Yaml);
    yaml_action_expression => ("action_expression", Yaml);
    yaml_action_bundle => ("action_bundle", Yaml);
    yaml_action_initialize_bundle => ("action_initialize_bundle", Yaml);
    yaml_lifecycle_stack => ("lifecycle_stack", Yaml);
    yaml_lifecycle_initialize_stack => ("lifecycle_initialize_stack", Yaml);
    yaml_lifecycle_loop => ("lifecycle_loop", Yaml);
    yaml_linking_user_invocable => ("linking_user_invocable", Yaml);
    yaml_trigger_kind => ("trigger_kind", Yaml);
    yaml_trigger_match => ("trigger_match", Yaml);
    yaml_trigger_payload => ("trigger_payload", Yaml);
    yaml_trigger_condition_operand => ("trigger_condition_operand", Yaml);
    yaml_trigger_combinator => ("trigger_combinator", Yaml);
    yaml_payload_property => ("payload_property", Yaml);
    json_library_kind => ("library_kind", Json);
    json_library_types => ("library_types", Json);
    json_action_communicate => ("action_communicate", Json);
    json_action_flow => ("action_flow", Json);
    json_action_shell => ("action_shell", Json);
    json_action_expression => ("action_expression", Json);
    json_action_bundle => ("action_bundle", Json);
    json_action_initialize_bundle => ("action_initialize_bundle", Json);
    json_lifecycle_stack => ("lifecycle_stack", Json);
    json_lifecycle_initialize_stack => ("lifecycle_initialize_stack", Json);
    json_lifecycle_loop => ("lifecycle_loop", Json);
    json_linking_user_invocable => ("linking_user_invocable", Json);
    json_trigger_kind => ("trigger_kind", Json);
    json_trigger_match => ("trigger_match", Json);
    json_trigger_payload => ("trigger_payload", Json);
    json_trigger_condition_operand => ("trigger_condition_operand", Json);
    json_trigger_combinator => ("trigger_combinator", Json);
    json_payload_property => ("payload_property", Json);
}

#[test]
fn matrix_tests_cover_the_table() {
    for syntax in [Syntax::Yaml, Syntax::Json] {
        let generated: Vec<&str> =
            GENERATED.iter().filter(|(_, generated)| *generated == syntax).map(|(column, _)| *column).collect();
        let table: Vec<&str> = COLUMNS.iter().map(|column| column.name).collect();
        assert_eq!(generated, table, "one {syntax:?} module per column");
    }
    assert_cells_are_the_shapes(GENERATED_CELLS);
}

/// A cell's bundle holds its column's triggers and no other: every other
/// trigger would prepare, and refuse, the edited file again.
#[test]
fn reduced_bundles_hold_only_the_columns_triggers() {
    use claudine::composition::inventory::{MemberKind, member};
    let shipped = shipped_bundle!();
    for column in COLUMNS {
        let mut triggers: Vec<&str> = reduced(&shipped, column)
            .into_iter()
            .map(|(name, _)| name)
            .filter(|name| member(name).is_some_and(|member| member.kind == MemberKind::Trigger))
            .collect();
        let mut expected: Vec<&str> = column.triggers.to_vec();
        if !expected.contains(&column.file) && member(column.file).is_some_and(|member| member.kind == MemberKind::Trigger) {
            expected.push(column.file);
        }
        triggers.sort_unstable();
        expected.sort_unstable();
        assert_eq!(triggers, expected, "{}", column.name);
        assert!(reduced(&shipped, column).iter().any(|(name, _)| *name == column.file), "{} keeps its file", column.name);
    }
}

#[test]
fn full_bundle_controls_yaml() {
    walk_full_bundle_controls(Syntax::Yaml, &shipped_bundle!(), Origin::Installed);
}

#[test]
fn full_bundle_controls_json() {
    walk_full_bundle_controls(Syntax::Json, &shipped_bundle!(), Origin::Installed);
}

#[test]
fn json_syntax_bundle_is_the_shipped_bundle() {
    // The JSON-syntax control holds the same values as the shipped YAML, so
    // every JSON cell differs from the shipped bundle by its edit alone.
    for (name, text) in shipped_bundle!().into_iter().filter(|(name, _)| is_matrix_file(name)) {
        let json_text = serialize(&as_json(&text), Syntax::Json, None, false);
        assert!(json_text.trim_start().starts_with('{'), "{name} is written in JSON syntax");
        assert_eq!(as_json(&json_text), as_json(&text), "{name}");
        let mut block = String::new();
        block_yaml(&as_json(&text), 0, &mut block);
        assert_eq!(as_json(&block), as_json(&text), "{name}'s block YAML round trip");
    }
}

/// The trigger envelope's extra cell (implementation-log ruling R3): a
/// non-string top-level key is an unknown key, not silently ignored. Only
/// block YAML can spell one; every JSON key is a string, which the envelope
/// already rejects as unknown.
#[test]
fn a_non_string_top_level_trigger_key_is_an_error() {
    assert_non_string_trigger_key_errors(&shipped_bundle!(), Origin::Installed);
}

/// The R3 cell from `origin`: the control, then three non-string keys.
pub(crate) fn assert_non_string_trigger_key_errors(shipped: &[BundleFile], origin: Origin) {
    let column = COLUMNS.iter().find(|column| column.name == "trigger_kind").expect("a table column");
    assert_eq!(observe(shipped, column, origin), CONTROL, "control");
    for key in ["42", "true", "[a, b]"] {
        let bundle: Vec<BundleFile> = shipped
            .iter()
            .map(|(name, text)| {
                let text = if *name == "composition.yaml" { format!("{text}\n{key}: extra\n") } else { text.clone() };
                (*name, text)
            })
            .collect();
        assert_eq!(observe(&bundle, column, origin), Error, "`{key}: extra` in composition.yaml");
    }
}
