//! [`FakeReportForge`]: an in-memory [`ReportForge`] with a small Git model
//! (commits with parents, a full file snapshot, author and signature), refs,
//! pull requests and comments, plus fault injection and hooks for the races
//! delivery must survive. Test-only (`test-fixtures`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard};

use async_trait::async_trait;

use crate::git_inputs::ObjectId;

use super::delivery::{WORKFLOW_LOGIN, WORKFLOW_USER_ID};
use super::forge::{BranchFacts, CommentFacts, CommitFacts, FileFacts, ForgeError, PullFacts, PullState, ReportForge};
use super::state::{MAIN_BRANCH, STATE_BRANCH};

/// A [`ReportForge`] method, for fault injection, hooks and call counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Op {
    MainHead,
    BranchHead,
    Branches,
    Commit,
    FileAt,
    CreateRef,
    CommitOnBranch,
    PullRequestsForHead,
    PullRequestsInto,
    PullRequest,
    CreateDraft,
    Comments,
    CreateComment,
    UpdateComment,
    PullCommits,
}

/// What an injected fault does to one call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// The write happens, then the response is lost
    /// ([`ForgeError::Uncertain`]).
    LoseResponse,
    /// The request is lost before it reaches GitHub: nothing is written, and
    /// the caller sees [`ForgeError::Uncertain`].
    DropRequest,
    /// [`ForgeError::Refused`] with this detail; nothing is written.
    Refuse(String),
    /// [`ForgeError::Conflict`]; nothing is written.
    Conflict,
    /// [`ForgeError::Unavailable`]; nothing is written or read.
    Unavailable,
}

/// Successful mutations by kind, for assertions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mutations {
    pub refs_created: u32,
    pub state_commits: u32,
    /// Commits on any branch but [`STATE_BRANCH`].
    pub branch_commits: u32,
    pub drafts_created: u32,
    pub comments_created: u32,
    pub comments_updated: u32,
}

impl Mutations {
    pub fn total(&self) -> u32 {
        self.refs_created + self.state_commits + self.branch_commits + self.drafts_created + self.comments_created + self.comments_updated
    }
}

/// One fake commit: a full snapshot of its tree.
#[derive(Debug, Clone)]
struct FakeCommit {
    parents: Vec<ObjectId>,
    author: Option<String>,
    verified: bool,
    message: String,
    files: BTreeMap<String, Vec<u8>>,
}

#[derive(Debug, Clone)]
struct FakePull {
    number: u64,
    state: PullState,
    merged: bool,
    draft: bool,
    author: String,
    head_ref: String,
    head_same_repository: bool,
    base_ref: String,
    /// The head when the branch is gone.
    last_head: ObjectId,
    /// `main`'s commits when the pull request opened: its commits are the
    /// head's first-parent commits outside this set.
    base_ancestry: BTreeSet<ObjectId>,
    title: String,
    body: String,
}

type Hook = Box<dyn FnOnce(&FakeReportForge) + Send>;

struct Inner {
    next_object: u64,
    commits: BTreeMap<ObjectId, FakeCommit>,
    refs: BTreeMap<String, ObjectId>,
    pulls: Vec<FakePull>,
    next_number: u64,
    comments: Vec<(u64, CommentFacts)>,
    next_comment: u64,
    app_login: String,
    sign_app_commits: bool,
    calls: BTreeMap<Op, u32>,
    faults: Vec<(Op, u32, Fault)>,
    mutations: Mutations,
}

/// An in-memory GitHub for delivery tests.
///
/// The App's writes (refs, commits, drafts) are authored by `app_login` and
/// signed unless [`Self::sign_app_commits`] turns signing off; comment writes
/// are authored by the standard workflow identity.
pub struct FakeReportForge {
    inner: Mutex<Inner>,
    hooks: Mutex<Vec<(Op, u32, Hook)>>,
}

impl FakeReportForge {
    /// A repository whose `main` holds one commit with `README.md`.
    pub fn new(app_login: &str) -> Self {
        let forge = Self {
            inner: Mutex::new(Inner {
                next_object: 1,
                commits: BTreeMap::new(),
                refs: BTreeMap::new(),
                pulls: Vec::new(),
                next_number: 100,
                comments: Vec::new(),
                next_comment: 5000,
                app_login: app_login.to_owned(),
                sign_app_commits: true,
                calls: BTreeMap::new(),
                faults: Vec::new(),
                mutations: Mutations::default(),
            }),
            hooks: Mutex::new(Vec::new()),
        };
        {
            let mut inner = forge.lock();
            let files = BTreeMap::from([("README.md".to_owned(), b"# repository\n".to_vec())]);
            let root = inner.add_commit(Vec::new(), Some("octocat".to_owned()), true, "initial", files);
            inner.refs.insert(MAIN_BRANCH.to_owned(), root);
        }
        forge
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    // --- injection ---------------------------------------------------------

    /// Applies `fault` to the `nth` call (1-based) of `op`.
    pub fn fail(&self, op: Op, nth: u32, fault: Fault) {
        self.lock().faults.push((op, nth, fault));
    }

    /// Runs `hook` immediately before the `nth` call (1-based) of `op`, with
    /// the forge unlocked, so it can act as a concurrent writer or a person.
    pub fn before(&self, op: Op, nth: u32, hook: impl FnOnce(&FakeReportForge) + Send + 'static) {
        self.hooks.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((op, nth, Box::new(hook)));
    }

    /// Whether the App's commits carry a verified signature.
    pub fn sign_app_commits(&self, signed: bool) {
        self.lock().sign_app_commits = signed;
    }

    /// Successful mutations so far.
    pub fn mutations(&self) -> Mutations {
        self.lock().mutations
    }

    /// Calls of `op` so far, faulted ones included.
    pub fn calls(&self, op: Op) -> u32 {
        self.lock().calls.get(&op).copied().unwrap_or(0)
    }

    // --- direct manipulation (people, other writers) -------------------------

    pub fn main(&self) -> ObjectId {
        self.head(MAIN_BRANCH).expect("main exists")
    }

    pub fn head(&self, branch: &str) -> Option<ObjectId> {
        self.lock().refs.get(branch).cloned()
    }

    /// A file at a branch head.
    pub fn file(&self, branch: &str, path: &str) -> Option<Vec<u8>> {
        let inner = self.lock();
        let head = inner.refs.get(branch)?;
        inner.commits.get(head)?.files.get(path).cloned()
    }

    /// The facts of a commit.
    pub fn commit_facts(&self, oid: &ObjectId) -> Option<CommitFacts> {
        self.lock().facts(oid)
    }

    /// The first-parent history of `branch`, newest first.
    pub fn history(&self, branch: &str) -> Vec<CommitFacts> {
        let inner = self.lock();
        let mut out = Vec::new();
        let mut current = inner.refs.get(branch).cloned();
        while let Some(oid) = current {
            let Some(facts) = inner.facts(&oid) else { break };
            current = facts.parents.first().cloned();
            out.push(facts);
        }
        out
    }

    /// Commits `path` = `contents` on `branch` as `author`, creating the
    /// branch at `main` when absent.
    pub fn push_commit(&self, branch: &str, path: &str, contents: &[u8], author: &str, verified: bool) -> ObjectId {
        let mut inner = self.lock();
        let parent = match inner.refs.get(branch) {
            Some(head) => head.clone(),
            None => inner.refs[MAIN_BRANCH].clone(),
        };
        let mut files = inner.commits[&parent].files.clone();
        files.insert(path.to_owned(), contents.to_vec());
        let oid = inner.add_commit(vec![parent], Some(author.to_owned()), verified, "push", files);
        inner.refs.insert(branch.to_owned(), oid.clone());
        oid
    }

    /// Advances `main` with one commit by a developer.
    pub fn advance_main(&self, path: &str, contents: &[u8]) -> ObjectId {
        self.push_commit(MAIN_BRANCH, path, contents, "octocat", true)
    }

    /// Advances `main` with one developer commit whose ID is exactly `oid`,
    /// so the forge's `main` names a commit of another Git fixture.
    pub fn advance_main_to(&self, oid: &ObjectId) {
        let mut inner = self.lock();
        assert!(!inner.commits.contains_key(oid), "{} is already a commit", oid.0);
        let parent = inner.refs[MAIN_BRANCH].clone();
        let files = inner.commits[&parent].files.clone();
        let commit = FakeCommit { parents: vec![parent], author: Some("octocat".to_owned()), verified: true, message: "push".to_owned(), files };
        inner.commits.insert(oid.clone(), commit);
        inner.refs.insert(MAIN_BRANCH.to_owned(), oid.clone());
    }

    /// The names of every branch starting with `prefix`.
    pub fn branches_named(&self, prefix: &str) -> Vec<String> {
        self.lock().refs.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
    }

    pub fn delete_branch(&self, branch: &str) {
        let mut inner = self.lock();
        if let Some(head) = inner.refs.remove(branch) {
            for pull in inner.pulls.iter_mut().filter(|pull| pull.head_ref == branch) {
                pull.last_head = head.clone();
            }
        }
    }

    /// Opens a pull request as `author` (a person, or a spoofing App).
    pub fn open_pull(&self, head: &str, author: &str, draft: bool, body: &str) -> u64 {
        let mut inner = self.lock();
        inner.open_pull(head, author, draft, "title", body)
    }

    pub fn pull(&self, number: u64) -> Option<PullFacts> {
        let inner = self.lock();
        inner.pulls.iter().find(|pull| pull.number == number).map(|pull| inner.pull_facts(pull))
    }

    pub fn pulls(&self) -> Vec<PullFacts> {
        let inner = self.lock();
        inner.pulls.iter().map(|pull| inner.pull_facts(pull)).collect()
    }

    pub fn mark_ready(&self, number: u64) {
        self.edit_pull(number, |pull| pull.draft = false);
    }

    pub fn edit_body(&self, number: u64, body: &str) {
        self.edit_pull(number, |pull| pull.body = body.to_owned());
    }

    pub fn edit_title(&self, number: u64, title: &str) {
        self.edit_pull(number, |pull| pull.title = title.to_owned());
    }

    pub fn close(&self, number: u64) {
        self.edit_pull(number, |pull| pull.state = PullState::Closed);
    }

    /// Merges the pull request: `main` gains a merge commit holding every
    /// file of the head.
    pub fn merge(&self, number: u64) {
        let mut inner = self.lock();
        let index = inner.pulls.iter().position(|pull| pull.number == number).expect("the pull request exists");
        let head = inner.refs.get(&inner.pulls[index].head_ref).cloned().unwrap_or_else(|| inner.pulls[index].last_head.clone());
        let main = inner.refs[MAIN_BRANCH].clone();
        let mut files = inner.commits[&main].files.clone();
        files.extend(inner.commits[&head].files.clone());
        let merged = inner.add_commit(vec![main, head], Some("octocat".to_owned()), true, "merge", files);
        inner.refs.insert(MAIN_BRANCH.to_owned(), merged);
        let pull = &mut inner.pulls[index];
        pull.merged = true;
        pull.state = PullState::Closed;
    }

    fn edit_pull(&self, number: u64, edit: impl FnOnce(&mut FakePull)) {
        let mut inner = self.lock();
        edit(inner.pulls.iter_mut().find(|pull| pull.number == number).expect("the pull request exists"));
    }

    /// Posts a comment as anyone.
    pub fn add_comment(&self, number: u64, author: &str, author_id: Option<u64>, body: &str) -> u64 {
        let mut inner = self.lock();
        inner.add_comment(number, author, author_id, body)
    }

    pub fn comments_on(&self, number: u64) -> Vec<CommentFacts> {
        self.lock().comments.iter().filter(|(on, _)| *on == number).map(|(_, comment)| comment.clone()).collect()
    }

    // --- call plumbing -------------------------------------------------------

    /// Counts the call, runs its hook, and returns its fault.
    fn enter(&self, op: Op) -> Option<Fault> {
        let nth = {
            let mut inner = self.lock();
            let count = inner.calls.entry(op).or_insert(0);
            *count += 1;
            *count
        };
        let hook = {
            let mut hooks = self.hooks.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            hooks.iter().position(|(hooked, at, _)| *hooked == op && *at == nth).map(|index| hooks.remove(index).2)
        };
        if let Some(hook) = hook {
            hook(self);
        }
        let mut inner = self.lock();
        let index = inner.faults.iter().position(|(faulted, at, _)| *faulted == op && *at == nth)?;
        Some(inner.faults.remove(index).2)
    }

    /// Runs a read under its fault.
    fn read<T>(&self, op: Op, read: impl FnOnce(&Inner) -> T) -> Result<T, ForgeError> {
        match self.enter(op) {
            None | Some(Fault::LoseResponse | Fault::DropRequest | Fault::Conflict | Fault::Refuse(_)) => Ok(read(&self.lock())),
            Some(Fault::Unavailable) => Err(ForgeError::Unavailable(format!("{op:?} injected outage"))),
        }
    }

    /// Runs a write under its fault.
    fn write<T>(&self, op: Op, write: impl FnOnce(&mut Inner) -> Result<T, ForgeError>) -> Result<T, ForgeError> {
        match self.enter(op) {
            None => write(&mut self.lock()),
            Some(Fault::LoseResponse) => {
                write(&mut self.lock())?;
                Err(ForgeError::Uncertain(format!("{op:?} response lost")))
            }
            Some(Fault::DropRequest) => Err(ForgeError::Uncertain(format!("{op:?} request lost"))),
            Some(Fault::Refuse(detail)) => Err(ForgeError::Refused(detail)),
            Some(Fault::Conflict) => Err(ForgeError::Conflict(format!("{op:?} injected conflict"))),
            Some(Fault::Unavailable) => Err(ForgeError::Unavailable(format!("{op:?} injected outage"))),
        }
    }
}

impl Inner {
    fn add_commit(
        &mut self,
        parents: Vec<ObjectId>,
        author: Option<String>,
        verified: bool,
        message: &str,
        files: BTreeMap<String, Vec<u8>>,
    ) -> ObjectId {
        let oid = ObjectId(format!("{:040x}", 0xc0_0000_0000_u64 + self.next_object));
        self.next_object += 1;
        self.commits.insert(oid.clone(), FakeCommit { parents, author, verified, message: message.to_owned(), files });
        oid
    }

    fn facts(&self, oid: &ObjectId) -> Option<CommitFacts> {
        let commit = self.commits.get(oid)?;
        let parent = commit.parents.first().and_then(|parent| self.commits.get(parent));
        let empty = BTreeMap::new();
        let before = parent.map_or(&empty, |parent| &parent.files);
        let paths: BTreeSet<&String> = before.keys().chain(commit.files.keys()).collect();
        let changed_paths = paths.into_iter().filter(|path| before.get(*path) != commit.files.get(*path)).cloned().collect();
        Some(CommitFacts {
            oid: oid.clone(),
            parents: commit.parents.clone(),
            author_login: commit.author.clone(),
            verified: commit.verified,
            changed_paths,
            message: commit.message.clone(),
        })
    }

    fn open_pull(&mut self, head: &str, author: &str, draft: bool, title: &str, body: &str) -> u64 {
        let number = self.next_number;
        self.next_number += 1;
        let last_head = self.refs.get(head).cloned().unwrap_or_else(|| self.refs[MAIN_BRANCH].clone());
        let base_ancestry = self.main_ancestry();
        self.pulls.push(FakePull {
            number,
            state: PullState::Open,
            merged: false,
            draft,
            author: author.to_owned(),
            head_ref: head.to_owned(),
            head_same_repository: true,
            base_ref: MAIN_BRANCH.to_owned(),
            last_head,
            base_ancestry,
            title: title.to_owned(),
            body: body.to_owned(),
        });
        number
    }

    fn pull_facts(&self, pull: &FakePull) -> PullFacts {
        PullFacts {
            number: pull.number,
            state: pull.state,
            merged: pull.merged,
            draft: pull.draft,
            author_login: pull.author.clone(),
            head_ref: pull.head_ref.clone(),
            head_same_repository: pull.head_same_repository,
            base_ref: pull.base_ref.clone(),
            head_sha: self.refs.get(&pull.head_ref).cloned().unwrap_or_else(|| pull.last_head.clone()),
            title: pull.title.clone(),
            body: pull.body.clone(),
        }
    }

    fn add_comment(&mut self, number: u64, author: &str, author_id: Option<u64>, body: &str) -> u64 {
        let id = self.next_comment;
        self.next_comment += 1;
        self.comments.push((number, CommentFacts { id, author_login: author.to_owned(), author_id, body: body.to_owned() }));
        id
    }

    /// Every commit reachable from `main`.
    fn main_ancestry(&self) -> BTreeSet<ObjectId> {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<ObjectId> = self.refs.get(MAIN_BRANCH).cloned().into_iter().collect();
        while let Some(oid) = stack.pop() {
            if seen.insert(oid.clone()) {
                stack.extend(self.commits.get(&oid).map(|commit| commit.parents.clone()).unwrap_or_default());
            }
        }
        seen
    }
}

#[async_trait]
impl ReportForge for FakeReportForge {
    async fn main_head(&self) -> Result<ObjectId, ForgeError> {
        self.read(Op::MainHead, |inner| inner.refs[MAIN_BRANCH].clone())
    }

    async fn branch_head(&self, branch: &str) -> Result<Option<ObjectId>, ForgeError> {
        self.read(Op::BranchHead, |inner| inner.refs.get(branch).cloned())
    }

    async fn branches(&self, prefix: &str) -> Result<Vec<BranchFacts>, ForgeError> {
        self.read(Op::Branches, |inner| {
            inner
                .refs
                .iter()
                .filter(|(name, _)| name.starts_with(prefix))
                .map(|(name, head)| BranchFacts { name: name.clone(), head: head.clone() })
                .collect()
        })
    }

    async fn commit(&self, oid: &ObjectId) -> Result<Option<CommitFacts>, ForgeError> {
        self.read(Op::Commit, |inner| inner.facts(oid))
    }

    async fn file_at(&self, commit: &ObjectId, path: &str) -> Result<Option<FileFacts>, ForgeError> {
        self.read(Op::FileAt, |inner| {
            let bytes = inner.commits.get(commit)?.files.get(path)?.clone();
            let digest = biscuit_hash::sha256_hash_bytes(&bytes);
            Some(FileFacts { blob: ObjectId(digest[..40].to_owned()), bytes })
        })
    }

    async fn create_ref(&self, branch: &str, at: &ObjectId) -> Result<(), ForgeError> {
        self.write(Op::CreateRef, |inner| {
            if inner.refs.contains_key(branch) {
                return Err(ForgeError::Conflict(format!("{branch} exists")));
            }
            if !inner.commits.contains_key(at) {
                return Err(ForgeError::Refused(format!("{} is not a commit", at.0)));
            }
            inner.refs.insert(branch.to_owned(), at.clone());
            inner.mutations.refs_created += 1;
            Ok(())
        })
    }

    async fn commit_on_branch(
        &self,
        branch: &str,
        expected_head: &ObjectId,
        path: &str,
        contents: &[u8],
        message: &str,
    ) -> Result<ObjectId, ForgeError> {
        self.write(Op::CommitOnBranch, |inner| {
            let Some(head) = inner.refs.get(branch).cloned() else {
                return Err(ForgeError::Conflict(format!("{branch} does not exist")));
            };
            if head != *expected_head {
                return Err(ForgeError::Conflict(format!("{branch} is at {}, not {}", head.0, expected_head.0)));
            }
            let mut files = inner.commits[&head].files.clone();
            files.insert(path.to_owned(), contents.to_vec());
            let (author, signed) = (inner.app_login.clone(), inner.sign_app_commits);
            let oid = inner.add_commit(vec![head], Some(author), signed, message, files);
            inner.refs.insert(branch.to_owned(), oid.clone());
            if branch == STATE_BRANCH {
                inner.mutations.state_commits += 1;
            } else {
                inner.mutations.branch_commits += 1;
            }
            Ok(oid)
        })
    }

    async fn pull_requests_for_head(&self, head_branch: &str) -> Result<Vec<PullFacts>, ForgeError> {
        self.read(Op::PullRequestsForHead, |inner| {
            inner.pulls.iter().filter(|pull| pull.head_ref == head_branch).map(|pull| inner.pull_facts(pull)).collect()
        })
    }

    async fn pull_requests_into(&self, base: &str) -> Result<Vec<PullFacts>, ForgeError> {
        self.read(Op::PullRequestsInto, |inner| {
            inner
                .pulls
                .iter()
                .filter(|pull| pull.base_ref == base && pull.head_same_repository)
                .map(|pull| inner.pull_facts(pull))
                .collect()
        })
    }

    async fn pull_request(&self, number: u64) -> Result<Option<PullFacts>, ForgeError> {
        self.read(Op::PullRequest, |inner| inner.pulls.iter().find(|pull| pull.number == number).map(|pull| inner.pull_facts(pull)))
    }

    async fn create_draft(&self, head: &str, base: &str, title: &str, body: &str) -> Result<u64, ForgeError> {
        self.write(Op::CreateDraft, |inner| {
            if !inner.refs.contains_key(head) || base != MAIN_BRANCH {
                return Err(ForgeError::Refused(format!("{head} into {base} is not a valid pull request")));
            }
            // GitHub answers 422 "A pull request already exists", which the
            // production transport maps to a conflict.
            if inner.pulls.iter().any(|pull| pull.head_ref == head && pull.base_ref == base && pull.state == PullState::Open) {
                return Err(ForgeError::Conflict(format!("a pull request already exists for {head}")));
            }
            let author = inner.app_login.clone();
            let number = inner.open_pull(head, &author, true, title, body);
            inner.mutations.drafts_created += 1;
            Ok(number)
        })
    }

    async fn comments(&self, pull_request: u64) -> Result<Vec<CommentFacts>, ForgeError> {
        self.read(Op::Comments, |inner| {
            inner.comments.iter().filter(|(on, _)| *on == pull_request).map(|(_, comment)| comment.clone()).collect()
        })
    }

    async fn create_comment(&self, pull_request: u64, body: &str) -> Result<u64, ForgeError> {
        self.write(Op::CreateComment, |inner| {
            if !inner.pulls.iter().any(|pull| pull.number == pull_request) {
                return Err(ForgeError::Refused(format!("#{pull_request} does not exist")));
            }
            let id = inner.add_comment(pull_request, WORKFLOW_LOGIN, Some(WORKFLOW_USER_ID), body);
            inner.mutations.comments_created += 1;
            Ok(id)
        })
    }

    async fn update_comment(&self, id: u64, body: &str) -> Result<(), ForgeError> {
        self.write(Op::UpdateComment, |inner| {
            let comment = inner
                .comments
                .iter_mut()
                .map(|(_, comment)| comment)
                .find(|comment| comment.id == id && comment.author_login == WORKFLOW_LOGIN)
                .ok_or_else(|| ForgeError::Refused(format!("comment {id} is not the workflow's")))?;
            comment.body = body.to_owned();
            inner.mutations.comments_updated += 1;
            Ok(())
        })
    }

    async fn pull_commits(&self, pull_request: u64) -> Result<Vec<CommitFacts>, ForgeError> {
        self.read(Op::PullCommits, |inner| {
            let Some(pull) = inner.pulls.iter().find(|pull| pull.number == pull_request) else {
                return Vec::new();
            };
            let mut current = inner.refs.get(&pull.head_ref).cloned().unwrap_or_else(|| pull.last_head.clone());
            let mut out = Vec::new();
            while !pull.base_ancestry.contains(&current) {
                let Some(facts) = inner.facts(&current) else { break };
                let parent = facts.parents.first().cloned();
                out.push(facts);
                match parent {
                    Some(parent) => current = parent,
                    None => break,
                }
            }
            out.reverse();
            out
        })
    }
}
