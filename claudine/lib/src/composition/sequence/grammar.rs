//! The Claudine sequence-source grammar.
//!
//! A `sequence:` frontmatter value is classified into one of four source
//! variants, and file references additionally carry an optional offset and
//! operator suffix:
//!
//! ```text
//! sequence: <file-ref> [-> <offset.path>] [::<operator>(<args>)]
//! ```
//!
//! The suffix is Claudine's, not an extension to the shared `biscuit-file`
//! reference grammar: the `<file-ref>` portion is handed to
//! [`biscuit_file::FileReference`] untouched, so every reference family (`@`,
//! `!`, `~`, `vault:`, `{{ env }}` interpolation, spaced paths, and paths
//! containing `@`) keeps its usual meaning. Splitting is therefore span-aware —
//! an `->` or `::` inside a quoted operator argument or inside a `{{ … }}`
//! interpolation segment is literal text, not a separator.

pub(super) use darkmatter::markdown::lists::reference::find_span_aware;
use darkmatter::markdown::lists::reference::{matching_paren, split_operator_args};
use serde_json::Value;
use simplified_schema::expression::scan::scan_plain;

use super::super::error::{CompositionError, SequenceSite, SourceSyntaxProblem};
use super::super::json_util::json_type_name;
use super::super::types::{LoopLocation, LoopOwner};

/// A classified `sequence:` frontmatter value, before any I/O or evaluation.
#[derive(Debug, Clone, PartialEq)]
pub enum SequenceSourceSpec {
    /// An authored inline list. Typed items bypass `ListFormat` entirely.
    Inline(Vec<Value>),
    /// A whole-value `{{ … }}` span; evaluated through Darkmatter.
    Expression(String),
    /// A whole-value `$( … )` span; approved and executed, then classified.
    Shell(String),
    /// A file reference plus its optional offset and operator.
    Reference(SequenceReference),
}

/// A parsed file-reference source: the untouched reference text plus the
/// Claudine-owned suffix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequenceReference {
    /// The `<file-ref>` portion, verbatim — never string-surgered.
    pub reference: String,
    /// The dot-notation offset introduced by `->`, if present.
    pub offset: Option<String>,
    /// The single `::` operator, if present.
    pub operator: Option<SourceOperator>,
}

/// The one operator a reference may carry. Exactly one per reference in v1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceOperator {
    /// `map(from, to)` — rename `from` to `to`, removing the original key.
    Map {
        /// The key to rename.
        from: String,
        /// The key it becomes.
        to: String,
    },
    /// `name(from)` — copy `from` into `name`, retaining the original key.
    Name {
        /// The key to copy from.
        from: String,
    },
    /// `template(expr)` — compute `name` per item with a Darkmatter expression.
    Template {
        /// The raw expression source, with the item's fields in scope.
        expr: String,
    },
}

impl SourceOperator {
    /// The authored operand supplying an effective row field. A template's
    /// generated name has no single source field.
    pub fn source_field<'a>(&'a self, field: &'a str) -> Option<&'a str> {
        match self {
            Self::Map { from, to } if field == to => Some(from),
            Self::Name { from } if field == "name" => Some(from),
            Self::Template { .. } if field == "name" => None,
            _ => Some(field),
        }
    }

    /// The operator name as authored, for error messages.
    pub fn verb(&self) -> &'static str {
        match self {
            Self::Map { .. } => "map",
            Self::Name { .. } => "name",
            Self::Template { .. } => "template",
        }
    }
}

/// Classify a raw `sequence:` frontmatter value into a source variant.
///
/// ## Errors
///
/// Returns [`CompositionError::SequenceSourceShape`] for a value that is neither a
/// list nor a string, and the typed suffix-syntax variants for a malformed
/// reference suffix.
pub fn classify_source(value: &Value) -> Result<SequenceSourceSpec, CompositionError> {
    match value {
        Value::Array(items) => Ok(SequenceSourceSpec::Inline(items.clone())),
        Value::String(raw) => classify_string_source(raw),
        other => Err(CompositionError::SequenceSourceShape {
            actual_type: json_type_name(other),
            list_only: false,
            site: Box::new(SequenceSite::unlocated()),
        }),
    }
}

/// Classify a string `sequence:` value.
///
/// A value that is *exactly* one `{{ … }}` or `$( … )` span is executable
/// state and produces a list directly; those two forms do not take the
/// offset/operator suffix. Everything else is a file reference.
fn classify_string_source(raw: &str) -> Result<SequenceSourceSpec, CompositionError> {
    let trimmed = raw.trim();

    // A literal token is stored data. Read as `{{ … }}` it would become an
    // expression, and decoded it would be data choosing the run's steps.
    if crate::composition::closure::opens_stored_token(trimmed) {
        return Err(CompositionError::sequence_invalid(
            crate::composition::error::Fault::of(crate::composition::error::SequenceRule::SourceLiteralToken),
            "`sequence` holds a stored literal token (`{{!data:…}}`), which is data; \
             author the list, file reference, expression, or shell expansion directly",
            SequenceSite::unlocated(),
        ));
    }

    if let Some(inner) = whole_value_span(trimmed, "{{", "}}").or_else(|| whole_value_expression(trimmed)) {
        return Ok(SequenceSourceSpec::Expression(inner.trim().to_string()));
    }
    if let Some(inner) = whole_value_span(trimmed, "$(", ")") {
        return Ok(SequenceSourceSpec::Shell(inner.trim().to_string()));
    }
    // A frontmatter suffix (`::ok`, `::result`, `::timeout:5`, …) turns a value
    // into something other than a list, or tunes a frontmatter command; a
    // sequence source is neither, so name that rather than misreading the
    // suffix as a reference operator.
    if let Some(shell) = darkmatter::markdown::compose::parse_frontmatter_shell_value_spanned(trimmed)
        && let Some(suffix) = trimmed.get(shell.close_span.end..)
        && suffix.starts_with("::")
    {
        return Err(CompositionError::sequence_invalid(
            crate::composition::error::Fault::of(crate::composition::error::SequenceRule::SourceShellSuffix).expression(trimmed).value(suffix),
            format!(
                "`sequence` shell source `{trimmed}` takes no suffix: `{suffix}` applies to a \
                 frontmatter value, and a sequence source must produce a list"
            ),
            SequenceSite::unlocated(),
        ));
    }

    Ok(SequenceSourceSpec::Reference(parse_reference(trimmed)?))
}

/// Return the inner text when `input` is exactly one `open … close` span — that
/// is, the opener is at the start, the matching closer is at the very end, and
/// no intermediate close ends the span early (so `{{a}} {{b}}` is *not* a
/// whole-value span and stays a file reference).
fn whole_value_span<'a>(input: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let rest = input.strip_prefix(open)?;
    let inner = rest.strip_suffix(close)?;
    if inner.contains(close) {
        return None;
    }
    Some(inner)
}

/// The inner text when the shared expression scanner reads `input` as exactly
/// one `{{ … }}` expression, so a `}}` inside one of its quoted strings
/// (`{{ load_data(f, "{a: {b: string}}") }}`) does not end the span early.
fn whole_value_expression(input: &str) -> Option<&str> {
    let first = scan_plain(input).expressions.into_iter().next()?;
    (first.start == 0 && first.end == input.len()).then(|| &input[2..input.len() - 2])
}

/// Parse `<file-ref> [-> <offset>] [::<operator>(<args>)]`.
fn parse_reference(input: &str) -> Result<SequenceReference, CompositionError> {
    let (before_operator, operator) = match find_span_aware(input, "::") {
        Some(at) => {
            let (head, tail) = input.split_at(at);
            (head, Some(parse_operator(input, &tail[2..])?))
        }
        None => (input, None),
    };

    let (reference, offset) = match find_span_aware(before_operator, "->") {
        Some(at) => {
            let (head, tail) = before_operator.split_at(at);
            let offset = tail[2..].trim();
            if offset.is_empty() {
                return Err(CompositionError::SequenceSourceSyntax {
                    authored: input.to_string(),
                    problem: SourceSyntaxProblem::OffsetWithoutPath,
                    site: Box::new(SequenceSite::unlocated()),
                });
            }
            (head.trim(), Some(offset.to_string()))
        }
        None => (before_operator.trim(), None),
    };

    if reference.is_empty() {
        return Err(CompositionError::SequenceSourceSyntax {
            authored: input.to_string(),
            problem: SourceSyntaxProblem::MissingReference,
            site: Box::new(SequenceSite::unlocated()),
        });
    }

    Ok(SequenceReference {
        reference: reference.to_string(),
        offset,
        operator,
    })
}

/// Parse the text following `::` into exactly one operator.
fn parse_operator(full: &str, tail: &str) -> Result<SourceOperator, CompositionError> {
    let tail = tail.trim();

    let open = tail.find('(').ok_or_else(|| CompositionError::SequenceSourceSyntax {
        authored: full.to_string(),
        problem: SourceSyntaxProblem::OperatorForm,
        site: Box::new(SequenceSite::unlocated()),
    })?;
    let verb = tail[..open].trim().to_string();

    let close = matching_paren(tail, open).ok_or_else(|| {
        CompositionError::SequenceSourceSyntax {
            authored: full.to_string(),
            problem: SourceSyntaxProblem::UnclosedOperator { operator: verb.clone() },
            site: Box::new(SequenceSite::unlocated()),
        }
    })?;

    let trailing = tail[close + 1..].trim();
    if !trailing.is_empty() {
        let problem = if trailing.starts_with("::") {
            SourceSyntaxProblem::ExtraOperator
        } else {
            SourceSyntaxProblem::TrailingText { text: trailing.to_string() }
        };
        return Err(CompositionError::SequenceSourceSyntax {
            authored: full.to_string(),
            problem,
            site: Box::new(SequenceSite::unlocated()),
        });
    }

    let args_text = &tail[open + 1..close];

    match verb.as_str() {
        // `template` takes one *expression*, not a comma-separated argument
        // list: splitting it would corrupt any expression containing a comma.
        "template" => {
            let expr = args_text.trim();
            if expr.is_empty() {
                return Err(CompositionError::SequenceOperatorArity {
                    operator: "template".to_string(),
                    expected: 1,
                    found: 0,
                    site: Box::new(SequenceSite::unlocated()),
                });
            }
            Ok(SourceOperator::Template {
                expr: expr.to_string(),
            })
        }
        "map" | "name" => {
            let args = split_operator_args(args_text);
            match (verb.as_str(), args.len()) {
                ("map", 2) => Ok(SourceOperator::Map {
                    from: args[0].clone(),
                    to: args[1].clone(),
                }),
                ("name", 1) => Ok(SourceOperator::Name {
                    from: args[0].clone(),
                }),
                ("map", found) => Err(CompositionError::SequenceOperatorArity {
                    operator: "map".to_string(),
                    expected: 2,
                    found,
                    site: Box::new(SequenceSite::unlocated()),
                }),
                (_, found) => Err(CompositionError::SequenceOperatorArity {
                    operator: "name".to_string(),
                    expected: 1,
                    found,
                    site: Box::new(SequenceSite::unlocated()),
                }),
            }
        }
        other => Err(CompositionError::SequenceUnknownOperator {
            operator: other.to_string(),
            site: Box::new(SequenceSite::unlocated()),
        }),
    }
}

/// Container event keys carried by inline sequences and group definitions.
pub const CONTAINER_EVENT_KEYS: &[&str] = &["initialize", "start", "success", "failure", "blocked", "cancelled", "finalize"];

/// Validate task grammar before preparation can execute any work.
///
/// Inline containers are validated transitively, an inline group's events and
/// legs included, so a nested container's events fail here, before the root
/// `initialize` runs, at any depth. Referenced containers are judged when
/// static preflight loads them. `property` is the task's authored path in
/// `origin` (`sequence[1]`, or empty for a file whose root is the task); it
/// locates the task `when`/`loop` diagnostics.
pub fn validate_task_grammar(map: &serde_json::Map<String, Value>, origin: &std::path::Path, property: &str) -> Result<(), CompositionError> {
    validate_task_grammar_at(map, origin, property, true)
}

/// [`validate_task_grammar`] for the task alone: its own keys, events,
/// declarations, guard, inputs, loop, inline group object, and the shape of
/// its `sequence:` value, but not its group legs or its inline list's items.
/// A check reads those one by one, so one bad leg or item does not hide its
/// siblings.
///
/// ## Errors
///
/// As [`validate_task_grammar`], less those of the legs and items.
pub fn validate_task_grammar_shallow(map: &serde_json::Map<String, Value>, origin: &std::path::Path, property: &str) -> Result<(), CompositionError> {
    validate_task_grammar_at(map, origin, property, false)
}

fn validate_task_grammar_at(
    map: &serde_json::Map<String, Value>,
    origin: &std::path::Path,
    property: &str,
    descend: bool,
) -> Result<(), CompositionError> {
    super::removed::refuse_removed(super::removed::RemovedOwner::Task, map, origin, property)?;
    let inline = matches!(map.get("sequence"), Some(Value::Array(_)));
    if !inline && let Some(key) = CONTAINER_EVENT_KEYS.iter().find(|key| map.contains_key(**key)) {
        return Err(CompositionError::RemovedGrammar {
            source_path: origin.to_path_buf(), path: (*key).into(), removed: (*key).into(),
            replacement: "container events belong on an inline `sequence:` list or inside a `group:` object; put referenced sequence events in its target document".into(),
            spelling: Box::new(crate::composition::error::RemovedSpelling::ReferencedContainerEvent),
            site: None,
        });
    }
    task_options(map, origin, property)?;
    super::declarations::task_declarations(map, origin, property)?;
    validate_container_events(map, origin, property)?;
    task_when(map, origin, property)?;
    task_with(map, origin, property)?;
    validate_default_values(map.get("default-values"), origin, &child_property(property, "default-values"))?;
    task_target(map, origin, property)?;
    task_loop(map, origin, property)?;
    if let Some(Value::Object(group)) = map.get("group") {
        let group_property = child_property(property, "group");
        validate_container_events(group, origin, &group_property)?;
        group_object_grammar(group, origin, &group_property)?;
        let legs = if descend { group.get("tasks").and_then(Value::as_array) } else { None };
        for (index, leg) in legs.into_iter().flatten().enumerate() {
            let Value::Object(leg) = leg else {
                // Same wording as `build_group`, which judges a group file's
                // legs; here the file is the one declaring the inline group.
                return Err(CompositionError::SequenceGroupInvalid {
                    group: group.get("name").and_then(Value::as_str).unwrap_or("<inline>").to_string(),
                    origin: origin.to_path_buf(),
                    problem: format!("task {} must be an object, got {}", index + 1, json_type_name(leg)),
                    fault: crate::composition::error::Fault::of(crate::composition::error::SequenceRule::GroupLegType).item(index + 1).actual_type(json_type_name(leg)),
                    site: Box::new(SequenceSite::at(origin, &format!("{group_property}.tasks[{index}]"))),
                });
            };
            validate_task_grammar(leg, origin, &format!("{group_property}.tasks[{index}]"))?;
        }
    }
    if let Some(value) = map.get("sequence") {
        let sequence_property = child_property(property, "sequence");
        match value {
            Value::Array(items) if descend => {
                super::normalize::normalize_plan_at(
                    items, super::model::SequenceSource::Inline, origin, true, &child_property(property, "sequence"),
                )?;
            }
            Value::Array(_) => {}
            Value::String(_) => {
                let spec = classify_source(value).map_err(|error| error.locate_sequence(origin, &sequence_property, None))?;
                if matches!(spec, SequenceSourceSpec::Shell(_)) {
                    return Err(CompositionError::sequence_invalid(
                        crate::composition::error::Fault::of(crate::composition::error::SequenceRule::NestedSourceCommand),
                        "task `sequence` must be a list or resolve to a file reference",
                        SequenceSite::at(origin, &sequence_property),
                    ));
                }
            }
            other => {
                return Err(CompositionError::sequence_invalid(
                    crate::composition::error::Fault::of(crate::composition::error::SequenceRule::NestedSourceType).actual_type(json_type_name(other)),
                    format!("task `sequence` must be a list or file reference, got {}", json_type_name(other)),
                    SequenceSite::at(origin, &sequence_property),
                ));
            }
        }
    }
    Ok(())
}

/// Join an authored property path and a child key; an empty parent is the
/// document root.
pub(crate) fn child_property(parent: &str, child: &str) -> String {
    if parent.is_empty() { child.to_string() } else { format!("{parent}.{child}") }
}

/// Validate a task's `when:` guard.
///
/// The guard must be a non-empty string that parses with the same condition
/// grammar as a lifecycle `when`. It is evaluated at the task's turn.
///
/// ## Errors
///
/// [`CompositionError::TaskWhenInvalid`] for a non-string, empty, or
/// unparsable guard. A guard on a step without an executable is refused
/// first, by [`task_options`].
fn task_when(map: &serde_json::Map<String, Value>, origin: &std::path::Path, property: &str) -> Result<(), CompositionError> {
    let Some(value) = map.get("when") else { return Ok(()) };
    let property = child_property(property, "when");
    let invalid = |message: String, actual_type, source| CompositionError::TaskWhenInvalid {
        source_path: origin.to_path_buf(), property: property.clone(), message, actual_type, source,
    };
    match value {
        Value::String(text) if text.trim().is_empty() => {
            return Err(invalid("`when` must not be an empty expression; remove the key to run the task unconditionally".into(), None, None));
        }
        Value::String(text) => {
            darkmatter::markdown::compose::expression::parse(text).map_err(|source| {
                invalid(format!("`when` is not a valid expression: {source}"), None, Some(source))
            })?;
        }
        other => {
            let actual = json_type_name(other);
            return Err(invalid(format!("`when` must be an expression string, got {actual}"), Some(actual), None));
        }
    }
    Ok(())
}

/// Refuse every task option the task's executable and authored form do not
/// take (the shipped `$key-advice-scope` table, read through
/// [`super::reserved::allows_task_option`]); a step with no executable takes
/// none. Presence decides, `null` included. Run before any option's value is
/// judged, so `with: 5` on a `task:` is a misplaced option, not a bad
/// mapping.
///
/// Container events and declarations keep their own placement errors, and a
/// task naming two executables is left to the exclusivity check.
///
/// ## Errors
///
/// [`CompositionError::SequenceTaskOptionInvalid`] at the first such option.
fn task_options(map: &serde_json::Map<String, Value>, origin: &std::path::Path, property: &str) -> Result<(), CompositionError> {
    use super::model::ExecutableField;
    use super::reserved;

    let mut executables = map.keys().filter_map(|key| ExecutableField::from_key(key));
    let executable = executables.next();
    if executables.next().is_some() {
        return Ok(());
    }
    let inline = executable == Some(ExecutableField::Sequence) && map.get("sequence").is_some_and(Value::is_array);
    let own_check = |key: &str| {
        CONTAINER_EVENT_KEYS.contains(&key) || matches!(key, "$schema" | "$state" | "template")
    };
    for key in map.keys() {
        if key == "name" || !reserved::is_task_option_key(key) || own_check(key) {
            continue;
        }
        let allowed = executable.is_some_and(|field| reserved::allows_task_option(field, &map[field.key()], key));
        if !allowed {
            return Err(CompositionError::SequenceTaskOptionInvalid {
                option: key.clone(),
                executable,
                inline,
                hint: option_hint(map, executable, key).1.into(),
                fault: crate::composition::error::Fault::of(option_hint(map, executable, key).0),
                site: Box::new(SequenceSite::at(origin, &child_property(property, key))),
            });
        }
    }
    Ok(())
}

/// Where a refused option belongs, for the task that wrote it.
fn option_hint(
    map: &serde_json::Map<String, Value>, executable: Option<super::model::ExecutableField>, key: &str,
) -> (crate::composition::error::SequenceRule, &'static str) {
    use super::model::ExecutableField as F;
    use crate::composition::error::SequenceRule as R;
    match (key, executable) {
        ("loop", Some(F::Group)) if map.get("group").is_some_and(Value::is_object) => (R::LoopOnInlineGroup,
            "a group's loop goes on its group object, beside `tasks:` (`group: { loop: …, tasks: […] }`)"),
        ("loop", Some(F::Group)) => (R::LoopOnGroupReference, "this task references a group; put `loop:` in that group file's object, beside its `tasks:`"),
        ("loop", Some(F::Sequence)) => (R::LoopOnSequenceReference, "this task references a sequence document; put `loop:` at that document's root, beside its `sequence:`"),
        ("loop", Some(F::Compose | F::InlineCompose | F::Prompt)) => (R::LoopOnPrompt,
            "a prompt task repeats through its document's own frontmatter `loop:`; or wrap the task in an inline `sequence:` and put `loop:` beside that"),
        ("loop", Some(F::Task)) => (R::LoopOnTaskReference, "this task references a task file; wrap it in an inline `sequence:` and put `loop:` beside that"),
        ("loop", Some(_)) => (R::LoopOnLeafTask, "shell and side-effect tasks repeat only inside a looping container; wrap the task in an inline `sequence:` and put `loop:` beside that"),
        ("loop", None) => (R::LoopOnBodyStep, "a step that runs the document body has no loop of its own; put `loop:` at the sequence document's root, or on an inline `sequence:` or a `group:` object"),
        ("when", None) => (R::WhenOnBodyStep, "`when` guards a task and goes beside its executable; a step that runs the document body takes no guard"),
        (_, None) => (R::OptionOnBodyStep, "a step that runs the document body takes no task options; give it an executable, or move the value into the document"),
        (_, Some(F::Task)) => (R::OptionOnTaskReference, "a `task:` reference takes only `name` and `when`; write the other options inside the referenced task file"),
        (_, Some(_)) => (R::OptionNotRead, "this executable does not read it; move it to a task whose executable does"),
    }
}

/// Check a task's `with:` against the shape every `with` shares, where the
/// task's executable takes one ([`task_options`] refused it elsewhere).
/// `with: {}` is valid and equals no `with`.
///
/// ## Errors
///
/// The `LifecycleWith*` shape errors, rooted at the task's `with`, or
/// [`CompositionError::SequenceTaskWithReserved`] at the offending key.
fn task_with(map: &serde_json::Map<String, Value>, origin: &std::path::Path, property: &str) -> Result<(), CompositionError> {
    let Some(value) = map.get("with") else { return Ok(()) };
    let with = super::super::lifecycle::with_mapping_shape(value, origin, property)?;
    if let Some(key) = with.keys().find(|key| reserved_value_key(key)) {
        return Err(CompositionError::SequenceTaskWithReserved {
            task: map.get("name").and_then(Value::as_str).unwrap_or("task").to_string(),
            key: key.clone(),
            site: Box::new(SequenceSite::at(origin, &child_property(property, &format!("with.{key}")))),
        });
    }
    Ok(())
}

/// Check an authored `default-values:` declaration, of a sequence, a task,
/// or a prompt document: absent, or a mapping naming no reserved sequence
/// key (a generated step field, `seq`/`group`/`loop`, or a sequence
/// declaration, through a dotted or indexed path too). A null entry inside
/// the mapping supplies no fallback for that key; a whole `null` is refused.
///
/// ## Errors
///
/// [`CompositionError::SequenceDefaultValuesInvalid`] at the option, or at
/// the reserved key inside it.
pub(crate) fn validate_default_values(value: Option<&Value>, origin: &std::path::Path, property: &str) -> Result<(), CompositionError> {
    match value {
        None => Ok(()),
        Some(Value::Object(values)) => match values.keys().find(|key| reserved_value_key(key)) {
            Some(key) => Err(CompositionError::SequenceDefaultValuesInvalid {
                problem: format!("`{key}` is reserved by sequences and cannot be given a fallback value"),
                key: Some(key.clone()),
                site: Box::new(SequenceSite::at(origin, &child_property(property, key))),
            }),
            None => Ok(()),
        },
        Some(other) => Err(CompositionError::SequenceDefaultValuesInvalid {
            problem: format!("`default-values` must be a mapping, got {}", json_type_name(other)),
            key: None,
            site: Box::new(SequenceSite::at(origin, property)),
        }),
    }
}

/// Whether a value key, or the root of its dotted or indexed path, is a
/// reserved sequence key.
pub(super) fn reserved_value_key(key: &str) -> bool {
    let root = key.split(['.', '[']).next().unwrap_or(key);
    super::reserved::is_reserved_state_key(root) || super::reserved::is_declaration_write(key)
}

/// Judge an authored `compose:`/`inline-compose:`/`prompt:` text as a plain
/// target ([`plain_target`]). A non-string or blank value is left to the
/// reference check that reads the target, which has always refused it.
fn task_target(map: &serde_json::Map<String, Value>, origin: &std::path::Path, property: &str) -> Result<(), CompositionError> {
    use super::model::ExecutableField;
    for field in ExecutableField::ALL.into_iter().filter(|field| field.runs_prompt()) {
        if let Some(value @ Value::String(text)) = map.get(field.key()) && !text.trim().is_empty() {
            plain_target(field, value, origin, &child_property(property, field.key()))?;
        }
    }
    Ok(())
}

/// Read `value` as the plain file reference a `compose:`, `inline-compose:`,
/// or `prompt:` target must be, authored at `property` of `origin`.
///
/// A plain target takes none of `sequence:`'s suffixes: a top-level `->`
/// offset or `::` operator is refused. An `->` or `::` inside quotes or a
/// `{{ … }}` span is literal text, as the sequence reference scanner reads
/// it. A whole `{{ … }}` value is a dynamic target and stays; a whole
/// `$( … )` expansion is refused.
///
/// ## Errors
///
/// [`CompositionError::SequenceTaskTargetInvalid`] for a non-string, empty,
/// suffixed, or shell-expansion target.
pub fn plain_target(
    field: super::model::ExecutableField,
    value: &Value,
    origin: &std::path::Path,
    property: &str,
) -> Result<String, CompositionError> {
    let invalid = |authored: &str, problem: String| CompositionError::SequenceTaskTargetInvalid {
        executable: field,
        authored: authored.to_string(),
        problem,
        site: Box::new(SequenceSite::at(origin, property)),
    };
    let raw = match value {
        Value::String(raw) => raw.trim(),
        other => return Err(invalid(&other.to_string(), format!("must be a file reference, got {}", json_type_name(other)))),
    };
    if raw.is_empty() {
        return Err(invalid(raw, "must not be empty".into()));
    }
    if whole_value_span(raw, "$(", ")").is_some() {
        return Err(invalid(raw, "a shell expansion cannot name the target; write the file reference".into()));
    }
    for (suffix, what) in [("->", "an `->` offset"), ("::", "an `::` operator")] {
        if find_span_aware(raw, suffix).is_some() {
            return Err(invalid(raw, format!("takes no suffix, but has {what}; only `sequence:` selects from a file")));
        }
    }
    Ok(raw.to_string())
}

/// Validate an inline nested sequence's `loop:` with the loop parser; on any
/// other task [`task_options`] refused it.
fn task_loop(map: &serde_json::Map<String, Value>, origin: &std::path::Path, property: &str) -> Result<(), CompositionError> {
    if map.contains_key("loop") && matches!(map.get("sequence"), Some(Value::Array(_))) {
        return container_loop(map, LoopOwner::Sequence, &LoopLocation { source_path: origin.to_path_buf(), property: child_property(property, "loop") }).map(drop);
    }
    Ok(())
}

/// Check a group object's own keys: `loop:` goes to [`container_loop`], and
/// `when:` is a task key, not a group key.
///
/// ## Errors
///
/// [`CompositionError::WhenMisplaced`] for `when`, and the loop parser's
/// errors for `loop`.
pub(crate) fn group_object_grammar(group: &serde_json::Map<String, Value>, origin: &std::path::Path, property: &str) -> Result<(), CompositionError> {
    if group.contains_key("when") {
        return Err(CompositionError::WhenMisplaced {
            source_path: origin.to_path_buf(), property: child_property(property, "when"),
            hint: "`when` is a task key; put it beside `group:` on the task that runs the group".into(),
        });
    }
    super::declarations::reject_group_declarations(group, origin, property)?;
    container_loop(group, LoopOwner::Group, &LoopLocation { source_path: origin.to_path_buf(), property: child_property(property, "loop") }).map(drop)
}

/// Check the root keys of a sequence document (Markdown frontmatter, a
/// standalone YAML file, or a referenced formal document) that belong to this
/// grammar rather than to the lifecycle parser.
///
/// `when:` is rejected: the document body is not a step, so it has nothing to
/// guard. `$state` and `template` are judged for placement and shape
/// ([`super::declarations::root_declarations`]) whatever the list holds, an
/// empty one included. `loop:` is a sequence loop, validated by the loop parser
/// (`container_loop`). Run this before the root's lifecycle events are
/// parsed, so a malformed root loop gets the loop parser's diagnostic rather
/// than a lifecycle one.
///
/// ## Errors
///
/// [`CompositionError::WhenMisplaced`] for a root `when`, the declaration
/// placement and shape errors, invalid `default-values`, and the loop
/// parser's errors for a root `loop`.
pub fn validate_sequence_root(root: &serde_json::Map<String, Value>, origin: &std::path::Path) -> Result<(), CompositionError> {
    visit_sequence_root(root, origin, &mut Err)
}

/// The authored root rules in launch order. The dry walk keeps independent
/// errors without imposing the launch's fail-fast boundary on the report.
pub(super) fn visit_sequence_root(
    root: &serde_json::Map<String, Value>,
    origin: &std::path::Path,
    report: &mut impl FnMut(CompositionError) -> Result<(), CompositionError>,
) -> Result<(), CompositionError> {
    if root.contains_key("when") {
        report(CompositionError::WhenMisplaced {
            source_path: origin.to_path_buf(), property: "when".into(),
            hint: "a sequence document's body is not a step, so its root takes no guard; `when` is a task key, written beside a step's executable".into(),
        })?;
    }
    super::declarations::visit_root_declarations(root, origin, report)?;
    if let Err(error) = validate_default_values(root.get("default-values"), origin, "default-values") {
        report(error)?;
    }
    if let Err(error) = container_loop(root, LoopOwner::Sequence, &LoopLocation::document_root(origin)) {
        report(error)?;
    }
    Ok(())
}

/// Parse the container `loop:` in `map`, if any, with `owner`'s grammar, so
/// an invalid loop is its own located error.
pub(crate) fn container_loop(
    map: &serde_json::Map<String, Value>, owner: LoopOwner, location: &LoopLocation,
) -> Result<Option<super::super::looping::LoopBlock>, CompositionError> {
    map.get("loop").map(|value| super::super::looping::parse_loop_block(value, owner, location)).transpose()
}

/// Parse each container event `map` carries, one at a time.
fn validate_container_events(
    map: &serde_json::Map<String, Value>, origin: &std::path::Path, property: &str,
) -> Result<(), CompositionError> {
    for key in CONTAINER_EVENT_KEYS {
        if let Some(value) = map.get(*key) {
            let mut root = serde_json::Map::new();
            root.insert((*key).into(), value.clone());
            if let Err(mut error) = super::super::lifecycle::parse_lifecycle_config(&Value::Object(root), origin) {
                // The event parser reads a synthetic top-level stack.
                match &mut error {
                    CompositionError::LifecycleStackInvalidShape { property: node, .. } => *node = child_property(property, node),
                    CompositionError::LifecycleCall(failure) => failure.property = child_property(property, &failure.property),
                    _ => {}
                }
                return Err(error);
            }
        }
    }
    Ok(())
}

