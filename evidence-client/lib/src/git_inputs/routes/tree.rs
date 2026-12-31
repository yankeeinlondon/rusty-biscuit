//! One commit's files by path, read from Git objects.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};

/// What a tree entry that is not a directory is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    File,
    Symlink,
    Submodule,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeFile {
    pub id: ObjectId,
    pub kind: FileKind,
}

/// What reading a path found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeRead {
    Found(Arc<Vec<u8>>),
    /// No regular file has this path. A symlink's target is never followed.
    Absent,
    /// The path names a blob the repository does not have.
    MissingObject(ObjectId),
}

/// The files of one commit. The whole listing is read when the view opens;
/// contents are read on demand, and each blob once per process however many
/// commits share it.
pub struct GitTreeView<'g> {
    git: Objects<'g>,
    files: BTreeMap<String, TreeFile>,
    /// Contents [`Self::overlay`] supplied, which the repository may lack.
    supplied: HashMap<ObjectId, Vec<u8>>,
}

enum Objects<'g> {
    Borrowed(&'g dyn GitObjects),
    Owned(Box<dyn GitObjects>),
    /// Everything is supplied.
    None,
}

impl Objects<'_> {
    async fn blob(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        match self {
            Self::Borrowed(git) => git.blob(id).await,
            Self::Owned(git) => git.blob(id).await,
            Self::None => Ok(None),
        }
    }
}

type BlobCache = Mutex<HashMap<ObjectId, Arc<Vec<u8>>>>;

fn blob_cache() -> &'static BlobCache {
    static CACHE: OnceLock<BlobCache> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

impl GitTreeView<'static> {
    /// As [`GitTreeView::open`], for a view that outlives its caller.
    ///
    /// # Errors
    ///
    /// Only when `git` itself cannot answer.
    pub async fn open_owned(
        git: Box<dyn GitObjects>,
        commit: &ObjectId,
    ) -> Result<Result<Self, ObjectId>, EvidenceError> {
        let files = match GitTreeView::open(git.as_ref(), commit).await? {
            Ok(view) => view.files,
            Err(id) => return Ok(Err(id)),
        };
        Ok(Ok(Self { git: Objects::Owned(git), files, supplied: HashMap::new() }))
    }

    /// A view of exactly `files`, with no repository behind it.
    pub fn of_files(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Self {
        let mut view = Self { git: Objects::None, files: BTreeMap::new(), supplied: HashMap::new() };
        view.overlay(files.into_iter().map(|(path, content)| (path, Some(content))));
        view
    }
}

impl<'g> GitTreeView<'g> {
    /// List every file of `commit`. The inner `Err` names an unavailable
    /// commit or tree: a partial listing would hide files.
    ///
    /// # Errors
    ///
    /// Only when `git` itself cannot answer.
    pub async fn open(git: &'g dyn GitObjects, commit: &ObjectId) -> Result<Result<Self, ObjectId>, EvidenceError> {
        let Some(root) = git.commit_tree(commit).await? else {
            return Ok(Err(commit.clone()));
        };
        let mut files = BTreeMap::new();
        let mut pending = vec![(String::new(), root)];
        while let Some((prefix, tree)) = pending.pop() {
            let Some(entries) = git.tree(&tree).await? else {
                return Ok(Err(tree));
            };
            for entry in entries {
                // No route can name a path that is not UTF-8.
                let path = format!("{prefix}{}", String::from_utf8_lossy(&entry.name));
                if entry.is_tree() {
                    pending.push((format!("{path}/"), entry.id));
                    continue;
                }
                let kind = match (entry.kind(), entry.canonical_mode()) {
                    ("commit", _) => FileKind::Submodule,
                    (_, 0o120000) => FileKind::Symlink,
                    _ => FileKind::File,
                };
                files.insert(path, TreeFile { id: entry.id, kind });
            }
        }
        Ok(Ok(Self { git: Objects::Borrowed(git), files, supplied: HashMap::new() }))
    }

    /// Replace the files of `changes` (`None` removes one), as a commit of
    /// exactly those contents would. IDs are the ones Git would give them.
    pub fn overlay(&mut self, changes: impl IntoIterator<Item = (String, Option<Vec<u8>>)>) {
        for (path, content) in changes {
            let Some(content) = content else {
                self.files.remove(&path);
                continue;
            };
            let id = gix::objs::compute_hash(gix::hash::Kind::Sha1, gix::objs::Kind::Blob, &content)
                .expect("SHA-1 of bytes in memory cannot collide with itself");
            let id = ObjectId(id.to_hex().to_string());
            self.supplied.insert(id.clone(), content);
            self.files.insert(path, TreeFile { id, kind: FileKind::File });
        }
    }

    async fn blob(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        match self.supplied.get(id) {
            Some(content) => Ok(Some(content.clone())),
            None => self.git.blob(id).await,
        }
    }

    /// Every file, symlink, and submodule, sorted by path.
    pub fn files(&self) -> impl Iterator<Item = (&str, &TreeFile)> {
        self.files.iter().map(|(path, file)| (path.as_str(), file))
    }

    pub fn file(&self, path: &str) -> Option<&TreeFile> {
        self.files.get(path)
    }

    /// Whether `path` is a regular file.
    pub fn is_file(&self, path: &str) -> bool {
        self.file(path).is_some_and(|file| file.kind == FileKind::File)
    }

    /// Whether `path` or a directory above it is a symlink, so that a
    /// checkout may have a file there although the tree lists none.
    pub fn crosses_symlink(&self, path: &str) -> bool {
        path.match_indices('/')
            .map(|(index, _)| &path[..index])
            .chain([path])
            .any(|prefix| self.file(prefix).is_some_and(|file| file.kind == FileKind::Symlink))
    }

    /// The files under `directory` (`""` for the root), as paths relative to
    /// it, sorted.
    pub fn under<'a>(&'a self, directory: &str) -> impl Iterator<Item = &'a str> + use<'a, 'g> {
        let prefix = if directory.is_empty() { String::new() } else { format!("{directory}/") };
        self.files
            .range(prefix.clone()..)
            .map_while(move |(path, _)| path.strip_prefix(prefix.as_str()))
    }

    /// Read the file at `path`.
    ///
    /// # Errors
    ///
    /// Only when `git` itself cannot answer.
    pub async fn read(&self, path: &str) -> Result<TreeRead, EvidenceError> {
        let Some(file) = self.file(path).filter(|file| file.kind == FileKind::File) else {
            return Ok(TreeRead::Absent);
        };
        let cached = blob_cache().lock().expect("the blob cache is never poisoned").get(&file.id).cloned();
        if let Some(bytes) = cached {
            return Ok(TreeRead::Found(bytes));
        }
        let Some(bytes) = self.blob(&file.id).await? else {
            return Ok(TreeRead::MissingObject(file.id.clone()));
        };
        let bytes = Arc::new(bytes);
        blob_cache().lock().expect("the blob cache is never poisoned").insert(file.id.clone(), Arc::clone(&bytes));
        Ok(TreeRead::Found(bytes))
    }

    /// Read many blobs without keeping their bytes: the route index keeps
    /// what it learned from each instead, since the workspace's Rust source
    /// is about 140 MB. `None` marks an unavailable object.
    ///
    /// # Errors
    ///
    /// Only when `git` itself cannot answer.
    pub(super) async fn read_blobs(
        &self,
        ids: &[ObjectId],
    ) -> Result<Vec<(ObjectId, Option<Vec<u8>>)>, EvidenceError> {
        let mut blobs = Vec::with_capacity(ids.len());
        for id in ids {
            blobs.push((id.clone(), self.blob(id).await?));
        }
        Ok(blobs)
    }
}

/// `path` relative to `directory`, with `.` and `..` folded. `None` when it
/// is absolute or leaves the repository.
pub fn join(directory: &str, path: &str) -> Option<String> {
    if path.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = directory.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

/// The directory of `path`, `""` at the root.
pub fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(directory, _)| directory)
}
