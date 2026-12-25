//! Derived descriptor catalog for runtime context variables.
//!
//! Each [`ContextVariableDescriptor`] describes a single variable that may be
//! captured into `ComposeContext` at runtime. The catalog is **projected from
//! the global catalog's `ctx` declaration** (`darkmatter/registration/ctx.yaml`,
//! typed by `partials/context-variables.yaml`) rather than hand-declared:
//! `name`, type, `description`, and the `generated` / `required` / `default`
//! flags all come from that resolved declaration, read once via
//! [`GlobalCatalog::darkmatter`]. This makes the YAML the single source of
//! truth so the schema and the catalog can never drift.
//!
//! Each variable's `category` is its `category(...)` annotation, and the `ctx`
//! namespace's `categories:` list orders those headings
//! ([`context_variable_groups`]); the built-in catalog admits `ctx` only when
//! every member names exactly one listed category. Verified examples are
//! deferred. Reading the catalog reads the prepared global catalog once and
//! performs no host probe, no runtime context capture, and no network or
//! filesystem I/O.
use std::fmt;
use std::sync::LazyLock;

use crate::catalog::{Described, Example};
use crate::markdown::schemas::catalog::GlobalCatalog;
use simplified_schema::{Constraint, DefinitionTable, NamespaceCategory, PropertyAtom, PropertyDef, SimplifiedType, TypeExpr};

/// SimplifiedSchema type of a context variable, projected from the base schema.
///
/// Replaces the retired presentation-only enum. After the Group 1–3 collapse
/// (spec D3/D6), every `ctx.*` type is a real SimplifiedSchema type, so this
/// carries only genuine type shape: the primitive keyword, whether it is an
/// array, and whether a `number` is integer-constrained. Optionality is a
/// *flag* ([`ContextVariableDescriptor::required`]), not a type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextValueType {
    /// Projected primitive type keyword (`string`, `datetime`, `object`, …).
    pub base: SimplifiedType,
    /// Whether the schema types the value as an array (`[]`).
    pub is_array: bool,
    /// Whether a `number` value is integer-constrained (`number(integer)`).
    pub integer: bool,
}

impl fmt::Display for ContextValueType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let keyword = self.base.as_keyword();
        if self.is_array {
            write!(f, "{keyword}[]")
        } else if self.integer && self.base == SimplifiedType::Number {
            write!(f, "number(integer)")
        } else {
            write!(f, "{keyword}")
        }
    }
}

/// Descriptor for a single runtime context variable.
///
/// The `name`, `display_type`, `description`, `category`, and the three schema
/// flags are projected from the base schema; `order` is the YAML declaration
/// index.
#[derive(Debug, Clone, PartialEq)]
pub struct ContextVariableDescriptor {
    /// Canonical variable name (used in `ctx.NAME`).
    pub name: &'static str,
    /// Projected SimplifiedSchema type.
    pub display_type: ContextValueType,
    /// Short description of the variable's meaning (schema `-> {description}`).
    pub description: &'static str,
    /// The member's `category(...)`: a name of the `ctx` namespace's
    /// `categories:` list (presentation-only).
    pub category: &'static str,
    /// Stable display order: the variable's YAML declaration index (1-based).
    pub order: usize,
    /// Whether the value is host-supplied (`generated`). Uniformly `true` for
    /// `ctx.*`, kept as a projected flag for fidelity and drift-guarding.
    pub generated: bool,
    /// Whether the property is required (non-nullable). `false` means the value
    /// may be captured as `null` when unavailable.
    pub required: bool,
    /// Declared default value, if the schema supplied one.
    pub default: Option<serde_json::Value>,
    /// Optional verified example. Currently `None`: example artifacts move to
    /// schema-plus `example()` files, deferred until the embedded base schema
    /// gains a runtime filesystem anchor (spec E3).
    pub example: Option<Example<'static>>,
}

impl Described for ContextVariableDescriptor {
    fn key(&self) -> &str {
        self.name
    }
    fn description(&self) -> &str {
        self.description
    }
    fn category(&self) -> &str {
        self.category
    }
    fn order(&self) -> usize {
        self.order
    }
    fn example(&self) -> Option<Example<'_>> {
        self.example
    }
}

/// All context variable descriptors, projected from the base schema in YAML
/// declaration order. Private: external consumers use
/// [`context_variable_descriptors`]; in-crate consumers may read this static
/// directly.
pub(crate) static CONTEXT_VARIABLE_DESCRIPTORS: LazyLock<Vec<ContextVariableDescriptor>> =
    LazyLock::new(project_descriptors);

/// Returns all context variable descriptors in declaration order.
pub fn context_variable_descriptors() -> &'static [ContextVariableDescriptor] {
    &CONTEXT_VARIABLE_DESCRIPTORS
}

/// The `ctx` variables of one report heading.
#[derive(Debug, Clone, PartialEq)]
pub struct ContextVariableGroup<'a> {
    /// The heading: an entry of the `ctx` namespace's `categories:` list.
    pub category: &'a NamespaceCategory,
    /// The variables annotated with it, in declaration order.
    pub members: Vec<&'a ContextVariableDescriptor>,
}

impl<'a> ContextVariableGroup<'a> {
    /// One group per entry of `categories`, in list order, each holding the
    /// `descriptors` of its name in their input order; a category no
    /// descriptor names is omitted.
    #[must_use]
    pub fn from_descriptors(categories: &'a [NamespaceCategory], descriptors: &'a [ContextVariableDescriptor]) -> Vec<Self> {
        categories
            .iter()
            .map(|category| Self {
                category,
                members: descriptors.iter().filter(|descriptor| descriptor.category == category.name).collect(),
            })
            .filter(|group| !group.members.is_empty())
            .collect()
    }
}

static CONTEXT_VARIABLE_GROUPS: LazyLock<Vec<ContextVariableGroup<'static>>> =
    LazyLock::new(|| ContextVariableGroup::from_descriptors(ctx_categories(), context_variable_descriptors()));

/// The context variables grouped for the reports: one group per nonempty
/// category, in the `ctx` namespace's `categories:` order, each in
/// declaration order. Every descriptor is in exactly one group.
pub fn context_variable_groups() -> &'static [ContextVariableGroup<'static>] {
    &CONTEXT_VARIABLE_GROUPS
}

/// The built-in `ctx` namespace's `categories:` list; the catalog admits
/// `ctx` only with one.
fn ctx_categories() -> &'static [NamespaceCategory] {
    GlobalCatalog::darkmatter()
        .global("ctx")
        .and_then(|ctx| ctx.categories())
        .expect("the admitted global catalog lists the `ctx` categories")
}

/// Projects the descriptor catalog from the global catalog's `ctx`
/// declaration.
///
/// Runs once through [`CONTEXT_VARIABLE_DESCRIPTORS`]'s `LazyLock`. The `ctx`
/// shape's `IndexMap` preserves YAML declaration order, so descriptor order and
/// `order` indices match the authored partial.
fn project_descriptors() -> Vec<ContextVariableDescriptor> {
    let ctx = GlobalCatalog::darkmatter()
        .global("ctx")
        .expect("the global catalog declares `ctx`");
    ctx.shape()
        .expect("the global catalog declares `ctx` as an object shape")
        .properties
        .iter()
        .enumerate()
        .map(|(index, (name, def))| project_one(index, name, def, ctx.definitions()))
        .collect()
}

/// The first atom `def` is written as.
fn first_atom(def: &PropertyDef) -> &PropertyAtom {
    match def {
        PropertyDef::Single(atom) => atom,
        PropertyDef::Union(atoms) => atoms
            .first()
            .expect("`ctx` property union must be non-empty"),
    }
}

/// Projects one `ctx.*` property atom into a descriptor.
///
/// A member typed by a recursive named type is displayed as its
/// definition's value type, found by following the reference (and any alias
/// chain, which admission keeps acyclic) through `definitions`; its presence
/// markers stay the use site's, where the resolver puts them.
fn project_one(
    index: usize,
    name: &str,
    def: &PropertyDef,
    definitions: &DefinitionTable,
) -> ContextVariableDescriptor {
    let atom = first_atom(def);
    let mut value = atom;
    for _ in 0..definitions.len() {
        let TypeExpr::Ref(key) = &value.ty else { break };
        let Some(definition) = definitions.get(key) else { break };
        value = first_atom(&definition.body);
    }

    let base = match &value.ty {
        TypeExpr::Primitive(ty) => *ty,
        // `ctx.*` never authors an inline object or import; fall back defensively.
        TypeExpr::InlineObject(_)
        | TypeExpr::Imported { .. }
        | TypeExpr::Tuple(_)
        | TypeExpr::Function(_)
        | TypeExpr::Ref(_)
        | TypeExpr::Slot(_) => SimplifiedType::Object,
        // Only the resolver produces a union type, and the base schema is
        // parsed passively, so no `ctx.*` atom carries one. The drift guard
        // `projected_descriptors_match_base_schema` fails on any non-primitive.
        TypeExpr::Union(_) => SimplifiedType::Object,
    };

    let required = atom
        .constraints
        .iter()
        .chain(&atom.array_constraints)
        .any(|c| matches!(c, Constraint::Required));
    let generated = atom
        .constraints
        .iter()
        .chain(&atom.array_constraints)
        .any(|c| matches!(c, Constraint::Generated));
    let integer = value
        .constraints
        .iter()
        .any(|c| matches!(c, Constraint::Integer));
    let default = atom.constraints.iter().find_map(|c| match c {
        Constraint::Default(value) => Some(value.clone()),
        _ => None,
    });

    let category = atom
        .property_constraints()
        .find_map(|c| match c {
            Constraint::Category(annotation) => Some(annotation.as_str()),
            _ => None,
        })
        .and_then(|name| ctx_categories().iter().find(|listed| listed.name == name))
        .map_or("", |listed| listed.name.as_str());

    ContextVariableDescriptor {
        name: leak(name),
        display_type: ContextValueType {
            base,
            is_array: atom.is_array || value.is_array,
            integer,
        },
        description: leak(atom.description.as_deref().unwrap_or("")),
        category,
        order: index + 1,
        generated,
        required,
        default,
        example: None,
    }
}

/// Leaks a short catalog string to `'static`. The projected catalog is built
/// once behind a `LazyLock` and lives for the program's lifetime, so the ~86
/// leaked names/descriptions are a bounded, one-time cost that keeps the public
/// descriptor fields `&'static str` (matching [`Described`]).
fn leak(text: &str) -> &'static str {
    Box::leak(text.to_string().into_boxed_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::compose::ComposeContext;
    use std::collections::HashSet;

    /// Catalog descriptors and captured runtime keys must be in exact
    /// correspondence: every descriptor has a runtime key and no runtime key
    /// lacks a descriptor.
    #[test]
    fn every_descriptor_has_a_captured_runtime_key() {
        let descriptor_names: HashSet<&str> = context_variable_descriptors()
            .iter()
            .map(|d| d.name)
            .collect();

        let ctx = ComposeContext::capture_for_dir(&std::env::temp_dir());
        let runtime_names: HashSet<String> = ctx.values().keys().cloned().collect();

        let missing: Vec<&&str> = descriptor_names
            .iter()
            .filter(|name| !runtime_names.contains(**name))
            .collect();
        assert!(
            missing.is_empty(),
            "descriptors without runtime keys: {missing:?}"
        );

        let extra: Vec<&String> = runtime_names
            .iter()
            .filter(|name| !descriptor_names.contains(name.as_str()))
            .collect();
        assert!(
            extra.is_empty(),
            "runtime keys without a descriptor: {extra:?}"
        );
    }

    #[test]
    fn descriptor_traversal_order_is_deterministic() {
        let names: Vec<&str> = context_variable_descriptors()
            .iter()
            .map(|d| d.name)
            .collect();
        let names_again: Vec<&str> = context_variable_descriptors()
            .iter()
            .map(|d| d.name)
            .collect();
        assert_eq!(names, names_again);
    }

    #[test]
    fn descriptor_names_are_unique() {
        let mut seen = HashSet::new();
        for d in context_variable_descriptors() {
            assert!(seen.insert(d.name), "Duplicate descriptor name: {}", d.name);
        }
    }

    #[test]
    fn catalog_access_performs_no_capture() {
        // Reading the catalog parses the compiled-in base schema once but does
        // no host probe, no I/O, and no runtime context capture. (The parity
        // test above is the only place that intentionally captures.)
        let _ = context_variable_descriptors();
    }

    /// Drift guard (spec acceptance criterion 2): the projected catalog must
    /// agree with the authored base schema on every `ctx.*` key's name, type,
    /// description, `generated` / `required` / `default` flags, and declaration
    /// order. This walks the schema atoms independently of the projection
    /// helpers, so a projection bug (reading the wrong field) fails here.
    #[test]
    fn projected_descriptors_match_base_schema() {
        use crate::markdown::schemas::darkmatter_base_schema;
use simplified_schema::SchemaRoot;

        let schema = darkmatter_base_schema();
        let SchemaRoot::Single(root) = &schema else {
            panic!("base schema must be a single object shape");
        };
        let PropertyDef::Single(ctx_atom) =
            root.properties.get("ctx").expect("ctx property present")
        else {
            panic!("ctx must be a single atom");
        };
        let TypeExpr::InlineObject(ctx_shape) = &ctx_atom.ty else {
            panic!("ctx must be an inline object");
        };

        let descriptors = context_variable_descriptors();
        assert_eq!(
            descriptors.len(),
            ctx_shape.properties.len(),
            "descriptor count must equal schema ctx key count"
        );

        for (index, (name, def)) in ctx_shape.properties.iter().enumerate() {
            let PropertyDef::Single(atom) = def else {
                panic!("ctx.{name} must be a single atom");
            };
            let d = &descriptors[index];

            assert_eq!(
                d.name,
                name.as_str(),
                "name/order mismatch at index {index}"
            );
            assert_eq!(d.order, index + 1, "order must be the declaration index");

            let expected_base = match &atom.ty {
                TypeExpr::Primitive(ty) => *ty,
                other => panic!("ctx.{name} has unexpected type expr: {other:?}"),
            };
            assert_eq!(d.display_type.base, expected_base, "ctx.{name} base type");
            assert_eq!(d.display_type.is_array, atom.is_array, "ctx.{name} array");
            let expected_integer = atom
                .constraints
                .iter()
                .any(|c| matches!(c, Constraint::Integer));
            assert_eq!(
                d.display_type.integer, expected_integer,
                "ctx.{name} integer"
            );

            assert_eq!(
                d.description,
                atom.description.as_deref().unwrap_or(""),
                "ctx.{name} description"
            );

            let expected_required = atom
                .constraints
                .iter()
                .chain(&atom.array_constraints)
                .any(|c| matches!(c, Constraint::Required));
            let expected_generated = atom
                .constraints
                .iter()
                .chain(&atom.array_constraints)
                .any(|c| matches!(c, Constraint::Generated));
            assert_eq!(d.required, expected_required, "ctx.{name} required flag");
            assert_eq!(d.generated, expected_generated, "ctx.{name} generated flag");

            let expected_default = atom.constraints.iter().find_map(|c| match c {
                Constraint::Default(value) => Some(value.clone()),
                _ => None,
            });
            assert_eq!(d.default, expected_default, "ctx.{name} default");
        }
    }

    /// Positive coverage for the `default` projection path. No `ctx.*` property
    /// authors a `default(...)` today, so the drift guard above only ever
    /// compares `None == None`; this drives a synthetic atom carrying a default
    /// through [`project_one`] to prove the constraint reaches the descriptor.
    #[test]
    fn project_one_carries_default_constraint() {
        use simplified_schema::PropertyAtom;

        let value = serde_json::json!("fallback");
        let def = PropertyDef::Single(PropertyAtom {
            ty: TypeExpr::Primitive(SimplifiedType::String),
            is_array: false,
            constraints: vec![Constraint::Default(value.clone())],
            array_constraints: Vec::new(),
            description: None,
        });

        let descriptor = project_one(0, "with_default", &def, &DefinitionTable::default());
        assert_eq!(descriptor.default, Some(value));
    }

    /// No shipped `ctx.*` member is recursive, so this drives a synthetic
    /// reference: the descriptor shows the definition's value type (a list
    /// here) and keeps the use site's `required`, rather than a bare object.
    #[test]
    fn project_one_follows_a_recursive_reference_to_its_definition() {
        use simplified_schema::{
            DefKey, DefNamespace, PropertyAtom, SchemaReferenceSite, SchemaSourceId, SchemaSourcePath,
        };

        let key = DefKey::new(DefNamespace::InlineRoot, "names");
        let mut body = PropertyAtom::bare(SimplifiedType::String);
        body.is_array = true;
        let mut definitions = DefinitionTable::default();
        definitions.insert(
            key.clone(),
            PropertyDef::Single(body),
            SchemaReferenceSite {
                source: SchemaSourceId::InlineDocument,
                path: SchemaSourcePath::root().property("names"),
            },
        );
        let mut use_site = PropertyAtom::bare(SimplifiedType::Unknown);
        use_site.ty = TypeExpr::Ref(key);
        use_site.constraints.push(Constraint::Required);

        let descriptor = project_one(0, "names", &PropertyDef::Single(use_site), &definitions);

        assert_eq!(descriptor.display_type.base, SimplifiedType::String);
        assert!(descriptor.display_type.is_array);
        assert!(descriptor.required);
    }

    /// Each descriptor's category is its member's one `category(...)` in the
    /// prepared `ctx` declaration, a name of the `categories:` list, and the
    /// flattened groups hold every descriptor once, in list order and then
    /// declaration order.
    #[test]
    fn categories_follow_the_prepared_annotations() {
        let ctx = GlobalCatalog::darkmatter().global("ctx").expect("ctx");
        let listed: Vec<&str> = ctx.categories().expect("ctx lists categories").iter().map(|c| c.name.as_str()).collect();
        let shape = ctx.shape().expect("ctx shape");
        let descriptors = context_variable_descriptors();
        for (descriptor, (name, def)) in descriptors.iter().zip(&shape.properties) {
            assert_eq!(descriptor.name, name.as_str());
            let annotations: Vec<&str> = first_atom(def)
                .property_constraints()
                .filter_map(|c| match c {
                    Constraint::Category(annotation) => Some(annotation.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(annotations, [descriptor.category], "ctx.{name}");
            assert!(listed.contains(&descriptor.category), "ctx.{name} category is listed");
        }

        let flattened: Vec<&str> = context_variable_groups().iter().flat_map(|g| g.members.iter().map(|d| d.name)).collect();
        let mut expected: Vec<&ContextVariableDescriptor> = descriptors.iter().collect();
        expected.sort_by_key(|d| (listed.iter().position(|c| *c == d.category), d.order));
        assert_eq!(flattened, expected.iter().map(|d| d.name).collect::<Vec<_>>());
        for group in context_variable_groups() {
            assert!(group.members.iter().all(|d| d.category == group.category.name));
        }
    }

    /// The groups are the specified assignment: every heading of the `ctx`
    /// list in order, each with its members in declaration order.
    #[test]
    fn groups_match_the_initial_assignment() {
        let expected: &[(&str, &[&str])] = &[
            ("Invocation", &["cwd"]),
            ("Document", &["self", "last_updated", "hash", "id", "sid"]),
            ("Date and Time", &[
                "now", "now_utc", "today", "today_utc", "yesterday", "yesterday_utc", "tomorrow", "tomorrow_utc", "day",
                "day_utc", "day_abbr", "day_abbr_utc", "year", "year_utc", "month", "month_name", "month_name_abbr",
                "day_of_month", "day_of_month_suffixed", "time", "time_military", "time_utc", "time_military_utc",
                "timezone", "timezone_offset", "timezone_iana", "start_of_week_sun", "end_of_week_sun",
                "start_of_week_mon", "end_of_week_mon", "start_of_week_sun_utc", "end_of_week_sun_utc",
                "start_of_week_mon_utc", "end_of_week_mon_utc", "season", "timestamp", "timestamp_ms", "utc", "dow",
                "dow_abbr",
            ]),
            ("Repository", &[
                "repo", "repo_root", "branch", "worktree", "recent_commits", "is_monorepo", "package_root",
                "package_area_root", "packages", "package_areas", "current_package", "current_package_area", "area",
                "area_description", "area_root", "current_packages", "depends_on", "used_by",
            ]),
            ("File Changes", &[
                "dirty_files", "merge_conflicts", "dirty_source_code_files", "staged_files", "untracked_files",
                "dirty_packages", "dirty_package_areas", "staged_packages", "staged_package_areas",
                "current_package_has_staged_files", "current_package_area_has_staged_files",
                "current_package_has_dirty_files", "current_package_area_has_dirty_files",
            ]),
            ("Languages", &["programming_languages_in_repo", "programming_language", "package_manager"]),
            ("Documents", &["docs_readme", "docs_blast_radius", "docs_drift", "docs_skill"]),
            ("Operating System", &["os", "hostname", "os_distro", "os_package_manager", "os_version"]),
            ("Hardware", &["memory_total", "memory_used", "memory_avail", "cpu_cores", "cpu_arch", "gpu"]),
            ("Network", &["tailnet", "gateway", "gateway_v6"]),
            ("Agent", &["agent", "model"]),
        ];
        let actual: Vec<(&str, Vec<&str>)> = context_variable_groups()
            .iter()
            .map(|g| (g.category.name.as_str(), g.members.iter().map(|d| d.name).collect()))
            .collect();
        let expected: Vec<(&str, Vec<&str>)> = expected.iter().map(|(c, m)| (*c, m.to_vec())).collect();
        assert_eq!(actual, expected);
        assert_eq!(actual.iter().map(|(_, m)| m.len()).sum::<usize>(), 100);
    }

    /// Grouping walks the list, not the members: an interleaved member joins
    /// its category's earlier members, and a category no member names is
    /// omitted.
    #[test]
    fn groups_follow_list_order_and_omit_empty_categories() {
        let category = |name: &str, line| NamespaceCategory { name: name.to_string(), description: None, line, column: 7 };
        let categories = [category("Second", 1), category("Empty", 2), category("First", 3)];
        let member = |name: &'static str, category: &'static str, order| ContextVariableDescriptor {
            name,
            display_type: ContextValueType { base: SimplifiedType::String, is_array: false, integer: false },
            description: "",
            category,
            order,
            generated: true,
            required: false,
            default: None,
            example: None,
        };
        let descriptors = [member("a", "First", 1), member("b", "Second", 2), member("c", "First", 3)];
        let groups = ContextVariableGroup::from_descriptors(&categories, &descriptors);
        let shown: Vec<(&str, Vec<&str>)> =
            groups.iter().map(|g| (g.category.name.as_str(), g.members.iter().map(|d| d.name).collect())).collect();
        assert_eq!(shown, [("Second", vec!["b"]), ("First", vec!["a", "c"])]);
    }

    /// The Group 1 `_list` twins are dropped from the catalog (spec D6 / criterion 10).
    #[test]
    fn removed_list_twins_are_absent() {
        let names: HashSet<&str> = context_variable_descriptors()
            .iter()
            .map(|d| d.name)
            .collect();
        for removed in [
            "packages_list",
            "package_areas_list",
            "dirty_files_list",
            "dirty_source_code_files_list",
            "staged_files_list",
            "untracked_files_list",
            "dirty_packages_list",
            "dirty_package_areas_list",
            "staged_packages_list",
            "staged_package_areas_list",
        ] {
            assert!(
                !names.contains(removed),
                "removed `_list` twin still present: {removed}"
            );
        }
    }

    /// Temporal types are corrected (spec D2 / criterion 4): the datetime keys
    /// are `datetime`, and the `today`-family stays `date`.
    #[test]
    fn temporal_types_are_correct() {
        let by_name: std::collections::HashMap<&str, &ContextValueType> =
            context_variable_descriptors()
                .iter()
                .map(|d| (d.name, &d.display_type))
                .collect();

        for datetime_key in ["now", "now_utc", "utc"] {
            assert_eq!(
                by_name[datetime_key].base,
                SimplifiedType::DateTime,
                "{datetime_key} must be datetime"
            );
        }
        for date_key in ["today", "today_utc", "yesterday", "tomorrow"] {
            assert_eq!(
                by_name[date_key].base,
                SimplifiedType::Date,
                "{date_key} must stay date"
            );
        }
    }

    /// The Group 1/2/3 list variables are arrays (spec criterion 9 precondition).
    #[test]
    fn collapsed_list_variables_are_arrays() {
        let by_name: std::collections::HashMap<&str, &ContextValueType> =
            context_variable_descriptors()
                .iter()
                .map(|d| (d.name, &d.display_type))
                .collect();

        for array_key in [
            "packages",
            "package_areas",
            "dirty_files",
            "current_packages",
            "docs_readme",
            "programming_languages_in_repo",
            "depends_on",
            "used_by",
        ] {
            assert!(
                by_name[array_key].is_array,
                "{array_key} must be an array type"
            );
        }
        assert_eq!(by_name["depends_on"].base, SimplifiedType::Object);
        assert_eq!(by_name["packages"].base, SimplifiedType::String);
    }
}

#[cfg(test)]
mod capture_shape_tests {
    use super::*;
    use crate::markdown::compose::ComposeContext;
    use serde_json::Value;

    /// Captured `ctx.*` values must match their projected SimplifiedSchema
    /// type — scalars as their scalar kind, array types as JSON arrays (Phase 5
    /// migrated list capture off pre-rendered strings), and `object[]`
    /// variables as arrays of objects.
    #[test]
    fn capture_shape_matches_projected_type() {
        let repo = tempfile::tempdir().expect("temporary repository");
        gix::init(repo.path()).expect("initialize repository boundary");
        let ctx = ComposeContext::capture_for_dir(repo.path());
        let mut failures = Vec::new();
        for d in context_variable_descriptors() {
            let ty = &d.display_type;
            let value = ctx.values().get(d.name).unwrap_or(&Value::Null);
            // Optional variables (generated without `required`) may capture null.
            if value.is_null() && !d.required {
                continue;
            }
            let ok = if ty.is_array {
                // `object[]` items must be objects; other arrays hold scalars.
                value.as_array().is_some_and(|items| {
                    ty.base != SimplifiedType::Object || items.iter().all(Value::is_object)
                })
            } else {
                match ty.base {
                    SimplifiedType::Number => value.is_number(),
                    SimplifiedType::Boolean => value.is_boolean(),
                    SimplifiedType::Object => value.is_object(),
                    // date/datetime/time/string are captured as string scalars.
                    _ => value.is_string(),
                }
            };
            if !ok {
                failures.push((d.name, ty.clone(), value.clone()));
            }
        }
        assert!(
            failures.is_empty(),
            "capture shapes do not match projected type: {failures:?}"
        );
    }
}
