//! `Cargo.lock` partial evidence (ruling R1).
//!
//! `Cargo.lock` records packages, not workspace paths, and local non-members
//! are source-less too, so exact membership cannot be recovered. A member
//! counts as present when a source-less entry has its name and resolved
//! manifest version. The result is `members_present` or `members_missing`,
//! never `match` or `mismatch`, and it never upgrades provenance.

use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;

use biscuit_file::toml_crate;

use super::super::cargo::{cargo_package_name, cargo_package_version_with_root};
use super::super::detection::ManifestStore;
use super::super::manifest_index::{CargoLockDocument, CargoLockVersions, LockField, LockVersion};
use super::super::seed::PackageSeed;
use super::super::standard::MonorepoLayer;
use super::{LockfileObservation, LockfileReason, LockfileStatus, Outcome, ParsedLockfile, membership};

/// One `Cargo.lock` parse, shared by dependency-version enrichment and
/// corroboration so the file is read and parsed once per request.
pub(crate) struct CargoLock {
    /// The lenient version index dependency enrichment has always used.
    pub(crate) versions: CargoLockVersions,
    /// The strict corroboration view; `Err` is parse-failure detail.
    pub(crate) membership: Result<Rc<ParsedLockfile>, String>,
}

impl CargoLock {
    /// Parse `Cargo.lock` content.
    ///
    /// ## Errors
    ///
    /// Only invalid TOML. A document the version index accepts can still carry
    /// a corroboration failure in [`CargoLock::membership`].
    pub(crate) fn parse(content: &str) -> Result<Self, String> {
        let document = Self::parse_document(content).map_err(|error| error.to_string())?;
        Ok(Self {
            membership: membership(&document).map(Rc::new),
            versions: CargoLockVersions::from_document(&document),
        })
    }
}

impl CargoLock {
    /// The typed document both [`CargoLock::parse`] and
    /// [`parse_cargo_lock_dependencies`] read.
    fn parse_document(content: &str) -> Result<CargoLockDocument, toml_crate::de::Error> {
        toml_crate::from_str(content)
    }
}

/// One `Cargo.lock` package record's identity. Two records can share a name
/// (two versions, or a registry and a Git copy), never all three fields.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CargoLockPackageId {
    pub name: String,
    pub version: String,
    /// `None` for a record with no `source`: a workspace member or another
    /// local path package.
    pub source: Option<String>,
}

/// One entry of a record's `dependencies` list, as Cargo spells it: `name`,
/// `name version`, or `name version (source)`, with only as much as Cargo
/// needed to make the reference unique.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CargoLockDependencyRef {
    pub name: String,
    pub version: Option<String>,
    pub source: Option<String>,
}

/// Where in a `Cargo.lock` a record or error is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CargoLockLocation {
    /// The TOML key path (`package[2].dependencies[0]`); empty for the
    /// document itself.
    pub key: String,
    /// One-based line and column, when known; for an entry's field, the
    /// entry's own position.
    pub line: Option<usize>,
    pub column: Option<usize>,
}

/// One package record and the records it depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoLockRecord {
    pub id: CargoLockPackageId,
    /// In lockfile order; an omitted list is empty.
    pub dependencies: Vec<CargoLockDependencyRef>,
    pub location: CargoLockLocation,
}

/// The strict dependency projection of one `Cargo.lock`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoLockDependencies {
    /// Sorted by [`CargoLockPackageId`]; each identity once.
    pub records: Vec<CargoLockRecord>,
}

impl CargoLockDependencies {
    pub fn record(&self, id: &CargoLockPackageId) -> Option<&CargoLockRecord> {
        self.records
            .binary_search_by(|record| record.id.cmp(id))
            .ok()
            .map(|index| &self.records[index])
    }

    /// The one record `reference` names, or `None` when no record or more
    /// than one matches what it spells.
    pub fn resolve(&self, reference: &CargoLockDependencyRef) -> Option<&CargoLockPackageId> {
        let mut matches = self.records.iter().map(|record| &record.id).filter(|id| {
            id.name == reference.name
                && reference.version.as_ref().is_none_or(|version| *version == id.version)
                && reference.source.as_ref().is_none_or(|source| Some(source) == id.source.as_ref())
        });
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }
}

/// Why a `Cargo.lock` has no strict dependency projection. Every variant
/// names the file and where in it the problem is.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CargoLockError {
    /// The bytes are not UTF-8; `offset` is the first invalid byte.
    #[error("{}: not UTF-8 at byte {offset}", path.display())]
    InvalidUtf8 { path: std::path::PathBuf, offset: usize },
    /// Not a TOML document: a syntax error, a duplicate key, or text after
    /// the last valid value.
    #[error("{}{}: {message}", path.display(), line_suffix(location))]
    Syntax {
        path: std::path::PathBuf,
        location: CargoLockLocation,
        message: String,
    },
    /// A consumed key holds the wrong kind of value.
    #[error("{}{}: `{}` must be {expected}, found {found}", path.display(), line_suffix(location), location.key)]
    WrongType {
        path: std::path::PathBuf,
        location: CargoLockLocation,
        expected: &'static str,
        found: &'static str,
    },
    /// A package record lacks `name` or `version`.
    #[error("{}{}: `{}` is missing", path.display(), line_suffix(location), location.key)]
    MissingField {
        path: std::path::PathBuf,
        location: CargoLockLocation,
    },
    /// A dependency string is not `name`, `name version` or
    /// `name version (source)`.
    #[error("{}{}: `{}` is not a dependency reference: {spelling:?}", path.display(), line_suffix(location), location.key)]
    MalformedDependency {
        path: std::path::PathBuf,
        location: CargoLockLocation,
        spelling: String,
    },
    /// Two records share a name, version and source.
    #[error("{}{}: package {} {} is recorded twice", path.display(), line_suffix(location), id.name, id.version)]
    DuplicateRecord {
        path: std::path::PathBuf,
        location: CargoLockLocation,
        id: Box<CargoLockPackageId>,
    },
}

fn line_suffix(location: &CargoLockLocation) -> String {
    match (location.line, location.column) {
        (Some(line), Some(column)) => format!(":{line}:{column}"),
        (Some(line), None) => format!(":{line}"),
        _ => String::new(),
    }
}

/// Parses `bytes` (the `Cargo.lock` at `path`, which only labels errors)
/// into its package records and their dependency references.
///
/// This is the strict view: the same document the lenient version index
/// reads, but any consumed value of the wrong shape is an error rather than
/// a skipped entry. An omitted `package` array has no records, an omitted
/// `source` is a local package record, and an omitted `dependencies` list
/// is empty. The lockfile format version is not checked; every format
/// spells dependencies in the forms [`CargoLockDependencyRef`] accepts.
///
/// ## Errors
///
/// [`CargoLockError`], located by key path and, where the parser reports
/// one, line and column.
pub fn parse_cargo_lock_dependencies(
    path: &std::path::Path,
    bytes: &[u8],
) -> Result<CargoLockDependencies, CargoLockError> {
    let path_buf = path.to_path_buf();
    let content = std::str::from_utf8(bytes).map_err(|error| CargoLockError::InvalidUtf8 {
        path: path_buf.clone(),
        offset: error.valid_up_to(),
    })?;
    let located = |key: String, span: Option<&std::ops::Range<usize>>| {
        let (line, column) = match span {
            Some(span) => {
                let (line, column) = line_column(content, span.start);
                (Some(line), Some(column))
            }
            None => (None, None),
        };
        CargoLockLocation { key, line, column }
    };
    let document = CargoLock::parse_document(content).map_err(|error| CargoLockError::Syntax {
        path: path_buf.clone(),
        location: located(String::new(), error.span().as_ref()),
        message: error.message().to_owned(),
    })?;
    let packages = &document.package;
    if let Some(found) = packages.wrong_type {
        return Err(CargoLockError::WrongType {
            path: path_buf,
            location: located("package".to_owned(), None),
            expected: "an array of tables",
            found,
        });
    }
    if let Some((index, found, span)) = packages.skipped_at.first() {
        return Err(CargoLockError::WrongType {
            path: path_buf,
            location: located(format!("package[{index}]"), span.as_ref()),
            expected: "a table",
            found,
        });
    }
    let mut records: Vec<CargoLockRecord> = Vec::with_capacity(packages.entries.len());
    for entry in &packages.entries {
        let at = |field: &str| located(format!("package[{}]{field}", entry.index), entry.span.as_ref());
        let required = |value: &LockField<String>, field: &str| match value {
            LockField::Present(value) => Ok(value.clone()),
            LockField::Absent => Err(CargoLockError::MissingField {
                path: path_buf.clone(),
                location: at(&format!(".{field}")),
            }),
            LockField::WrongType(found) => Err(CargoLockError::WrongType {
                path: path_buf.clone(),
                location: at(&format!(".{field}")),
                expected: "a string",
                found,
            }),
        };
        let name = required(&entry.name, "name")?;
        let version = required(&entry.version, "version")?;
        let source = match &entry.source {
            LockField::Absent => None,
            LockField::Present(source) => Some(source.clone()),
            LockField::WrongType(found) => {
                return Err(CargoLockError::WrongType {
                    path: path_buf,
                    location: at(".source"),
                    expected: "a string",
                    found,
                });
            }
        };
        let dependencies = match &entry.dependencies {
            LockField::Absent => Vec::new(),
            LockField::WrongType(found) => {
                return Err(CargoLockError::WrongType {
                    path: path_buf,
                    location: at(".dependencies"),
                    expected: "an array of strings",
                    found,
                });
            }
            LockField::Present(items) => {
                let mut references = Vec::with_capacity(items.len());
                for (position, item) in items.iter().enumerate() {
                    let key = format!(".dependencies[{position}]");
                    let spelling = match item {
                        LockField::Present(spelling) => spelling,
                        LockField::WrongType(found) => {
                            return Err(CargoLockError::WrongType {
                                path: path_buf,
                                location: at(&key),
                                expected: "a string",
                                found,
                            });
                        }
                        LockField::Absent => unreachable!("an array element is never absent"),
                    };
                    references.push(dependency_ref(spelling).ok_or_else(|| CargoLockError::MalformedDependency {
                        path: path_buf.clone(),
                        location: at(&key),
                        spelling: spelling.clone(),
                    })?);
                }
                references
            }
        };
        records.push(CargoLockRecord {
            id: CargoLockPackageId { name, version, source },
            dependencies,
            location: at(""),
        });
    }
    records.sort_by(|left, right| left.id.cmp(&right.id));
    if let Some(pair) = records.windows(2).find(|pair| pair[0].id == pair[1].id) {
        return Err(CargoLockError::DuplicateRecord {
            path: path_buf,
            location: pair[1].location.clone(),
            id: Box::new(pair[1].id.clone()),
        });
    }
    Ok(CargoLockDependencies { records })
}

/// `name`, `name version`, or `name version (source)`.
fn dependency_ref(spelling: &str) -> Option<CargoLockDependencyRef> {
    let (name, rest) = match spelling.split_once(' ') {
        Some((name, rest)) => (name, Some(rest)),
        None => (spelling, None),
    };
    if name.is_empty() {
        return None;
    }
    let (version, source) = match rest {
        None => (None, None),
        Some(rest) => match rest.split_once(' ') {
            None => (Some(rest), None),
            Some((version, source)) => {
                let source = source.strip_prefix('(')?.strip_suffix(')')?;
                (Some(version), Some(source))
            }
        },
    };
    if version.is_some_and(str::is_empty) || source.is_some_and(str::is_empty) {
        return None;
    }
    Some(CargoLockDependencyRef {
        name: name.to_owned(),
        version: version.map(str::to_owned),
        source: source.map(str::to_owned),
    })
}

/// One-based line and column (in characters) of byte `offset`.
fn line_column(content: &str, offset: usize) -> (usize, usize) {
    let before = &content[..offset.min(content.len())];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |tail| tail.chars().count()) + 1;
    (line, column)
}

/// The corroboration view of a `Cargo.lock`: its source-less entries.
///
/// v3 and v4 carry `version`; a lockfile without it is v2 unless a
/// `[metadata]` table marks it as v1, which is unsupported.
fn membership(document: &CargoLockDocument) -> Outcome {
    match document.version {
        LockVersion::Integer(3 | 4) => {}
        LockVersion::Integer(_) => return Ok(ParsedLockfile::UnsupportedVersion),
        LockVersion::Other => return Err("Cargo.lock version is not an integer".to_owned()),
        LockVersion::Absent if document.metadata.is_some() => {
            return Ok(ParsedLockfile::UnsupportedVersion);
        }
        LockVersion::Absent => {}
    }
    let packages = &document.package;
    // Cargo writes an entry for every workspace member, so a lockfile without
    // one proves nothing, whereas the version index reads it as empty.
    if !packages.is_array {
        return Err("Cargo.lock has no [[package]] array".to_owned());
    }
    if packages.skipped > 0 {
        return Err("a Cargo.lock package entry is not a table".to_owned());
    }
    let mut sourceless = Vec::new();
    for entry in &packages.entries {
        let (Some(name), Some(version)) = (entry.name.lenient(), entry.version.lenient()) else {
            return Err("a Cargo.lock package entry has no string name or version".to_owned());
        };
        if entry.source.is_absent() {
            sourceless.push((name.clone(), version.clone()));
        }
    }
    Ok(ParsedLockfile::CargoPackages(sourceless))
}

/// Check every non-root, non-excluded manifest member against the
/// source-less entries.
pub(super) fn compare(
    sourceless: &[(String, String)],
    layer: &MonorepoLayer,
    owned: Option<&[PackageSeed]>,
    store: &ManifestStore,
    paths: Vec<String>,
) -> LockfileObservation {
    let Some(owned) = owned else {
        return LockfileObservation::unverifiable(
            paths,
            LockfileReason::IncompleteManifestDiscovery,
        );
    };
    let locked: HashSet<(&str, &str)> = sourceless
        .iter()
        .map(|(name, version)| (name.as_str(), version.as_str()))
        .collect();
    let mut missing = BTreeSet::new();
    // `[workspace].exclude` directories are catalogued but are not members,
    // so Cargo never locks them as members. A directory matched by both
    // `members` and `exclude` has one seed of each here (they merge later), and
    // exclusion wins.
    let excluded: HashSet<&std::path::Path> = owned
        .iter()
        .filter(|seed| seed.is_excluded)
        .map(|seed| seed.path.as_path())
        .collect();
    for seed in owned
        .iter()
        .filter(|seed| !excluded.contains(seed.path.as_path()))
    {
        let member = match membership::manifest_member(&layer.root, &seed.path) {
            Ok(member) => member,
            Err(reason) => return LockfileObservation::unverifiable(paths, reason),
        };
        if member.is_empty() {
            continue;
        }
        let Some((name, version)) = resolved_identity(seed, layer, store) else {
            return LockfileObservation::unverifiable(
                paths,
                LockfileReason::IncompleteManifestDiscovery,
            );
        };
        if !locked.contains(&(name.as_str(), version.as_str())) {
            missing.insert(member);
        }
    }
    let status = if missing.is_empty() {
        LockfileStatus::MembersPresent
    } else {
        LockfileStatus::MembersMissing
    };
    LockfileObservation {
        missing: missing.into_iter().collect(),
        ..LockfileObservation::new(status, paths, Some(LockfileReason::SubsetOnly))
    }
}

/// A member's `(name, version)` as `Cargo.lock` records it, with workspace
/// version inheritance resolved and Cargo's `0.0.0` default for an omitted
/// version. `None` when the manifest cannot be read or parsed or the identity
/// cannot be resolved: the manifest-side set is then incomplete.
fn resolved_identity(
    seed: &PackageSeed,
    layer: &MonorepoLayer,
    store: &ManifestStore,
) -> Option<(String, String)> {
    let manifest = seed.path.join("Cargo.toml");
    let parsed = store.cargo(&manifest)?;
    let name = cargo_package_name(&parsed)?;
    let declares_version = parsed
        .get("package")
        .and_then(|package| package.get("version"))
        .is_some();
    if !declares_version {
        return Some((name, "0.0.0".to_owned()));
    }
    let root_manifest = layer.root.join("Cargo.toml");
    let root_parsed = store.cargo(&root_manifest);
    let (version, _, _) = cargo_package_version_with_root(
        &parsed,
        &manifest,
        &layer.root,
        &root_manifest,
        root_parsed.as_deref(),
    )?;
    Some((name, version))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packages(entries: &[(&str, &str)]) -> Option<ParsedLockfile> {
        Some(ParsedLockfile::CargoPackages(
            entries
                .iter()
                .map(|(name, version)| ((*name).to_owned(), (*version).to_owned()))
                .collect(),
        ))
    }

    fn membership_of(content: &str) -> Result<ParsedLockfile, String> {
        let lock = CargoLock::parse(content)?;
        lock.membership.map(|parsed| (*parsed).clone())
    }

    /// Every shipped `Cargo.lock` fixture, with the parse the accepted-version
    /// matrix specifies. `None` is `parse_failed`.
    #[test]
    fn every_shipped_cargo_fixture_parses_as_the_matrix_specifies() {
        let workspace = [
            ("alpha", "0.3.0"),
            ("fixture-root", "0.1.0"),
            ("hidden-tool", "0.1.0"),
            ("itoa", "0.1.0"),
            ("local-lib", "0.1.0"),
        ];
        let cases: [(&str, &str, Option<ParsedLockfile>); 8] = [
            (
                "cargo-1.98.1/workspace",
                include_str!("../../../../tests/fixtures/lockfiles/cargo-1.98.1/workspace/Cargo.lock"),
                packages(&workspace),
            ),
            (
                "cargo-1.77.2/workspace-v3",
                include_str!("../../../../tests/fixtures/lockfiles/cargo-1.77.2/workspace-v3/Cargo.lock"),
                packages(&workspace),
            ),
            (
                "cargo-1.52.0/workspace-v2",
                include_str!("../../../../tests/fixtures/lockfiles/cargo-1.52.0/workspace-v2/Cargo.lock"),
                packages(&workspace),
            ),
            (
                "cargo-1.98.1/workspace-edited-stale-extra",
                include_str!("../../../../tests/fixtures/lockfiles/cargo-1.98.1/workspace-edited-stale-extra/Cargo.lock"),
                packages(&[
                    ("alpha", "0.3.0"),
                    ("fixture-root", "0.1.0"),
                    ("gamma", "0.1.0"),
                    ("hidden-tool", "0.1.0"),
                    ("itoa", "0.1.0"),
                    ("local-lib", "0.1.0"),
                ]),
            ),
            (
                "cargo-1.98.1/workspace-edited-missing",
                include_str!("../../../../tests/fixtures/lockfiles/cargo-1.98.1/workspace-edited-missing/Cargo.lock"),
                packages(&[
                    ("alpha", "0.3.0"),
                    ("fixture-root", "0.1.0"),
                    ("hidden-tool", "0.1.0"),
                    ("local-lib", "0.1.0"),
                ]),
            ),
            (
                "cargo-1.98.1/workspace-edited-malformed-trailing",
                include_str!("../../../../tests/fixtures/lockfiles/cargo-1.98.1/workspace-edited-malformed-trailing/Cargo.lock"),
                None,
            ),
            (
                "cargo-1.98.1/workspace-edited-unknown-version",
                include_str!("../../../../tests/fixtures/lockfiles/cargo-1.98.1/workspace-edited-unknown-version/Cargo.lock"),
                Some(ParsedLockfile::UnsupportedVersion),
            ),
            (
                "cargo-1.98.1/workspace-edited-missing-required-field",
                include_str!("../../../../tests/fixtures/lockfiles/cargo-1.98.1/workspace-edited-missing-required-field/Cargo.lock"),
                None,
            ),
        ];
        for (fixture, content, expected) in cases {
            let parsed = membership_of(content).ok().map(|parsed| match parsed {
                ParsedLockfile::CargoPackages(mut entries) => {
                    entries.sort();
                    ParsedLockfile::CargoPackages(entries)
                }
                other => other,
            });
            assert_eq!(parsed, expected, "{fixture}");
        }
    }

    #[test]
    fn a_registry_entry_sharing_a_member_name_is_not_source_less() {
        let content = include_str!(
            "../../../../tests/fixtures/lockfiles/cargo-1.98.1/workspace-edited-missing/Cargo.lock"
        );
        let lock = CargoLock::parse(content).expect("valid TOML");
        let ParsedLockfile::CargoPackages(entries) = &*lock.membership.expect("accepted") else {
            panic!("an accepted lockfile yields packages");
        };
        assert!(entries.iter().all(|(name, _)| name != "itoa"), "{entries:?}");
        // The version index still resolves the registry crate.
        assert_eq!(lock.versions.resolve("itoa"), Some("1.0.18".to_owned()));
    }

    #[test]
    fn classifies_versions_by_number_and_signature() {
        let body = "[[package]]\nname = \"a\"\nversion = \"0.1.0\"\n";
        for (header, expected) in [
            ("version = 3\n", packages(&[("a", "0.1.0")])),
            ("version = 4\n", packages(&[("a", "0.1.0")])),
            ("", packages(&[("a", "0.1.0")])),
            ("version = 5\n", Some(ParsedLockfile::UnsupportedVersion)),
            ("version = 1\n", Some(ParsedLockfile::UnsupportedVersion)),
            ("version = \"4\"\n", None),
        ] {
            assert_eq!(membership_of(&format!("{header}{body}")).ok(), expected, "{header:?}");
        }
        // v1: no `version` key and a `[metadata]` checksum table.
        let v1 = format!("{body}\n[metadata]\n\"checksum a 0.1.0\" = \"abc\"\n");
        assert_eq!(membership_of(&v1), Ok(ParsedLockfile::UnsupportedVersion));
    }

    #[test]
    fn rejects_accepted_lockfiles_without_complete_package_records() {
        for (label, content) in [
            ("no package array", "version = 4\n"),
            ("package is a table", "version = 4\n[package]\nname = \"a\"\nversion = \"0.1.0\"\n"),
            ("entry without a name", "version = 4\n[[package]]\nversion = \"0.1.0\"\n"),
            ("entry without a version", "version = 4\n[[package]]\nname = \"a\"\n"),
            ("non-table entry", "version = 4\npackage = [\"a\"]\n"),
            ("integer name", "version = 4\npackage = [{ name = 1, version = \"0.1.0\" }]\n"),
        ] {
            let lock = CargoLock::parse(content).expect("valid TOML");
            assert!(lock.membership.is_err(), "{label}");
        }
        assert!(CargoLock::parse("[[package]\n").is_err());
    }

    /// The shared parse keeps `CargoLockVersions::resolve` byte for byte:
    /// the version index built from the corroboration document equals the
    /// generic `toml::Value` reference on every shipped fixture and on the
    /// workspace's own lockfile.
    #[test]
    fn version_index_is_unchanged_by_the_shared_parse() {
        for content in [
            include_str!("../../../../tests/fixtures/lockfiles/cargo-1.98.1/workspace/Cargo.lock"),
            include_str!("../../../../tests/fixtures/lockfiles/cargo-1.77.2/workspace-v3/Cargo.lock"),
            include_str!("../../../../tests/fixtures/lockfiles/cargo-1.52.0/workspace-v2/Cargo.lock"),
            include_str!("../../../../tests/fixtures/lockfiles/cargo-1.98.1/workspace-edited-missing-required-field/Cargo.lock"),
            include_str!("../../../../../../Cargo.lock"),
        ] {
            let lock = CargoLock::parse(content).expect("valid TOML");
            let reference = CargoLockVersions::parse_reference(content).expect("valid TOML");
            assert!(lock.versions == reference);
            for name in ["alpha", "itoa", "serde", "sniff", "missing"] {
                assert_eq!(lock.versions.resolve(name), reference.resolve(name), "{name}");
            }
        }
    }
}
