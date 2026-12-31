//! Which observations of one cell record retention keeps.
//!
//! The order between observations is the resolver's
//! (`qualification::resolve`): a qualifying observation supersedes another
//! only through a retry link inside the same original collection or run, a
//! later attempt of the same hosted workflow run at the same head, or by
//! strict Git ancestry of their heads. Timestamps, write order, pointer
//! age, and object age never order anything. A record holds one cell at one
//! input key, so classification never compares observations across input
//! keys: a pass at inputs that later return is still the evidence for them.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::canonical::Json;
use crate::contracts::{BlobRef, CellRecord};
use crate::qualification::HostedRun;
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};

/// How much of a record its scope still needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// A scope readers still consult: keep the latest qualifying passes,
    /// every unresolved failure or conflict, and every observation nothing
    /// qualifying has superseded yet.
    Live,
    /// A closed pull request's prefixes: passes are disposable (a merged
    /// pull request's were promoted; an unmerged one's are never read
    /// again), so keep only unresolved failures and conflicts.
    Closed,
}

/// One observation of a record, original or command, as the order sees it.
struct Member<'a> {
    id: &'a str,
    commit: &'a str,
    pass: bool,
    complete: bool,
    /// Every predecessor its retry chain names, within its own collection
    /// or run.
    retries: BTreeSet<&'a str>,
    /// The hosted run that produced it, with its test filter (a record's
    /// input key already fixes the cell and coverage; the filter is kept so
    /// the rule reads as the resolver's).
    /// The hosted run and the cell's `test_filter` and `filter_kind`.
    hosted: Option<(HostedRun<'a>, [Option<&'a Json>; 2])>,
}

/// The observations of `record`, with their retry chains.
fn members(record: &CellRecord) -> Vec<Member<'_>> {
    let mut members = Vec::new();
    for group in record.groups() {
        let links: HashMap<&str, Option<&str>> = group
            .observations()
            .iter()
            .map(|observation| (observation.id(), observation.retry_of()))
            .collect();
        for observation in group.observations() {
            members.push(Member {
                id: observation.id(),
                commit: group.head(),
                pass: observation.outcome() == "pass",
                complete: observation.completion() == "complete"
                    && observation.run_completion() == "complete",
                retries: chain(observation.retry_of(), &links),
                hosted: HostedRun::of_observation(observation).map(|run| (run, ["test_filter", "filter_kind"].map(|name| observation.cell().get(name)))),
            });
        }
    }
    let links: HashMap<&str, Option<&str>> = record
        .command_groups()
        .iter()
        .flat_map(|group| group.observations())
        .map(|observation| (observation.id(), observation.body().retry_of.as_deref()))
        .collect();
    for group in record.command_groups() {
        for observation in group.observations() {
            let body = observation.body();
            members.push(Member {
                id: observation.id(),
                commit: group.context().1,
                pass: body.outcome == "pass",
                complete: true,
                retries: chain(body.retry_of.as_deref(), &links),
                hosted: HostedRun::of_command(body).map(|run| (run, [None, None])),
            });
        }
    }
    members
}

fn chain<'a>(start: Option<&'a str>, links: &HashMap<&'a str, Option<&'a str>>) -> BTreeSet<&'a str> {
    let mut retries = BTreeSet::new();
    let mut cursor = start;
    while let Some(id) = cursor {
        if !retries.insert(id) {
            break;
        }
        cursor = links.get(id).copied().flatten();
    }
    retries
}

/// The passes of `record` whose qualification depends on bytes: complete,
/// with every reference available and bound to its original digest. Each
/// qualifies only if all its blobs are verified.
pub(crate) fn pass_proofs(record: &CellRecord) -> BTreeMap<&str, Vec<&BlobRef>> {
    members(record)
        .into_iter()
        .filter(|member| member.pass && member.complete)
        .filter_map(|member| Some((member.id, record.proof_blobs(member.id)?)))
        .collect()
}

/// Ancestry answers, reused across every record of one request.
#[derive(Default)]
pub(crate) struct Ancestry(HashMap<(String, String), bool>);

impl Ancestry {
    /// Whether `older` is a strict ancestor of `newer`; an unavailable
    /// commit orders nothing.
    pub(crate) async fn before(
        &mut self,
        git: &dyn GitObjects,
        older: &str,
        newer: &str,
    ) -> Result<bool, EvidenceError> {
        if older == newer {
            return Ok(false);
        }
        let pair = (older.to_owned(), newer.to_owned());
        if let Some(known) = self.0.get(&pair) {
            return Ok(*known);
        }
        let ordered = git
            .is_ancestor(&ObjectId(older.to_owned()), &ObjectId(newer.to_owned()))
            .await?
            == Some(true);
        self.0.insert(pair, ordered);
        Ok(ordered)
    }
}

/// Whether `newer` supersedes `older`, as the resolver's `supersedes` decides.
async fn supersedes(
    newer: &Member<'_>,
    older: &Member<'_>,
    git: &dyn GitObjects,
    ancestry: &mut Ancestry,
) -> Result<bool, EvidenceError> {
    if newer.commit == older.commit {
        let reruns = match (&newer.hosted, &older.hosted) {
            (Some((new, new_filter)), Some((old, old_filter))) => new_filter == old_filter && new.reruns(old),
            _ => false,
        };
        return Ok(reruns || newer.retries.contains(older.id));
    }
    ancestry.before(git, older.commit, newer.commit).await
}

/// The members of `among` no other member of `among` supersedes.
async fn frontier<'m>(
    among: &[&'m Member<'m>],
    git: &dyn GitObjects,
    ancestry: &mut Ancestry,
) -> Result<Vec<&'m Member<'m>>, EvidenceError> {
    let mut kept = Vec::new();
    for (position, member) in among.iter().enumerate() {
        let mut superseded = false;
        for (other_position, other) in among.iter().enumerate() {
            if other_position != position && supersedes(other, member, git, ancestry).await? {
                superseded = true;
                break;
            }
        }
        if !superseded {
            kept.push(*member);
        }
    }
    Ok(kept)
}

/// The observation IDs of `record` to keep.
///
/// `qualifying` names the passes whose bytes were verified; a failure
/// qualifies on its metadata alone. `late` names observations that arrived
/// while this request ran: they are kept untouched and classified by the
/// next request. Every kept observation keeps its retry predecessors, which
/// its group needs to validate.
pub(crate) async fn retained(
    record: &CellRecord,
    mode: Mode,
    qualifying: &BTreeSet<String>,
    late: &BTreeSet<String>,
    git: &dyn GitObjects,
    ancestry: &mut Ancestry,
) -> Result<BTreeSet<String>, EvidenceError> {
    let members = members(record);
    let qualifies = |member: &Member<'_>| member.complete && (!member.pass || qualifying.contains(member.id));
    let qualified: Vec<&Member<'_>> = members.iter().filter(|member| qualifies(member)).collect();
    let survivors = frontier(&qualified, git, ancestry).await?;
    let conflict = survivors.iter().any(|member| member.pass) && survivors.iter().any(|member| !member.pass);

    let mut keep: BTreeSet<&str> = BTreeSet::new();
    match mode {
        Mode::Closed => {
            keep.extend(
                survivors
                    .iter()
                    .filter(|member| conflict || !member.pass)
                    .map(|member| member.id),
            );
        }
        Mode::Live => {
            keep.extend(survivors.iter().map(|member| member.id));
            // The latest qualifying pass is kept even when a later failure
            // supersedes it, as the retention ruling words it.
            let passes: Vec<&Member<'_>> = qualified.iter().copied().filter(|member| member.pass).collect();
            keep.extend(frontier(&passes, git, ancestry).await?.iter().map(|member| member.id));
            // An observation nothing qualifying has superseded (a pass whose
            // bytes are missing, an incomplete run) is not yet proven
            // superseded, so it is not released.
            for member in members.iter().filter(|member| !qualifies(member)) {
                let mut superseded = false;
                for newer in &qualified {
                    if supersedes(newer, member, git, ancestry).await? {
                        superseded = true;
                        break;
                    }
                }
                if !superseded {
                    keep.insert(member.id);
                }
            }
        }
    }
    keep.extend(
        members
            .iter()
            .filter(|member| late.contains(member.id))
            .map(|member| member.id),
    );
    let predecessors: Vec<&str> = members
        .iter()
        .filter(|member| keep.contains(member.id))
        .flat_map(|member| member.retries.iter().copied())
        .collect();
    keep.extend(predecessors);
    Ok(keep.into_iter().map(str::to_owned).collect())
}
