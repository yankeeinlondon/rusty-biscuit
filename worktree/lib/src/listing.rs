//! The facts behind the `wt list` table: ref tips, branch comparisons, the
//! caption, and the fork tree.
//!
//! The design is item 5 of the worktree fix `2026-09-24-ux-improvements`.
//! Every column after Branch answers one question: what happens if this row's
//! branch merges into the column's target?

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use sniff::filesystem::git::{ComparisonContext, GitRepo, MergeDirection, MergePolicy, Prediction};

use crate::fork_origin::ForkOriginStore;
use crate::git::git_command_in;
use crate::pull_requests::unix_now;
use crate::worktree::WorktreeEntry;

/// Local and remote-tracking branch tips, read with one `git for-each-ref`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RefTips {
    /// Local branch name to full SHA.
    pub local: BTreeMap<String, String>,
    /// Remote-tracking name (`origin/main`) to full SHA. Symbolic `HEAD`
    /// entries are left out.
    pub remote: BTreeMap<String, String>,
    /// Symbolic remote `HEAD` (`origin/HEAD`) to the remote-tracking name it
    /// points at (`origin/main`), so its label can follow that name's tip in
    /// this snapshot.
    pub remote_heads: BTreeMap<String, String>,
}

impl RefTips {
    /// The `--format` [`RefTips::parse`] reads.
    pub const FORMAT: &'static str = "--format=%(objectname) %(refname) %(symref)";

    /// Reads every local and remote-tracking branch tip in the current
    /// repository; see [`RefTips::read_in`].
    pub fn read() -> Option<Self> {
        Self::read_in(Path::new("."))
    }

    /// Reads every local and remote-tracking branch tip in the repository at
    /// `repo`, in-process when `gix` can read its refs and with `git
    /// for-each-ref` otherwise. `None` when the read fails, so a failure is
    /// never mistaken for a repository without branches.
    pub fn read_in(repo: &Path) -> Option<Self> {
        let args = ["for-each-ref", Self::FORMAT, "refs/heads", "refs/remotes"];
        crate::questions::ask(&args).ok()?;
        let output = match for_each_ref_in_process(repo) {
            Some(output) => output,
            None => git_command_in(repo, &args).ok()?,
        };
        Some(Self::parse(&output))
    }

    /// Parses `<sha> <full refname> [<symref target>]` lines; other lines are
    /// skipped.
    pub fn parse(output: &str) -> Self {
        let mut tips = Self::default();
        for line in output.lines() {
            let mut fields = line.split_whitespace();
            let (Some(sha), Some(refname)) = (fields.next(), fields.next()) else {
                continue;
            };
            if let Some(branch) = refname.strip_prefix("refs/heads/") {
                tips.local.insert(branch.to_string(), sha.to_string());
            } else if let Some(remote) = refname.strip_prefix("refs/remotes/") {
                if !remote.ends_with("/HEAD") {
                    tips.remote.insert(remote.to_string(), sha.to_string());
                } else if let Some(target) = fields.next().and_then(|target| target.strip_prefix("refs/remotes/")) {
                    tips.remote_heads.insert(remote.to_string(), target.to_string());
                }
            }
        }
        tips
    }

    pub fn local(&self, branch: &str) -> Option<&str> {
        self.local.get(branch).map(String::as_str)
    }

    pub fn remote(&self, name: &str) -> Option<&str> {
        self.remote.get(name).map(String::as_str)
    }
}

/// What `git for-each-ref --format='%(objectname) %(refname) %(symref)'
/// refs/heads refs/remotes` prints, read with `gix`: a symbolic ref names the
/// object its target resolves to, and one whose target does not resolve is
/// left out, as Git leaves out a broken ref. `None` when `gix` cannot read
/// every ref (or a name is not UTF-8), for Git to read instead.
fn for_each_ref_in_process(repo: &Path) -> Option<String> {
    let repo = crate::git_metadata::open(repo)?;
    let platform = repo.references().ok()?;
    let mut output = String::new();
    for prefix in ["refs/heads/", "refs/remotes/"] {
        for reference in platform.prefixed(prefix).ok()? {
            let mut reference = reference.ok()?;
            let name = std::str::from_utf8(reference.name().as_bstr()).ok()?.to_string();
            let symref = match reference.target() {
                gix::refs::TargetRef::Symbolic(target) => std::str::from_utf8(target.as_bstr()).ok()?.to_string(),
                gix::refs::TargetRef::Object(_) => String::new(),
            };
            let Ok(id) = reference.follow_to_object() else {
                continue;
            };
            output.push_str(&format!("{id} {name} {symref}\n"));
        }
    }
    Some(output)
}

/// One ref read: the tips it found, whether `for-each-ref` succeeded, and
/// when it ran.
#[derive(Debug, Clone, Default)]
pub struct RefSnapshot {
    tips: RefTips,
    succeeded: bool,
    read_at: u64,
}

impl RefSnapshot {
    /// `tips` is `None` for a failed read; `read_at` is Unix seconds just
    /// before the read.
    pub fn new(tips: Option<RefTips>, read_at: u64) -> Self {
        Self { succeeded: tips.is_some(), tips: tips.unwrap_or_default(), read_at }
    }

    /// Reads the current repository's tips ([`RefTips::read`]).
    pub fn read() -> Self {
        Self::read_in(Path::new("."))
    }

    /// Reads the tips of the repository at `repo` ([`RefTips::read_in`]).
    pub fn read_in(repo: &Path) -> Self {
        let read_at = unix_now();
        Self::new(RefTips::read_in(repo), read_at)
    }

    /// The tips read; empty when the read failed.
    pub fn tips(&self) -> &RefTips {
        &self.tips
    }

    /// `for-each-ref` succeeded, so a branch missing from [`Self::tips`] is
    /// deleted.
    pub fn succeeded(&self) -> bool {
        self.succeeded
    }

    /// Unix seconds just before the read.
    pub fn read_at(&self) -> u64 {
        self.read_at
    }

    /// Both reads succeeded and found the same complete local,
    /// remote-tracking, and remote `HEAD` maps, so an addition or deletion
    /// counts as a change. A failed read is not an empty repository: it
    /// matches nothing, not even itself.
    pub fn matches(&self, other: &Self) -> bool {
        self.succeeded && other.succeeded && self.tips == other.tips
    }
}

pub use sniff::filesystem::git::{Comparison, MergeState};

/// The branch comparisons of one listing, each worked out at most once however
/// many columns, gathers, and threads ask for it. Nothing outlives the listing:
/// a merge driver or repository setting that changed is seen by the next one.
#[derive(Debug)]
pub struct ListingComparisons {
    /// `None` when the repository's comparison inputs could not be read, which
    /// makes every comparison unavailable.
    context: Option<ComparisonContext>,
    pairs: Mutex<HashMap<(String, String), Arc<Pair>>>,
}

/// What is known of one `(target, branch)` pair. A failure is an answer too,
/// so one listing never shows two different ones.
#[derive(Debug, Default)]
struct Pair {
    comparison: OnceLock<Option<Comparison>>,
    line: OnceLock<Option<LineSteps>>,
}

impl ListingComparisons {
    /// Captures the comparison inputs of the repository containing `repo`.
    pub(crate) fn capture(repo: &Path) -> Self {
        Self { context: capture_context(repo), pairs: Mutex::default() }
    }

    /// Captures the inputs again and reports whether they changed. The answers
    /// so far are kept only when they did not.
    pub(crate) fn recapture(&mut self, repo: &Path) -> bool {
        let context = capture_context(repo);
        let unchanged = match (&self.context, &context) {
            (Some(before), Some(now)) => before.same_inputs(now),
            (None, None) => true,
            _ => false,
        };
        if !unchanged {
            *self = Self { context, pairs: Mutex::default() };
        }
        !unchanged
    }

    /// `branch_sha` measured against `target_sha`, and whether merging it into
    /// the target would conflict. `None` when the history could not be counted.
    pub fn compare(&self, target_sha: &str, branch_sha: &str) -> Option<Comparison> {
        *self.pair(target_sha, branch_sha).comparison.get_or_init(|| {
            let context = self.context.as_ref()?;
            let range = format!("{target_sha}...{branch_sha}");
            crate::questions::ask(&["rev-list", "--left-right", "--count", &range]).ok()?;
            context.compare(branch_sha, target_sha, MergeDirection::IntoTarget, Prediction::Requested).ok()
        })
    }

    /// The first-parent steps from `branch_sha` to `target_sha`, which must
    /// descend from it.
    pub fn line_steps(&self, target_sha: &str, branch_sha: &str) -> Option<LineSteps> {
        *self.pair(target_sha, branch_sha).line.get_or_init(|| {
            let context = self.context.as_ref()?;
            let range = format!("{branch_sha}..{target_sha}");
            crate::questions::ask(&["rev-list", "--first-parent", "--parents", &range]).ok()?;
            let parents = context.first_parent_rows(branch_sha, target_sha).ok()?;
            Some(LineSteps {
                commits: parents.len(),
                merges: parents.iter().filter(|parents| **parents > 1).count(),
            })
        })
    }

    /// Whether `descendant` contains `ancestor`; `false` when that is unknown.
    pub(crate) fn is_ancestor(&self, ancestor: &str, descendant: &str) -> bool {
        self.context.as_ref().is_some_and(|context| context.is_ancestor(ancestor, descendant).unwrap_or(false))
    }

    /// The lock covers the lookup alone, so different pairs are worked out
    /// side by side.
    fn pair(&self, target_sha: &str, branch_sha: &str) -> Arc<Pair> {
        let mut pairs = self.pairs.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(pairs.entry((target_sha.to_string(), branch_sha.to_string())).or_default())
    }
}

fn capture_context(repo: &Path) -> Option<ComparisonContext> {
    let repo = GitRepo::discover(repo).ok()??;
    let context = ComparisonContext::capture(&repo, MergePolicy::LiveDrivers).ok()?;
    Some(context.with_spawn_observer(count_git_process))
}

fn count_git_process(_args: &[&str]) {
    crate::git::calls::started();
    #[cfg(any(test, feature = "count-git"))]
    crate::git::recorder::record(_args);
}

/// The local default branch measured against its **local tracking ref**
/// `origin/<default>`, as of the last fetch: the comparison that opens the
/// caption above the table.
/// Nothing here comes from the live remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caption {
    /// The local default branch, e.g. `main`.
    pub local: String,
    /// Its local tracking ref, e.g. `origin/main`.
    pub remote: String,
    /// The tracking ref's tip, from the same ref snapshot as the counts.
    pub tracking_sha: String,
    /// Local commits the tracking ref lacks.
    pub ahead: usize,
    /// Tracking-ref commits the local branch lacks.
    pub behind: usize,
    /// When behind: the tracking ref's own line (first-parent chain) from
    /// the local tip, which is shorter than `behind` when merges brought the
    /// rest in. `None` when not behind or Git couldn't say.
    pub behind_on_line: Option<LineSteps>,
}

pub use crate::cache::LineSteps;

/// How [`Caption`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptionState {
    InSync,
    Ahead(usize),
    Behind(usize),
    Diverged { ahead: usize, behind: usize },
}

impl Caption {
    pub fn state(&self) -> CaptionState {
        match (self.ahead, self.behind) {
            (0, 0) => CaptionState::InSync,
            (ahead, 0) => CaptionState::Ahead(ahead),
            (0, behind) => CaptionState::Behind(behind),
            (ahead, behind) => CaptionState::Diverged { ahead, behind },
        }
    }
}

/// A row's `-> parent` answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentComparison {
    /// No fork-origin record, or the parent is the default branch (the
    /// `-> {default}` column already answers it).
    NotApplicable,
    /// The recorded parent branch no longer exists.
    Deleted,
    /// Measured against the parent's tip. `None` when git failed.
    Compared(Option<Comparison>),
}

/// The comparisons for one branch in the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BranchComparisons {
    /// Against the default-branch target. `None` on the default branch
    /// itself, without a target, or when git failed.
    pub target: Option<Comparison>,
    pub parent: ParentComparison,
}

/// What a tree row names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeNode {
    Branch { name: String, is_default: bool },
    /// A recorded fork parent that no longer exists.
    DeletedBranch(String),
    /// A detached worktree, by its HEAD's first seven hex characters.
    Detached(String),
}

/// One row of the Branch column's tree, in display order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeRow {
    pub node: TreeNode,
    /// Index into the listing's worktree entries; `None` for a parent row
    /// that has no worktree.
    pub worktree: Option<usize>,
    /// The tree parent's branch name; `None` at the root level.
    pub parent: Option<String>,
    /// The tree parent is a deleted branch.
    pub parent_deleted: bool,
    /// For each ancestor below the root, outermost first: whether it has
    /// later siblings, so its vertical guide continues past this row. Empty at
    /// depths 0 and 1.
    pub guides: Vec<bool>,
    /// 0 at the root level.
    pub depth: usize,
    /// The last of its siblings.
    pub last: bool,
}

impl TreeRow {
    /// The branch this row names, when it names an existing one.
    pub fn branch(&self) -> Option<&str> {
        match &self.node {
            TreeNode::Branch { name, .. } => Some(name),
            _ => None,
        }
    }
}

/// Builds the Branch column's tree from the worktrees and fork-origin records.
///
/// - The default branch is the first root when it exists locally or a record
///   names it.
/// - A branch sits under its recorded parent. A parent without a worktree
///   still gets a row; a deleted parent gets a [`TreeNode::DeletedBranch`]
///   root. A branch without a record, or caught in a record cycle, is a root.
/// - Siblings follow the records' creation time, then name. Roots after the
///   default branch follow worktree order, then deleted parents by name, then
///   detached worktrees.
/// - Two worktrees on one branch give that branch two rows.
pub fn build_tree(
    entries: &[WorktreeEntry],
    default_branch: &str,
    local_branches: &BTreeMap<String, String>,
    forks: &ForkOriginStore,
) -> Vec<TreeRow> {
    let exists = |branch: &str| local_branches.contains_key(branch);

    let mut worktrees: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, entry) in entries.iter().enumerate() {
        if let Some(branch) = entry.branch.as_deref() {
            worktrees.entry(branch).or_default().push(index);
        }
    }

    // Every branch with a worktree, plus each recorded ancestor.
    let mut parent_of: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut pending: Vec<String> = worktrees.keys().map(|b| b.to_string()).collect();
    if exists(default_branch) {
        pending.push(default_branch.to_string());
    }
    while let Some(branch) = pending.pop() {
        if parent_of.contains_key(&branch) {
            continue;
        }
        let parent = if branch == default_branch || !exists(&branch) {
            None
        } else {
            forks
                .get(&branch)
                .map(|origin| origin.base_branch.clone())
                .filter(|parent| *parent != branch)
        };
        if let Some(parent) = &parent {
            pending.push(parent.clone());
        }
        parent_of.insert(branch, parent);
    }

    // A record cycle would hide its branches from every root; cut it where
    // the walk first returns to its start.
    let names: Vec<String> = parent_of.keys().cloned().collect();
    for name in &names {
        let mut seen = HashSet::from([name.clone()]);
        let mut cursor = parent_of[name].clone();
        while let Some(current) = cursor {
            if !seen.insert(current.clone()) {
                if current == *name {
                    parent_of.insert(name.clone(), None);
                }
                break;
            }
            cursor = parent_of.get(&current).cloned().flatten();
        }
    }

    let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (branch, parent) in &parent_of {
        if let Some(parent) = parent {
            children.entry(parent.clone()).or_default().push(branch.clone());
        }
    }
    let creation = |branch: &str| forks.get(branch).map(|origin| origin.created_at);
    for siblings in children.values_mut() {
        siblings.sort_by(|a, b| (creation(a), a).cmp(&(creation(b), b)));
    }

    let first_worktree = |branch: &str| {
        worktrees
            .get(branch)
            .and_then(|indices| indices.first().copied())
            .unwrap_or(usize::MAX)
    };
    let mut roots: Vec<String> = parent_of
        .iter()
        .filter(|(branch, parent)| parent.is_none() && *branch != default_branch)
        .map(|(branch, _)| branch.clone())
        .collect();
    roots.sort_by(|a, b| {
        (!exists(a), first_worktree(a), a).cmp(&(!exists(b), first_worktree(b), b))
    });
    if parent_of.contains_key(default_branch) {
        roots.insert(0, default_branch.to_string());
    }

    let mut rows = Vec::new();
    let context = Walk {
        default_branch,
        exists: &exists,
        worktrees: &worktrees,
        children: &children,
    };
    for root in &roots {
        context.emit(root, None, Vec::new(), 0, true, &mut rows);
    }

    for (index, entry) in entries.iter().enumerate() {
        if entry.branch.is_none() {
            let short = entry
                .head_sha
                .as_deref()
                .map(|sha| sha.chars().take(7).collect())
                .unwrap_or_default();
            rows.push(TreeRow {
                node: TreeNode::Detached(short),
                worktree: Some(index),
                parent: None,
                parent_deleted: false,
                guides: Vec::new(),
                depth: 0,
                last: true,
            });
        }
    }
    rows
}

struct Walk<'a> {
    default_branch: &'a str,
    exists: &'a dyn Fn(&str) -> bool,
    worktrees: &'a HashMap<&'a str, Vec<usize>>,
    children: &'a BTreeMap<String, Vec<String>>,
}

impl Walk<'_> {
    fn emit(
        &self,
        branch: &str,
        parent: Option<&str>,
        guides: Vec<bool>,
        depth: usize,
        last: bool,
        rows: &mut Vec<TreeRow>,
    ) {
        let node = if (self.exists)(branch) || branch == self.default_branch {
            TreeNode::Branch {
                name: branch.to_string(),
                is_default: branch == self.default_branch,
            }
        } else {
            TreeNode::DeletedBranch(branch.to_string())
        };
        let parent_deleted = parent.is_some_and(|parent| {
            parent != self.default_branch && !(self.exists)(parent)
        });
        let slots: Vec<Option<usize>> = match self.worktrees.get(branch) {
            Some(indices) => indices.iter().copied().map(Some).collect(),
            None => vec![None],
        };
        for worktree in slots {
            rows.push(TreeRow {
                node: node.clone(),
                worktree,
                parent: parent.map(str::to_string),
                parent_deleted,
                guides: guides.clone(),
                depth,
                last,
            });
        }

        let Some(kids) = self.children.get(branch) else {
            return;
        };
        let mut child_guides = guides;
        if depth >= 1 {
            child_guides.push(!last);
        }
        for (position, child) in kids.iter().enumerate() {
            let child_last = position + 1 == kids.len();
            self.emit(child, Some(branch), child_guides.clone(), depth + 1, child_last, rows);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::fork_origin::ForkOrigin;

    fn entry(path: &str, branch: Option<&str>, is_main: bool) -> WorktreeEntry {
        WorktreeEntry {
            path: PathBuf::from(path),
            branch: branch.map(str::to_string),
            head_sha: Some("a1b2c3d4e5f60718293a4b5c6d7e8f9012345678".to_string()),
            is_main,
            is_current: false,
            prunable: None,
        }
    }

    fn branches(names: &[&str]) -> BTreeMap<String, String> {
        names
            .iter()
            .map(|name| (name.to_string(), "0".repeat(40)))
            .collect()
    }

    fn forked(store: &mut ForkOriginStore, branch: &str, parent: &str, created_at: u64) {
        store.insert(
            branch,
            ForkOrigin {
                base_branch: parent.to_string(),
                base_sha: "0".repeat(40),
                created_at,
            },
        );
    }

    /// Each row as `indent + connector + label [@worktree]`, for readable
    /// assertions on the whole tree.
    fn outline(rows: &[TreeRow]) -> Vec<String> {
        rows.iter()
            .map(|row| {
                let mut line = String::new();
                for guide in &row.guides {
                    line.push_str(if *guide { "│  " } else { "   " });
                }
                if row.depth > 0 {
                    line.push_str(match (row.last, row.parent_deleted) {
                        (true, false) => "└─ ",
                        (false, false) => "├─ ",
                        (true, true) => "└┄ ",
                        (false, true) => "├┄ ",
                    });
                }
                match &row.node {
                    TreeNode::Branch { name, .. } => line.push_str(name),
                    TreeNode::DeletedBranch(name) => line.push_str(&format!("{name} (deleted)")),
                    TreeNode::Detached(sha) => line.push_str(&format!("detached @ {sha}")),
                }
                if let Some(index) = row.worktree {
                    line.push_str(&format!(" @{index}"));
                }
                line
            })
            .collect()
    }

    /// The spec's example table, row for row.
    #[test]
    fn the_spec_example_builds_the_spec_tree() {
        let entries = vec![
            entry("/r/base", Some("main"), true),
            entry("/r/fix-wt-ux", Some("fix/wt-ux"), false),
            entry("/r/feat-theme", Some("feat/theme"), false),
            entry("/r/feat-dark-fixes", Some("feat/dark-fixes"), false),
            entry("/r/old-cleanup", Some("chore/old-cleanup"), false),
            entry("/r/spike-parser", Some("spike/parser"), false),
            entry("/r/bisect", None, false),
        ];
        let local = branches(&[
            "main",
            "fix/wt-ux",
            "feat/theme",
            "feat/dark-fixes",
            "chore/old-cleanup",
            "spike/parser",
        ]);
        let mut forks = ForkOriginStore::default();
        forked(&mut forks, "fix/wt-ux", "main", 1);
        forked(&mut forks, "feat/theme", "main", 2);
        forked(&mut forks, "feat/dark-fixes", "feat/theme", 3);
        forked(&mut forks, "chore/old-cleanup", "main", 4);
        forked(&mut forks, "spike/parser", "experiments", 5);

        let rows = build_tree(&entries, "main", &local, &forks);
        assert_eq!(
            outline(&rows),
            [
                "main @0",
                "├─ fix/wt-ux @1",
                "├─ feat/theme @2",
                "│  └─ feat/dark-fixes @3",
                "└─ chore/old-cleanup @4",
                "experiments (deleted)",
                "└┄ spike/parser @5",
                "detached @ a1b2c3d @6",
            ]
        );
        assert_eq!(rows[3].parent.as_deref(), Some("feat/theme"));
        assert_eq!(rows[1].parent.as_deref(), Some("main"));
        assert!(rows[6].parent_deleted);
        assert_eq!(rows[5].node, TreeNode::DeletedBranch("experiments".into()));
    }

    #[test]
    fn a_parent_without_a_worktree_still_gets_a_row() {
        let entries = vec![
            entry("/r/base", Some("main"), true),
            entry("/r/dark", Some("feat/dark"), false),
        ];
        let local = branches(&["main", "feat/theme", "feat/dark"]);
        let mut forks = ForkOriginStore::default();
        forked(&mut forks, "feat/theme", "main", 1);
        forked(&mut forks, "feat/dark", "feat/theme", 2);

        let rows = build_tree(&entries, "main", &local, &forks);
        assert_eq!(outline(&rows), ["main @0", "└─ feat/theme", "   └─ feat/dark @1"]);
    }

    #[test]
    fn the_default_branch_gets_a_row_when_the_base_checkout_is_elsewhere() {
        let entries = vec![
            entry("/r/base", Some("feat/x"), true),
            entry("/r/y", Some("feat/y"), false),
        ];
        let local = branches(&["main", "feat/x", "feat/y"]);
        let mut forks = ForkOriginStore::default();
        forked(&mut forks, "feat/x", "main", 1);

        let rows = build_tree(&entries, "main", &local, &forks);
        assert_eq!(outline(&rows), ["main", "└─ feat/x @0", "feat/y @1"]);
        assert_eq!(
            rows[0].node,
            TreeNode::Branch { name: "main".into(), is_default: true }
        );
    }

    #[test]
    fn branches_without_records_sit_at_the_root_in_worktree_order() {
        let entries = vec![
            entry("/r/base", Some("main"), true),
            entry("/r/b", Some("zeta"), false),
            entry("/r/a", Some("alpha"), false),
        ];
        let rows = build_tree(&entries, "main", &branches(&["main", "zeta", "alpha"]), &ForkOriginStore::default());
        assert_eq!(outline(&rows), ["main @0", "zeta @1", "alpha @2"]);
        assert!(rows.iter().all(|row| row.depth == 0 && row.parent.is_none()));
    }

    #[test]
    fn siblings_follow_creation_time_then_name() {
        let entries = vec![
            entry("/r/base", Some("main"), true),
            entry("/r/c", Some("c"), false),
            entry("/r/b", Some("b"), false),
            entry("/r/a", Some("a"), false),
        ];
        let mut forks = ForkOriginStore::default();
        forked(&mut forks, "c", "main", 1);
        forked(&mut forks, "b", "main", 2);
        forked(&mut forks, "a", "main", 2);
        let rows = build_tree(&entries, "main", &branches(&["main", "a", "b", "c"]), &forks);
        assert_eq!(outline(&rows), ["main @0", "├─ c @1", "├─ a @3", "└─ b @2"]);
    }

    #[test]
    fn guides_continue_only_past_ancestors_with_later_siblings() {
        let entries = vec![
            entry("/r/base", Some("main"), true),
            entry("/r/1", Some("one"), false),
            entry("/r/2", Some("one-a"), false),
            entry("/r/3", Some("one-a-i"), false),
            entry("/r/4", Some("two"), false),
            entry("/r/5", Some("two-a"), false),
            entry("/r/6", Some("two-a-i"), false),
        ];
        let mut forks = ForkOriginStore::default();
        forked(&mut forks, "one", "main", 1);
        forked(&mut forks, "one-a", "one", 2);
        forked(&mut forks, "one-a-i", "one-a", 3);
        forked(&mut forks, "two", "main", 4);
        forked(&mut forks, "two-a", "two", 5);
        forked(&mut forks, "two-a-i", "two-a", 6);
        let local = branches(&["main", "one", "one-a", "one-a-i", "two", "two-a", "two-a-i"]);

        let rows = build_tree(&entries, "main", &local, &forks);
        assert_eq!(
            outline(&rows),
            [
                "main @0",
                "├─ one @1",
                "│  └─ one-a @2",
                "│     └─ one-a-i @3",
                "└─ two @4",
                "   └─ two-a @5",
                "      └─ two-a-i @6",
            ]
        );
    }

    #[test]
    fn a_record_cycle_cannot_hide_branches() {
        let entries = vec![
            entry("/r/base", Some("main"), true),
            entry("/r/a", Some("a"), false),
            entry("/r/b", Some("b"), false),
        ];
        let mut forks = ForkOriginStore::default();
        forked(&mut forks, "a", "b", 1);
        forked(&mut forks, "b", "a", 2);
        let rows = build_tree(&entries, "main", &branches(&["main", "a", "b"]), &forks);

        let named: HashSet<&str> = rows.iter().filter_map(TreeRow::branch).collect();
        assert_eq!(named, HashSet::from(["main", "a", "b"]));
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn a_record_naming_the_branch_itself_is_ignored() {
        let entries = vec![entry("/r/base", Some("main"), true), entry("/r/a", Some("a"), false)];
        let mut forks = ForkOriginStore::default();
        forked(&mut forks, "a", "a", 1);
        let rows = build_tree(&entries, "main", &branches(&["main", "a"]), &forks);
        assert_eq!(outline(&rows), ["main @0", "a @1"]);
    }

    #[test]
    fn two_worktrees_on_one_branch_give_two_rows() {
        let entries = vec![
            entry("/r/base", Some("main"), true),
            entry("/r/a1", Some("a"), false),
            entry("/r/a2", Some("a"), false),
        ];
        let mut forks = ForkOriginStore::default();
        forked(&mut forks, "a", "main", 1);
        let rows = build_tree(&entries, "main", &branches(&["main", "a"]), &forks);
        assert_eq!(outline(&rows), ["main @0", "└─ a @1", "└─ a @2"]);
    }

    #[test]
    fn detached_worktrees_come_last_at_the_root() {
        let mut detached = entry("/r/d", None, false);
        detached.head_sha = Some("ffffffffeeeeeee".to_string());
        let entries = vec![detached, entry("/r/base", Some("main"), true)];
        let rows = build_tree(&entries, "main", &branches(&["main"]), &ForkOriginStore::default());
        assert_eq!(outline(&rows), ["main @1", "detached @ fffffff @0"]);
    }

    #[test]
    fn ref_tips_parse_local_and_remote_branches_and_skip_symbolic_heads() {
        let output = "\
1111111111111111111111111111111111111111 refs/heads/main
2222222222222222222222222222222222222222 refs/heads/feat/theme
3333333333333333333333333333333333333333 refs/remotes/origin/HEAD
3333333333333333333333333333333333333333 refs/remotes/origin/main
malformed
";
        let tips = RefTips::parse(output);
        assert_eq!(tips.local("main"), Some("1111111111111111111111111111111111111111"));
        assert_eq!(tips.local("feat/theme"), Some("2222222222222222222222222222222222222222"));
        assert_eq!(tips.remote("origin/main"), Some("3333333333333333333333333333333333333333"));
        assert_eq!(tips.remote("origin/HEAD"), None);
        assert_eq!(tips.local.len(), 2);
        assert_eq!(tips.remote.len(), 1);
    }

    #[test]
    fn ref_tips_record_where_a_symbolic_remote_head_points() {
        let output = "\
3333333333333333333333333333333333333333 refs/remotes/origin/HEAD refs/remotes/origin/main
3333333333333333333333333333333333333333 refs/remotes/origin/main 
";
        let tips = RefTips::parse(output);
        assert_eq!(tips.remote_heads.get("origin/HEAD").map(String::as_str), Some("origin/main"));
        assert_eq!(tips.remote("origin/HEAD"), None, "the symbolic name is never a tip of its own");
    }

    #[test]
    fn only_two_successful_reads_of_equal_maps_match() {
        let tips = |output: &str| Some(RefTips::parse(output));
        let base = "1111111111111111111111111111111111111111 refs/heads/main\n\
                    1111111111111111111111111111111111111111 refs/remotes/origin/main\n";
        let advanced = "1111111111111111111111111111111111111111 refs/heads/main\n\
                        2222222222222222222222222222222222222222 refs/remotes/origin/main\n";
        let added = format!("{base}3333333333333333333333333333333333333333 refs/remotes/origin/feat\n");
        let deleted = "1111111111111111111111111111111111111111 refs/heads/main\n";
        let initial = RefSnapshot::new(tips(base), 1);

        assert!(initial.matches(&RefSnapshot::new(tips(base), 2)), "same maps, later read");
        for (changed, label) in [(advanced, "advance"), (added.as_str(), "addition"), (deleted, "deletion")] {
            assert!(!initial.matches(&RefSnapshot::new(tips(changed), 2)), "{label}");
        }
        let failed = RefSnapshot::new(None, 2);
        assert!(!failed.succeeded() && failed.tips() == &RefTips::default());
        assert!(!initial.matches(&failed) && !failed.matches(&initial), "a failed final or initial read");
        assert!(!failed.matches(&failed.clone()), "two failed reads are not two empty repositories");
        let empty = RefSnapshot::new(tips(""), 2);
        assert!(empty.matches(&RefSnapshot::new(tips(""), 3)), "an empty repository read twice is unchanged");
    }

    #[test]
    fn caption_states_cover_every_direction() {
        let caption = |ahead, behind| Caption {
            local: "main".into(),
            remote: "origin/main".into(),
            tracking_sha: "f".repeat(40),
            ahead,
            behind,
            behind_on_line: None,
        }
        .state();
        assert_eq!(caption(0, 0), CaptionState::InSync);
        assert_eq!(caption(0, 7), CaptionState::Behind(7));
        assert_eq!(caption(3, 0), CaptionState::Ahead(3));
        assert_eq!(caption(3, 7), CaptionState::Diverged { ahead: 3, behind: 7 });
    }
}

/// `list_worktrees` against real repositories with a local bare `origin`.
#[cfg(test)]
mod repo_tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::fork_origin::{ForkOrigin, fork_origin_path, record};
    use crate::git::recorder;
    use crate::remove::test_support::TestRepo;
    use crate::worktree::{WorktreeList, list_worktrees};

    struct DirGuard(PathBuf);

    impl DirGuard {
        fn enter(dir: &Path) -> Self {
            let old = std::env::current_dir().expect("cwd");
            std::env::set_current_dir(dir).expect("enter repo");
            Self(old)
        }
    }

    impl Drop for DirGuard {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.0);
        }
    }

    /// Removes the repository's fork store when dropped.
    struct StoreCleanup(Vec<PathBuf>);

    impl Drop for StoreCleanup {
        fn drop(&mut self) {
            for path in &self.0 {
                let _ = fs::remove_file(path);
            }
        }
    }

    fn stores(repo: &TestRepo) -> StoreCleanup {
        let paths = vec![fork_origin_path(&repo.path()).unwrap()];
        for path in &paths {
            let _ = fs::remove_file(path);
        }
        StoreCleanup(paths)
    }

    fn fork(repo: &TestRepo, branch: &str, parent: &str, created_at: u64) {
        let origin = ForkOrigin {
            base_branch: parent.to_string(),
            base_sha: repo.sha(parent),
            created_at,
        };
        record(&fork_origin_path(&repo.path()).unwrap(), branch, origin).unwrap();
    }

    fn comparisons(list: &WorktreeList, branch: &str) -> BranchComparisons {
        *list
            .comparisons
            .get(branch)
            .unwrap_or_else(|| panic!("no comparisons for {branch}: {:?}", list.comparisons))
    }

    fn target_state(list: &WorktreeList, branch: &str) -> MergeState {
        comparisons(list, branch).target.expect("target comparison").merge_state()
    }

    fn caption_state(list: &WorktreeList) -> Option<CaptionState> {
        list.caption.as_ref().map(Caption::state)
    }

    /// The in-process ref read gives what `git for-each-ref` prints, line for
    /// line: loose, packed, and symbolic refs, a remote ref naming an annotated
    /// tag, a broken symbolic ref, and from a linked checkout.
    #[test]
    fn ref_tips_read_in_process_match_git_for_each_ref() {
        let repo = TestRepo::new();
        let linked = repo.add_linked_worktree("topic");
        let lines = |output: &str| {
            let mut lines: Vec<String> = output.lines().map(|line| line.trim_end().to_string()).filter(|line| !line.is_empty()).collect();
            lines.sort();
            lines
        };
        let check = |case: &str| {
            for from in [repo.path(), linked.clone()] {
                let git = repo.git_in(&from, &["for-each-ref", RefTips::FORMAT, "refs/heads", "refs/remotes"]);
                let read = for_each_ref_in_process(&from).expect("gix reads the refs");
                assert_eq!(lines(&read), lines(&git), "{case} from {from:?}");
                assert_eq!(RefTips::read_in(&from), Some(RefTips::parse(&git)), "{case} from {from:?}");
            }
        };
        repo.git(&["branch", "feat/x"]);
        repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
        repo.git(&["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
        repo.git(&["tag", "-a", "-m", "annotated", "v1"]);
        repo.git(&["update-ref", "refs/remotes/origin/tagged", "refs/tags/v1"]);
        repo.git(&["symbolic-ref", "refs/heads/alias", "refs/heads/main"]);
        check("loose");
        repo.git(&["pack-refs", "--all"]);
        check("packed");
        repo.git(&["update-ref", "refs/heads/later", "HEAD"]);
        repo.git(&["update-ref", "refs/remotes/origin/main", "feat/x"]);
        check("packed and loose");
        repo.git(&["symbolic-ref", "refs/remotes/upstream/HEAD", "refs/remotes/upstream/gone"]);
        check("a broken symbolic ref");
    }

    /// One merge on `main`'s own line brings in two side commits: the line
    /// is one step, a merge, though `main` gained three commits.
    #[test]
    #[serial_test::serial]
    fn line_steps_count_only_the_first_parent_line_and_its_merges() {
        let repo = TestRepo::new();
        let _guard = DirGuard::enter(&repo.path());
        let base = repo.sha("HEAD");
        repo.git(&["checkout", "-q", "-b", "side"]);
        repo.commit("s1.txt");
        repo.commit("s2.txt");
        repo.git(&["checkout", "-q", "main"]);
        repo.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
        let merged = repo.sha("HEAD");
        let run = ListingComparisons::capture(&repo.path());
        assert_eq!(run.line_steps(&merged, &base), Some(LineSteps { commits: 1, merges: 1 }));
        let after = repo.commit("d1.txt");
        assert_eq!(run.line_steps(&after, &base), Some(LineSteps { commits: 2, merges: 1 }));
        assert_eq!(run.line_steps(&after, &after), Some(LineSteps { commits: 0, merges: 0 }));
    }

    #[test]
    #[serial_test::serial]
    fn the_caption_and_target_follow_origin_in_every_direction() {
        let repo = TestRepo::with_origin();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());
        let feature = repo.add_worktree("fix/x", "fix-x", "main");
        repo.commit_in(&feature, "fix.txt");

        // In sync: the local tip is the target.
        let list = list_worktrees().unwrap();
        assert_eq!(caption_state(&list), Some(CaptionState::InSync));
        let target = list.target.clone().unwrap();
        assert_eq!((target.reference.as_str(), target.diverged), ("main", false));
        assert_eq!(list.caption.as_ref().unwrap().remote, "origin/main");
        let fetched_tip = repo.sha("origin/main");
        assert_eq!(list.caption.as_ref().unwrap().tracking_sha, fetched_tip);

        // The caption reads only the local tracking ref: a push nobody has
        // fetched leaves it in sync, at the old tracking tip.
        let pushed = repo.push_commit_to_origin("main", "upstream.txt");
        let list = list_worktrees().unwrap();
        assert_eq!(caption_state(&list), Some(CaptionState::InSync));
        assert_eq!(list.caption.as_ref().unwrap().tracking_sha, fetched_tip);

        // PR-driven: origin moved on; the column compares against origin.
        repo.git(&["fetch", "-q", "origin"]);
        let list = list_worktrees().unwrap();
        assert_eq!(caption_state(&list), Some(CaptionState::Behind(1)));
        assert_eq!(list.caption.as_ref().unwrap().tracking_sha, pushed);
        assert_eq!(list.target.as_ref().unwrap().reference, "origin/main");
        assert_eq!(list.target.as_ref().unwrap().sha, repo.sha("origin/main"));
        assert_eq!(comparisons(&list, "fix/x").target.unwrap().behind, 1);

        // Diverged: origin is the target and says so.
        repo.commit("local.txt");
        let list = list_worktrees().unwrap();
        assert_eq!(caption_state(&list), Some(CaptionState::Diverged { ahead: 1, behind: 1 }));
        assert!(list.target.as_ref().unwrap().diverged);
        assert_eq!(list.target.as_ref().unwrap().reference, "origin/main");

        // Gitflow-style: local ahead; the local tip is the target.
        repo.git(&["reset", "-q", "--hard", "origin/main"]);
        repo.commit("gitflow.txt");
        let list = list_worktrees().unwrap();
        assert_eq!(caption_state(&list), Some(CaptionState::Ahead(1)));
        assert_eq!(list.target.as_ref().unwrap().reference, "main");
    }

    #[test]
    #[serial_test::serial]
    fn the_target_column_reports_clean_and_conflicts() {
        let repo = TestRepo::new();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());

        let merged = repo.add_worktree("chore/merged", "merged", "main");
        repo.commit_in(&merged, "merged.txt");
        repo.git(&["merge", "-q", "--ff-only", "chore/merged"]);

        let clean = repo.add_worktree("feat/clean", "clean", "main");
        repo.commit_in(&clean, "clean.txt");

        let conflicting = repo.add_worktree("feat/conflict", "conflict", "main");
        fs::write(conflicting.join("README.md"), "theirs\n").unwrap();
        repo.git_in(&conflicting, &["commit", "-q", "-am", "theirs"]);
        fs::write(repo.path().join("README.md"), "ours\n").unwrap();
        repo.git(&["commit", "-q", "-am", "ours"]);

        let list = list_worktrees().unwrap();
        let merged = comparisons(&list, "chore/merged").target.expect("target comparison");
        assert_eq!(merged.ahead, 0, "chore/merged has nothing to merge");
        assert_eq!(merged.merge_state(), MergeState::Clean);
        assert_eq!(target_state(&list, "feat/clean"), MergeState::Clean);
        assert_eq!(target_state(&list, "feat/conflict"), MergeState::Conflicts);
        assert!(!list.comparisons.contains_key("main"), "the default row has no comparison");
        assert_eq!(list.caption, None, "no remote, no caption");
        for branch in ["chore/merged", "feat/clean", "feat/conflict"] {
            assert_eq!(comparisons(&list, branch).parent, ParentComparison::NotApplicable);
        }
    }

    /// Moves `rev`'s blob out of the object store and returns
    /// `(where it is now, where it belongs)`.
    fn hide_blob(repo: &TestRepo, rev: &str) -> (PathBuf, PathBuf) {
        let blob = repo.sha(rev);
        let object = repo.path().join(".git/objects").join(&blob[..2]).join(&blob[2..]);
        let aside = repo.path().join(".git/aside");
        fs::rename(&object, &aside).unwrap();
        (aside, object)
    }

    /// `main` and `feat/x` change different lines of `shared.txt`, so
    /// predicting their clean merge reads both blobs.
    fn diverged_in_one_file(repo: &TestRepo) {
        fs::write(repo.path().join("shared.txt"), "1\n2\n3\n4\n5\n6\n7\n").unwrap();
        repo.git(&["add", "shared.txt"]);
        repo.git(&["commit", "-q", "-m", "shared"]);
        let feature = repo.add_worktree("feat/x", "x", "main");
        fs::write(feature.join("shared.txt"), "one\n2\n3\n4\n5\n6\n7\n").unwrap();
        repo.git_in(&feature, &["commit", "-q", "-am", "theirs"]);
        fs::write(repo.path().join("shared.txt"), "1\n2\n3\n4\n5\n6\nseven\n").unwrap();
        repo.git(&["commit", "-q", "-am", "ours"]);
    }

    /// `(comparisons asked, merges Git tried)` while `work` ran, and its result.
    fn comparison_work<T>(work: impl FnOnce() -> T) -> ((usize, usize), T) {
        crate::questions::start_recording();
        recorder::start_recording();
        let result = work();
        let calls = recorder::finish_recording();
        let asked = crate::questions::finish_recording();
        let counts = recorder::count_matching(&asked, |args| args.starts_with(&["rev-list".into(), "--left-right".into()]));
        let merges = recorder::count_matching(&calls, |args| args[0] == "merge-tree");
        assert_eq!(recorder::count_matching(&calls, |args| args[0] == "rev-list"), 0, "counted in-process: {calls:?}");
        ((counts, merges), result)
    }

    /// A merge Git could not try keeps its commit counts and is not reported
    /// as a conflict. The listing that found it keeps that answer; the next one
    /// tries again.
    #[test]
    #[serial_test::serial]
    fn a_merge_git_cannot_try_is_unknown_for_that_listing_only() {
        let repo = TestRepo::new();
        diverged_in_one_file(&repo);
        let (main, feature) = (repo.sha("main"), repo.sha("feat/x"));
        let (aside, object) = hide_blob(&repo, "feat/x:shared.txt");

        let run = ListingComparisons::capture(&repo.path());
        let (work, unknown) = comparison_work(|| run.compare(&main, &feature).expect("the counts are known"));
        assert_eq!((unknown.ahead, unknown.behind), (1, 1));
        assert_eq!(unknown.merge_state(), MergeState::Unknown);
        assert_eq!(work, (1, 1));

        fs::rename(&aside, &object).unwrap();
        let (work, again) = comparison_work(|| run.compare(&main, &feature));
        assert_eq!((work, again), ((0, 0), Some(unknown)), "one listing gives one answer");
        let next = ListingComparisons::capture(&repo.path()).compare(&main, &feature).unwrap();
        assert_eq!(next.merge_state(), MergeState::Clean);
    }

    #[test]
    #[serial_test::serial]
    fn unrelated_histories_do_not_merge() {
        let repo = TestRepo::new();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());
        let pages = repo.add_worktree("pages", "pages", "main");
        repo.git_in(&pages, &["checkout", "-q", "--orphan", "unrelated"]);
        repo.git_in(&pages, &["commit", "-q", "-m", "unrelated"]);

        let list = list_worktrees().unwrap();

        assert_eq!(target_state(&list, "unrelated"), MergeState::Conflicts);
    }

    /// The caption, the target column, and the parent column may ask for one
    /// pair at once, from different threads.
    #[test]
    #[serial_test::serial]
    fn threads_asking_for_one_pair_share_one_computation() {
        let repo = TestRepo::new();
        diverged_in_one_file(&repo);
        let (main, feature, missing) = (repo.sha("main"), repo.sha("feat/x"), "0".repeat(40));
        let run = ListingComparisons::capture(&repo.path());
        let ask_together = |branch: &str| {
            let start = std::sync::Barrier::new(8);
            std::thread::scope(|scope| {
                let threads: Vec<_> = (0..8)
                    .map(|_| {
                        scope.spawn(|| {
                            start.wait();
                            run.compare(&main, branch)
                        })
                    })
                    .collect();
                threads.into_iter().map(|thread| thread.join().unwrap()).collect::<Vec<_>>()
            })
        };

        let (work, answers) = comparison_work(|| ask_together(&feature));
        assert_eq!(work, (1, 1));
        assert_eq!(answers, [Some(Comparison { ahead: 1, behind: 1, is_clean: Some(true) }); 8]);

        let (work, failures) = comparison_work(|| ask_together(&missing));
        assert_eq!(work, (1, 0), "a failure is shared too");
        assert_eq!(failures, [None; 8]);
    }

    /// `main` and `branch` both change `<branch>.txt`, which `driver` merges.
    fn diverged_under_a_driver(repo: &TestRepo, branches: &[&str], driver: &str) {
        crate::test_support::configure(&repo.path(), &[("merge.marked.driver", driver)]);
        let change = |dir: &Path, branch: &str, text: &str| {
            fs::write(dir.join(format!("{branch}.txt")), text).unwrap();
            repo.git_in(dir, &["add", "."]);
            repo.git_in(dir, &["commit", "-q", "-m", text.trim()]);
        };
        fs::write(repo.path().join(".gitattributes"), "*.txt merge=marked\n").unwrap();
        for branch in branches {
            change(&repo.path(), branch, "base\n");
        }
        for branch in branches {
            let worktree = repo.add_worktree(branch, branch, "main");
            change(&worktree, branch, "theirs\n");
        }
        for branch in branches {
            change(&repo.path(), branch, "ours\n");
        }
    }

    /// `dir` as a merge driver's shell command names it.
    fn shell_path(dir: &Path) -> String {
        dir.to_string_lossy().replace('\\', "/")
    }

    /// `wt list` promises what `git merge` would do, so it runs the
    /// repository's own drivers, on every listing.
    #[test]
    #[serial_test::serial]
    fn the_configured_merge_driver_decides_the_answer_of_every_listing() {
        let repo = TestRepo::new();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());
        let marker = repo.path().join(".git/driver-ran");
        diverged_under_a_driver(&repo, &["driven"], &format!("echo ran >> '{}'", shell_path(&marker)));

        for runs in 1..=2 {
            let list = list_worktrees().unwrap();
            assert_eq!(target_state(&list, "driven"), MergeState::Clean, "the driver accepts both sides' edit");
            assert_eq!(fs::read_to_string(&marker).unwrap().lines().count(), runs);
        }
    }

    /// Each merge's driver waits for the other's, so both succeed only when
    /// the two comparisons run at once.
    #[test]
    #[serial_test::serial]
    fn independent_pairs_are_compared_side_by_side() {
        let repo = TestRepo::new();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());
        let arrived = repo.path().join(".git/arrived");
        fs::create_dir(&arrived).unwrap();
        let dir = shell_path(&arrived);
        let driver = format!(
            "touch '{dir}/'%P; for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25; do \
             test -e '{dir}/one.txt' && test -e '{dir}/two.txt' && exit 0; sleep 0.2; done; exit 1"
        );
        diverged_under_a_driver(&repo, &["one", "two"], &driver);

        let list = list_worktrees().unwrap();

        assert_eq!([target_state(&list, "one"), target_state(&list, "two")], [MergeState::Clean; 2]);
    }

    /// Answers survive a second look at the repository only when nothing that
    /// could change them did.
    #[test]
    #[serial_test::serial]
    fn recaptured_inputs_keep_or_drop_every_answer() {
        let repo = TestRepo::new();
        diverged_in_one_file(&repo);
        let (main, feature) = (repo.sha("main"), repo.sha("feat/x"));
        let mut run = ListingComparisons::capture(&repo.path());
        let first = run.compare(&main, &feature);

        assert!(!run.recapture(&repo.path()));
        assert_eq!(comparison_work(|| run.compare(&main, &feature)), ((0, 0), first), "same inputs");

        crate::test_support::configure(&repo.path(), &[("merge.marked.driver", "false")]);
        assert!(run.recapture(&repo.path()));
        assert_eq!(comparison_work(|| run.compare(&main, &feature)), ((1, 1), first), "a new merge driver");
    }

    /// Without the repository's inputs nothing is guessed, and a repository
    /// that becomes readable is noticed.
    #[test]
    #[serial_test::serial]
    fn unreadable_inputs_make_comparisons_unavailable() {
        let repo = TestRepo::new();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());
        diverged_in_one_file(&repo);
        let (main, feature) = (repo.sha("main"), repo.sha("feat/x"));
        let shallow = repo.path().join(".git/shallow");
        fs::write(&shallow, "not a commit\n").unwrap();

        let mut run = ListingComparisons::capture(&repo.path());
        assert_eq!(run.compare(&main, &feature), None);
        assert_eq!(run.line_steps(&main, &main), None);
        assert!(!run.is_ancestor(&main, &main));
        assert!(!run.recapture(&repo.path()), "still unreadable");

        fs::remove_file(&shallow).unwrap();
        assert!(run.recapture(&repo.path()));
        assert!(run.compare(&main, &feature).is_some());
    }

    /// Earlier versions of `wt` kept comparisons in `<repo hash>.json`. Such a
    /// file is not believed, rewritten, or created.
    #[test]
    #[serial_test::serial]
    fn a_comparison_file_from_an_earlier_version_is_left_alone() {
        let repo = TestRepo::new();
        let old = crate::cache::repo_cache_file(&repo.path(), "json").unwrap();
        let _stores = stores(&repo);
        let _old = StoreCleanup(vec![old.clone()]);
        let _guard = DirGuard::enter(&repo.path());
        diverged_in_one_file(&repo);
        let live = Comparison { ahead: 1, behind: 1, is_clean: Some(true) };

        assert_eq!(comparisons(&list_worktrees().unwrap(), "feat/x").target, Some(live));
        assert!(!old.exists(), "no comparison is stored");

        let contradiction = format!(
            r#"{{"format_version":3,"entries":[{{"key":{{"target_tip_sha":"{}","branch_tip_sha":"{}","version":3}},"value":{{"ahead":7,"behind":9,"is_clean":false}}}}]}}"#,
            repo.sha("main"),
            repo.sha("feat/x"),
        );
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(&old, &contradiction).unwrap();
        assert_eq!(comparisons(&list_worktrees().unwrap(), "feat/x").target, Some(live));
        assert_eq!(fs::read_to_string(&old).unwrap(), contradiction);
    }

    #[test]
    #[serial_test::serial]
    fn the_parent_column_and_tree_follow_the_fork_records_and_prune_stale_ones() {
        let repo = TestRepo::new();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());

        let theme = repo.add_worktree("feat/theme", "feat-theme", "main");
        fork(&repo, "feat/theme", "main", 1);
        repo.commit_in(&theme, "theme.txt");
        let dark = repo.add_worktree("feat/dark", "feat-dark", "feat/theme");
        fork(&repo, "feat/dark", "feat/theme", 2);
        fs::write(dark.join("theme.txt"), "dark\n").unwrap();
        repo.git_in(&dark, &["commit", "-q", "-am", "dark"]);
        fs::write(theme.join("theme.txt"), "light\n").unwrap();
        repo.git_in(&theme, &["commit", "-q", "-am", "light"]);

        repo.git(&["branch", "experiments"]);
        let spike = repo.add_worktree("spike/parser", "spike-parser", "experiments");
        fork(&repo, "spike/parser", "experiments", 3);
        repo.commit_in(&spike, "spike.txt");
        repo.git(&["branch", "-D", "experiments"]);
        fork(&repo, "gone", "main", 4);

        let list = list_worktrees().unwrap();

        assert_eq!(comparisons(&list, "feat/theme").parent, ParentComparison::NotApplicable);
        match comparisons(&list, "feat/dark").parent {
            ParentComparison::Compared(Some(comparison)) => {
                assert_eq!(comparison.merge_state(), MergeState::Conflicts);
            }
            other => panic!("feat/dark should compare with feat/theme, got {other:?}"),
        }
        assert_eq!(comparisons(&list, "spike/parser").parent, ParentComparison::Deleted);

        let labels: Vec<(TreeNode, usize, Option<String>)> = list
            .tree
            .iter()
            .map(|row| (row.node.clone(), row.depth, row.parent.clone()))
            .collect();
        let branch = |name: &str, is_default: bool| TreeNode::Branch { name: name.into(), is_default };
        assert_eq!(
            labels,
            [
                (branch("main", true), 0, None),
                (branch("feat/theme", false), 1, Some("main".into())),
                (branch("feat/dark", false), 2, Some("feat/theme".into())),
                (TreeNode::DeletedBranch("experiments".into()), 0, None),
                (branch("spike/parser", false), 1, Some("experiments".into())),
            ]
        );

        // The deleted branch's own record was pruned; the orphan's was kept.
        let store = crate::fork_origin::ForkOriginStore::load_from(&fork_origin_path(&repo.path()).unwrap());
        assert!(store.get("gone").is_none());
        assert_eq!(store.get("spike/parser").unwrap().base_branch, "experiments");
        assert_eq!(store.len(), 3);
    }

    /// `wt list` reads the worktree state, waits on the remote, and only then
    /// prunes: a `wt create` during that wait must keep its fork record, even
    /// when a deleted branch's record makes the listing rewrite the store.
    #[test]
    #[serial_test::serial]
    fn a_fork_record_written_while_the_listing_waits_survives_its_prune() {
        let repo = TestRepo::new();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());
        fork(&repo, "gone", "main", 4);

        let mut list = crate::worktree::parse_worktree_state().unwrap();
        repo.git(&["branch", "fix/during-the-wait"]);
        fork(&repo, "fix/during-the-wait", "main", crate::pull_requests::unix_now());
        crate::worktree::fill_worktree_statuses(&mut list).unwrap();

        let store = crate::fork_origin::ForkOriginStore::load_from(&fork_origin_path(&repo.path()).unwrap());
        assert!(store.get("gone").is_none(), "the deleted branch's record was pruned");
        assert_eq!(store.get("fix/during-the-wait").map(|origin| origin.base_branch.as_str()), Some("main"));
    }

    /// A copy record for a worktree that no longer exists, which a commit
    /// prunes. Returns its path.
    fn stale_copy_record(repo: &TestRepo) -> PathBuf {
        let gone = repo.path().with_file_name("removed-worktree");
        let record = crate::copy_record::CopyRecord {
            format_version: 1,
            worktree: gone.clone(),
            admin_dir: gone.join("admin"),
            registration: "nonce".into(),
            source: repo.path(),
            source_label: "main".into(),
            files: Vec::new(),
        };
        let path = crate::copy_record::record_path(&repo.path(), &gone).unwrap();
        crate::copy_record::write_atomic(&path, &record).unwrap();
        path
    }

    /// `wt list` gathers while the worker may still fetch, and may discard
    /// that gather. Nothing is pruned until the accepted one is committed.
    #[test]
    #[serial_test::serial]
    fn gathers_prune_nothing_until_one_commit() {
        let repo = TestRepo::with_origin();
        let _stores = stores(&repo);
        let copy_record = stale_copy_record(&repo);
        let _guard = DirGuard::enter(&repo.path());
        let feature = repo.add_worktree("fix/x", "fix-x", "main");
        repo.commit_in(&feature, "fix.txt");
        fork(&repo, "gone", "main", 4);
        let forks = || crate::fork_origin::ForkOriginStore::load_from(&fork_origin_path(&repo.path()).unwrap());

        let mut list = crate::worktree::parse_worktree_state().unwrap();
        let initial = list.ref_snapshot().clone();
        let run = list.comparisons_for_run();
        let (dirty, first) = list.gather_local(initial.tips(), &run);
        assert_eq!(first.caption.as_ref().map(Caption::state), Some(CaptionState::InSync));

        // The fetch lands after the first gather.
        repo.push_commit_to_origin("main", "upstream.txt");
        repo.git(&["fetch", "-q", "origin"]);
        let after = RefSnapshot::read();
        assert!(!initial.matches(&after));
        let last = list.gather_ref_facts(after.tips(), &run);
        assert!(forks().get("gone").is_some(), "no gather prunes fork records");
        assert!(copy_record.exists(), "no gather prunes copy records");

        list.commit(after, dirty, last);

        assert_eq!(caption_state(&list), Some(CaptionState::Behind(1)), "the committed gather is the final one");
        assert!(forks().get("gone").is_none(), "pruned by the commit");
        assert!(!copy_record.exists(), "pruned by the commit");
    }

    /// The gathers of one listing share its comparisons: only a moved tip is
    /// compared again.
    #[test]
    #[serial_test::serial]
    fn a_later_gather_compares_only_what_moved() {
        let repo = TestRepo::with_origin();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());
        let [one, _two] = ["one", "two"].map(|name| {
            let worktree = repo.add_worktree(name, name, "main");
            repo.commit_in(&worktree, &format!("{name}.txt"));
            worktree
        });
        repo.commit("main.txt");
        let list = crate::worktree::parse_worktree_state().unwrap();
        let initial = list.ref_snapshot().clone();
        let run = list.comparisons_for_run();

        // The caption and the two target comparisons.
        let (work, (_, first)) = comparison_work(|| list.gather_local(initial.tips(), &run));
        assert_eq!(work, (3, 2));

        let (work, again) = comparison_work(|| list.gather_ref_facts(initial.tips(), &run));
        assert_eq!(work, (0, 0));
        assert_eq!(again.comparisons, first.comparisons);

        repo.commit_in(&one, "more.txt");
        let moved = RefSnapshot::read();
        let (work, last) = comparison_work(|| list.gather_ref_facts(moved.tips(), &run));
        assert_eq!(work, (1, 1));
        assert_eq!(comparisons_of(&last, "one").target.unwrap().ahead, 2);
        assert_eq!(comparisons_of(&last, "two").target, comparisons_of(&first, "two").target);
    }

    /// Without a caption, containment decides between the local and the
    /// remote default tip, and an unknown answer counts as "no".
    #[test]
    #[serial_test::serial]
    fn ancestry_is_answered_or_denied() {
        let repo = TestRepo::new();
        let base = repo.sha("HEAD");
        let tip = repo.commit("tip.txt");
        let run = ListingComparisons::capture(&repo.path());

        assert!(run.is_ancestor(&base, &tip));
        assert!(!run.is_ancestor(&tip, &base));
        assert!(!run.is_ancestor(&base, &"0".repeat(40)));
    }

    fn comparisons_of<'a>(facts: &'a crate::worktree::RefFacts, branch: &str) -> &'a crate::listing::BranchComparisons {
        facts.comparisons.get(branch).unwrap_or_else(|| panic!("no comparison for {branch}"))
    }

    #[test]
    #[serial_test::serial]
    fn a_commit_after_a_failed_ref_read_never_prunes_fork_records() {
        let repo = TestRepo::new();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());
        fork(&repo, "gone", "main", 4);

        let mut list = crate::worktree::parse_worktree_state().unwrap();
        let run = list.comparisons_for_run();
        let failed = RefSnapshot::new(None, crate::pull_requests::unix_now());
        let (dirty, facts) = list.gather_local(failed.tips(), &run);
        list.commit(failed, dirty, facts);

        let store = crate::fork_origin::ForkOriginStore::load_from(&fork_origin_path(&repo.path()).unwrap());
        assert!(store.get("gone").is_some(), "an empty failed read would make every record look deleted");
        assert!(!list.ref_snapshot().succeeded());
    }

    #[test]
    #[serial_test::serial]
    fn a_dirtiness_refresh_measures_only_the_named_checkout_again() {
        let repo = TestRepo::new();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());
        let feature = repo.add_worktree("fix/x", "fix-x", "main");
        let mut list = list_worktrees().unwrap();
        let status_of = |list: &WorktreeList, path: &Path| {
            list.statuses.iter().find(|status| fs::canonicalize(&status.entry.path).unwrap() == fs::canonicalize(path).unwrap()).unwrap().dirty
        };
        fs::write(repo.path().join("main.rs"), "fn main() {}\n").unwrap();
        fs::write(feature.join("feature.rs"), "fn f() {}\n").unwrap();
        let main_entry = list.entries().iter().find(|entry| entry.is_main).unwrap().path.clone();

        recorder::start_recording();
        assert!(list.refresh_dirty_status(&main_entry));
        let calls = recorder::finish_recording();

        assert_eq!(calls.iter().filter(|args| args.iter().any(|arg| arg == "status")).count(), 1, "{calls:?}");
        assert_eq!(status_of(&list, &repo.path()), crate::worktree::DirtyStatus::DirtySource);
        assert_eq!(status_of(&list, &feature), crate::worktree::DirtyStatus::Clean, "not measured again");
        assert!(!list.refresh_dirty_status(&repo.path().join("not-a-worktree")));
    }

    #[test]
    #[serial_test::serial]
    fn prunable_entries_are_unknown_and_never_run_git_status() {
        use crate::availability::Availability;
        use crate::worktree::DirtyStatus;

        let repo = TestRepo::new();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());
        let healthy = repo.add_worktree("feat/healthy", "healthy", "main");
        let missing = repo.add_worktree("feat/missing", "missing", "main");
        let unlinked = repo.add_worktree("feat/unlinked", "unlinked", "main");
        fs::write(healthy.join("dirty.rs"), "fn f() {}\n").unwrap();
        fs::remove_dir_all(&missing).unwrap();
        fs::remove_file(unlinked.join(".git")).unwrap();

        recorder::start_recording();
        let mut list = list_worktrees().unwrap();
        let calls = recorder::finish_recording();

        let status_calls = calls.iter().filter(|args| args.iter().any(|arg| arg == "status")).count();
        assert_eq!(status_calls, 2, "one status for the main checkout and one for the healthy worktree: {calls:?}");
        for forbidden in ["repair", "prune", "remove"] {
            assert!(!calls.iter().any(|args| args.iter().any(|arg| arg == forbidden)), "listing ran {forbidden}: {calls:?}");
        }
        let by_name = |list: &WorktreeList, name: &str| {
            let status = list.statuses.iter().find(|status| status.entry.path.file_name() == Some(name.as_ref())).unwrap();
            (status.dirty, status.availability.clone())
        };
        assert_eq!(by_name(&list, "repo"), (DirtyStatus::Clean, Availability::Healthy));
        assert_eq!(by_name(&list, "healthy"), (DirtyStatus::DirtySource, Availability::Healthy));
        assert_eq!(by_name(&list, "missing"), (DirtyStatus::Unknown, Availability::Missing));
        assert_eq!(by_name(&list, "unlinked"), (DirtyStatus::Unknown, Availability::Unlinked));
        assert!(unlinked.is_dir() && !unlinked.join(".git").exists(), "listing changes nothing on disk");
        assert!(list.comparisons.contains_key("feat/unlinked"), "branch comparisons still come from refs");

        let unlinked_entry = list.entries().iter().find(|entry| entry.path.file_name() == Some("unlinked".as_ref())).unwrap().path.clone();
        recorder::start_recording();
        assert!(list.refresh_dirty_status(&unlinked_entry));
        assert!(recorder::finish_recording().is_empty(), "a refresh of a prunable entry runs no git");
        assert_eq!(by_name(&list, "unlinked").0, DirtyStatus::Unknown);
    }

    #[test]
    #[serial_test::serial]
    fn the_parent_column_measures_against_the_parents_local_tip() {
        let repo = TestRepo::with_origin();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());
        let base = repo.add_worktree("feat/base", "feat-base", "main");
        fork(&repo, "feat/base", "main", 1);
        repo.commit_in(&base, "base.txt");
        repo.publish("feat/base");
        let child = repo.add_worktree("feat/child", "feat-child", "feat/base");
        fork(&repo, "feat/child", "feat/base", 2);
        repo.commit_in(&child, "child.txt");

        // The local parent and its remote-tracking copy move apart.
        repo.commit_in(&base, "local.txt");
        repo.push_commit_to_origin("feat/base", "remote-1.txt");
        repo.push_commit_to_origin("feat/base", "remote-2.txt");
        repo.git(&["fetch", "-q", "origin"]);
        assert_ne!(repo.sha("feat/base"), repo.sha("origin/feat/base"));

        let list = list_worktrees().unwrap();
        match comparisons(&list, "feat/child").parent {
            ParentComparison::Compared(Some(comparison)) => {
                assert_eq!((comparison.ahead, comparison.behind), (1, 1), "against local feat/base");
                assert_ne!(comparison.behind, 2, "origin/feat/base would give two behind");
            }
            other => panic!("feat/child should compare with feat/base, got {other:?}"),
        }
    }

    #[test]
    #[serial_test::serial]
    fn a_behind_caption_with_forks_starts_git_only_for_its_line_and_merges() {
        let repo = TestRepo::with_origin();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());
        let theme = repo.add_worktree("feat/theme", "feat-theme", "main");
        fork(&repo, "feat/theme", "main", 1);
        repo.commit_in(&theme, "theme.txt");
        let dark = repo.add_worktree("feat/dark", "feat-dark", "feat/theme");
        fork(&repo, "feat/dark", "feat/theme", 2);
        repo.commit_in(&dark, "dark.txt");
        repo.push_commit_to_origin("main", "upstream.txt");
        repo.git(&["fetch", "-q", "origin"]);

        crate::questions::start_recording();
        recorder::start_recording();
        let list = list_worktrees().unwrap();
        let calls = recorder::finish_recording();
        let asked = crate::questions::finish_recording();

        assert_eq!(caption_state(&list), Some(CaptionState::Behind(1)));
        let asks = |command: &str, flag: &str| {
            recorder::count_matching(&asked, |args| args[0] == command && args[1] == flag)
        };
        assert_eq!(asks("rev-list", "--left-right"), 4, "the caption, two targets, and one parent: {asked:?}");
        assert_eq!(asks("rev-list", "--first-parent"), 1, "the caption is behind: {asked:?}");
        let started = |command: &str| recorder::count_matching(&calls, |args| args[0] == command);
        assert_eq!(started("rev-list"), 1, "only the first-parent walk: {calls:?}");
        assert_eq!(started("merge-base"), 0, "the target is chosen from the caption: {calls:?}");
        assert_eq!(started("merge-tree"), 2, "both forks diverged from origin/main, not from each other: {calls:?}");
    }

    /// Every thread a local gather spawns (dirtiness per entry and one per
    /// branch comparison) hands its count back, so a scope around the gather counts exactly the calls the
    /// recorder logs; none of them fails to start.
    #[test]
    #[serial_test::serial]
    fn a_counting_scope_sees_every_call_of_a_threaded_local_gather() {
        let repo = TestRepo::with_origin();
        let _stores = stores(&repo);
        let _guard = DirGuard::enter(&repo.path());
        let feature = repo.add_worktree("fix/x", "fix-x", "main");
        repo.commit_in(&feature, "fix.txt");
        let other = repo.add_worktree("fix/y", "fix-y", "main");
        repo.commit_in(&other, "other.txt");
        repo.push_commit_to_origin("main", "upstream.txt");
        repo.git(&["fetch", "-q", "origin"]);

        let list = crate::worktree::parse_worktree_state().unwrap();
        let refs = list.ref_snapshot().clone();
        let run = list.comparisons_for_run();
        recorder::start_recording();
        let scope = crate::git::calls::CallScope::enter();
        let (dirty, facts) = list.gather_local(refs.tips(), &run);
        let counted = scope.finish();
        let calls = recorder::finish_recording();

        assert_eq!(dirty.len(), 3);
        assert!(facts.comparisons.contains_key("fix/x") && facts.comparisons.contains_key("fix/y"));
        for command in ["status", "merge-tree"] {
            assert!(
                recorder::has_any_matching(&calls, |args| args.iter().any(|arg| arg == command)),
                "the gather ran `{command}` on a spawned thread: {calls:?}"
            );
        }
        assert_eq!(counted, calls.len() as u64, "{calls:?}");
    }
}
