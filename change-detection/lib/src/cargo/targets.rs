//! Cargo targets from captured declarations and conventional roots, and the
//! literal module tree under each target root.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::Edition;
use super::manifest::{Build, PackageDecl, TargetDecl, TargetDecls};
use super::paths::{child, file_name, join, parent};
use super::shape::{Doc, Got};
use crate::report::{Analysis, Entry, GitPath, Limit, LimitCode, Side, TargetKind};
use crate::side::{Findings, MAX_ANALYZED_FILE_BYTES, ModuleDecl, ReadOutcome, Snapshot, TargetModule};

/// One target root. Ambiguous declarations yield one candidate per root.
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
        let mut targets = Vec::new();

        for kind in [TargetKind::Lib, TargetKind::Bin, TargetKind::Example, TargetKind::Test, TargetKind::Bench] {
            if decls.kind_invalid(kind) {
                unknown(findings, None);
            }
            let explicit = decls.of_kind(kind);
            let mut declared: Vec<Target> = Vec::new();
            for decl in &explicit {
                self.explicit(kind, decl, lib_name.as_deref(), &mut declared, findings);
            }
            let auto = match package.auto.for_kind(kind) {
                Got::Valid(flag) => *flag,
                Got::Invalid => true,
                // Edition 2015 turns discovery off for a kind with explicit
                // declarations; later editions keep it on.
                Got::Absent => !(self.edition == Edition::E2015 && !explicit.is_empty() && kind != TargetKind::Lib),
            };
            if auto {
                let discovered: Vec<Target> = match kind {
                    TargetKind::Lib => match (&decls.lib, self.exists("src/lib.rs"), &lib_name) {
                        (Got::Valid(_), _, _) => Vec::new(),
                        (_, Some(root), Some(name)) => vec![Target { kind, name: name.clone(), root }],
                        _ => Vec::new(),
                    },
                    TargetKind::Bin => {
                        let mut found = self.conventional(convention(kind));
                        if let (Some(root), Some(name)) = (self.exists("src/main.rs"), self.package_name) {
                            found.push((name.to_owned(), root));
                        }
                        found.into_iter().map(|(name, root)| Target { kind, name, root }).collect()
                    }
                    _ => self
                        .conventional(convention(kind))
                        .into_iter()
                        .map(|(name, root)| Target { kind, name, root })
                        .collect(),
                };
                for target in discovered {
                    let overridden = declared
                        .iter()
                        .any(|explicit| explicit.name == target.name || explicit.root == target.root);
                    if !overridden {
                        targets.push(target);
                    }
                }
            }
            targets.extend(declared);
        }
        targets.sort();
        targets.dedup();

        let build_script = match &package.build {
            Got::Valid(Build::Path(text)) => join(self.dir, &text.value),
            Got::Valid(Build::Enabled) => Some(child(self.dir, b"build.rs")),
            Got::Absent => self.exists("build.rs"),
            Got::Valid(Build::Disabled) | Got::Invalid => None,
        };
        PackageTargets { targets, build_script }
    }

    fn explicit(&self, kind: TargetKind, decl: &TargetDecl, lib_name: Option<&str>, out: &mut Vec<Target>, findings: &mut Findings) {
        let doc = self.doc;
        let unknown = |findings: &mut Findings| findings.limit(doc.limit(LimitCode::TargetUnknown, decl.at.as_ref()));
        let name = match (&decl.name, kind) {
            (Got::Valid(text), _) => text.value.clone(),
            (Got::Absent, TargetKind::Lib) => match lib_name {
                Some(name) => name.to_owned(),
                None => return unknown(findings),
            },
            _ => return unknown(findings),
        };
        let roots: Vec<Vec<u8>> = match &decl.path {
            Got::Valid(text) => match join(self.dir, &text.value) {
                Some(root) if self.files.contains(&root) => vec![root],
                _ => Vec::new(),
            },
            Got::Invalid => Vec::new(),
            Got::Absent => {
                let mut candidates = match kind {
                    TargetKind::Lib => vec!["src/lib.rs".to_owned()],
                    _ => vec![
                        format!("{}/{name}.rs", convention(kind)),
                        format!("{}/{name}/main.rs", convention(kind)),
                    ],
                };
                if kind == TargetKind::Bin && self.package_name == Some(name.as_str()) {
                    candidates.push("src/main.rs".to_owned());
                }
                candidates.iter().filter_map(|candidate| self.exists(candidate)).collect()
            }
        };
        if roots.is_empty() {
            return unknown(findings);
        }
        out.extend(roots.into_iter().map(|root| Target {
            kind,
            name: name.clone(),
            root,
        }));
    }
}

/// Every file reached from a package's target roots through literal
/// out-of-line module declarations.
#[derive(Debug, Default)]
pub(super) struct ModuleMap {
    pub files: BTreeMap<Vec<u8>, BTreeSet<TargetModule>>,
    /// Targets with a module whose file could not be established; a file
    /// not found in `files` may belong to them at an unknown path.
    pub unknown: BTreeSet<(TargetKind, String)>,
}

pub(super) fn walk(
    side: Side,
    snapshot: &dyn Snapshot,
    targets: &[Target],
    declarations: &dyn Fn(&[u8]) -> Option<Vec<ModuleDecl>>,
    findings: &mut Findings,
) -> ModuleMap {
    let exists = |path: &[u8]| matches!(snapshot.entries().get(path), Some(Entry::Blob { .. }));
    let limit = |code: LimitCode, path: &[u8]| {
        Limit::new(code, Analysis::Cargo).side(side).path(GitPath::from(path))
    };
    let mut map = ModuleMap::default();
    for target in targets {
        let mut unknown = false;
        let mut visited: BTreeSet<(Vec<u8>, Vec<String>)> = BTreeSet::new();
        let mut queue: VecDeque<(Vec<u8>, Vec<String>, bool)> = VecDeque::from([(target.root.clone(), Vec::new(), true)]);
        while let Some((file, module_path, mod_rs)) = queue.pop_front() {
            if !visited.insert((file.clone(), module_path.clone())) {
                continue;
            }
            map.files.entry(file.clone()).or_default().insert(TargetModule {
                kind: target.kind,
                name: target.name.clone(),
                module_path: Some(module_path.clone()),
            });
            let bytes = match snapshot.read(&file, MAX_ANALYZED_FILE_BYTES) {
                Ok(ReadOutcome::Bytes(bytes)) => bytes,
                Ok(ReadOutcome::TooLarge) => {
                    findings.limit(limit(LimitCode::AnalysisLimitReached, &file));
                    unknown = true;
                    continue;
                }
                Ok(ReadOutcome::Absent) => {
                    unknown = true;
                    continue;
                }
                Err(error) => {
                    findings.read_failed(error, side, &file);
                    unknown = true;
                    continue;
                }
            };
            let Some(decls) = declarations(&bytes) else {
                unknown = true;
                continue;
            };
            let here = parent(&file).to_vec();
            let own_dir = if mod_rs {
                here.clone()
            } else {
                let name = file_name(&file);
                child(&here, name.strip_suffix(b".rs").unwrap_or(name))
            };
            for decl in decls {
                let name = decl.name.strip_prefix("r#").unwrap_or(&decl.name);
                let mut nested = own_dir.clone();
                for ancestor in &decl.inline_ancestry {
                    nested = child(&nested, ancestor.strip_prefix("r#").unwrap_or(ancestor).as_bytes());
                }
                let mut child_path = module_path.clone();
                child_path.extend(decl.inline_ancestry.iter().cloned());
                child_path.push(name.to_owned());
                if decl.unsupported_path_attribute {
                    findings.limit(limit(LimitCode::ModulePathUnknown, &file));
                    unknown = true;
                    continue;
                }
                if let Some(attribute) = &decl.path_attribute {
                    // Outside inline blocks a `#[path]` is relative to the
                    // declaring file's directory; the loaded file then owns
                    // its directory like a `mod.rs`.
                    let base = if decl.inline_ancestry.is_empty() { &here } else { &nested };
                    match join(base, attribute) {
                        Some(found) if exists(&found) => queue.push_back((found, child_path, true)),
                        _ => unknown = true,
                    }
                    continue;
                }
                let flat = child(&nested, format!("{name}.rs").as_bytes());
                let directory = child(&child(&nested, name.as_bytes()), b"mod.rs");
                match (exists(&flat), exists(&directory)) {
                    (true, true) => {
                        findings.limit(limit(LimitCode::ModulePathUnknown, &file));
                        unknown = true;
                    }
                    (true, false) => queue.push_back((flat, child_path, false)),
                    (false, true) => queue.push_back((directory, child_path, true)),
                    // A missing module file is a compile error, not a file to place.
                    (false, false) => {}
                }
            }
        }
        if unknown {
            map.unknown.insert((target.kind, target.name.clone()));
        }
    }
    map
}
