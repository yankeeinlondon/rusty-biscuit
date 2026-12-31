pub mod adapter;
pub mod analysis;
pub mod builtins;
pub mod cache;
pub mod blast_radius;
pub mod change;
pub mod corpus;
pub mod dead_code;
pub mod error;
pub mod file;
pub mod god_files;
pub mod ignore_directives;
pub mod package;
pub mod queries;
pub mod resolver;
pub mod rule_registry;
pub mod scanner;
pub mod shared;

// Re-export query subsystem for consumers
pub use queries::{
    compatibility::{CompatibilityRegistry, find_hook_predicates, find_unsupported_predicates},
    inventory::{CaptureEntry, LanguageInventory, NvimQuerySuite, QueryInventory, suite_for_kind},
    provenance::{QueryProvenance, TranslationStatus, all_query_provenance, query_provenance},
};

pub use blast_radius::{
    BlastCoverage, BlastEntry, BlastRadiusReport, BlastRadiusRequest, DependentSearch, FileBlast, NameMatch,
    NextestPlacement, NextestTarget, RunnerPlacement, SymbolBlast, TestDependent, TestDiscoveryCoverage,
    TestDiscoveryStatus, TestEvidenceStep, TestPlacement, TestSearchCoverage, TestSelection, UnplacedReason,
    blast_radius,
};
pub use builtins::is_builtin;
pub use dead_code::{find_dead_code_after, is_terminal_statement};
pub use error::TreeHuggerError;
pub use analysis::counters::{WorkCounters, work_counters};
pub use analysis::name_identity::{is_rust_conditional_attribute, is_rust_test_attribute, rust_identifier_key};
pub use file::EXTRACTOR_REVISION;
pub use file::captured::{
    CapturedRustAnalysis, RustConditionalInnerAttribute, RustImplBlock, RustInlineModule, RustMacroInvocation, RustModuleDeclaration,
    RustPathAttribute,
};

/// Version of the library that produces symbol records.
pub const PACKAGE_VERSION: &str = env!("CARGO_PKG_VERSION");
pub use file::naming::{NamingContext, lossless_portable_relative, portable_relative};
pub use file::pattern::{NamePattern, glob_match};
pub use file::query::{Capability, SymbolQuery, SymbolQueryResult};
pub use file::source_file::{SourceFile, file_identity};
pub use file::tree_file::TreeFile;
pub use ignore_directives::IgnoreDirectives;
pub use package::tree_package::{
    TreePackage, TreePackageConfig, find_git_root, find_package_root, has_package_manifest,
};
pub use package::references::{PackageReferenceReport, PackageReferenceRequest, package_references};
pub use rule_registry::{RuleRegistry, RuleSelector};
pub use shared::*;

#[cfg(test)]
#[path = "../tests/support/language_cases.rs"]
mod language_cases;
