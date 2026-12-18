//! `{{ … }}` slots in a parsed schema: finding them, and resolving them
//! through a host.
//!
//! A schema whose `enum(...)`/`suggest(...)` lists or constraint arguments hold
//! a slot (template constraints), or whose type atoms are one (template
//! types, [`TypeExpr::Slot`]), is a **template**. Finding slots is passive: it reads the typed
//! declaration and never evaluates an expression or reads a file. Lowering a
//! template fails with [`SchemaError::UnresolvedSlots`], which lists the
//! slots [`collect_slots`] finds and, from a resolution entry point, carries
//! a [`PendingSchema`].
//!
//! Resolution is explicit: [`PendingSchema::resolve`] (or
//! [`crate::SimplifiedSchema::resolve_slots`]) asks a [`SlotHost`] for each
//! slot's value, then runs the same resolution again inside
//! [`with_values`], where every lowering site [`substitute`]s the values
//! right after import expansion. The result is an ordinary concrete schema;
//! the template is never changed.
//!
//! See `simplified-schema/docs/topics/language/slots.md`.

mod host;
pub(crate) mod pending;
pub(crate) mod reads;
mod substitute;
mod template_type;
mod unquoted;

pub use host::{SlotAdmissionError, SlotFailure, SlotHost, SlotRequest, SlotResolutionError, SlotRunRequest};
pub use pending::{PendingSchema, Template};
pub use reads::{RefuseTemplateReads, SchemaRead, SchemaReadKind, SchemaReadOutcome, TemplateReads, with_template_reads};
pub(crate) use pending::{Attempt, Replay, resolve_with};
pub use substitute::{
    MAX_SLOT_PATTERN_BYTES, SlotKey, SlotValues, active_values, check_slot_pattern, substitute, with_values,
};
pub(crate) use substitute::{ExpansionSite, apply_active, apply_active_to_arm, omitting};
pub use unquoted::{decode_error_slot, quote_the_slot_message, unquoted_slot_hint};
pub(crate) use unquoted::{quote_slots, unquoted_slot_spans};

use std::path::Path;

use crate::errors::{SchemaError, UnresolvedSlots};
use crate::simplified::{
    Constraint, DefKey, DefinitionTable, FunctionParameters, PropertyAtom, PropertyDef, SchemaArm, SchemaRoot, SchemaShape,
    Slot, TypeExpr,
};

/// Code of the error for a kind definition that holds a slot. A kind
/// definition decides which documents it judges before anything could
/// resolve a slot, so it never holds one.
pub const SLOT_NOT_ALLOWED_IN_KIND_CODE: &str = "dm.schema.slot_not_allowed_in_kind";

/// The message for slots found where `place` (a kind definition, a host's
/// baseline or editor extension layer, a global catalog) may not hold any.
#[must_use]
pub fn slots_not_allowed_message(place: &str, unresolved: &crate::UnresolvedSlots) -> String {
    let count = unresolved.slots.len();
    let mut message = format!(
        "{place} cannot hold `{{{{ … }}}}` slots; it holds {count} slot{}",
        if count == 1 { "" } else { "s" }
    );
    if let Some(first) = unresolved.slots.first() {
        message.push_str(&format!(" (first: `{{{{ {} }}}}`)", first.expression));
    }
    message
}

/// Every slot `root` and `definitions` hold, in declaration order (the
/// root first, then each stored definition in allocation order), with the
/// slot of a definition reached from several places listed once.
pub fn collect_slots(root: &SchemaRoot, definitions: &DefinitionTable) -> Vec<Slot> {
    walk_slots(root, definitions, Walk::All)
}

/// Whether `root` and `definitions` hold slots and every one fills a
/// `suggest(...)` list. Such a template only advises: a host that cannot
/// evaluate it may serve it with no suggestions
/// ([`PendingSchema::without_suggestions`]), which leaves each value an
/// ordinary one.
pub fn advises_only(root: &SchemaRoot, definitions: &DefinitionTable) -> bool {
    !collect_slots(root, definitions).is_empty() && walk_slots(root, definitions, Walk::OutsideSuggestions).is_empty()
}

/// Which slots a walk collects.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Walk {
    All,
    /// Every slot except those of a `suggest(...)` list.
    OutsideSuggestions,
}

fn walk_slots(root: &SchemaRoot, definitions: &DefinitionTable, walk: Walk) -> Vec<Slot> {
    let mut slots = Vec::new();
    root_slots(root, &mut slots, walk);
    for (_, definition) in definitions.iter() {
        def_slots(&definition.body, &mut slots, walk);
    }
    slots
}

/// Whether `root` or `definitions` hold any slot.
pub fn has_dynamic(root: &SchemaRoot, definitions: &DefinitionTable) -> bool {
    !collect_slots(root, definitions).is_empty()
}

/// The slots of one property definition, in authored order.
pub fn definition_slots(def: &PropertyDef) -> Vec<Slot> {
    let mut slots = Vec::new();
    def_slots(def, &mut slots, Walk::All);
    slots
}

/// The slots of `def` and of every stored definition it reaches through a
/// [`TypeExpr::Ref`] in `definitions`, each once, in the order they are met.
pub fn reachable_slots(def: &PropertyDef, definitions: &DefinitionTable) -> Vec<Slot> {
    let mut slots = definition_slots(def);
    let mut seen = Vec::new();
    let mut pending = Vec::new();
    def_refs(def, &mut pending);
    while let Some(key) = pending.pop() {
        if seen.contains(&key) {
            continue;
        }
        if let Some(definition) = definitions.get(&key) {
            for slot in definition_slots(&definition.body) {
                push_unique(&mut slots, &slot);
            }
            def_refs(&definition.body, &mut pending);
        }
        seen.push(key);
    }
    slots
}

/// Removes the top-level properties `omitted` names from a single-object
/// `root`, then every stored definition the rest of it no longer reaches.
/// A root union is left as it is. Returns whether anything was removed.
pub(crate) fn omit_properties(root: &mut SchemaRoot, definitions: &mut DefinitionTable, omitted: &[String]) -> bool {
    let SchemaRoot::Single(shape) = root else {
        return false;
    };
    let before = shape.properties.len();
    shape.properties.retain(|name, _| !omitted.contains(name));
    if shape.properties.len() == before {
        return false;
    }
    let mut pending = Vec::new();
    for def in shape.properties.values().chain(shape.pattern_keys.iter().map(|pattern| &pattern.def)) {
        def_refs(def, &mut pending);
    }
    constraint_refs(&shape.constraints, &mut pending);
    let mut reached = std::collections::HashSet::new();
    while let Some(key) = pending.pop() {
        if let Some(definition) = definitions.get(&key)
            && reached.insert(key)
        {
            def_refs(&definition.body, &mut pending);
        }
    }
    definitions.retain(|key| reached.contains(key));
    true
}

/// Collects the definition keys `def` names directly.
fn def_refs(def: &PropertyDef, out: &mut Vec<DefKey>) {
    let atoms: &[PropertyAtom] = match def {
        PropertyDef::Single(atom) => std::slice::from_ref(atom),
        PropertyDef::Union(atoms) => atoms,
    };
    for atom in atoms {
        atom_refs(atom, out);
    }
}

fn atom_refs(atom: &PropertyAtom, out: &mut Vec<DefKey>) {
    constraint_refs(&atom.constraints, out);
    constraint_refs(&atom.array_constraints, out);
    match &atom.ty {
        TypeExpr::Ref(key) => out.push(key.clone()),
        TypeExpr::InlineObject(shape) => {
            shape.properties.values().chain(shape.pattern_keys.iter().map(|pattern| &pattern.def)).for_each(|def| def_refs(def, out));
            constraint_refs(&shape.constraints, out);
        }
        TypeExpr::Union(atoms) => atoms.iter().for_each(|atom| atom_refs(atom, out)),
        TypeExpr::Tuple(tuple) => {
            tuple.elements.iter().for_each(|element| def_refs(&element.def, out));
            if let Some(spread) = &tuple.spread {
                atom_refs(spread, out);
            }
        }
        TypeExpr::Function(function) => {
            function.parameters.as_slice().iter().for_each(|parameter| def_refs(&parameter.def, out));
            def_refs(&function.returns, out);
        }
        // A template type names no stored definition until it resolves.
        TypeExpr::Primitive(_) | TypeExpr::Imported { .. } | TypeExpr::Slot(_) => {}
    }
}

/// The definition keys the declarations among `constraints` name.
fn constraint_refs(constraints: &[Constraint], out: &mut Vec<DefKey>) {
    for constraint in constraints {
        if let Constraint::Property { declaration, .. } = constraint {
            def_refs(declaration, out);
        }
    }
}

/// `Err(UnresolvedSlots)` naming every slot when the schema is a template;
/// the guard every lowering entry point runs first, so no lowering ever
/// meets a dynamic constraint or builds a partial schema.
pub(crate) fn reject_unresolved(root: &SchemaRoot, definitions: &DefinitionTable) -> Result<(), SchemaError> {
    let slots = collect_slots(root, definitions);
    if slots.is_empty() {
        return Ok(());
    }
    Err(SchemaError::UnresolvedSlots(Box::new(UnresolvedSlots::new(slots))))
}

fn push_unique(slots: &mut Vec<Slot>, slot: &Slot) {
    if !slots.contains(slot) {
        slots.push(slot.clone());
    }
}

fn root_slots(root: &SchemaRoot, slots: &mut Vec<Slot>, walk: Walk) {
    match root {
        SchemaRoot::Single(shape) => shape_slots(shape, slots, walk),
        SchemaRoot::Union(arms) => {
            for arm in arms {
                if let SchemaArm::Inline(shape) = arm {
                    shape_slots(shape, slots, walk);
                }
            }
        }
    }
}

fn shape_slots(shape: &SchemaShape, slots: &mut Vec<Slot>, walk: Walk) {
    for def in shape.properties.values() {
        def_slots(def, slots, walk);
    }
    for pattern in &shape.pattern_keys {
        def_slots(&pattern.def, slots, walk);
    }
    constraint_slots(&shape.constraints, slots, walk);
}

fn def_slots(def: &PropertyDef, slots: &mut Vec<Slot>, walk: Walk) {
    match def {
        PropertyDef::Single(atom) => atom_slots(atom, slots, walk),
        PropertyDef::Union(atoms) => atoms.iter().for_each(|atom| atom_slots(atom, slots, walk)),
    }
}

fn atom_slots(atom: &PropertyAtom, slots: &mut Vec<Slot>, walk: Walk) {
    // A template type's slot is written before its suffix's constraints.
    if let TypeExpr::Slot(slot) = &atom.ty {
        push_unique(slots, slot);
    }
    constraint_slots(&atom.constraints, slots, walk);
    match &atom.ty {
        TypeExpr::Primitive(_) | TypeExpr::Imported { .. } | TypeExpr::Ref(_) | TypeExpr::Slot(_) => {}
        TypeExpr::InlineObject(shape) => shape_slots(shape, slots, walk),
        TypeExpr::Union(atoms) => atoms.iter().for_each(|atom| atom_slots(atom, slots, walk)),
        TypeExpr::Tuple(tuple) => {
            for element in &tuple.elements {
                def_slots(&element.def, slots, walk);
            }
            if let Some(spread) = &tuple.spread {
                atom_slots(spread, slots, walk);
            }
        }
        TypeExpr::Function(function) => {
            if let FunctionParameters::List(parameters) = &function.parameters {
                for parameter in parameters {
                    def_slots(&parameter.def, slots, walk);
                }
            }
            def_slots(&function.returns, slots, walk);
        }
    }
    constraint_slots(&atom.array_constraints, slots, walk);
}

fn constraint_slots(constraints: &[Constraint], slots: &mut Vec<Slot>, walk: Walk) {
    for constraint in constraints {
        if let Constraint::Property { declaration, .. } = constraint {
            def_slots(declaration, slots, walk);
        }
        if walk == Walk::OutsideSuggestions
            && let Constraint::Dynamic(list) = constraint
            && list.kind == crate::simplified::DynamicKind::Suggest
        {
            continue;
        }
        for slot in constraint.slots() {
            push_unique(slots, slot);
        }
    }
}

/// Sets `origin` on every slot of `atom` that has none: the slots of a
/// definition lifted out of the file `origin` evaluate in that file's
/// context wherever the definition is used.
pub(crate) fn stamp_atom_origin(atom: &mut PropertyAtom, origin: &Path) {
    visit_atom_slots_mut(atom, &mut |slot| {
        if slot.origin.is_none() {
            slot.origin = Some(origin.to_path_buf());
        }
    });
}

/// [`stamp_atom_origin`] for a whole declaration.
pub(crate) fn stamp_root_origin(root: &mut SchemaRoot, origin: &Path) {
    let mut stamp = |slot: &mut Slot| {
        if slot.origin.is_none() {
            slot.origin = Some(origin.to_path_buf());
        }
    };
    match root {
        SchemaRoot::Single(shape) => visit_shape_slots_mut(shape, &mut stamp),
        SchemaRoot::Union(arms) => {
            for arm in arms {
                if let SchemaArm::Inline(shape) = arm {
                    visit_shape_slots_mut(shape, &mut stamp);
                }
            }
        }
    }
}

fn visit_shape_slots_mut(shape: &mut SchemaShape, visit: &mut dyn FnMut(&mut Slot)) {
    for def in shape.properties.values_mut() {
        visit_def_slots_mut(def, visit);
    }
    for pattern in &mut shape.pattern_keys {
        visit_def_slots_mut(&mut pattern.def, visit);
    }
    visit_constraint_slots_mut(&mut shape.constraints, visit);
}

fn visit_def_slots_mut(def: &mut PropertyDef, visit: &mut dyn FnMut(&mut Slot)) {
    match def {
        PropertyDef::Single(atom) => visit_atom_slots_mut(atom, visit),
        PropertyDef::Union(atoms) => atoms.iter_mut().for_each(|atom| visit_atom_slots_mut(atom, visit)),
    }
}

fn visit_atom_slots_mut(atom: &mut PropertyAtom, visit: &mut dyn FnMut(&mut Slot)) {
    if let TypeExpr::Slot(slot) = &mut atom.ty {
        visit(slot);
    }
    visit_constraint_slots_mut(&mut atom.constraints, visit);
    match &mut atom.ty {
        TypeExpr::Primitive(_) | TypeExpr::Imported { .. } | TypeExpr::Ref(_) | TypeExpr::Slot(_) => {}
        TypeExpr::InlineObject(shape) => visit_shape_slots_mut(shape, visit),
        TypeExpr::Union(atoms) => atoms.iter_mut().for_each(|atom| visit_atom_slots_mut(atom, visit)),
        TypeExpr::Tuple(tuple) => {
            for element in &mut tuple.elements {
                visit_def_slots_mut(&mut element.def, visit);
            }
            if let Some(spread) = &mut tuple.spread {
                visit_atom_slots_mut(spread, visit);
            }
        }
        TypeExpr::Function(function) => {
            if let FunctionParameters::List(parameters) = &mut function.parameters {
                for parameter in parameters {
                    visit_def_slots_mut(&mut parameter.def, visit);
                }
            }
            visit_def_slots_mut(&mut function.returns, visit);
        }
    }
    visit_constraint_slots_mut(&mut atom.array_constraints, visit);
}

fn visit_constraint_slots_mut(constraints: &mut [Constraint], visit: &mut dyn FnMut(&mut Slot)) {
    for constraint in constraints {
        match constraint {
            Constraint::Property { declaration, .. } => visit_def_slots_mut(declaration, visit),
            Constraint::Dynamic(list) => {
                for element in &mut list.elements {
                    if let crate::simplified::DynamicElement::Slot(slot) = element {
                        visit(slot);
                    }
                }
            }
            Constraint::TemplateConstraint { slot, .. } => visit(slot),
            _ => {}
        }
    }
}
