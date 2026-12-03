//! Stored-type body substitution, and the structural comparison built on it.
//!
//! A resolved value refers to an acyclic stored definition by
//! [`TypeExpr::Ref`], with the use site's markers, postfix, and description
//! on the reference atom and the reusable body in its own
//! [`DefinitionTable`]. Two resolved values that mean the same thing can
//! therefore differ in form: one may reference a definition another writes
//! inline, or each may reference an equal body under a different key (two
//! files that each declare `context`). Substituting every acyclic reference
//! by its body, merged with the reference atom under the rules an inlined
//! use follows, removes that difference. A reference to a definition that
//! takes part in a cycle stays a reference: it is a back-reference, compared
//! by its key.

use std::collections::HashMap;

use super::super::{MergeSite, Tagged, is_key_bound, merge_constraints};
use crate::simplified::{
    DefKey, DefinitionTable, SchemaConstraintOrigin, SchemaReferenceSite, SchemaSourceId, SchemaSourcePath,
    grammar::is_suggestion_list,
    types::{Constraint, PropertyAtom, PropertyDef, TypeExpr},
};

/// `def` with every reference to an acyclic definition of `definitions`
/// replaced by that definition's body, at any depth, including inside the
/// substituted bodies.
///
/// The reference atom's constraints and description are laid over the body
/// with the resolver's postfix merge rules, so the result is the value an
/// inlined use of the same type gives:
///
/// - a reference to a union definition is the union's ordered alternatives:
///   a property-level union when the reference carries nothing, and one
///   union atom holding the reference's markers, list, and description
///   otherwise;
/// - over any other body, the reference's constraints merge after the
///   body's (a stricter bound replaces the looser one in place), key bounds
///   join an object's own, a list's container constraints join the
///   container, and the reference's description replaces the body's.
///
/// References to a definition that takes part in a cycle, or that the
/// table does not hold, are kept as written; whether a definition is cyclic
/// is decided in `definitions` alone.
pub fn substitute_acyclic_definitions(def: &PropertyDef, definitions: &DefinitionTable) -> PropertyDef {
    let mut def = def.clone();
    Substitution { definitions, cyclic: HashMap::new() }.def(&mut def);
    def
}

/// Whether two resolved values, each read in its own definition table, are
/// the same value.
///
/// Both sides are compared after [`substitute_acyclic_definitions`], so a
/// referenced body equals the same body written inline or stored under
/// another key. Everything else is compared exactly: the order of union
/// alternatives, every value constraint, and every nested description. Only
/// the description of the containing declaration (the top-level atom's) is
/// ignored. References to cyclic definitions compare by key.
///
/// This is not subtyping in both directions, which ignores annotations and
/// alternative order.
pub fn same_resolved_value(
    left: &PropertyDef,
    left_definitions: &DefinitionTable,
    right: &PropertyDef,
    right_definitions: &DefinitionTable,
) -> bool {
    let unlabeled = |def: &PropertyDef, definitions: &DefinitionTable| {
        let mut def = substitute_acyclic_definitions(def, definitions);
        if let PropertyDef::Single(atom) = &mut def {
            atom.description = None;
        }
        def
    };
    unlabeled(left, left_definitions) == unlabeled(right, right_definitions)
}

struct Substitution<'t> {
    definitions: &'t DefinitionTable,
    cyclic: HashMap<DefKey, bool>,
}

impl Substitution<'_> {
    fn def(&mut self, def: &mut PropertyDef) {
        match def {
            PropertyDef::Single(atom) => {
                if let Some(opened) = self.open(atom) {
                    *def = opened;
                } else {
                    self.children(atom);
                }
            }
            PropertyDef::Union(arms) => arms.iter_mut().for_each(|arm| self.atom(arm)),
        }
    }

    /// Substitutes inside an atom that must stay one atom: a union
    /// alternative, a list's union item, or a tuple spread. A reference that
    /// opens to a property-level union becomes the equivalent union atom.
    fn atom(&mut self, atom: &mut PropertyAtom) {
        match self.open(atom) {
            Some(PropertyDef::Single(opened)) => *atom = opened,
            Some(PropertyDef::Union(arms)) => {
                *atom = PropertyAtom {
                    ty: TypeExpr::Union(arms),
                    is_array: false,
                    constraints: Vec::new(),
                    array_constraints: Vec::new(),
                    description: None,
                };
            }
            None => self.children(atom),
        }
    }

    fn children(&mut self, atom: &mut PropertyAtom) {
        match &mut atom.ty {
            TypeExpr::InlineObject(shape) => {
                shape.properties.values_mut().for_each(|def| self.def(def));
                shape.pattern_keys.iter_mut().for_each(|pattern| self.def(&mut pattern.def));
            }
            TypeExpr::Union(arms) => arms.iter_mut().for_each(|arm| self.atom(arm)),
            TypeExpr::Tuple(tuple) => {
                tuple.elements.iter_mut().for_each(|element| self.def(&mut element.def));
                if let Some(spread) = &mut tuple.spread {
                    self.atom(spread);
                }
            }
            // A callable signature's types are never stored.
            TypeExpr::Ref(_)
            | TypeExpr::Primitive(_)
            | TypeExpr::Imported { .. }
            | TypeExpr::Function(_)
            | TypeExpr::Slot(_) => {}
        }
    }

    /// The substituted value of a reference to an acyclic definition;
    /// `None` for any other atom.
    fn open(&mut self, atom: &PropertyAtom) -> Option<PropertyDef> {
        let TypeExpr::Ref(key) = &atom.ty else {
            return None;
        };
        let definitions = self.definitions;
        let definition = definitions.get(key)?;
        let cyclic = *self.cyclic.entry(key.clone()).or_insert_with(|| definitions.is_cyclic(key));
        if cyclic {
            return None;
        }
        // An acyclic body never reaches its own key, so opening terminates.
        let mut body = definition.body.clone();
        self.def(&mut body);
        Some(lay_over(atom.clone(), body))
    }
}

/// `reference`'s markers, postfix, and description laid over `body`.
fn lay_over(reference: PropertyAtom, body: PropertyDef) -> PropertyDef {
    let PropertyAtom { is_array, constraints, array_constraints, description, .. } = reference;
    let body = match body {
        PropertyDef::Union(arms) if !is_array && constraints.is_empty() && array_constraints.is_empty() && description.is_none() => {
            return PropertyDef::Union(arms);
        }
        PropertyDef::Union(arms) => {
            return PropertyDef::Single(PropertyAtom {
                ty: TypeExpr::Union(arms),
                is_array,
                constraints,
                array_constraints,
                description,
            });
        }
        PropertyDef::Single(body) => body,
    };
    let PropertyAtom {
        mut ty,
        is_array: body_is_array,
        constraints: body_value,
        array_constraints: body_array,
        description: body_description,
    } = body;
    let (value, array) = if is_array {
        // `Name[]`: the body is the items, the reference's list the container.
        (merge(body_value, constraints), merge(body_array, array_constraints))
    } else if body_is_array {
        // The reference's container constraints count the body's items; a
        // suggestion list still describes the items.
        let (items, container): (Vec<_>, Vec<_>) =
            constraints.into_iter().chain(array_constraints).partition(is_suggestion_list);
        (merge(body_value, items), merge(body_array, container))
    } else if let TypeExpr::InlineObject(shape) = &mut ty {
        // `$constraints` and postfix key bounds are one scope, kept on the
        // shape as the inlined use keeps them.
        let (keys, other): (Vec<_>, Vec<_>) = std::mem::take(&mut shape.constraints).into_iter().partition(is_key_bound);
        let merged = merge(keys.into_iter().chain(body_value).collect(), constraints);
        let (keys, value): (Vec<_>, Vec<_>) = merged.into_iter().partition(is_key_bound);
        shape.constraints = other.into_iter().chain(keys).collect();
        (value, merge(body_array, array_constraints))
    } else {
        (merge(body_value, constraints), merge(body_array, array_constraints))
    };
    PropertyDef::Single(PropertyAtom {
        ty,
        is_array: is_array || body_is_array,
        constraints: value,
        array_constraints: array,
        description: description.or(body_description),
    })
}

/// `inherited` then `use_site` under [`merge_constraints`].
///
/// The resolver accepted this merge when it built the reference, so it
/// cannot conflict for a table the resolver produced; for one it did not,
/// both lists are kept whole, which a comparison then sees.
fn merge(inherited: Vec<Constraint>, use_site: Vec<Constraint>) -> Vec<Constraint> {
    if use_site.is_empty() {
        return inherited;
    }
    let site = SchemaReferenceSite { source: SchemaSourceId::InlineDocument, path: SchemaSourcePath::root() };
    let tag = |constraint: Constraint| -> Tagged {
        let origin = SchemaConstraintOrigin {
            source: SchemaSourceId::InlineDocument,
            path: SchemaSourcePath::root(),
            keyword: constraint.keyword().to_string(),
            occurrence: 0,
            span: None,
        };
        (constraint, origin)
    };
    let fallback: Vec<Constraint> = inherited.iter().chain(&use_site).cloned().collect();
    match merge_constraints(
        inherited.into_iter().map(tag).collect(),
        use_site.into_iter().map(tag).collect(),
        &MergeSite { name: "", site: &site },
    ) {
        Ok(merged) => merged.into_iter().map(|(constraint, _)| constraint).collect(),
        Err(_) => fallback,
    }
}

#[cfg(all(test, feature = "file"))]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::{SchemaRoot, embedded::ShippedSources, resolve::resolve_yaml_schema};

    /// `inner` (bounded by `min({bound})`), a `box` that holds it under a
    /// described member, a two-arm object union, and a recursive `node`.
    fn library(bound: u32, label: &str, arms: &str) -> String {
        format!(
            "kind: schema\ntypes:\n  inner: \"{{ n: number(min({bound})) }}\"\n  box: \"{{ label: string -> {label}, \
             inner: inner }}\"\n  pair: \"{arms}\"\n  node: \"{{ children: node[] }}\"\n"
        )
    }

    const ARMS: &str = "{ a: string } | { b: number }";

    /// A directory holding `types.yaml`, an equal `copy.yaml`, and variants
    /// that differ in one nested place.
    fn fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("temp dir");
        for (name, text) in [
            ("types.yaml", library(1, "the label", ARMS)),
            ("copy.yaml", library(1, "the label", ARMS)),
            ("bound.yaml", library(2, "the label", ARMS)),
            ("described.yaml", library(1, "another label", ARMS)),
            ("reversed.yaml", library(1, "the label", "{ b: number } | { a: string }")),
        ] {
            std::fs::write(dir.path().join(name), text).expect("write fixture");
        }
        dir
    }

    /// The resolved `a` written as `ty`, with its definition table.
    fn resolved(dir: &Path, ty: &str) -> (PropertyDef, DefinitionTable) {
        let value: serde_yaml_ng::Value =
            serde_yaml_ng::from_str(&format!("a: \"{ty}\"\n")).expect("fixture YAML");
        let resolved = resolve_yaml_schema(
            &value,
            dir,
            &biscuit_file::FileResolutionContext::new(dir),
            ShippedSources::NONE,
        )
        .expect("fixture resolves");
        let Some(SchemaRoot::Single(shape)) = resolved.simplified else {
            panic!("a single shape");
        };
        (shape.properties["a"].clone(), resolved.definitions.as_ref().clone())
    }

    fn same(dir: &Path, left: &str, right: &str) -> bool {
        let (left, left_definitions) = resolved(dir, left);
        let (right, right_definitions) = resolved(dir, right);
        same_resolved_value(&left, &left_definitions, &right, &right_definitions)
    }

    fn references(def: &PropertyDef) -> Vec<DefKey> {
        let mut found = Vec::new();
        crate::simplified::query::collect_def_refs(def, &mut found);
        found
    }

    #[test]
    fn a_stored_body_equals_the_same_body_written_inline_or_stored_elsewhere() {
        let dir = fixture();
        let (stored, definitions) = resolved(dir.path(), "box@./types.yaml");
        assert!(matches!(&stored, PropertyDef::Single(atom) if matches!(atom.ty, TypeExpr::Ref(_))), "{stored:?}");
        assert!(definitions.len() >= 2, "`box` and the `inner` it holds are stored");
        let opened = substitute_acyclic_definitions(&stored, &definitions);
        assert!(references(&opened).is_empty(), "every acyclic reference is opened: {opened:?}");

        let inline = "{ label: string -> the label, inner: inner@./types.yaml }";
        assert!(same(dir.path(), "box@./types.yaml", inline));
        assert!(same(dir.path(), inline, "box@./types.yaml"));
        assert!(same(dir.path(), "box@./types.yaml", "box@./copy.yaml"), "equal bodies under different keys");
        assert!(same(dir.path(), "box@./types.yaml -> one", "box@./copy.yaml -> two"), "the declarations' descriptions");
        assert!(same(dir.path(), "pair@./types.yaml", "pair@./copy.yaml"));
    }

    #[test]
    fn a_nested_bound_description_or_alternative_order_is_compared() {
        let dir = fixture();
        assert!(!same(dir.path(), "box@./types.yaml", "box@./bound.yaml"), "min(1) against min(2) inside `inner`");
        assert!(!same(dir.path(), "box@./types.yaml", "{ label: string -> the label, inner: inner@./bound.yaml }"));
        assert!(!same(dir.path(), "box@./types.yaml", "box@./described.yaml"), "a nested description");
        assert!(!same(dir.path(), "pair@./types.yaml", "pair@./reversed.yaml"), "alternative order");
    }

    #[test]
    fn a_use_site_postfix_merges_into_the_body_as_inlining_merges_it() {
        let dir = fixture();
        // A use-site bound on a list of a stored type joins the container.
        assert!(same(dir.path(), "inner[](min(2))@./types.yaml", "{ n: number(min(1)) }[](min(2))"));
        assert!(!same(dir.path(), "inner[](min(2))@./types.yaml", "{ n: number(min(1)) }[](min(3))"));
    }

    #[test]
    fn a_recursive_reference_stays_a_back_reference_compared_by_key() {
        let dir = fixture();
        let (node, definitions) = resolved(dir.path(), "node@./types.yaml");
        let opened = substitute_acyclic_definitions(&node, &definitions);
        assert_eq!(opened, node, "a cyclic definition is never opened");
        assert!(same(dir.path(), "node@./types.yaml", "node@./types.yaml"));
        assert!(!same(dir.path(), "node@./types.yaml", "node@./copy.yaml"), "another file's key is another definition");
    }
}
