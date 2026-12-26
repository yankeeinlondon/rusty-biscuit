//! One in-memory commit described by its files.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use async_trait::async_trait;
use evidence_client::EvidenceError;
use evidence_client::git_inputs::routes::GitTreeView;
use evidence_client::git_inputs::{GitObjects, ObjectId, RawTreeEntry};

use super::ready;

/// A commit whose files a test names. Blob IDs are digests of the contents,
/// so equal files share one as they do in Git.
#[derive(Clone, Default)]
pub struct Files {
    entries: BTreeMap<String, (u32, Vec<u8>)>,
    missing: Vec<String>,
}

/// A path, its mode, and its contents.
type Entry<'f> = (&'f str, u32, &'f [u8]);

fn id(kind: &str, bytes: &[u8]) -> ObjectId {
    ObjectId(biscuit_hash::sha256_hash_bytes(&[kind.as_bytes(), b"\0", bytes].concat())[..40].to_owned())
}

impl Files {
    pub fn new(files: &[(&str, &str)]) -> Self {
        files.iter().fold(Self::default(), |tree, (path, text)| tree.with(path, text))
    }

    /// Every file under `directory`, by its path relative to it.
    pub fn read(directory: &Path) -> Self {
        let mut tree = Self::default();
        let mut pending = vec![(directory.to_path_buf(), String::new())];
        while let Some((directory, prefix)) = pending.pop() {
            let entries = std::fs::read_dir(&directory).unwrap_or_else(|error| panic!("{}: {error}", directory.display()));
            for entry in entries {
                let entry = entry.expect("a directory entry");
                let path = format!("{prefix}{}", entry.file_name().to_str().expect("a UTF-8 name"));
                if entry.file_type().expect("a file type").is_dir() {
                    pending.push((entry.path(), format!("{path}/")));
                } else {
                    tree.entries.insert(path, (0o100644, std::fs::read(entry.path()).expect("a readable file")));
                }
            }
        }
        tree
    }

    pub fn with(mut self, path: &str, text: &str) -> Self {
        self.entries.insert(path.to_owned(), (0o100644, text.as_bytes().to_vec()));
        self
    }

    pub fn with_bytes(mut self, path: &str, bytes: &[u8]) -> Self {
        self.entries.insert(path.to_owned(), (0o100644, bytes.to_vec()));
        self
    }

    pub fn with_symlink(mut self, path: &str, target: &str) -> Self {
        self.entries.insert(path.to_owned(), (0o120000, target.as_bytes().to_vec()));
        self
    }

    pub fn without(mut self, path: &str) -> Self {
        assert!(self.entries.remove(path).is_some(), "{path} is not in the tree");
        self
    }

    /// Keep the path but make its blob unavailable.
    pub fn with_missing_blob(mut self, path: &str) -> Self {
        assert!(self.entries.contains_key(path), "{path} is not in the tree");
        self.missing.push(path.to_owned());
        self
    }

    /// Replace the one occurrence of `from` in the file at `path`.
    pub fn edit(self, path: &str, from: &str, to: &str) -> Self {
        let text = String::from_utf8(self.entries[path].1.clone()).expect("a text file");
        assert_eq!(text.matches(from).count(), 1, "{path} must hold {from:?} once");
        self.with(path, &text.replace(from, to))
    }

    pub fn map_text(mut self, change: impl Fn(&str) -> String) -> Self {
        for (_, bytes) in self.entries.values_mut() {
            *bytes = change(std::str::from_utf8(bytes).expect("a text file")).into_bytes();
        }
        self
    }

    pub fn repository(&self) -> FileRepository {
        let mut repository = FileRepository::default();
        for path in &self.missing {
            repository.missing.push(id("blob", &self.entries[path].1));
        }
        let entries: Vec<Entry<'_>> =
            self.entries.iter().map(|(path, (mode, bytes))| (path.as_str(), *mode, bytes.as_slice())).collect();
        repository.root = Some(repository.add(&entries));
        repository
    }
}

#[derive(Default)]
pub struct FileRepository {
    root: Option<ObjectId>,
    trees: HashMap<ObjectId, Vec<RawTreeEntry>>,
    blobs: HashMap<ObjectId, Vec<u8>>,
    missing: Vec<ObjectId>,
}

impl FileRepository {
    pub fn commit(&self) -> ObjectId {
        ObjectId("c".repeat(40))
    }

    pub fn view(&self) -> GitTreeView<'_> {
        ready(GitTreeView::open(self, &self.commit())).expect("in-memory reads").expect("every tree is present")
    }

    fn add(&mut self, files: &[Entry<'_>]) -> ObjectId {
        let mut entries = Vec::new();
        let mut directories: BTreeMap<&str, Vec<Entry<'_>>> = BTreeMap::new();
        for &(path, mode, bytes) in files {
            match path.split_once('/') {
                Some((directory, rest)) => directories.entry(directory).or_default().push((rest, mode, bytes)),
                None => {
                    let blob = id("blob", bytes);
                    self.blobs.insert(blob.clone(), bytes.to_vec());
                    entries.push(RawTreeEntry { mode, name: path.into(), id: blob });
                }
            }
        }
        for (name, files) in directories {
            let tree = self.add(&files);
            entries.push(RawTreeEntry { mode: 0o040000, name: name.into(), id: tree });
        }
        let tree = id("tree", format!("{entries:?}").as_bytes());
        self.trees.insert(tree.clone(), entries);
        tree
    }
}

#[async_trait]
impl GitObjects for FileRepository {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.root.clone().filter(|_| *commit == self.commit()))
    }

    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        Ok(self.trees.get(tree).cloned())
    }

    async fn blob(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(self.blobs.get(id).filter(|_| !self.missing.contains(id)).cloned())
    }

    async fn is_ancestor(&self, _: &ObjectId, _: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        Ok(None)
    }
}
