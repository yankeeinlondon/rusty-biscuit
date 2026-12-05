//! Passive member views over the prepared lifecycle event declarations.

use std::collections::BTreeMap;

use simplified_schema::SimplifiedSchema;
use simplified_schema::completion::PathStep;
use simplified_schema::simplified::{DefinitionTable, PropertyAtom, PropertyDef, SimplifiedType, TypeExpr};
use simplified_schema::simplified::query::resolved_alternatives;

/// Whether an exact code or a classification segment matches a guard.
pub fn matches_selection(code: &str, member: &str, value: &str) -> bool {
    if member == "code" { return code == value; }
    if code.parse::<super::Classification>().is_err() { return false; }
    let mut parts = code.split('/');
    let part = match member { "type" => parts.next(), "subtype" => parts.nth(1), "kind" => parts.nth(2), _ => None };
    part == Some(value)
}

/// The prepared detail schemas on the selected lifecycle host's surface.
/// An entry with no schema can still participate in class selection.
#[derive(Debug, Default)]
pub struct EventTypeCatalog {
    templates: BTreeMap<String, Option<&'static SimplifiedSchema>>,
}

impl EventTypeCatalog {
    /// Record a registered code and the template it selects, when available.
    pub fn insert(&mut self, code: String, detail: Option<&'static SimplifiedSchema>) {
        self.templates.insert(code, detail);
    }

    /// Members common to the codes reachable under every selector.
    pub fn members(&self, path: &[PathStep<'_>], selectors: &[(&str, &str)]) -> TypedEventMembers {
        let mut reachable = self.templates.iter().filter(|(code, _)| {
            !selectors.is_empty() && selectors.iter().all(|(member, value)| matches_selection(code, member, value))
        }).map(|(_, schema)| match schema {
            Some(schema) => detail_members(schema, path),
            None => TypedEventMembers::open(),
        });
        let Some(mut members) = reachable.next() else { return TypedEventMembers::open() };
        for mut other in reachable {
            members.fields.retain_mut(|field| {
                let Some(index) = other.fields.iter().position(|candidate| candidate.name == field.name && candidate.kind() == field.kind()) else {
                    return false;
                };
                field.merge(other.fields.swap_remove(index));
                true
            });
            members.open |= other.open;
        }
        members
    }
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

    fn merge(&mut self, other: Self) {
        for arm in other.arms {
            if !self.arms.contains(&arm) {
                self.arms.push(arm);
            }
        }
        self.optional |= other.optional;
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
