//! Structural admission of one host registration member: which of the five
//! member kinds a file is, and whether its top-level envelope is the closed
//! key set that kind's definition (`simplified-schema/schemas/*.yaml`)
//! allows, each key holding a value of the right YAML type.
//!
//! This is the one place the envelope rules of a registration member are
//! written for readers that do not prepare the member: Darkmatter's
//! registration loader classifies every member with [`admit_member`] before
//! its full preparation, and Claudine's build script refuses an ill-formed
//! inventory with it before any code is generated. The full preparation
//! (envelope admission against the compiled definitions, payload grammar,
//! imports) stays with the loader and the generator; nothing here resolves
//! or parses a schema.
//!
//! Because Claudine's build script compiles this file through `#[path]`, it
//! depends on `std` and `serde_yaml_ng` only.
//!
//! | Kind | Keys | Required |
//! |---|---|---|
//! | `schema-trigger` | `kind`, `name`, `description`, `match`, `$schema`, `types`, `registration-mode` | `match` (a missing or `null` `$schema` is a matcher-only trigger); with `registration-mode: additive`, a `$schema` mapping |
//! | `yaml-schema` | `kind`, `description`, `categories`, `$schema`, `types`, and from format 4 `list-rendering` | `$schema` |
//! | `namespace-schema` | `kind`, `namespace`, `extend`, `description`, `categories`, `$schema`, `types` | a string `namespace`, a `$schema` mapping; `extend`, when written, a boolean; `categories`, when written and not `null`, a nonempty list of strings |
//! | `schema` (types-only) | `kind`, `name`, `description`, `categories`, `$schema`, `types` | a non-empty `types` mapping; `$schema` absent or `null` |
//! | `expression-schema` | `kind`, `description`, `categories`, `types` | a non-empty `categories` list and a non-empty `types` mapping |
//!
//! A `kind: mutation-schema` file is refused on its `kind`: a host declares
//! expressions, never actions ([`MUTATION_REFUSAL`]). An expression catalog's
//! callable semantics are judged by Darkmatter's catalog reader, not here.
//!
//! From registration format 4 ([`LIST_RENDERING_FORMAT`]) a `yaml-schema`
//! member may declare `list-rendering`: the property holding the rows of
//! the list its kind describes and the host's row key classifications
//! ([`ListRendering`]). It is refused in an earlier format and on every
//! other member kind. Whether the rows property is declared by the
//! member's `$schema`, and whether the member claims exactly one kind, need
//! the prepared schema and are judged by the registration loader.
//!
//! A trigger's `registration-mode` may be omitted (the trigger identifies
//! its host) or written as the string `additive` (it only adds types);
//! `null`, an empty string, another string, or another YAML type is refused.
//! Whether an additive payload only types keys (no closure, `required`,
//! `default`, or eager value) needs the parsed payload, which the semantic
//! loader judges.
//!
//! An optional scalar may be omitted; written as `null`, a `name` and a
//! trigger's or namespace's `description` are refused, while a
//! `yaml-schema`'s or library's `description` reads as absent, as every
//! load path of those documents reads it.

use serde_yaml_ng::Value;

/// What a member file is, by its own `kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MemberKind {
    /// `kind: schema-trigger`: selects and types Markdown documents.
    Trigger,
    /// `kind: yaml-schema`: defines a YAML document kind.
    YamlSchema,
    /// `kind: namespace-schema`: declares one expression global.
    Namespace,
    /// `kind: schema` with `types` and no `$schema`: reusable types.
    Library,
    /// `kind: expression-schema`: the host's expression functions, with a
    /// derived `.facts.json` companion.
    ExpressionSchema,
}

impl MemberKind {
    /// The `kind` value a member of this kind declares.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Trigger => "schema-trigger",
            Self::YamlSchema => "yaml-schema",
            Self::Namespace => "namespace-schema",
            Self::Library => "schema",
            Self::ExpressionSchema => "expression-schema",
        }
    }

    /// Every top-level key a member of this kind may write; the closed
    /// envelope of its definition.
    #[must_use]
    pub const fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Trigger => &["kind", "name", "description", "match", "$schema", "types", REGISTRATION_MODE_KEY],
            Self::YamlSchema => &["kind", "description", "categories", "$schema", "types"],
            Self::Namespace => &["kind", "namespace", "extend", "description", "categories", "$schema", "types"],
            Self::Library => &["kind", "name", "description", "categories", "$schema", "types"],
            Self::ExpressionSchema => &["kind", "description", "categories", "types"],
        }
    }
}

/// A member whose envelope [`admit_member`] admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmittedMember {
    #[allow(missing_docs)]
    pub kind: MemberKind,
    /// The display `name` of a trigger or library, when it declares one.
    pub name: Option<String>,
    /// A format 4 `yaml-schema` member's list metadata, when it declares
    /// one.
    pub list_rendering: Option<ListRendering>,
    /// Whether a trigger declares `registration-mode: additive`: it adds
    /// types beneath any host and never identifies its own.
    pub additive: bool,
}

/// The key a trigger member declares its registration mode under.
pub const REGISTRATION_MODE_KEY: &str = "registration-mode";

/// The registration format from which a `yaml-schema` member may declare
/// `list-rendering`.
pub const LIST_RENDERING_FORMAT: u64 = 4;

/// The key a `yaml-schema` member declares its list metadata under.
pub const LIST_RENDERING_KEY: &str = "list-rendering";

/// A host list kind's metadata, as a format 4 `yaml-schema` member's
/// `list-rendering` declares it: where a document of the kind keeps its
/// rows, and how the host classifies row keys.
///
/// Admission guarantees each key list holds unique, nonblank strings,
/// `execution_only_keys` is a subset of `reserved_keys`, and
/// `execution_keys` and `reserved_keys` share no key. A key may be both an
/// execution key and a reserved template key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListRendering {
    /// The literal top-level key whose array holds the rows
    /// (`rows-property`).
    pub rows_property: String,
    /// Keys a row may author that the host executes; they are kept in the
    /// rendered row and left out of the `$state` view (`execution-keys`).
    pub execution_keys: Vec<String>,
    /// Keys no author may write in a row or a template (`reserved-keys`).
    pub reserved_keys: Vec<String>,
    /// Reserved keys only the host's runner supplies, such as an
    /// invocation ID (`execution-only-keys`).
    pub execution_only_keys: Vec<String>,
    /// Further keys a template may not write (`reserved-template-keys`).
    pub reserved_template_keys: Vec<String>,
}

/// The fields of `list-rendering`, all required.
const LIST_RENDERING_FIELDS: [&str; 5] =
    ["rows-property", "execution-keys", "reserved-keys", "execution-only-keys", "reserved-template-keys"];

/// Why a member's envelope is not admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberRefusal {
    /// The member's kind, when its `kind` named one.
    pub kind: Option<MemberKind>,
    /// The top-level key the refusal is about; `None` for the document as a
    /// whole.
    pub field: Option<String>,
    /// Whether `field` is absent from the document: the refusal is about the
    /// mapping that lacks it, which is where a reader reports it, rather than
    /// about a value written under it.
    pub absent: bool,
    /// The keys and indices below `field` the refusal is about
    /// (`["rows-property"]` under `list-rendering`); empty for `field`
    /// itself. With [`Self::absent`], the last one names what is missing
    /// from the mapping the others lead to.
    pub below: Vec<String>,
    #[allow(missing_docs)]
    pub message: String,
}

impl std::fmt::Display for MemberRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

/// The member kinds, as a refusal lists them.
pub const MEMBER_KINDS: &str =
    "a `schema-trigger`, `yaml-schema`, `namespace-schema`, `expression-schema`, or types-only `schema`";

/// Why a `kind: mutation-schema` member is refused.
pub const MUTATION_REFUSAL: &str = "host-defined actions are not supported";

/// [`admit_member`] over `text`, read as one YAML document.
///
/// ## Errors
///
/// Text that is not one YAML document, and every refusal of
/// [`admit_member`].
pub fn admit_member_text(text: &str) -> Result<AdmittedMember, MemberRefusal> {
    admit_member_text_in(text, LIST_RENDERING_FORMAT - 1)
}

/// [`admit_member_text`] for a member of a bundle in registration format
/// `format_version`.
///
/// ## Errors
///
/// As [`admit_member_in`].
pub fn admit_member_text_in(text: &str, format_version: u64) -> Result<AdmittedMember, MemberRefusal> {
    let value: Value = serde_yaml_ng::from_str(text)
        .map_err(|cause| refusal(None, format!("the file is not one YAML document: {cause}")))?;
    admit_member_in(&value, format_version)
}

/// Admits `value`, one member's document, by its `kind` and closed
/// envelope (see the module table).
///
/// ## Errors
///
/// The first problem found: a document that is not a mapping, a missing or
/// unknown `kind`, a key the kind does not allow, a required key that is
/// missing or `null`, an optional scalar written as `null`, and a value of
/// the wrong YAML type. A missing `kind` or required key is refused
/// [`absent`](MemberRefusal::absent); a written `null` is not.
pub fn admit_member(value: &Value) -> Result<AdmittedMember, MemberRefusal> {
    admit_member_in(value, LIST_RENDERING_FORMAT - 1)
}

/// [`admit_member`] for a member of a bundle in registration format
/// `format_version`: from [`LIST_RENDERING_FORMAT`], a `yaml-schema` may
/// also declare `list-rendering`.
///
/// ## Errors
///
/// Every refusal of [`admit_member`]; a `list-rendering` in an earlier
/// format or on another kind; and a `list-rendering` that is not a
/// [`ListRendering`] (see its guarantees): `null`, not a mapping, a missing
/// or unknown field, a blank `rows-property`, a key list that is not a list
/// of unique nonblank strings, execution-only keys that are not reserved,
/// or a key that is both an execution key and reserved.
pub fn admit_member_in(value: &Value, format_version: u64) -> Result<AdmittedMember, MemberRefusal> {
    let Value::Mapping(mapping) = value else {
        return Err(refusal(None, "the file is not a YAML mapping".to_string()));
    };
    let kind = match mapping.get("kind") {
        Some(Value::String(kind)) => match kind.as_str() {
            "schema-trigger" => MemberKind::Trigger,
            "yaml-schema" => MemberKind::YamlSchema,
            "namespace-schema" => MemberKind::Namespace,
            "schema" => MemberKind::Library,
            "expression-schema" => MemberKind::ExpressionSchema,
            "mutation-schema" => return Err(at("kind", MUTATION_REFUSAL.to_string())),
            other => return Err(at("kind", format!("its `kind` is `{other}`; a member is {MEMBER_KINDS}"))),
        },
        Some(other) => return Err(at("kind", format!("its `kind` must be a string, got {}", yaml_kind(other)))),
        None => return Err(missing("kind", format!("it declares no `kind`; a member is {MEMBER_KINDS}"))),
    };
    admit_kind(mapping, kind, format_version).map_err(|refusal| MemberRefusal { kind: Some(kind), ..refusal })
}

fn admit_kind(mapping: &serde_yaml_ng::Mapping, kind: MemberKind, format_version: u64) -> Result<AdmittedMember, MemberRefusal> {
    let label = kind_label(kind);
    for key in mapping.keys() {
        match key.as_str() {
            Some(key) if kind.keys().contains(&key) => {}
            Some(LIST_RENDERING_KEY) if kind != MemberKind::YamlSchema => {
                return Err(at(
                    LIST_RENDERING_KEY,
                    format!("`{LIST_RENDERING_KEY}` is not a field of {label}; only a `yaml-schema` declares list metadata"),
                ));
            }
            Some(LIST_RENDERING_KEY) if format_version < LIST_RENDERING_FORMAT => {
                return Err(at(
                    LIST_RENDERING_KEY,
                    format!(
                        "`{LIST_RENDERING_KEY}` needs registration format {LIST_RENDERING_FORMAT}; this bundle's manifest \
                         declares format {format_version}"
                    ),
                ));
            }
            Some(LIST_RENDERING_KEY) => {}
            Some(key) => {
                return Err(at(key, format!("`{key}` is not a field of {label}; it declares only {}", listed(kind.keys()))));
            }
            None => return Err(refusal(None, format!("{label} has a key that is not a string"))),
        }
    }
    let field = |key: &str| mapping.get(key);
    let name = match kind {
        MemberKind::Trigger | MemberKind::Library => name(field("name"))?,
        MemberKind::YamlSchema | MemberKind::Namespace | MemberKind::ExpressionSchema => None,
    };
    // A `kind: schema` or `yaml-schema` document reads a null `description`
    // as absent on every load path; a trigger's and a namespace's refuse it.
    // A catalog's `description` may be omitted or empty, never `null`.
    let kinded = matches!(kind, MemberKind::YamlSchema | MemberKind::Library);
    description(field("description"), Description { null_is_absent: kinded, not_empty: kinded })?;
    match kind {
        MemberKind::Trigger => {
            match field("match") {
                None => return Err(missing("match", format!("{label} declares a non-null `match`"))),
                Some(Value::Null) => return Err(at("match", format!("{label} declares a non-null `match`"))),
                Some(Value::Mapping(_) | Value::Sequence(_)) => {}
                Some(other) => {
                    return Err(at("match", format!("`match` must be a condition mapping or a list of them, got {}", yaml_kind(other))));
                }
            }
            let additive = registration_mode(field(REGISTRATION_MODE_KEY))?;
            match field("$schema") {
                None if additive => {
                    return Err(missing("$schema", format!("an additive {} declares the types it adds as a `$schema` mapping", &label[2..])));
                }
                Some(Value::Null) if additive => {
                    return Err(at("$schema", format!("an additive {} declares the types it adds as a `$schema` mapping", &label[2..])));
                }
                // A missing or null `$schema` is a matcher-only trigger.
                None | Some(Value::Null) => {}
                Some(payload) => schema_carrier(payload)?,
            }
            if additive && let Some(payload) = field("$schema").filter(|payload| !payload.is_mapping()) {
                return Err(at(
                    "$schema",
                    format!("an additive trigger's `$schema` must be an inline mapping, got {}", yaml_kind(payload)),
                ));
            }
            types(field("types"), label, Types::Optional)?;
        }
        MemberKind::YamlSchema => {
            match field("$schema") {
                None => return Err(missing("$schema", format!("{label} declares a `$schema` mapping"))),
                Some(Value::Null) => return Err(at("$schema", format!("{label} declares a `$schema` mapping"))),
                Some(Value::Mapping(_)) => {}
                Some(other) => return Err(at("$schema", format!("`$schema` must be a mapping, got {}", yaml_kind(other)))),
            }
            categories(field("categories"), kind)?;
            types(field("types"), label, Types::NullableNotEmpty)?;
        }
        MemberKind::Namespace => {
            match field("namespace") {
                Some(Value::String(_)) => {}
                None => return Err(missing("namespace", format!("{label} declares a string `namespace`"))),
                Some(other) => return Err(at("namespace", format!("`namespace` must be a string, got {}", yaml_kind(other)))),
            }
            match field("extend") {
                None | Some(Value::Bool(_)) => {}
                Some(other) => return Err(at("extend", format!("`extend` must be `true` or `false`, got {}", yaml_kind(other)))),
            }
            match field("$schema") {
                Some(Value::Mapping(_)) => {}
                None => return Err(missing("$schema", format!("{label} declares a `$schema` mapping"))),
                Some(other) => return Err(at("$schema", format!("`$schema` must be a mapping, got {}", yaml_kind(other)))),
            }
            categories(field("categories"), kind)?;
            types(field("types"), label, Types::Optional)?;
        }
        MemberKind::Library => {
            if field("$schema").is_some_and(|payload| !payload.is_null()) {
                return Err(at("$schema", format!("{label} is a types-only library; it may not declare `$schema`")));
            }
            categories(field("categories"), kind)?;
            types(field("types"), label, Types::RequiredNotEmpty)?;
        }
        MemberKind::ExpressionSchema => {
            match field("categories") {
                None => return Err(missing("categories", format!("{label} declares a non-empty `categories` list"))),
                Some(Value::Null) => return Err(at("categories", format!("{label} declares a non-empty `categories` list"))),
                Some(value) => categories(Some(value), kind)?,
            }
            types(field("types"), label, Types::RequiredNotEmpty)?;
        }
    }
    let list_rendering = match kind {
        MemberKind::YamlSchema => field(LIST_RENDERING_KEY).map(list_rendering).transpose()?,
        _ => None,
    };
    let additive = kind == MemberKind::Trigger && field(REGISTRATION_MODE_KEY).is_some();
    Ok(AdmittedMember { kind, name, list_rendering, additive })
}

/// A trigger's written `registration-mode`: `false` when omitted, `true`
/// for `additive`.
fn registration_mode(value: Option<&Value>) -> Result<bool, MemberRefusal> {
    match value {
        None => Ok(false),
        Some(Value::String(mode)) if mode == "additive" => Ok(true),
        Some(Value::Null) => Err(not_null(REGISTRATION_MODE_KEY)),
        Some(Value::String(mode)) if mode.trim().is_empty() => Err(at(
            REGISTRATION_MODE_KEY,
            format!("its `{REGISTRATION_MODE_KEY}` must not be empty; omit it for an identifying trigger, or write `additive`"),
        )),
        Some(Value::String(mode)) => Err(at(
            REGISTRATION_MODE_KEY,
            format!("its `{REGISTRATION_MODE_KEY}` `{mode}` is not a registration mode; omit it, or write `additive`"),
        )),
        Some(other) => Err(at(
            REGISTRATION_MODE_KEY,
            format!("its `{REGISTRATION_MODE_KEY}` must be the string `additive`, got {}", yaml_kind(other)),
        )),
    }
}

/// A written `list-rendering` value, admitted.
fn list_rendering(value: &Value) -> Result<ListRendering, MemberRefusal> {
    let Value::Mapping(map) = value else {
        let got = yaml_kind(value);
        return Err(at(LIST_RENDERING_KEY, format!("`{LIST_RENDERING_KEY}` must be a mapping of list metadata, got {got}")));
    };
    for key in map.keys() {
        match key.as_str() {
            Some(key) if LIST_RENDERING_FIELDS.contains(&key) => {}
            Some(key) => {
                return Err(below(
                    &[key],
                    format!("`{key}` is not a field of `{LIST_RENDERING_KEY}`; it declares only {}", listed(&LIST_RENDERING_FIELDS)),
                ));
            }
            None => return Err(at(LIST_RENDERING_KEY, format!("`{LIST_RENDERING_KEY}` has a key that is not a string"))),
        }
    }
    for field in LIST_RENDERING_FIELDS {
        if !map.contains_key(field) {
            return Err(MemberRefusal {
                absent: true,
                ..below(&[field], format!("`{LIST_RENDERING_KEY}` declares `{field}`; write `[]` for an empty key list"))
            });
        }
    }
    let rows_property = match map.get("rows-property") {
        Some(Value::String(text)) if !text.trim().is_empty() => text.clone(),
        Some(Value::String(_)) => return Err(below(&["rows-property"], "`rows-property` must not be blank".to_string())),
        Some(other) => {
            return Err(below(&["rows-property"], format!("`rows-property` must be a string key, got {}", yaml_kind(other))));
        }
        None => unreachable!("every field is present"),
    };
    let keys = |field: &str| key_list(field, &map[field]);
    let rendering = ListRendering {
        rows_property,
        execution_keys: keys("execution-keys")?,
        reserved_keys: keys("reserved-keys")?,
        execution_only_keys: keys("execution-only-keys")?,
        reserved_template_keys: keys("reserved-template-keys")?,
    };
    if let Some((index, key)) =
        rendering.execution_only_keys.iter().enumerate().find(|(_, key)| !rendering.reserved_keys.contains(key))
    {
        return Err(below(
            &["execution-only-keys", &index.to_string()],
            format!("`{key}` is an execution-only key, so `reserved-keys` must list it too"),
        ));
    }
    if let Some((index, key)) =
        rendering.execution_keys.iter().enumerate().find(|(_, key)| rendering.reserved_keys.contains(key))
    {
        return Err(below(
            &["execution-keys", &index.to_string()],
            format!("`{key}` is both an execution key and a reserved key; a row may author an execution key"),
        ));
    }
    Ok(rendering)
}

/// One `list-rendering` key list: unique nonblank strings, possibly none.
fn key_list(field: &str, value: &Value) -> Result<Vec<String>, MemberRefusal> {
    let Value::Sequence(items) = value else {
        return Err(below(&[field], format!("`{field}` must be a list of keys, got {}", yaml_kind(value))));
    };
    let mut keys: Vec<String> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let at = [field, &index.to_string()];
        let key = match item {
            Value::String(key) if key.trim().is_empty() => return Err(below(&at, format!("`{field}[{index}]` must not be blank"))),
            Value::String(key) => key,
            other => return Err(below(&at, format!("`{field}[{index}]` must be a string key, got {}", yaml_kind(other)))),
        };
        if keys.contains(key) {
            return Err(below(&at, format!("`{field}` lists `{key}` twice")));
        }
        keys.push(key.clone());
    }
    Ok(keys)
}

/// A refusal of the value at `path` under `list-rendering`.
fn below(path: &[&str], message: String) -> MemberRefusal {
    MemberRefusal { below: path.iter().map(|segment| (*segment).to_string()).collect(), ..at(LIST_RENDERING_KEY, message) }
}

/// The display `name` `text` declares, read leniently so a reader that
/// refuses the file can still name it: a kebab-case string `name` on a
/// `kind: schema-trigger` document, or on a `kind: schema` document without
/// a `$schema` export (a types-only library). `None` for every other
/// document, including text that is not YAML; an invalid `name` is the
/// document's failure, never a label.
#[must_use]
pub fn declared_name(text: &str) -> Option<String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let value: Value = serde_yaml_ng::from_str(text).ok()?;
    let map = value.as_mapping()?;
    let labeled = match map.get("kind").and_then(Value::as_str)? {
        "schema-trigger" => true,
        "schema" => map.get("$schema").is_none_or(Value::is_null),
        _ => false,
    };
    let name = map.get("name")?.as_str().filter(|name| is_kebab_case(name))?;
    labeled.then(|| name.to_string())
}

/// How a kind's `types` is written.
enum Types {
    /// May be omitted, never `null`; may be empty.
    Optional,
    /// May be omitted or `null`; never empty when written.
    NullableNotEmpty,
    /// Required, never empty.
    RequiredNotEmpty,
}

fn types(value: Option<&Value>, label: &str, rule: Types) -> Result<(), MemberRefusal> {
    match (value, rule) {
        (None, Types::Optional | Types::NullableNotEmpty) | (Some(Value::Null), Types::NullableNotEmpty) => Ok(()),
        (None, Types::RequiredNotEmpty) => Err(missing("types", format!("{label} declares a non-empty `types` mapping"))),
        (Some(Value::Null), Types::RequiredNotEmpty) => {
            Err(at("types", format!("{label} declares a non-empty `types` mapping")))
        }
        (Some(Value::Null), Types::Optional) => Err(not_null("types")),
        (Some(Value::Mapping(table)), Types::RequiredNotEmpty) if table.is_empty() => {
            Err(at("types", format!("{label} declares a non-empty `types` mapping")))
        }
        (Some(Value::Mapping(table)), Types::NullableNotEmpty) if table.is_empty() => {
            Err(at("types", "`types` must not be empty; omit it instead".to_string()))
        }
        (Some(Value::Mapping(_)), _) => Ok(()),
        (Some(other), _) => Err(at("types", format!("`types` must be a mapping of named types, got {}", yaml_kind(other)))),
    }
}

fn name(value: Option<&Value>) -> Result<Option<String>, MemberRefusal> {
    match value {
        None => Ok(None),
        Some(Value::Null) => Err(not_null("name")),
        Some(Value::String(name)) if is_kebab_case(name) => Ok(Some(name.clone())),
        Some(Value::String(name)) => Err(at("name", format!("its `name` `{name}` is not a kebab-case identifier"))),
        Some(other) => Err(at("name", format!("its `name` must be a string, got {}", yaml_kind(other)))),
    }
}

/// How a kind's `description` is written.
struct Description {
    null_is_absent: bool,
    not_empty: bool,
}

fn description(value: Option<&Value>, rule: Description) -> Result<(), MemberRefusal> {
    match value {
        None => Ok(()),
        Some(Value::Null) if rule.null_is_absent => Ok(()),
        Some(Value::Null) => Err(not_null("description")),
        Some(Value::String(text)) if rule.not_empty && text.is_empty() => {
            Err(at("description", "its `description` must not be empty; omit it instead".to_string()))
        }
        Some(Value::String(_)) => Ok(()),
        Some(other) => Err(at("description", format!("its `description` must be a string, got {}", yaml_kind(other)))),
    }
}

/// Why a written `categories:` value is not a list of category names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryListFault {
    /// The value is not a sequence; `got` names its YAML type.
    NotAList {
        #[allow(missing_docs)]
        got: &'static str,
    },
    /// The sequence is empty.
    Empty,
    /// The entry at `index` is not a written YAML string: `- 5` is a
    /// number and `- ~` is null, while `- "5"` is the name `5`.
    NotAString {
        #[allow(missing_docs)]
        index: usize,
        #[allow(missing_docs)]
        got: &'static str,
    },
}

impl std::fmt::Display for CategoryListFault {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAList { got } => write!(formatter, "`categories` must be a list of strings, got {got}"),
            Self::Empty => formatter.write_str("`categories` must not be empty; omit it instead"),
            Self::NotAString { index, got } => write!(formatter, "`categories[{index}]` must be a string, got {got}"),
        }
    }
}

/// The written shape of a `categories:` value, before any conversion: an
/// omitted or `null` list declares none, and a written one is a nonempty
/// sequence of YAML strings. Every reader of a list (bundle admission,
/// envelope admission, a whole-file check) shares this one verdict.
///
/// ## Errors
///
/// The first [`CategoryListFault`] in the value.
pub fn written_category_list(value: Option<&Value>) -> Result<(), CategoryListFault> {
    match value {
        None | Some(Value::Null) => Ok(()),
        Some(Value::Sequence(items)) if items.is_empty() => Err(CategoryListFault::Empty),
        Some(Value::Sequence(items)) => match items.iter().position(|item| !matches!(item, Value::String(_))) {
            None => Ok(()),
            Some(index) => Err(CategoryListFault::NotAString { index, got: yaml_kind(&items[index]) }),
        },
        Some(other) => Err(CategoryListFault::NotAList { got: yaml_kind(other) }),
    }
}

/// `kind`'s `categories:` value admitted; a namespace's bad entry is
/// refused at its index.
fn categories(value: Option<&Value>, kind: MemberKind) -> Result<(), MemberRefusal> {
    written_category_list(value).map_err(|fault| {
        let mut refusal = at("categories", fault.to_string());
        if let (MemberKind::Namespace, CategoryListFault::NotAString { index, .. }) = (kind, fault) {
            refusal.below = vec![index.to_string()];
        }
        refusal
    })
}

/// A trigger's `$schema` carrier: a reference, a mapping, or a root union,
/// never empty.
fn schema_carrier(payload: &Value) -> Result<(), MemberRefusal> {
    let empty = match payload {
        Value::String(text) => text.trim().is_empty(),
        Value::Mapping(map) => map.is_empty(),
        Value::Sequence(items) => items.is_empty(),
        other => {
            return Err(at(
                "$schema",
                format!("`$schema` must be a schema reference or a schema mapping, got {}", yaml_kind(other)),
            ));
        }
    };
    if empty {
        return Err(at("$schema", "`$schema` must not be empty; omit it for a matcher-only trigger".to_string()));
    }
    Ok(())
}

fn kind_label(kind: MemberKind) -> &'static str {
    match kind {
        MemberKind::Trigger => "a `schema-trigger`",
        MemberKind::YamlSchema => "a `yaml-schema`",
        MemberKind::Namespace => "a `namespace-schema`",
        MemberKind::Library => "a `kind: schema` member",
        MemberKind::ExpressionSchema => "an `expression-schema`",
    }
}

fn listed(keys: &[&str]) -> String {
    let quoted: Vec<String> = keys.iter().map(|key| format!("`{key}`")).collect();
    match quoted.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{}, and {last}", rest.join(", ")),
        _ => quoted.join(""),
    }
}

/// Lowercase letters, digits, and inner single dashes, starting with a
/// letter (`inline-compose-schema`).
fn is_kebab_case(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && !name.ends_with('-')
        && !name.contains("--")
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn yaml_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Sequence(_) => "sequence",
        Value::Mapping(_) => "mapping",
        Value::Tagged(_) => "tagged value",
    }
}

fn not_null(key: &str) -> MemberRefusal {
    at(key, format!("its `{key}` must not be null; omit it instead"))
}

fn at(key: &str, message: String) -> MemberRefusal {
    refusal(Some(key.to_string()), message)
}

/// A refusal of the required `key`, which the document omits.
fn missing(key: &str, message: String) -> MemberRefusal {
    MemberRefusal { absent: true, ..at(key, message) }
}

fn refusal(field: Option<String>, message: String) -> MemberRefusal {
    MemberRefusal { kind: None, field, absent: false, below: Vec::new(), message }
}
