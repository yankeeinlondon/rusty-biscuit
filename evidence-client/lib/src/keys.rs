//! Repository binding, scopes, cell identity, and object keys.
//!
//! Every variable key segment is percent-encoded ([`encode_segment`]), so a
//! package, tag, or environment name can never add a `/`, a dot segment, or
//! an ambiguous byte to a key. The layout is in
//! `evidence-client/docs/input-identity.md`.

use crate::contracts::{FilterKind, TestFilter};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::storage::ObjectKey;

/// The single repository this client serves, bound in configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryContext {
    /// First key segment of every object (`rb/...`).
    pub segment: String,
    /// GitHub's numeric repository ID; names can be transferred, IDs cannot.
    pub repository_id: u64,
    /// `owner/name` on GitHub.
    pub full_name: String,
}

impl RepositoryContext {
    /// The rusty-biscuit repository's binding.
    pub fn rusty_biscuit() -> Self {
        Self {
            segment: "rb".to_owned(),
            repository_id: 1_131_837_348,
            full_name: "yankeeinlondon/rusty-biscuit".to_owned(),
        }
    }
}

/// Where an observation was recorded, and therefore who may read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// Observations at a verified ancestor of `origin/main`.
    Main,
    /// A same-repository pull request, by number.
    PullRequest(u64),
    /// A source branch, by the SHA-256 (64 lowercase hex digits) of its
    /// canonical name triple.
    Branch { digest: String },
}

impl Scope {
    /// The scope as key prefixes and record headers spell it: `main`,
    /// `prs/<number>`, or `branches/<digest>`.
    pub fn label(&self) -> String {
        match self {
            Self::Main => "main".to_owned(),
            Self::PullRequest(number) => format!("prs/{number}"),
            Self::Branch { digest } => format!("branches/{digest}"),
        }
    }
}

/// One unit of planned work: `{package, environment, gate}`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CellKey {
    pub package: String,
    pub environment: String,
    pub gate: String,
}

/// Percent-encode one key segment (RFC 3986): every byte of its UTF-8 except
/// ASCII letters, digits, `-`, `_`, and `~` becomes `%XX` with uppercase hex.
/// Periods are encoded too, so no segment is ever `.` or `..`.
///
/// ```
/// use evidence_client::keys::encode_segment;
///
/// assert_eq!(encode_segment("v1.2.0").unwrap(), "v1%2E2%2E0");
/// assert_eq!(encode_segment("feat/é").unwrap(), "feat%2F%C3%A9");
/// ```
///
/// # Errors
///
/// [`EvidenceError::InvalidInput`] for an empty segment, which would make
/// `a//b` keys whose segments no longer line up.
pub fn encode_segment(segment: &str) -> Result<String, EvidenceError> {
    if segment.is_empty() {
        return Err(EvidenceError::InvalidInput("an object key segment cannot be empty".to_owned()));
    }
    let mut encoded = String::with_capacity(segment.len());
    for &byte in segment.as_bytes() {
        if is_unreserved(byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    Ok(encoded)
}

fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'~')
}

pub(crate) fn is_revision_attempt(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() == 32
        && bytes[12] == b'4'
        && matches!(bytes[16], b'8' | b'9' | b'a' | b'b')
        && bytes.iter().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The inverse of [`encode_segment`], decoding exactly once: `%2541` is
/// `%41`, never `A`.
///
/// # Errors
///
/// [`EvidenceError::InvalidInput`] for anything [`encode_segment`] cannot
/// have produced: an empty segment, a byte outside the preserved set, a
/// lowercase or truncated escape, an escape of a preserved byte, or bytes
/// that are not UTF-8.
pub fn decode_segment(encoded: &str) -> Result<String, EvidenceError> {
    let invalid = || EvidenceError::InvalidInput(format!("not an encoded key segment: {encoded:?}"));
    if encoded.is_empty() {
        return Err(invalid());
    }
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if is_unreserved(byte) {
            decoded.push(byte);
            index += 1;
            continue;
        }
        if byte != b'%' {
            return Err(invalid());
        }
        let digit = |offset: usize| {
            let digit = *bytes.get(index + offset)?;
            match digit {
                b'0'..=b'9' => Some(digit - b'0'),
                b'A'..=b'F' => Some(digit - b'A' + 10),
                _ => None,
            }
        };
        let value = (digit(1).ok_or_else(invalid)? << 4) | digit(2).ok_or_else(invalid)?;
        if is_unreserved(value) {
            return Err(invalid());
        }
        decoded.push(value);
        index += 3;
    }
    String::from_utf8(decoded).map_err(|_| invalid())
}

/// The branch digest of a source branch: SHA-256 of the canonical JSON
/// `["github.com", <source repository ID>, "refs/heads/<branch>"]`.
///
/// Keyed on the *source* repository's numeric ID, so a fork's branch named
/// like one of ours never shares its prefix, and a renamed repository keeps
/// its digests. `branch` is the name below `refs/heads/`.
pub fn branch_digest(source_repository_id: u64, branch: &str) -> String {
    use crate::canonical::{Json, canonical, identity};
    let triple = Json::Array(vec![
        Json::string("github.com"),
        Json::uint(source_repository_id),
        Json::string(&format!("refs/heads/{branch}")),
    ]);
    identity(&canonical(&triple))
}

/// SHA-256 of a narrowed cell's exact test filter, as lowercase hex.
pub fn filter_digest(filter: &str) -> String {
    biscuit_hash::sha256_hash_bytes(filter.as_bytes())
}

/// The `{inputs}` part of a cell key: what a record's observations were
/// tested against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputDescriptor {
    /// The cell's gate-input identity (lowercase hex); reusable on any tree
    /// whose recomputed identity agrees.
    Identity(String),
    /// No declared input closure: exact-tree reuse only, `tree-<tree>`.
    Tree(ObjectId),
    /// A narrowed cell: `narrowed/<filter-digest>/tree-<tree>` for a
    /// `test-input` filter, `narrowed-test-code/…` for a `test-code` one.
    Narrowed { kind: FilterKind, filter_digest: String, tree: ObjectId },
    /// The same selected tests, reusable wherever the cell's gate-input
    /// identity agrees: `narrowed[-test-code]/<filter-digest>/<identity>`.
    NarrowedIdentity { kind: FilterKind, filter_digest: String, identity: String },
}

impl InputDescriptor {
    /// A narrowed descriptor for `filter`, digesting its expression with
    /// [`filter_digest`].
    pub fn narrowed(filter: &TestFilter, tree: ObjectId) -> Self {
        Self::Narrowed { kind: filter.kind, filter_digest: filter_digest(&filter.expression), tree }
    }

    /// [`Self::NarrowedIdentity`] for `filter` at `identity`.
    pub fn narrowed_identity(filter: &TestFilter, identity: String) -> Self {
        Self::NarrowedIdentity { kind: filter.kind, filter_digest: filter_digest(&filter.expression), identity }
    }

    /// The gate-input identity it names, of a whole tier or of selected tests.
    pub fn identity(&self) -> Option<&str> {
        match self {
            Self::Identity(identity) | Self::NarrowedIdentity { identity, .. } => Some(identity),
            Self::Tree(_) | Self::Narrowed { .. } => None,
        }
    }

    /// The exact tree it names.
    pub fn tree(&self) -> Option<&ObjectId> {
        match self {
            Self::Tree(tree) | Self::Narrowed { tree, .. } => Some(tree),
            Self::Identity(_) | Self::NarrowedIdentity { .. } => None,
        }
    }

    /// Whether it is of the tests `filter` selects.
    pub fn selects(&self, filter: &TestFilter) -> bool {
        match self {
            Self::Narrowed { kind, filter_digest: digest, .. } | Self::NarrowedIdentity { kind, filter_digest: digest, .. } => {
                *kind == filter.kind && *digest == filter_digest(&filter.expression)
            }
            Self::Identity(_) | Self::Tree(_) => false,
        }
    }

    /// The descriptor's key segments, encoded.
    ///
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] unless an identity is 8–64 lowercase
    /// hex digits, a filter digest 64, and a tree a 40-hex object ID: those
    /// shapes are what keep the forms from colliding.
    pub fn segments(&self) -> Result<Vec<String>, EvidenceError> {
        match self {
            Self::Identity(identity) => {
                require_hex(identity, 8..=64, "gate-input identity")?;
                Ok(vec![identity.clone()])
            }
            Self::Tree(tree) => Ok(vec![tree_segment(tree)?]),
            Self::Narrowed { kind, filter_digest, tree } => {
                require_hex(filter_digest, 64..=64, "filter digest")?;
                Ok(vec![narrowed_prefix(*kind).to_owned(), filter_digest.clone(), tree_segment(tree)?])
            }
            Self::NarrowedIdentity { kind, filter_digest, identity } => {
                require_hex(filter_digest, 64..=64, "filter digest")?;
                require_hex(identity, 8..=64, "gate-input identity")?;
                Ok(vec![narrowed_prefix(*kind).to_owned(), filter_digest.clone(), identity.clone()])
            }
        }
    }
}

impl InputDescriptor {
    /// The descriptor a record header, index, or bundle spells as `text`.
    pub fn parse(text: &str) -> Option<Self> {
        Self::from_segments(&text.split('/').collect::<Vec<_>>())
    }

    /// The descriptor whose (encoded) key segments are `segments`; `None`
    /// for anything [`Self::segments`] cannot have produced.
    pub fn from_segments(segments: &[&str]) -> Option<Self> {
        let tree = |segment: &str| {
            segment
                .strip_prefix("tree-")
                .filter(|tree| require_hex(tree, 40..=40, "tree").is_ok())
                .map(|tree| ObjectId(tree.to_owned()))
        };
        match segments {
            [only] => match tree(only) {
                Some(tree) => Some(Self::Tree(tree)),
                None => require_hex(only, 8..=64, "identity").is_ok().then(|| Self::Identity((*only).to_owned())),
            },
            [prefix, digest, last] => {
                let kind = [FilterKind::TestInput, FilterKind::TestCode]
                    .into_iter()
                    .find(|kind| narrowed_prefix(*kind) == *prefix)?;
                require_hex(digest, 64..=64, "filter digest").ok()?;
                let filter_digest = (*digest).to_owned();
                match tree(last) {
                    Some(tree) => Some(Self::Narrowed { kind, filter_digest, tree }),
                    None => require_hex(last, 8..=64, "identity")
                        .is_ok()
                        .then(|| Self::NarrowedIdentity { kind, filter_digest, identity: (*last).to_owned() }),
                }
            }
            _ => None,
        }
    }
}

/// The first key segment of a narrowed descriptor. `test-input` keeps the
/// bare word every stored record of it uses.
fn narrowed_prefix(kind: FilterKind) -> &'static str {
    match kind {
        FilterKind::TestInput => "narrowed",
        FilterKind::TestCode => "narrowed-test-code",
    }
}

/// How a problem names every accepted descriptor shape.
pub(crate) const DESCRIPTOR_SHAPES: &str =
    "must be a gate-input identity or tree-{tree}, or either after narrowed[-test-code]/{filter-digest}/";

/// Where a cell index or revision key puts its record: scope, cell, and
/// input key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellCoordinates {
    pub scope: Scope,
    pub cell: CellKey,
    pub inputs: InputDescriptor,
}

fn tree_segment(tree: &ObjectId) -> Result<String, EvidenceError> {
    require_object_id(tree, "tree")?;
    Ok(format!("tree-{}", tree.0))
}

fn require_hex(
    value: &str,
    length: std::ops::RangeInclusive<usize>,
    what: &str,
) -> Result<(), EvidenceError> {
    let hex = value.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    if hex && length.contains(&value.len()) {
        Ok(())
    } else {
        Err(EvidenceError::InvalidInput(format!("{what} must be lowercase hex: {value:?}")))
    }
}

fn require_object_id(id: &ObjectId, what: &str) -> Result<(), EvidenceError> {
    require_hex(&id.0, 40..=40, what)
}

fn require_positive(value: u64, what: &str) -> Result<(), EvidenceError> {
    if value == 0 {
        Err(EvidenceError::InvalidInput(format!("a {what} must be a positive decimal")))
    } else {
        Ok(())
    }
}

/// The stored members of one admitted attempt ([`Keys::run_member`]).
pub const RUN_MEMBERS: &[&str] = &["admission.json", "post-merge-record.json", "manifest.json"];
/// The admitted-commit index entries of one attempt ([`Keys::run_index`]):
/// the start marker, then the final reference.
pub const RUN_INDEX_ENTRIES: &[&str] = &["started.json", "ref.json"];

/// The top-level areas of the object layout [`Keys::area`] lists.
pub const AREAS: &[&str] = &[
    "main",
    "prs",
    "branches",
    "revisions",
    "releases",
    "promotions",
    "runs",
    "legacy",
    "superseded",
    "blobs/sha256",
];

/// Builds every object key for one repository segment. Fixed words (`main`,
/// `prs`, `revisions`, ...) are written as is; everything variable is
/// encoded with [`encode_segment`], and `.json` is appended after encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keys {
    segment: String,
    pub(crate) repository_id: u64,
}

impl Keys {
    pub fn new(context: &RepositoryContext) -> Self {
        Self { segment: context.segment.clone(), repository_id: context.repository_id }
    }

    fn key<I, S>(&self, fixed_and_encoded: I, suffix: &str) -> Result<ObjectKey, EvidenceError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut key = encode_segment(&self.segment)?;
        for part in fixed_and_encoded {
            key.push('/');
            key.push_str(part.as_ref());
        }
        key.push_str(suffix);
        Ok(ObjectKey(key))
    }

    /// `main`, `prs/<number>`, or `branches/<digest>`.
    fn scope_segments(scope: &Scope) -> Result<Vec<String>, EvidenceError> {
        match scope {
            Scope::Main => Ok(vec!["main".to_owned()]),
            Scope::PullRequest(number) => Ok(vec!["prs".to_owned(), number.to_string()]),
            Scope::Branch { digest } => {
                require_hex(digest, 64..=64, "branch digest")?;
                Ok(vec!["branches".to_owned(), digest.clone()])
            }
        }
    }

    fn cell_segments(cell: &CellKey) -> Result<Vec<String>, EvidenceError> {
        [&cell.package, &cell.environment, &cell.gate].into_iter().map(|part| encode_segment(part)).collect()
    }

    /// The cell index naming the current revision:
    /// `rb/<scope>/<package>/<environment>/<gate>/<inputs>.json`.
    pub fn cell_index(
        &self,
        scope: &Scope,
        cell: &CellKey,
        inputs: &InputDescriptor,
    ) -> Result<ObjectKey, EvidenceError> {
        let parts = [Self::scope_segments(scope)?, Self::cell_segments(cell)?, inputs.segments()?];
        self.key(parts.concat(), ".json")
    }

    /// An immutable record revision:
    /// `rb/revisions/<scope>/<package>/<environment>/<gate>/<inputs>/<revision>.json`.
    /// A UUIDv4 identifies a write attempt. A SHA-256 name is a historical
    /// read-only revision.
    pub fn revision(
        &self,
        scope: &Scope,
        cell: &CellKey,
        inputs: &InputDescriptor,
        revision: &str,
    ) -> Result<ObjectKey, EvidenceError> {
        if !is_revision_attempt(revision) {
            require_hex(revision, 64..=64, "revision")?;
        }
        let parts = [
            vec!["revisions".to_owned()],
            Self::scope_segments(scope)?,
            Self::cell_segments(cell)?,
            inputs.segments()?,
            vec![revision.to_owned()],
        ];
        self.key(parts.concat(), ".json")
    }

    /// Allocates a new revision key for a single conditional index attempt.
    pub(crate) fn fresh_revision(
        &self,
        scope: &Scope,
        cell: &CellKey,
        inputs: &InputDescriptor,
    ) -> Result<ObjectKey, EvidenceError> {
        self.revision(scope, cell, inputs, &uuid::Uuid::new_v4().simple().to_string())
    }

    /// Resolves a validated revision citation only within the requested
    /// scope, cell, and inputs.
    pub(crate) fn bound_revision(
        &self,
        relative: &str,
        scope: &Scope,
        cell: &CellKey,
        inputs: &InputDescriptor,
    ) -> Option<ObjectKey> {
        let (coordinates, revision) = Self::parse_relative_revision(relative)?;
        if coordinates.scope != *scope || coordinates.cell != *cell || coordinates.inputs != *inputs {
            return None;
        }
        self.revision(scope, cell, inputs, revision).ok()
    }

    /// Main's pointer to its current record:
    /// `rb/main/<package>/<environment>/<gate>/latest.json`.
    pub fn latest(&self, cell: &CellKey) -> Result<ObjectKey, EvidenceError> {
        let parts = [vec!["main".to_owned()], Self::cell_segments(cell)?, vec!["latest".to_owned()]];
        self.key(parts.concat(), ".json")
    }

    /// A content-addressed report, listing, or completion record:
    /// `rb/blobs/sha256/<digest>`, without a suffix.
    pub fn blob(&self, sha256: &str) -> Result<ObjectKey, EvidenceError> {
        require_hex(sha256, 64..=64, "blob digest")?;
        self.key(["blobs", "sha256", sha256], "")
    }

    /// An imported version-1 receipt: `rb/legacy/<environment>/<tree>.json`.
    pub fn legacy(&self, environment: &str, tree: &ObjectId) -> Result<ObjectKey, EvidenceError> {
        require_object_id(tree, "tree")?;
        self.key(["legacy".to_owned(), encode_segment(environment)?, tree.0.clone()], ".json")
    }

    /// A completed promotion boundary: `rb/promotions/<head>.json`.
    pub fn promotion(&self, head: &ObjectId) -> Result<ObjectKey, EvidenceError> {
        require_object_id(head, "head")?;
        self.key(["promotions", head.0.as_str()], ".json")
    }

    /// A post-merge coverage boundary: `rb/anchors/<environment>.json`.
    pub fn anchor(&self, environment: &str) -> Result<ObjectKey, EvidenceError> {
        self.key(["anchors".to_owned(), encode_segment(environment)?], ".json")
    }



    /// The commit of `main` an environment has nothing open before:
    /// `rb/complete/<environment>.json`.
    pub fn complete_through(&self, environment: &str) -> Result<ObjectKey, EvidenceError> {
        self.key(["complete".to_owned(), encode_segment(environment)?], ".json")
    }

    /// Everything plan transport stores: `rb/plans/` (plan bytes, lookup
    /// records, conflict markers, and the lists of commits).
    pub fn plans_prefix(&self) -> Result<ObjectKey, EvidenceError> {
        self.key(["plans"], "/")
    }

    /// Every environment's coverage anchor: `rb/anchors/`.
    pub fn anchors_prefix(&self) -> Result<ObjectKey, EvidenceError> {
        self.key(["anchors"], "/")
    }

    /// The note import's journal: `rb/control/migration.json`.
    pub fn migration_journal(&self) -> Result<ObjectKey, EvidenceError> {
        self.key(["control", "migration"], ".json")
    }

    /// A content-addressed canonical plan: `rb/plans/sha256/<sha256>`.
    pub fn plan(&self, sha256: &str) -> Result<ObjectKey, EvidenceError> {
        require_hex(sha256, 64..=64, "plan digest")?;
        self.key(["plans", "sha256", sha256], "")
    }

    /// A selection lookup record, named by its planning context's SHA-256:
    /// `rb/plans/context/sha256/<sha256>.json`.
    pub fn plan_context(&self, context_sha256: &str) -> Result<ObjectKey, EvidenceError> {
        require_hex(context_sha256, 64..=64, "planning context digest")?;
        self.key(["plans", "context", "sha256", context_sha256], ".json")
    }

    /// The record naming the one list of tests of a pushed commit:
    /// `rb/plans/commits/<commit>.json`.
    pub fn commit_plan(&self, commit: &str) -> Result<ObjectKey, EvidenceError> {
        require_hex(commit, 40..=40, "commit")?;
        self.key(["plans", "commits", commit], ".json")
    }

    /// The immutable conflict marker of a planning context:
    /// `rb/plans/conflicts/sha256/<sha256>.json`.
    pub fn plan_conflict(&self, context_sha256: &str) -> Result<ObjectKey, EvidenceError> {
        require_hex(context_sha256, 64..=64, "planning context digest")?;
        self.key(["plans", "conflicts", "sha256", context_sha256], ".json")
    }

    /// Immutable provenance for the release App's draft pull request.
    pub fn release_proposal(&self, pr: u64) -> Result<ObjectKey, EvidenceError> {
        if pr == 0 {
            return Err(EvidenceError::InvalidInput("a release proposal needs a positive pull request number".into()));
        }
        self.key(["release-proposals".to_owned(), pr.to_string()], ".json")
    }

    /// An immutable prepared release manifest: `rb/releases/<tag>.json`.
    pub fn release(&self, tag: &str) -> Result<ObjectKey, EvidenceError> {
        self.key(["releases".to_owned(), encode_segment(tag)?], ".json")
    }

    /// The selected authorization attempt of a reviewed release batch.
    pub fn release_selector(&self, lead: &str) -> Result<ObjectKey, EvidenceError> {
        self.key(["release-attempts".to_owned(), encode_segment(lead)?, "selected".to_owned()], ".json")
    }

    /// One immutable authorization attempt.
    pub fn release_attempt(&self, lead: &str, digest: &str) -> Result<ObjectKey, EvidenceError> {
        require_hex(digest, 64..=64, "release attempt digest")?;
        self.key(["release-attempts".to_owned(), encode_segment(lead)?, digest.to_owned()], ".json")
    }

    /// The guard verdict that established accepted-tree equivalence.
    pub fn release_guard(&self, digest: &str) -> Result<ObjectKey, EvidenceError> {
        require_hex(digest, 64..=64, "release guard digest")?;
        self.key(["release-guards", digest], ".json")
    }

    /// A recoverable publication result: `rb/release-results/<tag>.json`.
    pub fn release_result(&self, tag: &str) -> Result<ObjectKey, EvidenceError> {
        self.key(["release-results".to_owned(), encode_segment(tag)?], ".json")
    }

    /// A record a release cites, named by the SHA-256 of its bytes:
    /// `rb/releases/<tag>/<package>/<environment>/<gate>/<inputs>/<sha256>.json`.
    /// Each version of a record gets its own create-only key, so a record
    /// that changes between pinning and the final check is pinned again
    /// beside the old snapshot instead of colliding with it.
    pub fn release_record(
        &self,
        tag: &str,
        cell: &CellKey,
        inputs: &InputDescriptor,
        sha256: &str,
    ) -> Result<ObjectKey, EvidenceError> {
        require_hex(sha256, 64..=64, "record digest")?;
        let parts = [
            vec!["releases".to_owned(), encode_segment(tag)?],
            Self::cell_segments(cell)?,
            inputs.segments()?,
            vec![sha256.to_owned()],
        ];
        self.key(parts.concat(), ".json")
    }

    /// A sealed, prune-eligible snapshot of `original` (a key of this
    /// repository) taken on `date` (`yyyy-mm-dd`):
    /// `rb/superseded/<date>/<original without rb/>`.
    pub fn superseded(&self, date: &str, original: &ObjectKey) -> Result<ObjectKey, EvidenceError> {
        let is_date = date.len() == 10
            && date.bytes().enumerate().all(|(index, byte)| match index {
                4 | 7 => byte == b'-',
                _ => byte.is_ascii_digit(),
            });
        if !is_date {
            return Err(EvidenceError::InvalidInput(format!("not a yyyy-mm-dd date: {date:?}")));
        }
        let own = format!("{}/", encode_segment(&self.segment)?);
        let Some(relative) = original.0.strip_prefix(&own) else {
            return Err(EvidenceError::InvalidInput(format!("{} is not under {own}", original.0)));
        };
        if relative.starts_with("superseded/") {
            return Err(EvidenceError::InvalidInput(format!("{} is already a snapshot", original.0)));
        }
        self.key(["superseded", date, relative], "")
    }

    /// A sealed revision snapshot keeps its own content digest after the
    /// index no longer names it. Historical keys already include the digest.
    pub(crate) fn superseded_revision(
        &self,
        date: &str,
        original: &ObjectKey,
        digest: &str,
    ) -> Result<ObjectKey, EvidenceError> {
        let (_, revision) = self.parse_revision(original).ok_or_else(|| {
            EvidenceError::InvalidInput(format!("{} is not a revision key", original.0))
        })?;
        let mut sealed = self.superseded(date, original)?;
        if is_revision_attempt(&revision) {
            require_hex(digest, 64..=64, "sealed revision digest")?;
            sealed.0.truncate(sealed.0.len() - ".json".len());
            sealed.0.push_str(&format!("/{digest}.json"));
        }
        Ok(sealed)
    }

    /// Everything under one scope's indexes: `rb/main/`, `rb/prs/<number>/`,
    /// or `rb/branches/<digest>/`.
    pub fn scope_prefix(&self, scope: &Scope) -> Result<ObjectKey, EvidenceError> {
        self.key(Self::scope_segments(scope)?, "/")
    }

    /// Every revision of one scope: `rb/revisions/<scope>/`.
    pub fn revisions_prefix(&self, scope: &Scope) -> Result<ObjectKey, EvidenceError> {
        self.key([vec!["revisions".to_owned()], Self::scope_segments(scope)?].concat(), "/")
    }

    /// The listing prefix of one top-level area of the layout, `rb/<area>/`.
    ///
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] for a name outside [`AREAS`].
    pub fn area(&self, area: &str) -> Result<ObjectKey, EvidenceError> {
        if !AREAS.contains(&area) {
            return Err(EvidenceError::InvalidInput(format!("{area:?} is not an area of the object layout")));
        }
        self.key([area], "/")
    }

    /// A complete maintenance sweep's manifest, named by its SHA-256:
    /// `rb/maintenance/sweeps/<sha256>.json`.
    pub fn sweep(&self, sha256: &str) -> Result<ObjectKey, EvidenceError> {
        require_hex(sha256, 64..=64, "sweep digest")?;
        self.key(["maintenance", "sweeps", sha256], ".json")
    }

    /// The pointer to the last complete sweep: `rb/maintenance/sweeps/latest.json`.
    pub fn sweep_pointer(&self) -> Result<ObjectKey, EvidenceError> {
        self.key(["maintenance", "sweeps", "latest"], ".json")
    }

    /// One content-addressed inventory page: `rb/maintenance/pages/<sha256>.json`.
    pub fn inventory_page(&self, sha256: &str) -> Result<ObjectKey, EvidenceError> {
        require_hex(sha256, 64..=64, "page digest")?;
        self.key(["maintenance", "pages", sha256], ".json")
    }

    /// A stored retention certificate: `rb/maintenance/certificates/<sha256>.json`.
    pub fn retention_certificate(&self, sha256: &str) -> Result<ObjectKey, EvidenceError> {
        require_hex(sha256, 64..=64, "certificate digest")?;
        self.key(["maintenance", "certificates", sha256], ".json")
    }

    /// One stored member of an admitted attempt's run records:
    /// `rb/runs/<run_id>/<attempt>/<member>`, where `member` is one of
    /// [`RUN_MEMBERS`].
    ///
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] for a zero ID or an unknown member.
    pub fn run_member(&self, run_id: u64, attempt: u64, member: &str) -> Result<ObjectKey, EvidenceError> {
        require_positive(run_id, "run ID")?;
        require_positive(attempt, "attempt")?;
        if !RUN_MEMBERS.contains(&member) {
            return Err(EvidenceError::InvalidInput(format!("{member:?} is not a run-record member")));
        }
        self.key(["runs".to_owned(), run_id.to_string(), attempt.to_string(), member.to_owned()], "")
    }

    /// The run, attempt, and member of a run-record member key, when `key`
    /// is exactly the key [`Self::run_member`] builds for them.
    pub fn parse_run_member(&self, key: &ObjectKey) -> Option<(u64, u64, String)> {
        let path = self.relative(key)?.strip_prefix("runs/")?;
        let [run_id, attempt, member] = path.split('/').collect::<Vec<_>>()[..] else {
            return None;
        };
        let parsed = (run_id.parse().ok()?, attempt.parse().ok()?, member.to_owned());
        let rebuilt = self.run_member(parsed.0, parsed.1, &parsed.2).ok()?;
        (rebuilt == *key).then_some(parsed)
    }

    /// The admitted-commit index:`rb/runs/by-head/`, or one commit's entries
    /// `rb/runs/by-head/<head>/` when `head` is given.
    pub fn run_index_prefix(&self, head: Option<&ObjectId>) -> Result<ObjectKey, EvidenceError> {
        match head {
            None => self.key(["runs", "by-head"], "/"),
            Some(head) => {
                require_object_id(head, "admitted head")?;
                self.key(["runs", "by-head", head.0.as_str()], "/")
            }
        }
    }

    /// One admitted-commit index entry:
    /// `rb/runs/by-head/<head>/<run_id>/<attempt>/<entry>`, where `entry` is
    /// one of [`RUN_INDEX_ENTRIES`].
    ///
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] for an abbreviated head, a zero ID, or
    /// an unknown entry.
    pub fn run_index(&self, head: &ObjectId, run_id: u64, attempt: u64, entry: &str) -> Result<ObjectKey, EvidenceError> {
        require_object_id(head, "admitted head")?;
        require_positive(run_id, "run ID")?;
        require_positive(attempt, "attempt")?;
        if !RUN_INDEX_ENTRIES.contains(&entry) {
            return Err(EvidenceError::InvalidInput(format!("{entry:?} is not a run index entry")));
        }
        self.key(["runs".to_owned(), "by-head".to_owned(), head.0.clone(), run_id.to_string(), attempt.to_string(), entry.to_owned()], "")
    }

    /// The admitted head, run, attempt, and entry of an index key, when `key`
    /// is exactly the key [`Self::run_index`] builds for them.
    pub fn parse_run_index(&self, key: &ObjectKey) -> Option<(ObjectId, u64, u64, String)> {
        let path = self.relative(key)?.strip_prefix("runs/by-head/")?;
        let [head, run_id, attempt, entry] = path.split('/').collect::<Vec<_>>()[..] else {
            return None;
        };
        let parsed = (ObjectId(head.to_owned()), run_id.parse().ok()?, attempt.parse().ok()?, entry.to_owned());
        let rebuilt = self.run_index(&parsed.0, parsed.1, parsed.2, &parsed.3).ok()?;
        (rebuilt == *key).then_some(parsed)
    }

    /// A durable historical coverage certification: the exact certification
    /// bytes an anchor carried, kept after the anchor moves.
    /// `rb/runs/anchor-certifications/<environment>/<certification_sha256>/<plan_sha256>.json`.
    pub fn anchor_certification(
        &self,
        environment: &str,
        certification_sha256: &str,
        plan_sha256: &str,
    ) -> Result<ObjectKey, EvidenceError> {
        require_hex(certification_sha256, 64..=64, "certification digest")?;
        require_hex(plan_sha256, 64..=64, "plan digest")?;
        self.key(
            [
                "runs".to_owned(),
                "anchor-certifications".to_owned(),
                encode_segment(environment)?,
                certification_sha256.to_owned(),
                plan_sha256.to_owned(),
            ],
            ".json",
        )
    }

    /// `key` without this repository's segment and `/`; `None` for another
    /// repository's key.
    fn relative<'k>(&self, key: &'k ObjectKey) -> Option<&'k str> {
        key.0.strip_prefix(&encode_segment(&self.segment).ok()?)?.strip_prefix('/')
    }

    /// The scope, cell, and inputs `segments` spell: a scope's segments, the
    /// three cell segments, then the input segments.
    fn coordinates(segments: &[&str]) -> Option<CellCoordinates> {
        let (scope, rest) = match segments {
            ["main", rest @ ..] => (Scope::Main, rest),
            ["prs", number, rest @ ..] => {
                let parsed: u64 = number.parse().ok().filter(|number| *number > 0)?;
                (parsed.to_string() == *number).then_some(())?;
                (Scope::PullRequest(parsed), rest)
            }
            ["branches", digest, rest @ ..] => {
                require_hex(digest, 64..=64, "branch digest").ok()?;
                (Scope::Branch { digest: (*digest).to_owned() }, rest)
            }
            _ => return None,
        };
        let [package, environment, gate, inputs @ ..] = rest else {
            return None;
        };
        Some(CellCoordinates {
            scope,
            cell: CellKey {
                package: decode_segment(package).ok()?,
                environment: decode_segment(environment).ok()?,
                gate: decode_segment(gate).ok()?,
            },
            inputs: InputDescriptor::from_segments(inputs)?,
        })
    }

    /// The coordinates of a cell index key, when `key` is exactly the key
    /// [`Self::cell_index`] builds for them; `None` for anything else under
    /// a scope (main's `latest.json` pointers included).
    pub fn parse_index(&self, key: &ObjectKey) -> Option<CellCoordinates> {
        let path = self.relative(key)?.strip_suffix(".json")?;
        let segments: Vec<&str> = path.split('/').collect();
        let coordinates = Self::coordinates(&segments)?;
        let rebuilt = self.cell_index(&coordinates.scope, &coordinates.cell, &coordinates.inputs).ok()?;
        (rebuilt == *key).then_some(coordinates)
    }

    /// The coordinates and attempt ID (or historical SHA-256) of a revision.
    pub fn parse_revision(&self, key: &ObjectKey) -> Option<(CellCoordinates, String)> {
        let (coordinates, revision) = Self::parse_relative_revision(self.relative(key)?)?;
        let rebuilt = self.revision(&coordinates.scope, &coordinates.cell, &coordinates.inputs, revision).ok()?;
        (rebuilt == *key).then(|| (coordinates, revision.to_owned()))
    }

    pub(crate) fn parse_relative_revision(relative: &str) -> Option<(CellCoordinates, &str)> {
        let path = relative.strip_prefix("revisions/")?.strip_suffix(".json")?;
        let (path, revision) = path.rsplit_once('/')?;
        if !is_revision_attempt(revision) && require_hex(revision, 64..=64, "revision").is_err() {
            return None;
        }
        let segments: Vec<&str> = path.split('/').collect();
        Some((Self::coordinates(&segments)?, revision))
    }

    /// The tag, cell, inputs, and record SHA-256 of a release-cited record
    /// key, when `key` is exactly the key [`Self::release_record`] builds
    /// for them.
    pub fn parse_release_record(&self, key: &ObjectKey) -> Option<(String, CellKey, InputDescriptor, String)> {
        let path = self.relative(key)?.strip_prefix("releases/")?.strip_suffix(".json")?;
        let (path, sha256) = path.rsplit_once('/')?;
        let segments: Vec<&str> = path.split('/').collect();
        let [tag, package, environment, gate, inputs @ ..] = segments.as_slice() else {
            return None;
        };
        let cell = CellKey {
            package: decode_segment(package).ok()?,
            environment: decode_segment(environment).ok()?,
            gate: decode_segment(gate).ok()?,
        };
        let inputs = InputDescriptor::from_segments(inputs)?;
        let tag = decode_segment(tag).ok()?;
        let rebuilt = self.release_record(&tag, &cell, &inputs, sha256).ok()?;
        (rebuilt == *key).then(|| (tag, cell, inputs, sha256.to_owned()))
    }
}
