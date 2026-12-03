//! Descriptors for the reserved expression roots.
//!
//! A reserved root is a top-level name no frontmatter key or injected global
//! may shadow. `current` is the lazy counterpart of `ctx` (spec R30–R32): every
//! `ctx` key with the same value type, observed when a reference is evaluated
//! instead of at launch. A registered host may add members of its own (its
//! `current` extension), which have no `ctx` counterpart; those are not part
//! of this descriptor. The evaluator resolves it through the request's refresh authority
//! ([`CurrentAuthority`](crate::markdown::compose::CurrentAuthority)); this
//! catalog is the descriptor projection the roots publish, and enumerating it
//! observes nothing.

use crate::markdown::compose::context::{ContextVariableDescriptor, context_variable_descriptors};

/// When a root's members are observed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootEvaluation {
    /// Fixed for the whole composition request.
    Eager,
    /// Observed each time an expression evaluation first reads a key, and
    /// memoized only within that one expression evaluation.
    Lazy,
}

/// The key set and value types a root exposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootMembers {
    /// The document's own frontmatter values.
    DocumentFrontmatter,
    /// Every `ctx.*` variable descriptor, by name and with the same type and
    /// optionality ([`context_variable_descriptors`]).
    ContextVariables,
    /// Environment variables: string values, open key set, `null` when unset.
    EnvironmentVariables,
    /// The names bound by the enclosing lexical scopes (callback and
    /// iteration parameters). The key set exists only at a site inside a
    /// scope, so a descriptor enumerates no members, and outside any scope
    /// every key is absent.
    LexicalBindings,
}

/// Descriptor for one reserved expression root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReservedRootDescriptor {
    /// The root name as written in expressions.
    pub name: &'static str,
    /// When members are observed.
    pub evaluation: RootEvaluation,
    /// The eager root whose keys this one shares key for key, if any. A host
    /// extension can add further members to the lazy root, never to the
    /// eager one.
    pub mirrors: Option<&'static str>,
    /// The key set and value types.
    pub members: RootMembers,
    /// Short description of the root.
    pub description: &'static str,
}

impl ReservedRootDescriptor {
    /// The cataloged member descriptors for a root whose keys are the `ctx`
    /// variables; empty for open or document-defined key sets. Enumerating
    /// members reads descriptors only and never materializes a value.
    pub fn context_members(&self) -> &'static [ContextVariableDescriptor] {
        match self.members {
            RootMembers::ContextVariables => context_variable_descriptors(),
            RootMembers::DocumentFrontmatter | RootMembers::EnvironmentVariables | RootMembers::LexicalBindings => &[],
        }
    }
}

const RESERVED_ROOTS: &[ReservedRootDescriptor] = &[
    ReservedRootDescriptor {
        name: super::super::FRONTMATTER_ROOT,
        evaluation: RootEvaluation::Eager,
        mirrors: None,
        members: RootMembers::DocumentFrontmatter,
        description: "The document's frontmatter values.",
    },
    ReservedRootDescriptor {
        name: "ctx",
        evaluation: RootEvaluation::Eager,
        mirrors: None,
        members: RootMembers::ContextVariables,
        description: "Runtime context captured once at the start of execution.",
    },
    ReservedRootDescriptor {
        name: "env",
        evaluation: RootEvaluation::Eager,
        mirrors: None,
        members: RootMembers::EnvironmentVariables,
        description: "Environment variables from the snapshot frozen at the start of execution.",
    },
    ReservedRootDescriptor {
        name: "current",
        evaluation: RootEvaluation::Lazy,
        mirrors: Some("ctx"),
        members: RootMembers::ContextVariables,
        description: "The ctx keys, each observed when referenced, plus any members the selected \
            host adds. Request-owned identity, source path, and resolution anchors stay fixed; mutable facts such as the branch refresh.",
    },
    ReservedRootDescriptor {
        name: super::super::LOCAL_ROOT,
        evaluation: RootEvaluation::Eager,
        mirrors: None,
        members: RootMembers::LexicalBindings,
        description: "Bindings of the enclosing callback or directive scopes; empty outside any scope.",
    },
];

/// All reserved expression roots, in display order.
pub fn reserved_root_descriptors() -> &'static [ReservedRootDescriptor] {
    RESERVED_ROOTS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reserved_roots_are_exactly_fm_ctx_env_current_local() {
        let names: Vec<&str> = reserved_root_descriptors().iter().map(|root| root.name).collect();
        assert_eq!(names, ["fm", "ctx", "env", "current", "local"]);
    }

    /// A lazy root shares an eager root's cataloged member set, so every
    /// `ctx.<key>` has its `current.<key>`, with no nested `current.ctx` or
    /// `current.env` shape. Host members are added outside this descriptor.
    #[test]
    fn lazy_roots_mirror_an_eager_root_member_for_member() {
        for root in reserved_root_descriptors() {
            match (root.evaluation, root.mirrors) {
                (RootEvaluation::Eager, None) => {}
                (RootEvaluation::Lazy, Some(mirrored)) => {
                    let eager = reserved_root_descriptors()
                        .iter()
                        .find(|candidate| candidate.name == mirrored)
                        .unwrap_or_else(|| panic!("{} mirrors unknown root {mirrored}", root.name));
                    assert_eq!(eager.evaluation, RootEvaluation::Eager);
                    assert_eq!(eager.members, root.members, "{} members", root.name);
                    assert!(
                        std::ptr::eq(eager.context_members(), root.context_members()),
                        "{} must enumerate the same descriptor slice",
                        root.name
                    );
                }
                other => panic!("{} has an inconsistent evaluation/mirror pair: {other:?}", root.name),
            }
        }
        let current = reserved_root_descriptors().iter().find(|root| root.name == "current").unwrap();
        let keys: Vec<&str> = current.context_members().iter().map(|member| member.name).collect();
        assert!(keys.contains(&"branch") && keys.contains(&"recent_commits"));
        assert!(!keys.contains(&"ctx") && !keys.contains(&"env"));
    }
}
