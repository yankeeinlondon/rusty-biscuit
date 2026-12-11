//! Passive member views over the prepared lifecycle event declarations.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use simplified_schema::completion::PathStep;
use simplified_schema::simplified::query::{flattened_alternatives, resolved_alternatives};
use simplified_schema::simplified::{DefinitionTable, PropertyAtom, PropertyDef, SimplifiedType, TypeExpr};
use simplified_schema::{Constraint, SchemaShape, SimplifiedSchema, is_definition_subtype_with_definitions, is_subtype};

use super::Classification;
use super::catalog::{embedded_detail, host_classifications};
use super::contracts::{CANCELLATION_CODE, public_records};
use crate::lifecycle::registry::ERROR_GLOBAL;
use crate::markdown::lists::ListErrorCode;
use crate::markdown::schemas::catalog::GlobalCatalog;

/// Whether an exact code or a classification segment matches a guard.
pub fn matches_selection(code: &str, member: &str, value: &str) -> bool {
    if member == "code" { return code == value; }
    if code.parse::<super::Classification>().is_err() { return false; }
    let mut parts = code.split('/');
    let part = match member { "type" => parts.next(), "subtype" => parts.nth(1), "kind" => parts.nth(2), _ => None };
    part == Some(value)
}

/// The public error records one lifecycle host can report, by code.
///
/// Built-in hosts ([`Self::builtin`]) know each code's closed `detail`; a
/// contract is read from its declaration when a query first selects the code.
/// An external host ([`Self::external`]) publishes names only.
#[derive(Debug, Clone)]
pub struct EventTypeCatalog {
    entries: BTreeMap<String, EventEntry>,
    /// Whether `entries` lists every code the host reports.
    closed: bool,
    /// Whether the host's codes are classifications, with typed records.
    classified: bool,
}

#[derive(Debug, Clone)]
enum EventEntry {
    /// A classified record, whose template declares its detail.
    Classified(Classification),
    /// A supplied detail declaration.
    Declared(Arc<SimplifiedSchema>),
    /// The host's routine cancellation record.
    Cancellation,
    /// A code whose detail names have no types.
    Names(Vec<String>),
}

impl EventEntry {
    fn declaration(&self) -> Option<&SimplifiedSchema> {
        match self {
            Self::Classified(code) => Some(embedded_detail(*code).ok()??.schema()),
            Self::Declared(schema) => Some(schema),
            Self::Cancellation | Self::Names(_) => None,
        }
    }
}

/// What the guards at a site prove about the record at one boundary.
#[derive(Debug, Default, Clone)]
pub struct RecordFacts {
    /// The single values proven for the record's own `code`, `type`,
    /// `subtype`, and `kind`.
    pub selectors: Vec<(&'static str, String)>,
    /// The record is proven present. A selector proves it too.
    pub present: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Boundary {
    /// `err`, or a cancellation's `detail.cause`: any record of the host.
    Public,
    /// A record's `cause`: a classified record.
    Cause,
}

impl EventTypeCatalog {
    /// The records a built-in `host` reports, shared by the process. `None`
    /// for any other host, whose own inventory is authoritative.
    pub fn builtin(host: &str) -> Option<&'static Self> {
        static MD: LazyLock<EventTypeCatalog> = LazyLock::new(|| EventTypeCatalog::of_host("md"));
        static CLAUDINE: LazyLock<EventTypeCatalog> = LazyLock::new(|| EventTypeCatalog::of_host("claudine"));
        match host {
            "md" => Some(&MD),
            "claudine" => Some(&CLAUDINE),
            _ => None,
        }
    }

    fn of_host(host: &str) -> Self {
        let mut entries: BTreeMap<String, EventEntry> = host_classifications(host)
            .filter_map(|code| Some((code.to_string(), EventEntry::Classified(code.parse().ok()?))))
            .collect();
        if host == "claudine" {
            entries.insert(CANCELLATION_CODE.to_string(), EventEntry::Cancellation);
        }
        Self { entries, closed: true, classified: true }
    }

    /// The records of an external host that `published` its codes with their
    /// detail names. The shared list codes are added; an empty inventory
    /// leaves the set of codes open.
    pub fn external(published: &BTreeMap<String, Vec<String>>) -> Self {
        let mut entries: BTreeMap<String, EventEntry> = published.iter()
            .map(|(code, names)| (code.clone(), EventEntry::Names(names.clone())))
            .collect();
        entries.extend(ListErrorCode::ALL.into_iter().map(|code| {
            let names = code.detail().iter().map(|(name, _)| (*name).to_string()).collect();
            (code.as_str().to_string(), EventEntry::Names(names))
        }));
        Self { entries, closed: !published.is_empty(), classified: false }
    }

    /// Record a code whose detail `declaration` gives, replacing any contract
    /// the host has for it.
    pub fn insert(&mut self, code: String, declaration: SimplifiedSchema) {
        self.entries.insert(code, EventEntry::Declared(Arc::new(declaration)));
    }

    /// Whether the host reports no code outside [`Self::codes`].
    pub fn is_closed(&self) -> bool { self.closed }

    /// Every known code, sorted.
    pub fn codes(&self) -> impl Iterator<Item = &str> { self.entries.keys().map(String::as_str) }

    /// Whether the host's codes are classifications, with typed records.
    pub fn is_classified(&self) -> bool { self.classified }

    /// Whether the host reports `code`.
    pub fn contains(&self, code: &str) -> bool { self.entries.contains_key(code) }

    /// The members at `path` below `err`. `facts` answers what is proven
    /// about the record at a boundary, given the boundary's own path below
    /// `err`; every boundary is asked only for itself.
    pub fn record_members(&self, path: &[PathStep<'_>], facts: &dyn Fn(&[PathStep<'_>]) -> RecordFacts) -> TypedEventMembers {
        let mut start = 0;
        let mut boundary = Boundary::Public;
        loop {
            let proven = facts(&path[..start]);
            // Whatever can only be read through an absent cause is absent.
            let optional = boundary == Boundary::Cause && !proven.present && proven.selectors.is_empty();
            let selectors: Vec<(&str, &str)> = proven.selectors.iter().map(|(member, value)| (*member, value.as_str())).collect();
            let selected = self.selected(boundary, &selectors);
            let cancelled = !selected.is_empty() && selected.iter().all(|(_, entry)| matches!(entry, EventEntry::Cancellation));
            let rest = &path[start..];
            match rest {
                [PathStep::Key("cause"), ..] if boundary == Boundary::Public && !cancelled => {
                    boundary = Boundary::Cause;
                    start += 1;
                }
                [PathStep::Key("detail"), PathStep::Key("cause"), ..] if cancelled => {
                    boundary = Boundary::Public;
                    start += 2;
                }
                [PathStep::Key("detail"), rest @ ..] => return self.detail_of(&selected, rest),
                _ => return self.envelope(boundary, &selected, rest, optional),
            }
        }
    }

    /// The entries every selector admits; none without a selector.
    fn selected(&self, boundary: Boundary, selectors: &[(&str, &str)]) -> Vec<(&str, &EventEntry)> {
        if selectors.is_empty() { return Vec::new(); }
        self.candidates(boundary).filter(|(code, _)| selectors.iter().all(|(member, value)| {
            (self.classified || *member == "code") && matches_selection(code, member, value)
        })).collect()
    }

    /// Every entry a record at `boundary` may be.
    fn candidates(&self, boundary: Boundary) -> impl Iterator<Item = (&str, &EventEntry)> {
        self.entries.iter()
            .filter(move |(_, entry)| boundary == Boundary::Public || !matches!(entry, EventEntry::Cancellation))
            .map(|(code, entry)| (code.as_str(), entry))
    }

    fn detail_of(&self, selected: &[(&str, &EventEntry)], path: &[PathStep<'_>]) -> TypedEventMembers {
        match selected {
            [] => return TypedEventMembers::open(),
            [(_, EventEntry::Cancellation)] => {
                let Some(records) = public_records() else { return TypedEventMembers::open() };
                let Some(definition) = records.definition("cancellation_error") else { return TypedEventMembers::open() };
                let path: Vec<_> = std::iter::once(PathStep::Key("detail")).chain(path.iter().copied()).collect();
                return schema_members(&[definition], &records.definitions, &path, false);
            }
            [(_, EventEntry::Names(names))] => return match path {
                [] => TypedEventMembers {
                    fields: names.iter().map(|name| TypedEventField::untyped(name)).collect(),
                    open: false,
                },
                _ => TypedEventMembers::open(),
            },
            _ => {}
        }
        let mut schemas: Vec<&SimplifiedSchema> = Vec::new();
        for (_, entry) in selected {
            let Some(schema) = entry.declaration() else { return TypedEventMembers::open() };
            // Codes without their own template share their ancestor's.
            if !schemas.iter().any(|known| std::ptr::eq(*known, schema)) { schemas.push(schema); }
        }
        match schemas.as_slice() {
            [schema] => detail_members(schema, path),
            schemas => family_members(schemas, path),
        }
    }

    /// Members of the record itself, outside its `detail`. A host that is not
    /// classified may add fields of its own.
    fn envelope(&self, boundary: Boundary, selected: &[(&str, &EventEntry)], path: &[PathStep<'_>], optional: bool) -> TypedEventMembers {
        let candidates: Vec<(&str, &EventEntry)> =
            if selected.is_empty() { self.candidates(boundary).collect() } else { selected.to_vec() };
        let global = GlobalCatalog::darkmatter().global(ERROR_GLOBAL);
        let records = public_records();
        let (definitions, sources): (&DefinitionTable, Vec<&PropertyDef>) = match (self.classified, boundary, global, records) {
            (false, Boundary::Public, Some(global), _) => (global.definitions(), vec![global.definition()]),
            (_, _, _, Some(records)) => {
                let classified = if boundary == Boundary::Cause { "user_event_cause" } else { "user_event" };
                let cancellation = candidates.iter().any(|(_, entry)| matches!(entry, EventEntry::Cancellation));
                let event = candidates.iter().any(|(_, entry)| !matches!(entry, EventEntry::Cancellation));
                let sources = [(event, classified), (cancellation, "cancellation_error")].into_iter()
                    .filter_map(|(present, name)| present.then(|| records.definition(name))?)
                    .collect();
                (&records.definitions, sources)
            }
            _ => return TypedEventMembers::open(),
        };
        let mut members = schema_members(&sources, definitions, path, optional);
        if path.is_empty() {
            members.fields.retain_mut(|field| {
                let Some(domain) = self.domain(&field.name, &candidates) else { return true };
                field.arms = domain.arms;
                field.optional = optional || domain.optional;
                !field.arms.is_empty()
            });
        }
        members.open |= !self.classified;
        members
    }

    /// The finite values of one classification member over `candidates`;
    /// `None` for any other member.
    fn domain(&self, member: &str, candidates: &[(&str, &EventEntry)]) -> Option<Domain> {
        if !matches!(member, "code" | "type" | "subtype" | "kind") { return None; }
        if member == "code" {
            let values: Vec<String> = candidates.iter().map(|(code, _)| (*code).to_string()).collect();
            let arms = vec![if self.closed || self.classified { enumeration(values) } else { PropertyAtom::bare(SimplifiedType::String) }];
            return Some(Domain { arms, optional: false });
        }
        if !self.classified { return Some(Domain { arms: vec![PropertyAtom::bare(SimplifiedType::String)], optional: true }); }
        let mut values = Vec::new();
        let mut optional = false;
        for (code, _) in candidates {
            let segment = code.parse::<Classification>().ok().and_then(|code| match member {
                "type" => Some(code.type_segment()),
                "subtype" => Some(code.subtype()),
                _ => code.kind(),
            });
            match segment {
                Some(segment) => values.push(segment.to_string()),
                None => optional = true,
            }
        }
        values.sort_unstable();
        values.dedup();
        let arms = if values.is_empty() { Vec::new() } else { vec![enumeration(values)] };
        Some(Domain { arms, optional })
    }
}

struct Domain {
    arms: Vec<PropertyAtom>,
    optional: bool,
}

fn enumeration(values: Vec<String>) -> PropertyAtom {
    let mut atom = PropertyAtom::bare(SimplifiedType::Enum);
    atom.constraints.push(Constraint::Members(values));
    atom
}

/// Detail members every one of several declarations proves.
fn family_members(schemas: &[&SimplifiedSchema], path: &[PathStep<'_>]) -> TypedEventMembers {
    let shared = |name: &str| {
        let views: Vec<_> = schemas.iter().map(|schema| schema.property(name)).collect::<Option<_>>()?;
        let definitions: Vec<&PropertyDef> = views.iter().map(|view| view.def()).collect();
        shared_definition(&definitions)
    };
    let none = DefinitionTable::default();
    match path {
        [] => TypedEventMembers {
            fields: schemas[0].properties().iter()
                .filter_map(|(name, _)| Some(TypedEventField::from_def(name, &shared(name)?, &none)))
                .collect(),
            open: false,
        },
        [PathStep::Key(name), rest @ ..] => match shared(name) {
            Some(definition) => schema_members(&[&definition], &none, rest, !definition.is_required()),
            None => TypedEventMembers::default(),
        },
        _ => TypedEventMembers::default(),
    }
}

/// The definition that holds whichever of `definitions` applies: their common
/// supertype, or for objects the members they share. Template declarations
/// name no other type, so the definitions stand alone.
fn shared_definition(definitions: &[&PropertyDef]) -> Option<PropertyDef> {
    let (first, rest) = definitions.split_first()?;
    let mut shared = if rest.iter().all(|other| other == first) {
        (*first).clone()
    } else if let Some(object) = shared_object(definitions) {
        object
    } else {
        let widest = definitions.iter()
            .find(|candidate| definitions.iter().all(|other| is_definition_subtype_with_definitions(other, candidate, &DefinitionTable::default())))?;
        with_shared_rules(widest, definitions)?
    };
    let required = definitions.iter().all(|definition| definition.is_required());
    if !required {
        match &mut shared {
            PropertyDef::Single(atom) => make_optional(atom),
            PropertyDef::Union(atoms) => atoms.iter_mut().for_each(make_optional),
        }
    }
    Some(shared)
}

/// `widest`, a type admitting every value of `definitions`, with only the
/// value rules all of them state: type comparison ignores value rules, so one
/// that only some state is not proven. `None` when an object alternative
/// differs between them.
fn with_shared_rules(widest: &PropertyDef, definitions: &[&PropertyDef]) -> Option<PropertyDef> {
    let leaves = |definition: &PropertyDef| -> Vec<PropertyAtom> {
        flattened_alternatives(definition).into_iter().map(|alternative| {
            PropertyAtom { is_array: alternative.is_array, ..alternative.atom.clone() }
        }).collect()
    };
    let others: Vec<PropertyAtom> = definitions.iter().flat_map(|definition| leaves(definition)).collect();
    let mut arms = Vec::new();
    for mut arm in leaves(widest) {
        let covered: Vec<&PropertyAtom> = others.iter().filter(|other| is_subtype(other, &arm)).collect();
        if !matches!(arm.ty, TypeExpr::Primitive(_)) && covered.iter().any(|other| **other != arm) {
            return None;
        }
        arm.constraints.retain(|rule| names_type(rule) || covered.iter().all(|other| other.constraints.contains(rule)));
        arm.array_constraints.retain(|rule| names_type(rule) || covered.iter().all(|other| other.array_constraints.contains(rule)));
        arms.push(arm);
    }
    Some(match <[PropertyAtom; 1]>::try_from(arms) {
        Ok([arm]) => PropertyDef::Single(arm),
        Err(arms) => PropertyDef::Union(arms),
    })
}

/// Whether a constraint is part of which type an atom is, or of whether the
/// member is present, rather than a rule on its values.
fn names_type(constraint: &Constraint) -> bool {
    matches!(constraint, Constraint::Members(_) | Constraint::LiteralValue(_) | Constraint::Options(_) | Constraint::Required)
}

/// The rules every one of `lists` states.
fn shared_rules<'a>(mut lists: impl Iterator<Item = &'a Vec<Constraint>>) -> Vec<Constraint> {
    let mut shared = lists.next().cloned().unwrap_or_default();
    for rules in lists { shared.retain(|rule| rules.contains(rule)); }
    shared
}

/// The shared members of definitions that are each one object, or one array
/// of objects, possibly nullable.
fn shared_object(definitions: &[&PropertyDef]) -> Option<PropertyDef> {
    let mut objects: Vec<(&PropertyAtom, &SchemaShape, bool)> = Vec::new();
    let mut nullable = false;
    let mut required = true;
    for definition in definitions {
        let mut object = None;
        for alternative in flattened_alternatives(definition) {
            match &alternative.atom.ty {
                TypeExpr::InlineObject(shape) if object.is_none() => object = Some((alternative.atom, shape, alternative.is_array)),
                TypeExpr::Primitive(SimplifiedType::Null) if !alternative.is_array => nullable = true,
                _ => return None,
            }
        }
        objects.push(object?);
        required &= definition.is_required();
    }
    let (_, first, is_array) = *objects.first()?;
    if objects.iter().any(|(_, _, other)| *other != is_array) { return None; }
    let mut shape = SchemaShape { constraints: shared_rules(objects.iter().map(|(_, shape, _)| &shape.constraints)), ..SchemaShape::default() };
    if objects.iter().all(|(_, other, _)| other.pattern_keys == first.pattern_keys) {
        shape.pattern_keys.clone_from(&first.pattern_keys);
    }
    for name in first.properties.keys() {
        let members: Option<Vec<&PropertyDef>> = objects.iter().map(|(_, shape, _)| shape.properties.get(name)).collect();
        if let Some(shared) = members.and_then(|members| shared_definition(&members)) {
            shape.properties.insert(name.clone(), shared);
        }
    }
    let mut object = PropertyAtom {
        ty: TypeExpr::InlineObject(shape),
        is_array,
        constraints: shared_rules(objects.iter().map(|(atom, ..)| &atom.constraints)),
        array_constraints: shared_rules(objects.iter().map(|(atom, ..)| &atom.array_constraints)),
        ..PropertyAtom::bare(SimplifiedType::Object)
    };
    make_optional(&mut object);
    if required {
        if is_array { &mut object.array_constraints } else { &mut object.constraints }.push(Constraint::Required);
    }
    Some(if nullable {
        PropertyDef::Union(vec![object, PropertyAtom::bare(SimplifiedType::Null)])
    } else {
        PropertyDef::Single(object)
    })
}

fn make_optional(atom: &mut PropertyAtom) {
    for constraints in [&mut atom.constraints, &mut atom.array_constraints] {
        constraints.retain(|constraint| !matches!(constraint, Constraint::Required));
    }
    if let TypeExpr::Union(arms) = &mut atom.ty { arms.iter_mut().for_each(make_optional); }
}

fn detail_members(schema: &SimplifiedSchema, path: &[PathStep<'_>]) -> TypedEventMembers {
    match path {
        [] => TypedEventMembers {
            fields: schema.properties().iter().map(|(name, field)| {
                TypedEventField::from_def(name, field.def(), field.definitions())
            }).collect(),
            open: false,
        },
        [PathStep::Key(first), rest @ ..] => {
            let Some(def) = schema.property(first) else { return TypedEventMembers::default() };
            schema_members(&[def.def()], def.definitions(), rest, !def.is_required())
        }
        _ => TypedEventMembers::default(),
    }
}

/// A declared event member with its resolved types and presence.
#[derive(Debug, Clone)]
pub struct TypedEventField {
    /// The declared member name.
    pub name: String,
    /// The member's alternative types.
    pub arms: Vec<PropertyAtom>,
    /// The member may be missing.
    pub optional: bool,
}

impl TypedEventField {
    /// Resolve aliases as far as the member type, leaving its children lazy.
    pub fn from_def(name: &str, def: &PropertyDef, definitions: &DefinitionTable) -> Self {
        let arms = resolved_alternatives(def, definitions).into_iter().map(|alternative| {
            let mut atom = alternative.atom.clone();
            atom.is_array = alternative.is_array;
            atom
        }).collect();
        Self { name: name.to_string(), arms, optional: !def.is_required() }
    }

    /// A member known by name only.
    pub fn untyped(name: &str) -> Self {
        Self { name: name.to_string(), arms: Vec::new(), optional: true }
    }

    /// Whether the member's types are known.
    pub fn is_typed(&self) -> bool { !self.arms.is_empty() }

    /// The comparable type vocabulary for completion and common-field checks.
    pub fn kind(&self) -> String {
        let mut kinds: Vec<_> = self.arms.iter().map(|atom| {
            let kind = match &atom.ty {
                TypeExpr::Primitive(kind) => kind.as_keyword(),
                _ => "object",
            };
            if atom.is_array { format!("{kind}[]") } else { kind.to_string() }
        }).collect();
        kinds.sort_unstable();
        kinds.dedup();
        kinds.join(" | ")
    }
}

/// Declared members and whether additional keys are possible.
#[derive(Default)]
pub struct TypedEventMembers {
    /// Named fields in the prepared declaration.
    pub fields: Vec<TypedEventField>,
    /// An opaque arm or pattern permits more members.
    pub open: bool,
}

impl TypedEventMembers {
    fn open() -> Self {
        Self { fields: Vec::new(), open: true }
    }
}

/// Select a field or one of its homogeneous array elements. An index can
/// miss an item, so the result of indexing is nullable.
pub(crate) fn selected_type(
    path: &[PathStep<'_>],
    members_at: impl FnOnce(&[PathStep<'_>]) -> TypedEventMembers,
) -> Option<TypedEventField> {
    let (name, parent, item) = match path {
        [parent @ .., PathStep::Key(name)] => (*name, parent, false),
        [parent @ .., PathStep::Key(name), PathStep::Index(_)] => (*name, parent, true),
        _ => return None,
    };
    let mut field = members_at(parent).fields.into_iter().find(|field| field.name == name)?;
    if item {
        field.arms.retain_mut(|arm| {
            let array = arm.is_array;
            arm.is_array = false;
            array
        });
        field.optional = true;
    }
    (!field.arms.is_empty()).then_some(field)
}

/// Follow one parent at a time so a union contributes the members of each
/// reachable arm and marks a member optional if any arm lacks it.
pub fn schema_members(
    defs: &[&PropertyDef],
    definitions: &DefinitionTable,
    path: &[PathStep<'_>],
    optional: bool,
) -> TypedEventMembers {
    let (item, path) = match path {
        [PathStep::Index(_), rest @ ..] => (true, rest),
        _ => (false, path),
    };
    let alternatives: Vec<_> = defs.iter().flat_map(|def| resolved_alternatives(def, definitions)).collect();
    let objects: Vec<_> = alternatives.iter().filter(|alt| alt.is_array == item).filter_map(|alt| match &alt.atom.ty {
        TypeExpr::InlineObject(shape) => Some(shape),
        _ => None,
    }).collect();
    let open = alternatives.iter().any(|alt| alt.is_array == item && matches!(&alt.atom.ty,
        TypeExpr::Primitive(SimplifiedType::Object | SimplifiedType::Unknown) | TypeExpr::Ref(_)
    )) || objects.iter().any(|shape| !shape.pattern_keys.is_empty());
    let optional = optional || item || objects.len() != alternatives.len();
    if let [step, rest @ ..] = path {
        let PathStep::Key(key) = step else { return TypedEventMembers::open() };
        let children: Vec<_> = objects.iter().filter_map(|shape| shape.properties.get(*key)).collect();
        if children.is_empty() {
            return TypedEventMembers { fields: Vec::new(), open };
        }
        let child_optional = optional || children.len() != objects.len() || children.iter().any(|def| !def.is_required());
        let mut members = schema_members(&children, definitions, rest, child_optional);
        members.open |= open;
        return members;
    }
    let mut fields = BTreeMap::<&str, (TypedEventField, usize)>::new();
    for shape in &objects {
        for (name, def) in &shape.properties {
            let candidate = TypedEventField::from_def(name, def, definitions);
            fields.entry(name)
                .and_modify(|(field, count)| {
                    field.optional |= candidate.optional;
                    for arm in &candidate.arms {
                        if !field.arms.contains(arm) { field.arms.push(arm.clone()); }
                    }
                    *count += 1;
                })
                .or_insert((candidate, 1));
        }
    }
    TypedEventMembers {
        fields: fields.into_values().map(|(mut field, count)| {
            field.optional |= optional || count != objects.len();
            field
        }).collect(),
        open,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use simplified_schema::SchemaRoot;
    use simplified_schema::embedded::ShippedSources;

    /// What several codes declaring `declarations` for one member prove of it.
    fn shared(declarations: &[&str]) -> Option<PropertyDef> {
        let definitions: Vec<PropertyDef> = declarations.iter().map(|declaration| property(declaration)).collect();
        shared_definition(&definitions.iter().collect::<Vec<_>>())
    }

    fn property(declaration: &str) -> PropertyDef {
        let dir = std::env::temp_dir();
        let context = biscuit_file::FileResolutionContext::new(&dir);
        let yaml = serde_yaml_ng::from_str(&serde_json::json!({ "member": declaration }).to_string()).unwrap();
        let resolved = simplified_schema::resolve::resolve_yaml_schema(&yaml, &dir, &context, ShippedSources::NONE).unwrap();
        let Some(SchemaRoot::Single(shape)) = resolved.simplified else { panic!("{declaration}") };
        shape.properties["member"].clone()
    }

    #[test]
    fn a_member_shared_by_several_codes_keeps_only_the_rules_all_of_them_state() {
        for (declarations, proven) in [
            (vec!["number(min(0))", "number(max(5))"], "number"),
            (vec!["number(max(5))", "number(min(0))"], "number"),
            (vec!["number(min(0);max(5))", "number(min(0))"], "number(min(0))"),
            (vec!["number(min(0);required)", "number(max(5);required)"], "number(required)"),
            (vec!["number(min(0);required)", "number(max(5))"], "number"),
            (vec!["string(not-empty) | null", "string | null"], "string | null"),
            (vec!["string(min(1)) | number(min(0))", "string(max(9)) | number(min(0))"], "string | number(min(0))"),
            (vec!["string[](unique)", "string[](min(1))"], "string[]"),
            (vec!["string(not-empty)[]", "string[]"], "string[]"),
            (vec!["enum(a, b)", "enum(a)"], "enum(a, b)"),
            (vec!["enum(a)", "string(not-empty)"], "string"),
        ] {
            assert_eq!(shared(&declarations), Some(property(proven)), "{declarations:?}");
        }
        assert_eq!(shared(&["number", "string"]), None);
    }

    #[test]
    fn a_shared_object_keeps_only_the_rules_and_members_all_of_them_state() {
        for (declarations, proven) in [
            (vec!["{ a: string, b: number }(min-keys(1))", "{ a: string }"], "{ a: string }"),
            (vec!["{ a: string }", "{ a: string }(min-keys(1))"], "{ a: string }"),
            (vec!["{ a: number(min(0)) }", "{ a: number(max(5)) }"], "{ a: number }"),
            (vec!["{ a: string, b: number }[](min(1))", "{ a: string }[]"], "{ a: string }[]"),
        ] {
            assert_eq!(shared(&declarations), Some(property(proven)), "{declarations:?}");
        }
        let nullable = shared(&["{ a: string, b: number }(required) | null", "{ a: string }(required)"]).unwrap();
        let PropertyDef::Union(arms) = &nullable else { panic!("{nullable:?}") };
        assert!(arms[1] == PropertyAtom::bare(SimplifiedType::Null) && nullable.is_required(), "{nullable:?}");
    }

    #[test]
    fn an_object_alternative_the_codes_state_differently_is_not_shared() {
        assert_eq!(shared(&["{ a: number(min(0)) } | string", "{ a: number(max(5)) } | string"]), None);
    }
}
