//! Idempotent inspection and convergence of the evidence bucket, its grace
//! lifecycle rule, and its account API tokens.
//!
//! [`provision`] first reads everything (bucket, public access, lifecycle,
//! permission groups, every token page) and classifies each resource as
//! `ok`, `missing`, `tolerated`, or `drift`. Inspection stops there. Apply
//! refuses, having written nothing, when anything drifted; otherwise it
//! creates only what is missing. Nothing is ever modified in place,
//! deleted, or revoked. A created token's secret goes only to a new
//! owner-restricted file under the request's secrets directory.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::canonical::{Json, Object, canonical};
use crate::config::{Access, HostConfig};
use crate::contracts::Document;
use crate::error::EvidenceError;
use crate::retention::GRACE_DAYS;
use crate::storage::r2::R2Settings;

use super::cloudflare::{At, Cloudflare, Method};
use super::private;

/// The only storage class the Free allowance covers.
pub const STORAGE_CLASS: &str = "Standard";
/// The grace copies' prefix; the lifecycle rule expires only these.
pub const GRACE_PREFIX: &str = "rb/superseded/";
/// The ID apply gives the grace rule.
pub const GRACE_RULE_ID: &str = "rb-superseded-grace";
/// Cloudflare adds this rule to a new bucket; it aborts multipart uploads
/// left incomplete for 7 days and never touches a committed object, so it
/// is tolerated (kept, never added).
pub const DEFAULT_ABORT_RULE_ID: &str = "Default Multipart Abort Rule";
const DEFAULT_ABORT_SECONDS: u64 = 7 * 86_400;

/// Permission group names, as Cloudflare lists them.
pub const ITEM_READ: &str = "Workers R2 Storage Bucket Item Read";
pub const ITEM_WRITE: &str = "Workers R2 Storage Bucket Item Write";
pub const ANALYTICS_READ: &str = "Account Analytics Read";
const STORAGE_WRITE: &str = "Workers R2 Storage Write";
const ACCOUNT_TOKENS_WRITE: &str = "Account API Tokens Write";

/// Token pages read before the listing is reported unavailable.
const TOKEN_PAGE_BOUND: u64 = 200;
const TOKEN_PAGE_SIZE: u64 = 50;

/// What a token is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenRole {
    /// Protected GitHub writers: Object Read & Write on this bucket.
    Writer,
    /// Pull-request planning and other readers: Object Read on this bucket.
    Reader,
    /// One developer host or test rig: Object Read & Write on this bucket.
    Host,
    /// Usage monitoring: Account Analytics Read, no object access.
    Metrics,
}

impl TokenRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Writer => "writer",
            Self::Reader => "reader",
            Self::Host => "host",
            Self::Metrics => "metrics",
        }
    }
}

/// What to converge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvisionRequest {
    pub bucket: String,
    /// Hosts whose token must exist, by name (`[a-z0-9-]`, 1 to 40). Host
    /// tokens not named here are still recognized and checked.
    pub hosts: Vec<String>,
    /// Where apply writes created secrets.
    pub secrets: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Inspect,
    Apply,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inspect => "inspect",
            Self::Apply => "apply",
        }
    }
}

/// One resource's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Missing,
    /// Present, not this client's, and harmless: kept as it is.
    Tolerated,
    /// Present and wrong; apply refuses while any exists.
    Drift,
    /// Created by this apply.
    Created,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Missing => "missing",
            Self::Tolerated => "tolerated",
            Self::Drift => "drift",
            Self::Created => "created",
        }
    }
}

/// One resource, as found or as apply left it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// `bucket`, `public-access`, `lifecycle-rule`, or `token`.
    pub resource: &'static str,
    /// The bucket, domain, rule ID, or token name.
    pub name: String,
    /// The token ID (also the token's S3 access key ID), when one exists.
    pub id: Option<String>,
    pub status: Status,
    pub detail: String,
    /// Where apply wrote a created token's secret.
    pub secret_file: Option<PathBuf>,
}

impl Finding {
    fn new(resource: &'static str, name: &str, status: Status, detail: impl Into<String>) -> Self {
        Self { resource, name: name.to_owned(), id: None, status, detail: detail.into(), secret_file: None }
    }
}

/// The overall answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Everything exists as it should.
    Converged,
    /// Inspection only: something is missing and nothing drifted.
    Missing,
    /// Something drifted; apply refused it.
    Drift,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Converged => "converged",
            Self::Missing => "missing",
            Self::Drift => "drift",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvisionReport {
    pub mode: Mode,
    pub bucket: String,
    pub state: State,
    pub findings: Vec<Finding>,
    /// Write requests sent.
    pub writes: u64,
}

impl ProvisionReport {
    /// The `operator_provision` document. It holds no secret and no account
    /// ID.
    pub fn to_json(&self) -> Json {
        let findings = self
            .findings
            .iter()
            .map(|finding| {
                let mut object = Object::new();
                object
                    .insert("resource", finding.resource)
                    .insert("name", Json::string(&finding.name))
                    .insert("status", finding.status.as_str())
                    .insert("detail", Json::string(&finding.detail));
                if let Some(id) = &finding.id {
                    object.insert("id", Json::string(id));
                }
                if let Some(path) = &finding.secret_file {
                    object.insert("secret_file", Json::string(&path.display().to_string()));
                }
                Json::Object(object)
            })
            .collect();
        let mut object = Object::new();
        object
            .insert("kind", "operator_provision")
            .insert("mode", self.mode.as_str())
            .insert("bucket", Json::string(&self.bucket))
            .insert("state", self.state.as_str())
            .insert("findings", Json::Array(findings))
            .insert("writes", Json::uint(self.writes));
        Json::Object(object)
    }

    /// The bucket name, every rule ID, and every token ID found or created.
    pub fn resource_ids(&self) -> Vec<String> {
        let mut ids = vec![format!("bucket:{}", self.bucket)];
        for finding in &self.findings {
            match (finding.resource, &finding.id) {
                ("lifecycle-rule", _) => ids.push(format!("lifecycle-rule:{}", finding.name)),
                ("token", Some(id)) => ids.push(format!("token:{}:{id}", finding.name)),
                _ => {}
            }
        }
        ids
    }
}

/// The token name of `role` (`host` names its host).
pub fn token_name(bucket: &str, role: TokenRole, host: Option<&str>) -> String {
    match host {
        Some(host) => format!("{bucket}-host-{host}"),
        None => format!("{bucket}-{}", role.as_str()),
    }
}

/// The file apply writes a created token's secret to.
pub fn secret_file(secrets: &Path, role: TokenRole, host: Option<&str>) -> PathBuf {
    match (role, host) {
        (TokenRole::Host, Some(host)) => secrets.join(format!("host-{host}.config.json")),
        _ => secrets.join(format!("{}.env", role.as_str())),
    }
}

/// The R2 S3 secret access key of an API token: the SHA-256 hex of its
/// value (its access key ID is the token's ID).
pub fn s3_secret(token_value: &str) -> String {
    biscuit_hash::sha256_hash_bytes(token_value.as_bytes())
}

fn check_host(host: &str) -> Result<(), EvidenceError> {
    let shaped = (1..=40).contains(&host.len())
        && host.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && !host.starts_with('-')
        && !host.ends_with('-');
    if shaped {
        Ok(())
    } else {
        Err(EvidenceError::InvalidInput(format!(
            "host {host:?} must be 1 to 40 lowercase letters, digits, and inner hyphens"
        )))
    }
}

// --- What the account holds --------------------------------------------------

struct Groups {
    read: String,
    write: String,
    analytics: String,
}

#[derive(Debug, Clone)]
pub(super) struct Token {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) status: String,
    /// `(effect, resources canonical with the account as {account}, group IDs)`.
    pub(super) policies: Vec<(String, String, BTreeSet<String>)>,
}

#[derive(Debug, Clone)]
enum RuleClass {
    Grace,
    DefaultAbort,
    Foreign(String),
}

#[derive(Debug, Clone)]
struct Rule {
    id: String,
    /// As read, so a kept rule is sent back unchanged.
    raw: Json,
    class: RuleClass,
}

struct Bucket {
    storage_class: String,
    public_dev_url: bool,
    custom_domains: Vec<String>,
    rules: Vec<Rule>,
}

/// Inspects, or converges, the bucket, its lifecycle, and its tokens.
///
/// # Errors
///
/// `InvalidInput` for a bad request, a secrets directory that cannot hold
/// protected files, or a secret file already in place (apply, before any
/// write); `Unauthorized` when the API refuses the token; `Malformed`,
/// located, for a response that does not have the documented shape;
/// `Unavailable` otherwise. A read error leaves nothing applied; a write
/// error stops apply where it is, and the next inspection shows what
/// exists.
pub async fn provision(api: &Cloudflare, request: &ProvisionRequest, mode: Mode) -> Result<ProvisionReport, EvidenceError> {
    let mut hosts = BTreeSet::new();
    for host in &request.hosts {
        check_host(host)?;
        if !hosts.insert(host.as_str()) {
            return Err(EvidenceError::InvalidInput(format!("host {host:?} is named twice")));
        }
    }
    let bucket = read_bucket(api, &request.bucket).await?;
    let groups = read_groups(api).await?;
    let tokens = read_tokens(api).await?;

    let mut findings = bucket_findings(&request.bucket, bucket.as_ref());
    let expected = expected_tokens(&request.bucket, &hosts, &tokens);
    findings.extend(token_findings(api, &request.bucket, &groups, &expected, &tokens));
    let report = |findings: Vec<Finding>| ProvisionReport {
        mode,
        bucket: request.bucket.clone(),
        state: overall(&findings),
        findings,
        writes: api.writes(),
    };
    if mode == Mode::Inspect || findings.iter().any(|finding| finding.status == Status::Drift) {
        return Ok(report(findings));
    }

    // Apply. Every secret file must be writable before the first token
    // exists, so a created secret is never lost to a refused file.
    let creating: Vec<(TokenRole, Option<String>)> = expected
        .iter()
        .filter(|(name, _)| !tokens.iter().any(|token| &token.name == *name))
        .map(|(_, (role, host))| (*role, host.clone()))
        .collect();
    if !creating.is_empty() {
        private::probe(&request.secrets)?;
        for (role, host) in &creating {
            let path = secret_file(&request.secrets, *role, host.as_deref());
            if std::fs::symlink_metadata(&path).is_ok() {
                return Err(EvidenceError::InvalidInput(format!(
                    "{} already exists; move it away before a new {} token is created",
                    path.display(),
                    role.as_str()
                )));
            }
        }
    }

    let mut bucket = bucket;
    if bucket.is_none() {
        let mut body = Object::new();
        body.insert("name", Json::string(&request.bucket)).insert("storageClass", STORAGE_CLASS);
        api.v4(Method::Post, "/accounts/{account}/r2/buckets", Some(&Json::Object(body)), false).await?;
        bucket = read_bucket(api, &request.bucket).await?;
        let Some(created) = &bucket else {
            return Err(EvidenceError::Unavailable(format!(
                "Cloudflare reported {} created, but it cannot be read back",
                request.bucket
            )));
        };
        let mut fresh = bucket_findings(&request.bucket, Some(created));
        for finding in &mut fresh {
            if finding.resource == "bucket" {
                finding.status = Status::Created;
                finding.detail = format!("created, private, storage class {STORAGE_CLASS}");
            }
        }
        findings.retain(|finding| finding.resource == "token");
        fresh.extend(findings);
        findings = fresh;
        if findings.iter().any(|finding| finding.status == Status::Drift) {
            return Ok(report(findings));
        }
    }
    let rules = bucket.as_ref().map(|bucket| bucket.rules.clone()).unwrap_or_default();
    if !rules.iter().any(|rule| matches!(rule.class, RuleClass::Grace)) {
        let mut sent: Vec<Json> = rules.iter().map(|rule| rule.raw.clone()).collect();
        sent.push(grace_rule());
        let mut body = Object::new();
        body.insert("rules", Json::Array(sent));
        let path = format!("/accounts/{{account}}/r2/buckets/{}/lifecycle", request.bucket);
        api.v4(Method::Put, &path, Some(&Json::Object(body)), false).await?;
        for finding in &mut findings {
            if finding.resource == "lifecycle-rule" && finding.status == Status::Missing {
                finding.status = Status::Created;
                finding.detail = grace_detail();
            }
        }
    }
    for (role, host) in creating {
        let name = token_name(&request.bucket, role, host.as_deref());
        let (id, value) = create_token(api, &request.bucket, &groups, role, &name).await?;
        let path = secret_file(&request.secrets, role, host.as_deref());
        private::create(&path, &secret_document(api, &request.bucket, role, &id, &value)?)?;
        if let Some(finding) = findings.iter_mut().find(|finding| finding.resource == "token" && finding.name == name) {
            finding.status = Status::Created;
            finding.id = Some(id);
            finding.detail = format!("created; its secret is only in {}", path.display());
            finding.secret_file = Some(path);
        }
    }
    Ok(report(findings))
}

fn overall(findings: &[Finding]) -> State {
    if findings.iter().any(|finding| finding.status == Status::Drift) {
        State::Drift
    } else if findings.iter().any(|finding| finding.status == Status::Missing) {
        State::Missing
    } else {
        State::Converged
    }
}

// --- Bucket, public access, lifecycle ---------------------------------------

async fn read_bucket(api: &Cloudflare, name: &str) -> Result<Option<Bucket>, EvidenceError> {
    let base = format!("/accounts/{{account}}/r2/buckets/{name}");
    let Some(result) = api.v4(Method::Get, &base, None, true).await? else {
        return Ok(None);
    };
    let source = format!("GET {base}");
    let at = At::new(api, &source);
    let root = at.root(&result).map_err(|_| at.shape("/result", "must be an object"))?;
    let found = at.text(root, "/result", "name")?;
    if found != name {
        return Err(at.shape("/result/name", &format!("is {found:?}, not the requested bucket {name:?}")));
    }
    let storage_class = at.text(root, "/result", "storage_class")?;

    let managed_path = format!("{base}/domains/managed");
    let managed = required(api.v4(Method::Get, &managed_path, None, false).await?);
    let source = format!("GET {managed_path}");
    let at = At::new(api, &source);
    let public_dev_url = at.flag(at.root(&managed).map_err(|_| at.shape("/result", "must be an object"))?, "/result", "enabled")?;

    let custom_path = format!("{base}/domains/custom");
    let custom = required(api.v4(Method::Get, &custom_path, None, false).await?);
    let source = format!("GET {custom_path}");
    let at = At::new(api, &source);
    let custom_root = at.root(&custom).map_err(|_| at.shape("/result", "must be an object"))?;
    let domains = at.list(custom_root, "/result", "domains")?;
    let custom_domains = at
        .elements(domains, "/result/domains")?
        .into_iter()
        .map(|(pointer, domain)| at.text(domain, &pointer, "domain"))
        .collect::<Result<_, _>>()?;

    let lifecycle_path = format!("{base}/lifecycle");
    let lifecycle = required(api.v4(Method::Get, &lifecycle_path, None, false).await?);
    let source = format!("GET {lifecycle_path}");
    let at = At::new(api, &source);
    let lifecycle_root = at.root(&lifecycle).map_err(|_| at.shape("/result", "must be an object"))?;
    let listed = at.list(lifecycle_root, "/result", "rules")?;
    let rules = at
        .elements(listed, "/result/rules")?
        .into_iter()
        .map(|(pointer, rule)| read_rule(&at, &pointer, rule))
        .collect::<Result<_, _>>()?;
    Ok(Some(Bucket { storage_class, public_dev_url, custom_domains, rules }))
}

/// `v4` with `absent_ok: false` never answers `None`.
fn required(result: Option<Json>) -> Json {
    result.unwrap_or(Json::Null)
}

/// An `Age` transition's seconds, or why the condition is not one.
fn age(at: &At<'_>, transition: &Object, pointer: &str) -> Result<Result<u64, String>, EvidenceError> {
    let condition = at.object(transition, pointer, "condition")?;
    let pointer = format!("{pointer}/condition");
    let kind = at.text(condition, &pointer, "type")?;
    if kind != "Age" {
        return Ok(Err(format!("a {kind} condition")));
    }
    Ok(Ok(at.count(condition, &pointer, "maxAge")?))
}

fn read_rule(at: &At<'_>, pointer: &str, rule: &Object) -> Result<Rule, EvidenceError> {
    let id = at.text(rule, pointer, "id")?;
    let enabled = at.flag(rule, pointer, "enabled")?;
    let conditions = at.object(rule, pointer, "conditions")?;
    // Cloudflare omits the prefix from a rule that covers the whole bucket.
    let prefix = match conditions.get("prefix") {
        None => String::new(),
        Some(_) => at.string(conditions, &format!("{pointer}/conditions"), "prefix")?,
    };
    let optional_object = |name: &str| -> Result<Option<&Object>, EvidenceError> {
        match rule.get(name) {
            None => Ok(None),
            Some(_) => at.object(rule, pointer, name).map(Some),
        }
    };
    let delete = optional_object("deleteObjectsTransition")?;
    let abort = optional_object("abortMultipartUploadsTransition")?;
    let tiers = match rule.get("storageClassTransitions") {
        None => 0,
        Some(_) => at.list(rule, pointer, "storageClassTransitions")?.len(),
    };
    let delete_age = match delete {
        Some(delete) => Some(age(at, delete, &format!("{pointer}/deleteObjectsTransition"))?),
        None => None,
    };
    let abort_age = match abort {
        Some(abort) => Some(age(at, abort, &format!("{pointer}/abortMultipartUploadsTransition"))?),
        None => None,
    };
    let grace_seconds = GRACE_DAYS * 86_400;
    let class = match (enabled, &delete_age, &abort_age, tiers) {
        (true, Some(Ok(seconds)), None, 0) if prefix == GRACE_PREFIX && *seconds == grace_seconds => RuleClass::Grace,
        (_, None, Some(Ok(DEFAULT_ABORT_SECONDS)), 0) if prefix.is_empty() => RuleClass::DefaultAbort,
        _ => {
            let mut actions = Vec::new();
            match &delete_age {
                Some(Ok(seconds)) => actions.push(format!("expires objects after {}", duration(*seconds))),
                Some(Err(condition)) => actions.push(format!("expires objects on {condition}")),
                None => {}
            }
            match &abort_age {
                Some(Ok(seconds)) => actions.push(format!("aborts multipart uploads after {}", duration(*seconds))),
                Some(Err(condition)) => actions.push(format!("aborts multipart uploads on {condition}")),
                None => {}
            }
            if tiers > 0 {
                actions.push("changes storage class".to_owned());
            }
            if actions.is_empty() {
                actions.push("does nothing".to_owned());
            }
            let scope = if prefix.is_empty() { "every object".to_owned() } else { format!("prefix {prefix:?}") };
            RuleClass::Foreign(format!(
                "{} rule on {scope}: {}",
                if enabled { "an enabled" } else { "a disabled" },
                actions.join(", ")
            ))
        }
    };
    Ok(Rule { id, raw: Json::Object(rule.clone()), class })
}

fn duration(seconds: u64) -> String {
    if seconds.is_multiple_of(86_400) { format!("{} days", seconds / 86_400) } else { format!("{seconds} seconds") }
}

fn grace_rule() -> Json {
    let mut condition = Object::new();
    condition.insert("type", "Age").insert("maxAge", Json::uint(GRACE_DAYS * 86_400));
    let mut transition = Object::new();
    transition.insert("condition", Json::Object(condition));
    let mut conditions = Object::new();
    conditions.insert("prefix", GRACE_PREFIX);
    let mut rule = Object::new();
    rule.insert("id", GRACE_RULE_ID)
        .insert("enabled", Json::Bool(true))
        .insert("conditions", Json::Object(conditions))
        .insert("deleteObjectsTransition", Json::Object(transition));
    Json::Object(rule)
}

fn grace_detail() -> String {
    format!("expires objects under {GRACE_PREFIX} after {GRACE_DAYS} days")
}

fn bucket_findings(name: &str, bucket: Option<&Bucket>) -> Vec<Finding> {
    let Some(bucket) = bucket else {
        return vec![
            Finding::new("bucket", name, Status::Missing, format!("absent; apply creates it private, storage class {STORAGE_CLASS}")),
            Finding::new("lifecycle-rule", GRACE_RULE_ID, Status::Missing, grace_detail()),
        ];
    };
    let mut findings = vec![if bucket.storage_class == STORAGE_CLASS {
        Finding::new("bucket", name, Status::Ok, format!("storage class {STORAGE_CLASS}"))
    } else {
        Finding::new(
            "bucket",
            name,
            Status::Drift,
            format!("storage class {} where {STORAGE_CLASS} is required; nothing is changed", bucket.storage_class),
        )
    }];
    if bucket.public_dev_url {
        findings.push(Finding::new("public-access", "r2.dev", Status::Drift, "the public r2.dev URL is enabled; disable it"));
    }
    for domain in &bucket.custom_domains {
        findings.push(Finding::new("public-access", domain, Status::Drift, "a custom domain serves the bucket; remove it"));
    }
    let mut grace = false;
    for rule in &bucket.rules {
        findings.push(match &rule.class {
            RuleClass::Grace => {
                grace = true;
                Finding::new("lifecycle-rule", &rule.id, Status::Ok, grace_detail())
            }
            RuleClass::DefaultAbort => Finding::new(
                "lifecycle-rule",
                &rule.id,
                Status::Tolerated,
                "aborts multipart uploads left incomplete for 7 days; touches no committed object",
            ),
            RuleClass::Foreign(what) => Finding::new(
                "lifecycle-rule",
                &rule.id,
                Status::Drift,
                format!("{what}; only the grace rule may expire evidence, and nothing removes this rule automatically"),
            ),
        });
    }
    if !grace {
        findings.push(Finding::new("lifecycle-rule", GRACE_RULE_ID, Status::Missing, grace_detail()));
    }
    findings
}

// --- Tokens --------------------------------------------------------------------

pub(super) async fn permission_group_id(api: &Cloudflare, name: &str) -> Result<String, EvidenceError> {
    let path = format!("/accounts/{{account}}/tokens/permission_groups?name={}", name.replace(' ', "%20"));
    let result = required(api.v4(Method::Get, &path, None, false).await?);
    let source = format!("GET {path}");
    let at = At::new(api, &source);
    let items = result.as_array().ok_or_else(|| at.shape("/result", "must be a list"))?;
    let mut ids = Vec::new();
    for (pointer, group) in at.elements(items, "/result")? {
        if at.text(group, &pointer, "name")? == name {
            ids.push(at.text(group, &pointer, "id")?);
        }
    }
    match ids.as_slice() {
        [id] => Ok(id.clone()),
        [] => Err(EvidenceError::Unavailable(format!("Cloudflare offers no permission group named {name:?}"))),
        _ => Err(at.shape("/result", &format!("lists {name:?} more than once"))),
    }
}

/// Verify the account-owned management token and its account-scoped policy.
pub async fn preflight(api: &Cloudflare, now: u64) -> Result<String, EvidenceError> {
    account_grants(api, &[STORAGE_WRITE, ACCOUNT_TOKENS_WRITE, ANALYTICS_READ]).await?;
    let usage = super::usage::usage(api, now).await;
    if usage.state == super::usage::UsageState::Unavailable {
        return Err(EvidenceError::Unavailable("management token could not prove Account Analytics Read".to_owned()));
    }
    Ok(crate::canonical::identity(api.credentials().account_id()))
}

pub(super) async fn account_grants(api: &Cloudflare, capabilities: &[&str]) -> Result<String, EvidenceError> {
    let verify_path = "/accounts/{account}/tokens/verify";
    let verified = required(api.v4(Method::Get, verify_path, None, false).await?);
    let at = At::new(api, verify_path);
    let verified = at.root(&verified)?;
    let id = at.text(verified, "/result", "id")?;
    if id.len() != 32 || !id.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        || at.text(verified, "/result", "status")? != "active"
    {
        return Err(at.shape("/result", "must identify an active account-owned token"));
    }
    let detail_path = format!("/accounts/{{account}}/tokens/{id}");
    let detail = required(api.v4(Method::Get, &detail_path, None, false).await?);
    let at = At::new(api, "GET /accounts/{account}/tokens/{token-id}");
    let actual = read_token(api, &at, "/result", at.root(&detail)?)?;
    if actual.id != id || actual.status != "active" {
        return Err(at.shape("/result", "token identity or status differs from verification"));
    }
    let account_scope = canonical(&Json::Object({
        let mut resources = Object::new();
        resources.insert(&account_resource("{account}"), "*");
        resources
    }));
    let grants: BTreeSet<_> = actual.policies.iter()
        .filter(|(_, resources, _)| resources == &account_scope)
        .filter(|(effect, _, _)| effect == "allow")
        .flat_map(|(_, _, ids)| ids.iter())
        .collect();
    for &name in capabilities {
        let group = permission_group_id(api, name).await?;
        let denied = actual.policies.iter().any(|(effect, _, ids)| effect != "allow" && ids.contains(&group));
        if denied || !grants.contains(&group) {
            return Err(EvidenceError::Unavailable(format!("token lacks a verified account grant for {name}")));
        }
    }
    Ok(id)
}

async fn read_groups(api: &Cloudflare) -> Result<Groups, EvidenceError> {
    Ok(Groups {
        read: permission_group_id(api, ITEM_READ).await?,
        write: permission_group_id(api, ITEM_WRITE).await?,
        analytics: permission_group_id(api, ANALYTICS_READ).await?,
    })
}

pub(super) async fn read_tokens(api: &Cloudflare) -> Result<Vec<Token>, EvidenceError> {
    let mut tokens = Vec::new();
    for page in 1..=TOKEN_PAGE_BOUND {
        let path = format!("/accounts/{{account}}/tokens?page={page}&per_page={TOKEN_PAGE_SIZE}");
        let envelope = api.envelope(Method::Get, &path, None, false).await?.unwrap_or_default();
        let source = format!("GET {path}");
        let at = At::new(api, &source);
        let items = at.list(&envelope, "", "result")?;
        for (pointer, token) in at.elements(items, "/result")? {
            tokens.push(read_token(api, &at, &pointer, token)?);
        }
        let info = at.object(&envelope, "", "result_info")?;
        let count = at.count(info, "/result_info", "count")?;
        let total = at.count(info, "/result_info", "total_count")?;
        if count != items.len() as u64 {
            return Err(at.shape("/result_info/count", &format!("is {count}, but the page lists {}", items.len())));
        }
        if tokens.len() as u64 >= total {
            return Ok(tokens);
        }
        if items.is_empty() {
            return Err(EvidenceError::Unavailable(format!(
                "Cloudflare {source}: the token listing ended at {} of {total} tokens",
                tokens.len()
            )));
        }
    }
    Err(EvidenceError::Unavailable(format!("the token listing did not end within {TOKEN_PAGE_BOUND} pages")))
}

fn read_token(api: &Cloudflare, at: &At<'_>, pointer: &str, token: &Object) -> Result<Token, EvidenceError> {
    let id = at.text(token, pointer, "id")?;
    let name = at.text(token, pointer, "name")?;
    let status = at.text(token, pointer, "status")?;
    let mut policies = Vec::new();
    let listed = at.list(token, pointer, "policies")?;
    for (pointer, policy) in at.elements(listed, &format!("{pointer}/policies"))? {
        let effect = at.text(policy, &pointer, "effect")?;
        let resources = at.object(policy, &pointer, "resources")?;
        let resources = api.redact(&canonical(&Json::Object(resources.clone())));
        let groups = at.list(policy, &pointer, "permission_groups")?;
        let ids = at
            .elements(groups, &format!("{pointer}/permission_groups"))?
            .into_iter()
            .map(|(pointer, group)| at.text(group, &pointer, "id"))
            .collect::<Result<BTreeSet<_>, _>>()?;
        policies.push((effect, resources, ids));
    }
    Ok(Token { id, name, status, policies })
}

/// Every token name this request expects or recognizes, with its role and
/// host: the three fixed roles, each requested host, and each host token
/// already in the account.
fn expected_tokens(bucket: &str, hosts: &BTreeSet<&str>, tokens: &[Token]) -> BTreeMap<String, (TokenRole, Option<String>)> {
    let mut expected = BTreeMap::new();
    for role in [TokenRole::Writer, TokenRole::Reader, TokenRole::Metrics] {
        expected.insert(token_name(bucket, role, None), (role, None));
    }
    let host_prefix = format!("{bucket}-host-");
    let existing = tokens.iter().filter_map(|token| token.name.strip_prefix(&host_prefix)).filter(|host| check_host(host).is_ok());
    for host in hosts.iter().copied().chain(existing) {
        expected.insert(token_name(bucket, TokenRole::Host, Some(host)), (TokenRole::Host, Some(host.to_owned())));
    }
    expected
}

/// `(resources, group IDs)` a role's token must hold, with the account ID
/// as `{account}`.
fn scope(bucket: &str, groups: &Groups, role: TokenRole) -> (String, BTreeSet<String>) {
    let (resource, ids) = match role {
        TokenRole::Writer => {
            (bucket_resource("{account}", bucket), vec![groups.read.clone(), groups.write.clone()])
        }
        TokenRole::Reader | TokenRole::Host => (bucket_resource("{account}", bucket), vec![groups.read.clone()]),
        TokenRole::Metrics => (account_resource("{account}"), vec![groups.analytics.clone()]),
    };
    let mut resources = Object::new();
    resources.insert(&resource, "*");
    (canonical(&Json::Object(resources)), ids.into_iter().collect())
}

pub(super) fn bucket_resource(account: &str, bucket: &str) -> String {
    format!("com.cloudflare.edge.r2.bucket.{account}_default_{bucket}")
}

fn account_resource(account: &str) -> String {
    format!("com.cloudflare.api.account.{account}")
}

fn describe(role: TokenRole) -> &'static str {
    match role {
        TokenRole::Writer => "Object Read & Write on this bucket only",
        TokenRole::Reader | TokenRole::Host => "Object Read on this bucket only",
        TokenRole::Metrics => "Account Analytics Read only",
    }
}

fn token_findings(
    api: &Cloudflare,
    bucket: &str,
    groups: &Groups,
    expected: &BTreeMap<String, (TokenRole, Option<String>)>,
    tokens: &[Token],
) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (name, (role, _)) in expected {
        let held: Vec<&Token> = tokens.iter().filter(|token| &token.name == name).collect();
        let (resources, ids) = scope(bucket, groups, *role);
        let finding = match held.as_slice() {
            [] => Finding::new("token", name, Status::Missing, format!("absent; apply creates it with {}", describe(*role))),
            [token] => {
                let scoped = matches!(token.policies.as_slice(), [(effect, held, held_ids)]
                    if effect == "allow" && *held == resources && *held_ids == ids);
                let mut finding = if token.status != "active" {
                    Finding::new("token", name, Status::Drift, format!("status is {:?}, not active", token.status))
                } else if scoped {
                    Finding::new("token", name, Status::Ok, describe(*role))
                } else {
                    let held = token.policies.iter().map(|(effect, resources, _)| format!("{effect} {resources}")).collect::<Vec<_>>();
                    Finding::new(
                        "token",
                        name,
                        Status::Drift,
                        api.redact(&format!(
                            "wrongly scoped: must hold exactly {} ({resources}); holds {}",
                            describe(*role),
                            if held.is_empty() { "no policy".to_owned() } else { held.join("; ") }
                        )),
                    )
                };
                finding.id = Some(token.id.clone());
                finding
            }
            many => {
                let mut finding = Finding::new(
                    "token",
                    name,
                    Status::Drift,
                    format!(
                        "{} tokens share this name ({}); revoke all but one by hand",
                        many.len(),
                        many.iter().map(|token| token.id.as_str()).collect::<Vec<_>>().join(", ")
                    ),
                );
                finding.id = Some(many[0].id.clone());
                finding
            }
        };
        findings.push(finding);
    }
    let prefix = format!("{bucket}-");
    for token in tokens.iter().filter(|token| token.name.starts_with(&prefix) && !expected.contains_key(&token.name)) {
        let mut finding = Finding::new(
            "token",
            &token.name,
            Status::Drift,
            "an extra token in this bucket's name space; revoke it by hand if it is not wanted",
        );
        finding.id = Some(token.id.clone());
        findings.push(finding);
    }
    findings
}

async fn create_token(
    api: &Cloudflare,
    bucket: &str,
    groups: &Groups,
    role: TokenRole,
    name: &str,
) -> Result<(String, String), EvidenceError> {
    let account = api.credentials().account_id();
    let (resource, ids) = match role {
        TokenRole::Writer => (bucket_resource(account, bucket), vec![&groups.read, &groups.write]),
        TokenRole::Reader | TokenRole::Host => (bucket_resource(account, bucket), vec![&groups.read]),
        TokenRole::Metrics => (account_resource(account), vec![&groups.analytics]),
    };
    let mut resources = Object::new();
    resources.insert(&resource, "*");
    let permission_groups = ids
        .into_iter()
        .map(|id| {
            let mut group = Object::new();
            group.insert("id", Json::string(id));
            Json::Object(group)
        })
        .collect();
    let mut policy = Object::new();
    policy
        .insert("effect", "allow")
        .insert("resources", Json::Object(resources))
        .insert("permission_groups", Json::Array(permission_groups));
    let mut body = Object::new();
    body.insert("name", Json::string(name)).insert("policies", Json::Array(vec![Json::Object(policy)]));
    let path = "/accounts/{account}/tokens";
    let result = required(api.v4(Method::Post, path, Some(&Json::Object(body)), false).await?);
    let source = format!("POST {path}");
    let at = At::new(api, &source);
    let root = at.root(&result).map_err(|_| at.shape("/result", "must be an object"))?;
    // The ID first: an answer without a value still names the token to
    // revoke.
    let id = at.text(root, "/result", "id")?;
    let value = at.text(root, "/result", "value").map_err(|error| {
        EvidenceError::Unavailable(format!("token {id} ({name}) was created but its secret was not returned ({error}); revoke it"))
    })?;
    Ok((id, value))
}

/// The bytes of a created token's secret file: a host configuration for a
/// host, `KEY=value` lines for `gh secret set -f` otherwise.
fn secret_document(api: &Cloudflare, bucket: &str, role: TokenRole, id: &str, value: &str) -> Result<Vec<u8>, EvidenceError> {
    let credentials = api.credentials();
    let settings = R2Settings {
        endpoint: credentials.s3_endpoint(),
        bucket: bucket.to_owned(),
        access_key_id: id.to_owned(),
        secret_access_key: s3_secret(value),
    };
    let lines = |names: [&str; 4]| {
        let values = [&settings.endpoint, &settings.bucket, &settings.access_key_id, &settings.secret_access_key];
        names.iter().zip(values).map(|(name, value)| format!("{name}={value}\n")).collect::<String>().into_bytes()
    };
    Ok(match role {
        TokenRole::Host => {
            let config = HostConfig { access: Access::ReadOnly, settings };
            let mut text = config.to_canonical().map_err(|error| EvidenceError::Integrity(error.to_string()))?;
            text.push('\n');
            text.into_bytes()
        }
        TokenRole::Writer => lines(crate::config::WRITER_VARIABLES),
        TokenRole::Reader => lines(crate::config::READER_VARIABLES),
        TokenRole::Metrics => format!(
            "CLOUDFLARE_METRICS_API_TOKEN={value}\nCLOUDFLARE_ACCOUNT_ID={}\n",
            credentials.account_id()
        )
        .into_bytes(),
    })
}
