//! Cargo targets from captured declarations and conventional roots, and the
//! literal module tree under each target root.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;

use tree_hugger::{RustPathAttribute, rust_identifier_key};

use super::Edition;
use super::manifest::{Build, PackageDecl, TargetDecl, TargetDecls};
use super::paths::{child, file_name, join, parent};
use super::shape::{Doc, Got};
use crate::report::{Analysis, Entry, GitPath, Limit, LimitCode, Side, TargetKind, TestTarget};
use crate::documentation::opens_closed_envelope;
use crate::side::{
    Findings, MAX_ANALYZED_FILE_BYTES, ModuleDecl, ReadError, ReadOutcome, Snapshot, TargetUncertainty, is_markdown_path,
};

/// One established target identity and its captured root.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Target {
    pub kind: TargetKind,
    pub name: String,
    pub root: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct PackageTargets {
    pub targets: Vec<Target>,
    pub build_script: Option<Vec<u8>>,
    /// Captured roots whose target identity could not be established.
    pub uncertain_roots: BTreeSet<Vec<u8>>,
    /// Suppressed targets can also hide test identities in their modules.
    pub uncertain_targets: TargetUncertainty,
}

/// Where each kind's conventional roots live.
fn convention(kind: TargetKind) -> &'static str {
    match kind {
        TargetKind::Lib | TargetKind::Bin => "src/bin",
        TargetKind::Example => "examples",
        TargetKind::Test => "tests",
        TargetKind::Bench => "benches",
    }
}

pub(super) struct Discovery<'a> {
    pub doc: Doc<'a>,
    pub dir: &'a [u8],
    /// Regular files on this side.
    pub files: &'a BTreeSet<Vec<u8>>,
    pub package_name: Option<&'a str>,
    pub edition: Edition,
}

impl Discovery<'_> {
    fn exists(&self, relative: &str) -> Option<Vec<u8>> {
        let path = join(self.dir, relative)?;
        self.files.contains(&path).then_some(path)
    }

    /// `dir/<sub>/<name>.rs` and `dir/<sub>/<name>/main.rs` files.
    fn conventional(&self, sub: &str) -> Vec<(String, Vec<u8>)> {
        let Some(prefix) = join(self.dir, sub) else { return Vec::new() };
        let mut prefix = prefix;
        prefix.push(b'/');
        let mut out = Vec::new();
        for path in self.files.range(prefix.clone()..).take_while(|path| path.starts_with(&prefix)) {
            let rest = &path[prefix.len()..];
            let name = match rest.iter().position(|byte| *byte == b'/') {
                None => rest.strip_suffix(b".rs"),
                Some(slash) if &rest[slash..] == b"/main.rs" => Some(&rest[..slash]),
                Some(_) => None,
            };
            if let Some(name) = name.and_then(|name| std::str::from_utf8(name).ok())
                && !name.is_empty()
            {
                out.push((name.to_owned(), path.clone()));
            }
        }
        out
    }

    pub(super) fn discover(&self, package: &PackageDecl, decls: &TargetDecls, findings: &mut Findings) -> PackageTargets {
        let doc = self.doc;
        let unknown = |findings: &mut Findings, at: Option<&std::ops::Range<usize>>| {
            findings.limit(doc.limit(LimitCode::TargetUnknown, at));
        };
        let lib_name = self.package_name.map(|name| name.replace('-', "_"));
        let mut result = PackageTargets::default();

        for kind in [TargetKind::Lib, TargetKind::Bin, TargetKind::Example, TargetKind::Test, TargetKind::Bench] {
            let explicit = decls.of_kind(kind);
            let auto = match package.auto.for_kind(kind) {
                Got::Valid(flag) => Some(*flag),
                Got::Invalid => None,
                Got::Absent if kind == TargetKind::Lib || explicit.is_empty() => Some(true),
                Got::Absent => match self.edition {
                    Edition::E2015 => Some(false),
                    Edition::E2018 | Edition::E2021 | Edition::E2024 => Some(true),
                    Edition::Unknown => None,
                },
            };
            let mut unread_declarations = decls.kind_invalid(kind);
            if unread_declarations {
                result.uncertain_targets.kinds.insert(kind);
            }
            if unread_declarations || auto.is_none() {
                unknown(findings, None);
            }

            let mut names = BTreeMap::<String, usize>::new();
            let explicit: Vec<_> = explicit.into_iter().map(|decl| {
                let name = match (&decl.name, kind) {
                    (Got::Valid(text), _) => Some(text.value.clone()),
                    (Got::Absent, TargetKind::Lib) => lib_name.clone(),
                    _ => None,
                };
                if let Some(name) = &name {
                    *names.entry(name.clone()).or_default() += 1;
                }
                let roots = self.explicit_roots(kind, decl, name.as_deref());
                (decl, name, roots)
            }).collect();

            let mut declared = Vec::new();
            let mut unresolved_names = BTreeSet::new();
            let mut unresolved_roots = BTreeSet::new();
            for (decl, name, roots) in explicit {
                if let (Some(name), [root]) = (&name, roots.as_slice())
                    && names[name] == 1 && self.files.contains(root)
                {
                    declared.push(Target { kind, name: name.clone(), root: root.clone() });
                } else {
                    unknown(findings, decl.at.as_ref());
                    unread_declarations |= name.is_none() && roots.is_empty();
                    if name.is_none() {
                        result.uncertain_targets.kinds.insert(kind);
                    }
                    unresolved_names.extend(name);
                    unresolved_roots.extend(roots);
                }
            }
            result.uncertain_targets.names.extend(
                unresolved_names.iter().cloned().map(|name| TestTarget { kind, name }),
            );
            result.uncertain_roots.extend(unresolved_roots.iter().filter(|root| self.files.contains(*root)).cloned());

            if auto == Some(false) {
                result.targets.extend(declared);
                continue;
            }

            let package_default = match kind {
                TargetKind::Lib => Some(("src/lib.rs", lib_name.as_deref())),
                TargetKind::Bin => Some(("src/main.rs", self.package_name)),
                _ => None,
            };
            let mut conventional = if kind == TargetKind::Lib { Vec::new() } else { self.conventional(convention(kind)) };
            if let Some((relative, name)) = package_default
                && let Some(root) = self.exists(relative)
            {
                if kind == TargetKind::Lib && decls.lib.is_present() {
                    if declared.is_empty() {
                        result.uncertain_roots.insert(root);
                    }
                } else if let Some(name) = name {
                    conventional.push((name.to_owned(), root));
                } else {
                    unknown(findings, None);
                    result.uncertain_roots.insert(root);
                    result.uncertain_targets.kinds.insert(kind);
                }
            }

            let mut discovered = BTreeMap::<String, Vec<Vec<u8>>>::new();
            for (name, root) in conventional {
                if declared.iter().any(|target| target.name == name || target.root == root) {
                    continue;
                }
                if auto.is_none() || unread_declarations || unresolved_names.contains(&name) || unresolved_roots.contains(&root) {
                    result.uncertain_roots.insert(root);
                    result.uncertain_targets.names.insert(TestTarget { kind, name });
                } else {
                    discovered.entry(name).or_default().push(root);
                }
            }
            for (name, mut roots) in discovered {
                if roots.len() == 1 {
                    let root = roots.pop().expect("the sole conventional root");
                    result.targets.push(Target { kind, name, root });
                } else {
                    // Cargo requires a unique target name within each kind.
                    unknown(findings, None);
                    result.uncertain_roots.extend(roots);
                    result.uncertain_targets.names.insert(TestTarget { kind, name });
                }
            }
            result.targets.extend(declared);
        }
        result.targets.sort();

        result.build_script = match &package.build {
            Got::Valid(Build::Path(text)) => join(self.dir, &text.value),
            Got::Valid(Build::Enabled) => Some(child(self.dir, b"build.rs")),
            Got::Absent => self.exists("build.rs"),
            Got::Valid(Build::Disabled) | Got::Invalid => None,
        };
        result
    }

    /// Known paths still reserve a root when the target name is unreadable.
    /// A written path also reserves its name when its root is outside capture.
    fn explicit_roots(&self, kind: TargetKind, decl: &TargetDecl, name: Option<&str>) -> Vec<Vec<u8>> {
        match &decl.path {
            Got::Valid(text) => join(self.dir, &text.value).into_iter().collect(),
            Got::Invalid => Vec::new(),
            Got::Absent if kind == TargetKind::Lib => self.exists("src/lib.rs").into_iter().collect(),
            Got::Absent => {
                let Some(name) = name else { return Vec::new() };
                let mut candidates = vec![
                    format!("{}/{name}.rs", convention(kind)),
                    format!("{}/{name}/main.rs", convention(kind)),
                ];
                if kind == TargetKind::Bin && self.package_name == Some(name) {
                    candidates.push("src/main.rs".to_owned());
                }
                candidates.iter().filter_map(|candidate| self.exists(candidate)).collect()
            }
        }
    }
}

/// Every file reached from one captured Rust root.
#[derive(Debug, Default)]
pub(super) struct ModuleMap {
    pub files: BTreeMap<Vec<u8>, BTreeSet<ModuleRoute>>,
    /// A branch of this root's module tree could not be established.
    pub incomplete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ModuleRoute {
    pub module_path: Vec<String>,
    pub conditional: bool,
    pub test_only: bool,
}

#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
struct Visit {
    file: Vec<u8>,
    route: ModuleRoute,
    mod_rs: bool,
    ancestry: Rc<BTreeSet<Vec<u8>>>,
}

pub(super) fn walk(
    side: Side,
    snapshot: &dyn Snapshot,
    root: &[u8],
    failed: &BTreeSet<&[u8]>,
    declarations: &dyn Fn(&[u8]) -> Option<Vec<ModuleDecl>>,
    findings: &mut Findings,
) -> ModuleMap {
    let exists = |path: &[u8]| {
        if failed.contains(path) {
            return Err(());
        }
        Ok(matches!(snapshot.entries().get(path), Some(Entry::Blob { .. })))
    };
    let limit = |code: LimitCode, path: &[u8]| {
        Limit::new(code, Analysis::Cargo).side(side).path(GitPath::from(path))
    };
    let mut map = ModuleMap::default();
    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::from([Visit {
        file: root.to_vec(),
        route: ModuleRoute { module_path: Vec::new(), conditional: false, test_only: false },
        mod_rs: true,
        ancestry: Rc::new(BTreeSet::from([root.to_vec()])),
    }]);
    while let Some(visit) = queue.pop_front() {
        // Conditional alternatives can share a file and module name
        // while contributing different roles or child resolutions.
        if !visited.insert(visit.clone()) {
            continue;
        }
        let Visit { file, route, mod_rs, ancestry } = visit;
        map.files.entry(file.clone()).or_default().insert(route.clone());
        let read = snapshot.read(&file, MAX_ANALYZED_FILE_BYTES);
        if is_markdown_path(&file) && opens_with_markdown_envelope(snapshot, &file, &read) {
            findings.limit(limit(LimitCode::ModulePathUnknown, &file));
            map.incomplete = true;
            continue;
        }
        let bytes = match read {
            Ok(ReadOutcome::Bytes(bytes)) => bytes,
            Ok(ReadOutcome::TooLarge) => {
                findings.limit(limit(LimitCode::AnalysisLimitReached, &file));
                map.incomplete = true;
                continue;
            }
            Ok(ReadOutcome::Absent) => {
                findings.limit(limit(LimitCode::ModulePathUnknown, &file));
                map.incomplete = true;
                continue;
            }
            Err(error) => {
                findings.read_failed(error, side, &file);
                map.incomplete = true;
                continue;
            }
        };
        let Some(decls) = declarations(&bytes) else {
            findings.limit(limit(LimitCode::ModulePathUnknown, &file));
            map.incomplete = true;
            continue;
        };
        for decl in decls {
            let name = rust_identifier_key(&decl.name);
            match resolve_module(&file, mod_rs, &decl, &name, &exists) {
                Ok(None) => {}
                Ok(Some((next_file, next_mod_rs))) if !ancestry.contains(&next_file) => {
                    let mut next_ancestry = ancestry.as_ref().clone();
                    next_ancestry.insert(next_file.clone());
                    let mut module_path = route.module_path.clone();
                    module_path.extend(decl.inline_ancestry.iter().map(|ancestor| rust_identifier_key(&ancestor.name).into_owned()));
                    module_path.push(name.into_owned());
                    queue.push_back(Visit {
                        file: next_file,
                        route: ModuleRoute {
                            module_path,
                            conditional: route.conditional || decl.conditional,
                            test_only: route.test_only || decl.test_only,
                        },
                        mod_rs: next_mod_rs,
                        ancestry: Rc::new(next_ancestry),
                    });
                }
                // A repeated file cuts only its own branch. A sibling route
                // can still use the same captured file.
                _ => {
                    findings.limit(limit(LimitCode::ModulePathUnknown, &file));
                    map.incomplete = true;
                }
            }
        }
    }
    map
}

/// Whether the Markdown document at `path` opens with a frontmatter
/// envelope closed within the header window
/// ([`crate::side::MAX_DOCUMENT_HEADER_BYTES`]), which no Rust source can,
/// so a code example quoted inside it never establishes a module route. A
/// closer past the window is not recognized, and the route follows `read`. The header decides wherever the full
/// `read` was unavailable (past a size bound, worktree bytes Git does not
/// have, or a stored object that cannot be read), so every mode reaches the
/// same decision; a failed read stays a failure when the header cannot
/// decide either.
fn opens_with_markdown_envelope(snapshot: &dyn Snapshot, path: &[u8], read: &Result<ReadOutcome, ReadError>) -> bool {
    match read {
        Ok(ReadOutcome::Bytes(bytes)) => opens_closed_envelope(bytes, true),
        Ok(ReadOutcome::Absent) => false,
        Ok(ReadOutcome::TooLarge) | Err(_) => {
            matches!(snapshot.read_header(path), Ok(Some(header)) if opens_closed_envelope(&header.bytes, header.complete))
        }
    }
}

/// A flat conventional file defers its own name until the first conventional
/// inline ancestor or a conventional child. A literal override applies to the
/// directory before that deferred component and consumes it.
fn resolve_module(
    file: &[u8],
    mod_rs: bool,
    decl: &ModuleDecl,
    name: &str,
    exists: &impl Fn(&[u8]) -> Result<bool, ()>,
) -> Result<Option<(Vec<u8>, bool)>, ()> {
    let mut directory = parent(file).to_vec();
    let filename = file_name(file);
    let mut relative = (!mod_rs).then(|| filename.strip_suffix(b".rs").unwrap_or(filename));
    for ancestor in &decl.inline_ancestry {
        match &ancestor.path {
            RustPathAttribute::Literal(path) => {
                directory = join(&directory, path).ok_or(())?;
                relative = None;
            }
            RustPathAttribute::Absent => {
                if let Some(component) = relative.take() {
                    directory = child(&directory, component);
                }
                let name = rust_identifier_key(&ancestor.name);
                directory = child(&directory, name.as_bytes());
            }
            RustPathAttribute::Unsupported => return Err(()),
        }
    }
    match &decl.path {
        RustPathAttribute::Literal(path) => {
            // An explicitly loaded file takes its parent directory as its
            // base even when its name is not mod.rs.
            let path = join(&directory, path).ok_or(())?;
            if exists(&path)? { Ok(Some((path, true))) } else { Err(()) }
        }
        RustPathAttribute::Absent => {
            if let Some(component) = relative {
                directory = child(&directory, component);
            }
            let flat = child(&directory, format!("{name}.rs").as_bytes());
            let nested = child(&child(&directory, name.as_bytes()), b"mod.rs");
            match (exists(&flat)?, exists(&nested)?) {
                (true, true) => Err(()),
                (true, false) => Ok(Some((flat, false))),
                (false, true) => Ok(Some((nested, true))),
                // A missing conventional module is a compile error, so
                // there is no captured file to place.
                (false, false) => Ok(None),
            }
        }
        RustPathAttribute::Unsupported => Err(()),
    }
}
