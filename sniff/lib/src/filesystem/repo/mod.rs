pub mod aggregate;
pub mod aggregate_view;
pub mod area;
pub mod cargo;
pub mod detection;
pub(crate) mod discovery_inputs;
pub mod dotnet;
pub mod glob;
pub mod go;
pub mod gradle;
pub mod identity;
pub(crate) mod jsonc;
pub(crate) mod lockfile;
pub mod manifest_index;
pub mod maven;
pub(crate) mod nested;
#[cfg(any(test, feature = "bench-internals"))]
#[doc(hidden)]
pub use nested::benchmark as nested_benchmark;
pub mod npm;
pub mod nx_turbo;
pub(crate) mod ownership;
pub mod polyglot;
pub mod python;
pub mod scope;
pub(crate) mod seed;
pub mod standard;
pub(crate) mod test_runner_usage;
pub(crate) mod topology;
pub mod types;
pub mod uv;

pub use detection::package_area_from_manifest_dir;
pub use aggregate::{
    AggregateResult, AggregateScope, PathAttribution, TestRunnerAttribution, VersionAttribution,
    VersionSource, VersionSourceAttribution, aggregate_package_values, aggregate_test_runners,
    aggregate_versions, attribute_paths, bare_aggregate_version, collect_external_dependencies,
    resolve_directory_version, resolve_scope, resolve_scope_with_overrides,
};
pub use aggregate_view::{
    AggregateCwdContext, RepoAggregate, RepoAggregateObservation, area_changed_paths,
    detect_repo_aggregate, observed_scope_paths, scope_paths,
};
pub use ownership::PackageOwnershipLookup;
pub use area::{AreaError, detect_area};
pub use discovery_inputs::{
    DISCOVERY_INPUT_FILE_NAMES, DISCOVERY_INPUT_SUFFIXES, discovery_input_globs, discovery_inputs,
    is_discovery_input,
};
pub use glob::PACKAGE_MANIFEST_FILE_NAMES;
pub use scope::resolve_package_and_area;
pub use identity::{RepoIdentity, detect_repo_identity, detect_repo_identity_with_repo};
pub use lockfile::cargo::{
    CargoLockDependencies, CargoLockDependencyRef, CargoLockError, CargoLockLocation,
    CargoLockPackageId, CargoLockRecord, parse_cargo_lock_dependencies,
};
pub use lockfile::{
    LockfileObservation, LockfileReason, LockfileStatus, StandaloneLockfileObservation,
    StandaloneLockfileTool,
};
pub use standard::{
    BinarySource, BinarySpec, DetectedStandard, DetectionConfidence, GlobDialect,
    InvocationTemplate, Marker, MarkerConfidence, MarkerContent, MembershipModel, MonorepoLayer,
    MonorepoStandard, MonorepoStandardSpec, NestingPolicy, PackageProvenance, ResolvedBinary, Role,
    RootMembership, Token, WorkspaceMultiplicity, WrapperScript,
};
pub use test_runner_usage::{TestRunnerSource, TestRunnerUsage, detect_test_runners_for_dir};
pub use types::{
    ExternalDependency, ExternalDependencyFamily, ExternalDependencyFilter, Package,
    PackageEcosystem, PackageNameSource, RepoInfo, detect_repo, detect_repo_structure,
    detect_repo_structure_or_root_package, detect_repo_with_inventory, detect_repo_with_request,
    detect_repo_with_request_or_root_package,
};

pub use crate::package::{DependencyEntry, DependencyKind};
