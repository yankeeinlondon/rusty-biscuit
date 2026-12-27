//! Shared L1 helpers: synchronous polling, the frozen qualification corpus
//! with an in-memory repository built from its loose objects, and a
//! commit-only repository for tests that need just trees and ancestry.

pub mod files;
pub mod memory;
pub mod s3_fake;
pub mod stub_forge;
#[cfg(windows)]
pub mod windows_owner;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use async_trait::async_trait;
use evidence_client::EvidenceError;
use evidence_client::git_inputs::{
    GitObjects, LooseObject, ObjectId, ObjectKind, RawTreeEntry, parse_commit, parse_loose,
    parse_tree,
};
use serde_json::Value;

/// Every fake answers synchronously, so one poll completes the future.
pub fn ready<F: Future>(future: F) -> F::Output {
    thread_local! {
        static TIMER: tokio::runtime::Runtime =
            tokio::runtime::Builder::new_current_thread().enable_time().build().expect("test timer");
    }
    TIMER.with(|timer| {
        let _entered = timer.enter();
        match pin!(future).as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("a synchronous fake suspended"),
        }
    })
}

/// A pared-down plan sample tagged with the generation it stands for.
///
/// Qualification samples (and the shared Python corpus) carry only the
/// fields qualification reads, with no `schema_version`. The production reader
/// refuses an unversioned plan, so a fixture builder tags its sample as the
/// version-10 plan it abbreviates before handing it over; an explicit version
/// is left alone.
pub fn plan_sample(mut plan: Value) -> Value {
    if let Some(root) = plan.as_object_mut() {
        root.entry("schema_version").or_insert_with(|| Value::from(10));
    }
    plan
}

/// [`plan_sample`] over serialized bytes, inserted as text so a duplicate
/// key or trailing content the sample exists to exercise survives. Bytes
/// that do not parse as an unversioned object pass through unchanged.
pub fn plan_sample_bytes(bytes: &[u8]) -> Vec<u8> {
    let unversioned = serde_json::from_slice::<Value>(bytes)
        .ok()
        .and_then(|plan| plan.as_object().map(|root| !root.contains_key("schema_version")))
        .unwrap_or(false);
    let Some(open) = bytes.iter().position(|byte| *byte == b'{').filter(|_| unversioned) else {
        return bytes.to_vec();
    };
    let empty = bytes[open + 1..].iter().find(|byte| !byte.is_ascii_whitespace()) == Some(&b'}');
    let tag: &[u8] = if empty { br#""schema_version":10"# } else { br#""schema_version":10,"# };
    [&bytes[..=open], tag, &bytes[open + 1..]].concat()
}

pub fn json(path: &Path) -> Value {
    let text = std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_slice(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The corpus root, its manifest, and every case of one entry point.
pub struct Corpus {
    pub root: PathBuf,
    objects: HashMap<String, Option<LooseObject>>,
}

impl Corpus {
    pub fn new(root: PathBuf) -> Self {
        Self { root, objects: HashMap::new() }
    }

    /// The manifest's case files of `entry_point`, in manifest order.
    pub fn case_files(&self, entry_point: &str) -> Vec<String> {
        let manifest = json(&self.root.join("manifest.json"));
        manifest["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .filter(|case| case["entry_point"] == entry_point)
            .map(|case| case["file"].as_str().expect("file").to_owned())
            .collect()
    }

    pub fn cases(&self, entry_point: &str) -> Vec<Value> {
        self.case_files(entry_point).iter().map(|file| json(&self.root.join(file))).collect()
    }

    /// `{"$value": "values/…"}` read from its store; anything else as is.
    pub fn value(&self, value: &Value) -> Value {
        match value.get("$value").and_then(Value::as_str) {
            Some(path) => json(&self.root.join(path)),
            None => value.clone(),
        }
    }

    /// A file's exact bytes from `blobs/`.
    pub fn blob(&self, sha256: &str) -> Vec<u8> {
        let path = self.root.join("blobs").join(sha256);
        std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    fn object(&mut self, id: &str) -> Option<LooseObject> {
        let root = &self.root;
        self.objects
            .entry(id.to_owned())
            .or_insert_with(|| {
                let bytes = std::fs::read(root.join("objects").join(id)).ok()?;
                Some(parse_loose(&bytes).unwrap_or_else(|| panic!("objects/{id} is not a loose object")))
            })
            .clone()
    }

    /// The repository a case's call saw: the test's objects, minus those that
    /// did not exist yet, with its refs.
    pub fn repository(&mut self, case: &Value) -> FrozenRepository {
        let graph = &case["graph"];
        let listed = json(&self.root.join(graph["objects"].as_str().expect("graph objects")));
        let absent: BTreeSet<&str> =
            graph["absent_objects"].as_array().expect("absent").iter().filter_map(Value::as_str).collect();
        let mut objects = HashMap::new();
        for id in listed["objects"].as_array().expect("objects").iter().filter_map(Value::as_str) {
            if !absent.contains(id)
                && let Some(object) = self.object(id)
            {
                objects.insert(id.to_owned(), object);
            }
        }
        let strings = |key: &str| -> BTreeMap<String, String> {
            graph[key]
                .as_object()
                .map(|map| map.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_owned())).collect())
                .unwrap_or_default()
        };
        FrozenRepository {
            objects,
            refs: strings("refs"),
            symrefs: strings("symrefs"),
            head: graph["head"].as_str().map(str::to_owned),
        }
    }
}

pub struct FrozenRepository {
    pub objects: HashMap<String, LooseObject>,
    pub refs: BTreeMap<String, String>,
    symrefs: BTreeMap<String, String>,
    head: Option<String>,
}

impl FrozenRepository {
    pub fn of_kind(&self, id: &ObjectId, kind: ObjectKind) -> Option<&[u8]> {
        self.objects.get(&id.0).filter(|object| object.kind == kind).map(|object| object.data.as_slice())
    }

    pub fn reference(&self, name: &str) -> Option<String> {
        if let Some(target) = self.symrefs.get(name) {
            return self.reference(target);
        }
        self.refs.get(name).cloned()
    }

    /// `rev-parse` for the spellings the suites pass: an object ID, `HEAD`,
    /// a full ref, a short branch, tag, or remote name, each with an optional
    /// `~N` first-parent suffix.
    pub fn resolve(&self, spelling: &str) -> Option<ObjectId> {
        let (base, steps) = match spelling.split_once('~') {
            Some((base, steps)) => (base, if steps.is_empty() { 1 } else { steps.parse().ok()? }),
            None => (spelling, 0),
        };
        let mut id = if base.len() == 40 && base.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            base.to_owned()
        } else if base == "HEAD" {
            let head = self.head.as_deref()?;
            match head.strip_prefix("ref: ") {
                Some(name) => self.reference(name)?,
                None => head.to_owned(),
            }
        } else {
            [String::new(), "refs/".into(), "refs/tags/".into(), "refs/heads/".into(), "refs/remotes/".into()]
                .iter()
                .find_map(|prefix| self.reference(&format!("{prefix}{base}")))?
        };
        for _ in 0..steps {
            let commit = parse_commit(self.of_kind(&ObjectId(id.clone()), ObjectKind::Commit)?)?;
            id = commit.parents.first()?.0.clone();
        }
        Some(ObjectId(id))
    }

    /// A commit's parents; `None` when the commit is not here.
    pub fn parents(&self, commit: &ObjectId) -> Option<Vec<ObjectId>> {
        Some(parse_commit(self.of_kind(commit, ObjectKind::Commit)?)?.parents)
    }

    /// Every commit reachable from `start`, `start` included, in Git's
    /// equal-date walk order: breadth first, parents in order.
    pub fn walk(&self, start: &ObjectId) -> Vec<ObjectId> {
        let mut seen = BTreeSet::from([start.clone()]);
        let mut queue = VecDeque::from([start.clone()]);
        let mut order = Vec::new();
        while let Some(commit) = queue.pop_front() {
            if let Some(parents) = self.parents(&commit) {
                for parent in parents {
                    if seen.insert(parent.clone()) {
                        queue.push_back(parent);
                    }
                }
            }
            order.push(commit);
        }
        order
    }

    /// The blob a path names in a tree, following directories.
    pub fn tree_path(&self, tree: &ObjectId, path: &str) -> Option<(bool, ObjectId)> {
        let mut current = tree.clone();
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        if parts.is_empty() {
            return Some((true, current));
        }
        for (index, part) in parts.iter().enumerate() {
            let entries = parse_tree(self.of_kind(&current, ObjectKind::Tree)?)?;
            let entry = entries.into_iter().find(|entry| entry.name == part.as_bytes())?;
            if index + 1 == parts.len() {
                return Some((entry.is_tree(), entry.id));
            }
            if !entry.is_tree() {
                return None;
            }
            current = entry.id;
        }
        None
    }

    /// `git notes --ref <ref> list`: annotated commit to note blob, from the
    /// notes tree (fan-out directories joined).
    pub fn notes(&self, reference: &str) -> Option<BTreeMap<String, ObjectId>> {
        let commit = ObjectId(self.reference(reference)?);
        let tree = parse_commit(self.of_kind(&commit, ObjectKind::Commit)?)?.tree;
        let mut notes = BTreeMap::new();
        let mut pending = vec![(String::new(), tree)];
        while let Some((prefix, tree)) = pending.pop() {
            for entry in parse_tree(self.of_kind(&tree, ObjectKind::Tree)?)? {
                let name = format!("{prefix}{}", String::from_utf8_lossy(&entry.name));
                if entry.is_tree() {
                    pending.push((name, entry.id));
                } else if name.len() == 40 {
                    notes.insert(name, entry.id);
                }
            }
        }
        Some(notes)
    }

    fn reaches(&self, ancestor: &ObjectId, descendant: &ObjectId) -> Option<bool> {
        let mut seen = BTreeSet::from([descendant.clone()]);
        let mut queue = VecDeque::from([descendant.clone()]);
        self.parents(ancestor)?;
        while let Some(commit) = queue.pop_front() {
            if &commit == ancestor {
                return Some(true);
            }
            for parent in self.parents(&commit)? {
                if seen.insert(parent.clone()) {
                    queue.push_back(parent);
                }
            }
        }
        Some(false)
    }
}

#[async_trait]
impl GitObjects for FrozenRepository {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.of_kind(commit, ObjectKind::Commit).and_then(parse_commit).map(|fields| fields.tree))
    }
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        Ok(self.of_kind(tree, ObjectKind::Tree).map(|data| parse_tree(data).expect("frozen tree parses")))
    }
    async fn blob(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(self.of_kind(id, ObjectKind::Blob).map(<[u8]>::to_vec))
    }
    async fn is_ancestor(&self, ancestor: &ObjectId, descendant: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        Ok(self.reaches(ancestor, descendant))
    }
}

/// Commits as `(tree, parents)`; nothing else is held.
pub struct Commits(pub BTreeMap<String, (String, Vec<String>)>);

#[async_trait]
impl GitObjects for Commits {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.0.get(&commit.0).map(|(tree, _)| ObjectId(tree.clone())))
    }
    async fn tree(&self, _: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        Ok(None)
    }
    async fn blob(&self, _: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(None)
    }
    async fn is_ancestor(&self, ancestor: &ObjectId, descendant: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        let (Some(_), Some(_)) = (self.0.get(&ancestor.0), self.0.get(&descendant.0)) else {
            return Ok(None);
        };
        let mut pending = vec![descendant.0.clone()];
        while let Some(commit) = pending.pop() {
            if commit == ancestor.0 {
                return Ok(Some(true));
            }
            pending.extend(self.0.get(&commit).map(|(_, parents)| parents.clone()).unwrap_or_default());
        }
        Ok(Some(false))
    }
}

/// A filter to the tests that read a changed file.
pub fn test_input(expression: &str) -> evidence_client::contracts::TestFilter {
    evidence_client::contracts::TestFilter::new(evidence_client::contracts::FilterKind::TestInput, expression)
}

/// A filter to the tests that compile a changed file.
pub fn test_code(expression: &str) -> evidence_client::contracts::TestFilter {
    evidence_client::contracts::TestFilter::new(evidence_client::contracts::FilterKind::TestCode, expression)
}
