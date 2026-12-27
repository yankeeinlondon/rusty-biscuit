//! Which Cargo targets compile a file, derived from one commit's objects.
//!
//! [`RouteIndex`] follows every workspace target from its root through
//! `mod`, `#[path]`, `include!`, `include_str!`, and `include_bytes!`, and
//! says for each file and package whether only test builds compile it.
//! Nothing reads a checkout or runs Cargo, so an older commit is indexed the
//! same way as the current one. See
//! `evidence-client/docs/input-routes.md`.

mod cfg;
mod facts;
mod index;
mod manifest;
mod predicate;
mod refine;
mod tokens;
mod tree;

pub use index::{Classification, FileUse, Incomplete, IndexedTarget, Route, RouteIndex, TestUse};
pub use manifest::{CiFeatures, Dependency, DependencyKind, Package, Target, TargetKind, Workspace};
pub use predicate::{CfgUse, Predicate, Resolved, TargetFacts, cfg_uses};
pub use refine::Refinement;
pub use tokens::{Kind as TokenKind, Token, tokenize};
pub use tree::{FileKind, GitTreeView, TreeFile, TreeRead, join, parent};
