//! Immutable provenance for a draft opened by the release App.

use bytes::Bytes;

use crate::canonical::{Json, Object, Problem};
use crate::contracts::{CONTROL_DOCUMENT_LIMIT, Document, Fields, array, git_object, positive, string};
use crate::storage::ObjectStore;
use crate::{EvidenceError, RepositoryContext, keys::Keys};

/// The prefix of every draft branch the release App pushes.
pub const DRAFT_BRANCH_PREFIX: &str = "release-plz-";

/// Whether `branch` is `release-plz-<base>-<run_id>-<run_attempt>`, with both
/// run numbers positive and written without a leading zero.
pub fn is_draft_branch(branch: &str, base: &str) -> bool {
    let Some(suffix) = branch.strip_prefix(DRAFT_BRANCH_PREFIX).and_then(|rest| rest.strip_prefix(base))
        .and_then(|rest| rest.strip_prefix('-'))
    else {
        return false;
    };
    let positive = |part: &str| {
        part.bytes().all(|byte| byte.is_ascii_digit()) && part.as_bytes().first().is_some_and(|first| *first != b'0')
    };
    matches!(suffix.split_once('-'), Some((run, attempt)) if positive(run) && positive(attempt))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReleaseProposal {
    pub repository_id: u64,
    pub repository: String,
    pub pr: u64,
    pub base: String,
    pub base_tree: String,
    pub initial_head: String,
    pub branch: String,
    pub bot_id: u64,
    pub packages: Vec<String>,
}

impl Document for ReleaseProposal {
    const KIND: &'static str = "release-proposal";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository_id = fields.required("repository_id", positive);
        let repository = fields.required("repository", string);
        let pr = fields.required("pr", positive);
        let base = fields.required("base", git_object);
        let base_tree = fields.required("base_tree", git_object);
        let initial_head = fields.required("initial_head", git_object);
        let branch = fields.required("branch", string);
        let bot_id = fields.required("bot_id", positive);
        let packages = fields.required("packages", |value, pointer| array(value, pointer, string));
        Some(Self {
            repository_id: repository_id?, repository: repository?, pr: pr?, base: base?, base_tree: base_tree?,
            initial_head: initial_head?, branch: branch?, bot_id: bot_id?, packages: packages?,
        })
    }

    fn body(&self) -> Object {
        let mut fields = Object::new();
        fields.insert("repository_id", Json::uint(self.repository_id))
            .insert("repository", Json::string(&self.repository))
            .insert("pr", Json::uint(self.pr))
            .insert("base", Json::string(&self.base))
            .insert("base_tree", Json::string(&self.base_tree))
            .insert("initial_head", Json::string(&self.initial_head))
            .insert("branch", Json::string(&self.branch))
            .insert("bot_id", Json::uint(self.bot_id))
            .insert("packages", Json::Array(self.packages.iter().map(|name| Json::string(name)).collect()));
        fields
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut violations = Vec::new();
        if self.packages.is_empty() || self.packages.windows(2).any(|pair| pair[0] >= pair[1]) {
            violations.push(Problem::new("invalid-field", "/packages", "expected sorted distinct package names".into()));
        }
        if self.initial_head == self.base {
            violations.push(Problem::new("invalid-field", "/initial_head", "draft must be distinct from its base".into()));
        }
        if !is_draft_branch(&self.branch, &self.base) {
            violations.push(Problem::new(
                "invalid-field",
                "/branch",
                format!("expected {DRAFT_BRANCH_PREFIX}<base>-<run_id>-<run_attempt>"),
            ));
        }
        violations
    }
}

impl ReleaseProposal {
    fn check_repository(&self, context: &RepositoryContext, pr: u64) -> Result<(), EvidenceError> {
        if self.repository_id != context.repository_id || self.repository != context.full_name || self.pr != pr {
            return Err(EvidenceError::Integrity("release proposal repository or pull request does not match its key".into()));
        }
        Ok(())
    }

    pub async fn get(store: &dyn ObjectStore, context: &RepositoryContext, pr: u64) -> Result<Option<Self>, EvidenceError> {
        let key = Keys::new(context).release_proposal(pr)?;
        let Some(body) = store.get(&key, CONTROL_DOCUMENT_LIMIT as u64).await? else { return Ok(None); };
        let bytes = body.bytes().await?;
        let proposal = Self::load(&bytes).map_err(|error| error.into_stored_error(&key.0))?;
        proposal.check_repository(context, pr)?;
        Ok(Some(proposal))
    }

    pub async fn put(&self, store: &dyn ObjectStore, context: &RepositoryContext) -> Result<(), EvidenceError> {
        self.check_repository(context, self.pr)?;
        let key = Keys::new(context).release_proposal(self.pr)?;
        let bytes = self.to_canonical().map_err(|error| error.into_input_error("release proposal"))?;
        crate::retention::scan::put_content_named(store, &key, Bytes::from(bytes), CONTROL_DOCUMENT_LIMIT).await.map(|_| ())
    }
}
