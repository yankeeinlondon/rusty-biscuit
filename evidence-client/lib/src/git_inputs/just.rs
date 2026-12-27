//! Which Just recipes a gate executes.
//!
//! [`JustGraph`] reads a root Just file with its imports and modules as one
//! commit has them, and [`resolve`] collects what a set of recipes executes
//! as text two commits can be compared by. See
//! `evidence-client/docs/input-routes.md`.

mod closure;
mod graph;
mod lexer;
mod model;
mod parse;
mod shell;
#[cfg(feature = "test-fixtures")]
pub mod v1;

pub use closure::{Closure, resolve};
pub use graph::{JustGraph, Module};
pub use model::{
    Alias, Assignment, Attribute, Dependency, Fragment, Function, Inclusion, Item, Line, Parameter, ParameterKind,
    Problem, Recipe, References, Setting, Unexport,
};
pub use parse::parse;
