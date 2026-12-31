//! Resolve the authority from canonical main and persist a validated offline reading.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use async_trait::async_trait;

use crate::canonical::{Json, Object};
use crate::contracts::{CutoverState, Document, Fields, git_object, one_of, positive, string};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::RepositoryContext;

mod github;
pub use github::GitHubMain;

pub const AUTHORITY_PATH: &str = ".github/ci/evidence-authority.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authority {
    Notes,
    Paused,
    R2,
}

impl Authority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Notes => "notes",
            Self::Paused => "paused",
            Self::R2 => "r2",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthoritySource {
    CanonicalMain(CutoverState),
    LocalCache(CutoverState),
    Unreadable(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorityReading {
    pub authority: Authority,
    pub repository_id: u64,
    pub commit: Option<ObjectId>,
    pub source: AuthoritySource,
}

impl AuthorityReading {
    pub fn unavailable(repository: &RepositoryContext, reason: String) -> Self {
        Self { authority: Authority::Paused, repository_id: repository.repository_id, commit: None,
            source: AuthoritySource::Unreadable(reason) }
    }

    fn validated(repository_id: u64, commit: ObjectId, source: AuthoritySource) -> Self {
        let authority = match &source {
            AuthoritySource::CanonicalMain(state) | AuthoritySource::LocalCache(state) => match state.state.as_str() {
                "notes" => Authority::Notes,
                "r2" => Authority::R2,
                _ => Authority::Paused,
            },
            AuthoritySource::Unreadable(_) => Authority::Paused,
        };
        Self { authority, repository_id, commit: Some(commit), source }
    }

    pub fn source_name(&self) -> &'static str {
        match &self.source {
            AuthoritySource::CanonicalMain(_) => "canonical_main",
            AuthoritySource::LocalCache(_) => "local_cache",
            AuthoritySource::Unreadable(_) => "unavailable",
        }
    }

    pub fn reason(&self) -> &str {
        match &self.source {
            AuthoritySource::CanonicalMain(state) | AuthoritySource::LocalCache(state) => &state.reason,
            AuthoritySource::Unreadable(reason) => reason,
        }
    }

    pub fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("kind", "cutover_reading")
            .insert("schema_version", Json::uint(1))
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("authority", self.authority.as_str())
            .insert("source", self.source_name())
            .insert("reason", Json::string(self.reason()));
        if let Some(commit) = &self.commit {
            object.insert("commit", Json::string(&commit.0));
        }
        Json::Object(object)
    }
}

/// Only disconnection permits falling back to a local cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MainFileError {
    Disconnected(String),
    Invalid(String),
    /// The path does not exist at the commit. A missing authority file is
    /// as invalid as a malformed one; a missing pin means main pins nothing.
    Missing(String),
}

#[async_trait]
pub trait MainAuthority: Send + Sync {
    /// Resolve the canonical repository's exact refs/heads/main as a commit.
    async fn main_commit(&self, repository: &RepositoryContext) -> Result<ObjectId, MainFileError>;
    /// Read a regular file from the pinned canonical commit.
    async fn file(&self, repository: &RepositoryContext, commit: &ObjectId, path: &str)
        -> Result<Vec<u8>, MainFileError>;
}

pub struct AuthorityCache {
    path: PathBuf,
}

impl AuthorityCache {
    pub fn under(home: &Path) -> Self {
        Self { path: crate::config::config_path(home).with_file_name("authority.json") }
    }

    fn load(&self, repository: &RepositoryContext) -> Result<Option<CachedMain>, EvidenceError> {
        let Some(bytes) = crate::config::read_private(&self.path)? else {
            return Ok(None);
        };
        let cached = CachedMain::load(&bytes)
            .map_err(|error| error.into_input_error(&self.path.display().to_string()))?;
        if cached.repository_id != repository.repository_id {
            return Err(EvidenceError::InvalidInput(format!("{}: /repository_id does not match the canonical repository", self.path.display())));
        }
        Ok(Some(cached))
    }

    fn save(&self, reading: &CachedMain) -> Result<(), EvidenceError> {
        let invalid = |error: std::io::Error| EvidenceError::Unavailable(format!("{}: {error}", self.path.display()));
        let bytes = reading.to_canonical()?;
        let parent = self.path.parent().expect("the authority cache is in the client directory");
        crate::config::create_private_directory(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent).map_err(invalid)?;
        crate::config::restrict_to_owner(file.path())?;
        if !crate::config::check_private(file.path())? {
            return Err(EvidenceError::Unavailable("the authority cache temporary file vanished".to_owned()));
        }
        file.write_all(bytes.as_bytes()).and_then(|()| file.as_file().sync_all()).map_err(invalid)?;
        file.persist(&self.path).map_err(|error| invalid(error.error))?;
        Ok(())
    }
}

struct CachedMain {
    repository_id: u64,
    commit: ObjectId,
    state: CutoverState,
}

impl Document for CachedMain {
    const KIND: &'static str = "authority_cache";
    const MAX_BYTES: usize = CutoverState::MAX_BYTES;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository_id = fields.required("repository_id", positive);
        let commit = fields.required("commit", git_object);
        let state = fields.required("state", one_of(crate::contracts::CUTOVER_STATES));
        let reason = fields.required("reason", string);
        Some(Self { repository_id: repository_id?, commit: ObjectId(commit?),
            state: CutoverState { state: state?, reason: reason? } })
    }

    fn body(&self) -> Object {
        let mut object = self.state.body();
        object.insert("repository_id", Json::uint(self.repository_id)).insert("commit", Json::string(&self.commit.0));
        object
    }
}

/// Resolve one reading. Hosted callers pass no cache.
pub async fn read_authority(
    forge: &dyn MainAuthority,
    repository: &RepositoryContext,
    cache: Option<&AuthorityCache>,
) -> AuthorityReading {
    let (result, commit) = match forge.main_commit(repository).await {
        Ok(commit) if commit.to_raw().is_some_and(|raw| raw != [0; 20]) => {
            let result = forge.file(repository, &commit, AUTHORITY_PATH).await.and_then(|bytes| {
                CutoverState::load(&bytes).map_err(|error| MainFileError::Invalid(format!("{AUTHORITY_PATH}: {error}")))
            });
            (result, Some(commit))
        }
        Ok(_) => (Err(MainFileError::Invalid("refs/heads/main did not resolve to a full commit ID".to_owned())), None),
        Err(error) => (Err(error), None),
    };
    match result {
        Ok(state) => {
            let commit = commit.expect("a live state was read from the resolved commit");
            if let Some(cache) = cache {
                let _ = cache.save(&CachedMain { repository_id: repository.repository_id, commit: commit.clone(), state: state.clone() });
            }
            AuthorityReading::validated(repository.repository_id, commit, AuthoritySource::CanonicalMain(state))
        }
        Err(MainFileError::Disconnected(reason)) => {
            if let Some(cache) = cache {
                match cache.load(repository) {
                    Ok(Some(cached)) => return AuthorityReading::validated(
                        cached.repository_id, cached.commit, AuthoritySource::LocalCache(cached.state),
                    ),
                    Ok(None) => {}
                    Err(error) => return AuthorityReading::unavailable(repository, format!("{reason}; {error}")),
                }
            }
            AuthorityReading::unavailable(repository, reason)
        }
        Err(MainFileError::Invalid(reason) | MainFileError::Missing(reason)) => {
            let mut reading = AuthorityReading::unavailable(repository, reason);
            reading.commit = commit;
            reading
        }
    }
}

/// Resolve canonical main using the credentials available to this caller.
pub async fn github_authority(env: impl Fn(&str) -> Option<String>, home: Option<&Path>) -> AuthorityReading {
    let repository = RepositoryContext::rusty_biscuit();
    match github_main(env, home) {
        Ok((forge, cache)) => read_authority(&forge, &repository, cache.as_ref()).await,
        Err(reason) => AuthorityReading::unavailable(&repository, reason),
    }
}

/// The GitHub reader and, off Actions, the host cache: Actions always
/// requires a live reading.
pub(crate) fn github_main(
    env: impl Fn(&str) -> Option<String>, home: Option<&Path>,
) -> Result<(GitHubMain, Option<AuthorityCache>), String> {
    let hosted = env("GITHUB_ACTIONS").as_deref() == Some("true");
    let token = main_token(&env, hosted, crate::github::gh_token);
    let cache = if hosted { None } else { home.map(AuthorityCache::under) };
    match GitHubMain::new(token) {
        Ok(forge) => Ok((forge, cache)),
        Err(MainFileError::Disconnected(reason) | MainFileError::Invalid(reason) | MainFileError::Missing(reason)) => {
            Err(reason)
        }
    }
}

/// The credential main is read with. A host without a token in its environment
/// uses its `gh` login: GitHub answers only 60 anonymous requests an hour.
fn main_token(
    env: impl Fn(&str) -> Option<String>, hosted: bool, host_login: impl FnOnce() -> Option<String>,
) -> Option<String> {
    let nonempty = |name| env(name).filter(|token| !token.is_empty());
    if hosted {
        return nonempty("GITHUB_TOKEN");
    }
    nonempty("GH_TOKEN").or_else(|| nonempty("GITHUB_TOKEN")).or_else(host_login)
}

pub fn not_authoritative(reading: &AuthorityReading, operation: &str) -> EvidenceError {
    EvidenceError::Unavailable(format!(
        "{operation} refused: the evidence authority is {} ({}): {}",
        reading.authority.as_str(), reading.source_name(), reading.reason(),
    ))
}

#[cfg(test)]
mod tests {
    use super::main_token;

    #[test]
    fn main_is_read_with_the_hosts_login_only_where_no_token_is_set() {
        let both = |name: &str| matches!(name, "GH_TOKEN" | "GITHUB_TOKEN").then(|| name.to_lowercase());
        let none = |_: &str| None;
        let login = || Some("gh-login".to_owned());
        assert_eq!(main_token(both, false, || panic!("a token was set")).as_deref(), Some("gh_token"));
        assert_eq!(main_token(none, false, login).as_deref(), Some("gh-login"));
        assert_eq!(main_token(none, false, || None), None);
        assert_eq!(main_token(both, true, || panic!("a workflow has no login")).as_deref(), Some("github_token"));
        assert_eq!(main_token(none, true, || panic!("a workflow has no login")), None);
    }
}
