//! The declaration-only type of a list's rendered rows, and the per-call
//! facts that carry it to a passive call check.
//!
//! [`rows_shape`] reads a [`ListDeclaration`] and nothing else: no file is
//! opened, no `$state` reference or import is resolved, and no template is
//! evaluated. It is deliberately conservative, because `$state` validates a
//! copy of each row and a template can be overridden by any authored row:
//!
//! - `name` and `id` are strings, `index` and `count` numbers, `is_first`
//!   and `is_last` booleans;
//! - every template key, host execution key, and field an inline `$state`
//!   mapping declares is a member of unknown type that may be absent;
//! - a row is closed (a misspelled member is provable) only when its
//!   `$state` arm is an inline mapping declared `closed` with no pattern key
//!   or composition; a reference, an absent `$state`, or an open arm leaves
//!   it open;
//! - a root-union `$state` keeps one row alternative per arm.
//!
//! [`ListFacts`] holds such shapes keyed by the `load_data` call they type,
//! as written; a caller that already has them (an editor's background
//! observation) supplies them through
//! [`DeclaredTypes::with_list_facts`](crate::markdown::compose::expression::DeclaredTypes::with_list_facts)
//! or [`ComposeOptions::with_list_facts`](crate::markdown::compose::ComposeOptions::with_list_facts).

use serde_json::Value;
use simplified_schema::expression::ast::Expr;
use simplified_schema::{Constraint, SchemaArm, SchemaRoot, SchemaShape, SimplifiedType};

use super::declaration::ListDeclaration;
use super::ids::GENERATED_KEYS;
use crate::markdown::compose::expression::scope::Shape;

/// The type of the array `load_data` returns for `declaration`.
#[must_use]
pub fn rows_shape(declaration: &ListDeclaration) -> Shape {
    Shape::array_of(&row_shape(declaration))
}

/// The type of one rendered row of `declaration`: the union of one object
/// per `$state` alternative (see the [module documentation](self)).
#[must_use]
pub fn row_shape(declaration: &ListDeclaration) -> Shape {
    let mut base: Vec<(String, Shape)> = vec![("name".to_string(), fixed(SimplifiedType::String))];
    let push = |fields: &mut Vec<(String, Shape)>, key: &str| {
        if !fields.iter().any(|(known, _)| known == key) && !GENERATED_KEYS.contains(&key) {
            fields.push((key.to_string(), may_be_anything()));
        }
    };
    for key in declaration.template().into_iter().flat_map(|template| template.keys()) {
        push(&mut base, key);
    }
    for key in declaration.policy().execution_keys() {
        push(&mut base, key);
    }
    let arms = state_arms(declaration.state());
    let mut rows: Option<Shape> = None;
    for arm in arms {
        let mut fields = base.clone();
        for key in &arm.fields {
            push(&mut fields, key);
        }
        for key in GENERATED_KEYS {
            fields.push((key.to_string(), fixed(generated_type(key))));
        }
        let row = Shape::object_with(fields, !arm.closed);
        rows = Some(match rows {
            Some(rows) => rows.union(&row),
            None => row,
        });
    }
    rows.unwrap_or(Shape::Unknown { non_null: true })
}

/// One `$state` alternative as the row type sees it.
struct StateArm {
    /// The literal property names it declares, in order.
    fields: Vec<String>,
    /// It refuses every other key.
    closed: bool,
}

/// The alternatives of `state`: one open arm with no fields when it is
/// absent, a reference, or does not parse (structural validation reports
/// that); one per root-union arm otherwise.
fn state_arms(state: Option<&Value>) -> Vec<StateArm> {
    let open = || vec![StateArm { fields: Vec::new(), closed: false }];
    let Some(state @ (Value::Object(_) | Value::Array(_))) = state else {
        return open();
    };
    let Ok(yaml) = serde_yaml_ng::to_value(state) else {
        return open();
    };
    match simplified_schema::parse_yaml_schema(&yaml) {
        Ok(SchemaRoot::Single(shape)) => vec![inline_arm(&shape)],
        Ok(SchemaRoot::Union(arms)) if !arms.is_empty() => arms
            .iter()
            .map(|arm| match arm {
                SchemaArm::Inline(shape) => inline_arm(shape),
                SchemaArm::FileRef(_) => StateArm { fields: Vec::new(), closed: false },
            })
            .collect(),
        _ => open(),
    }
}

fn inline_arm(shape: &SchemaShape) -> StateArm {
    StateArm {
        fields: shape.properties.keys().cloned().collect(),
        closed: shape.constraints.contains(&Constraint::Closed)
            && shape.pattern_keys.is_empty()
            && shape.composition.is_none(),
    }
}

/// The type of the generated field `key`.
fn generated_type(key: &str) -> SimplifiedType {
    match key {
        "index" | "count" => SimplifiedType::Number,
        "is_first" | "is_last" => SimplifiedType::Boolean,
        _ => SimplifiedType::String,
    }
}

/// A field every row holds, of type `ty`.
fn fixed(ty: SimplifiedType) -> Shape {
    Shape::of_type(&simplified_schema::PropertyDef::Single(simplified_schema::PropertyAtom::bare(ty)))
}

/// A field whose raw type the declaration cannot prove, and which may be
/// absent: a template default can be overridden by any row, and `$state`
/// may coerce or default it only on the validation copy.
fn may_be_anything() -> Shape {
    Shape::Unknown { non_null: false }
}

/// Declaration facts for `load_data` calls: each call, as written (compared
/// without spans), with the type of the rows its list renders.
///
/// Immutable once built; a call check only reads it. An explicit `as`
/// contract still types its call ahead of any fact here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListFacts {
    calls: Vec<(Expr, Shape)>,
}

impl ListFacts {
    /// No facts.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records that `call` returns rows of type `rows`. A call recorded
    /// twice keeps the union of both types.
    pub fn insert(&mut self, call: Expr, rows: Shape) {
        match self.calls.iter_mut().find(|(known, _)| *known == call) {
            Some((_, known)) => *known = known.union(&rows),
            None => self.calls.push((call, rows)),
        }
    }

    /// The rows type recorded for `call`.
    #[must_use]
    pub fn get(&self, call: &Expr) -> Option<&Shape> {
        self.calls.iter().find(|(known, _)| known == call).map(|(_, shape)| shape)
    }

    #[allow(missing_docs)]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.calls.is_empty()
    }

    /// Every recorded call and its rows type, in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&Expr, &Shape)> {
        self.calls.iter().map(|(call, shape)| (call, shape))
    }
}
