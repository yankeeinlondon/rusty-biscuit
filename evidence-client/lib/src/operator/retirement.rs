//! Exact legacy Worker retirement. Cloudflare identifiers and ownership are
//! read again against an immutable inventory before applying any deletion.

use std::collections::BTreeSet;
use std::path::Path;

use crate::canonical::{Json, Object, canonical, identity, load_strict};
use crate::error::EvidenceError;

use super::BUCKET;
use super::cloudflare::{At, Cloudflare, Method};
use super::journal::{Entry, Journal};
use super::provision::{account_grants, bucket_resource, permission_group_id, read_tokens, ITEM_READ, ITEM_WRITE};

const LEGACY: &str = "evidence-store-development";
const RESTORE: &str = "evidence-store-restore-test";
const LEGACY_D1: &str = "960d8e9e-7a45-4823-bff5-5436c46889a8";
const SURVIVING_D1: &str = "rusty-biscuit";
const LEGACY_BUCKET: &str = "/accounts/{account}/r2/buckets/evidence-store-development";
const OBJECTS: &str = "/accounts/{account}/r2/buckets/evidence-store-development/objects";
const CAPABILITIES: &[&str] = &["Workers Scripts Write", "D1 Write", "Workers R2 Storage Write", "Account API Tokens Write"];

fn refusal(detail: &str) -> EvidenceError {
    EvidenceError::InvalidInput(format!("retirement inventory {detail}"))
}

#[derive(Debug, PartialEq, Eq)]
pub struct Inventory {
    account: String,
    head: String,
    resources: [String; 3],
    survivors: [String; 2],
    tokens: BTreeSet<String>,
}

impl Inventory {
    /// Decode the complete inventory before Cloudflare is contacted.
    pub fn parse(bytes: &[u8]) -> Result<Self, EvidenceError> {
        let document = load_strict(bytes, 1024 * 1024)
            .map_err(|error| refusal(&format!("/: {error}")))?;
        let object = document.as_object().ok_or_else(|| refusal("/: expected an object"))?;
        let string = |field| {
            object.get(field).and_then(Json::as_str)
                .ok_or_else(|| refusal(&format!("/{field}: expected a string")))
        };
        let hex = |field, len| {
            let value = string(field)?;
            if !lower_hex(value, len) {
                return Err(refusal(&format!("/{field}: expected {len} lowercase hexadecimal digits")));
            }
            Ok(value.to_owned())
        };
        if string("kind")? != "worker_store_retirement_inventory" {
            return Err(refusal("/kind: unsupported document kind"));
        }
        if !matches!(object.get("schema_version"), Some(Json::Number(n)) if n.as_u64() == Some(1))
            || object.len() != 14
        {
            return Err(refusal("/: expected the exact v1 inventory fields"));
        }
        if string("restore_test")? != "absent" {
            return Err(refusal("/restore_test: expected absent"));
        }
        for (field, value) in [("worker_name", LEGACY), ("d1_id", LEGACY_D1), ("bucket_name", LEGACY)] {
            if string(field)? != value {
                return Err(refusal(&format!("/{field}: differs from the legacy deployment")));
            }
        }
        let fingerprint = |field| {
            if string(field)? == "absent" { Ok("absent".to_owned()) } else { hex(field, 64) }
        };
        let values = object.get("exclusive_token_ids").and_then(Json::as_array)
            .ok_or_else(|| refusal("/exclusive_token_ids: expected a list"))?;
        let mut tokens = BTreeSet::new();
        for (index, item) in values.iter().enumerate() {
            let id = item.as_str().filter(|id| lower_hex(id, 32))
                .ok_or_else(|| refusal(&format!("/exclusive_token_ids/{index}: invalid token ID")))?;
            if !tokens.insert(id.to_owned()) {
                return Err(refusal(&format!("/exclusive_token_ids/{index}: repeated token ID")));
            }
        }
        Ok(Self {
            account: hex("account_fingerprint", 64)?,
            head: hex("head", 40)?,
            resources: [fingerprint("worker")?, fingerprint("d1")?, fingerprint("bucket")?],
            survivors: [hex("production_bucket", 64)?, hex("unrelated_d1", 64)?],
            tokens,
        })
    }

    pub fn to_json(&self) -> Json {
        let mut object = Object::new();
        object.insert("kind", "worker_store_retirement_inventory")
            .insert("schema_version", Json::uint(1))
            .insert("head", Json::string(&self.head))
            .insert("account_fingerprint", Json::string(&self.account))
            .insert("worker_name", LEGACY)
            .insert("d1_id", LEGACY_D1)
            .insert("bucket_name", LEGACY)
            .insert("worker", Json::string(&self.resources[0]))
            .insert("d1", Json::string(&self.resources[1]))
            .insert("bucket", Json::string(&self.resources[2]))
            .insert("restore_test", "absent")
            .insert("production_bucket", Json::string(&self.survivors[0]))
            .insert("unrelated_d1", Json::string(&self.survivors[1]))
            .insert("exclusive_token_ids", Json::Array(self.tokens.iter().map(|id| Json::string(id)).collect()));
        Json::Object(object)
    }
}

fn lower_hex(value: &str, length: usize) -> bool {
    value.len() == length && value.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

async fn inspect(api: &Cloudflare, head: &str, token: &str) -> Result<(Inventory, BTreeSet<String>), EvidenceError> {
    let account = identity(api.credentials().account_id());
    let deployed_worker = worker(api).await?;
    if bucket(api, RESTORE).await?.is_some() {
        return Err(refusal("/restore_test: a previously absent bucket now exists"));
    }
    let databases = databases(api).await?;
    if databases.iter().any(|(name, _)| name == RESTORE) {
        return Err(refusal("/restore_test: previously absent database now exists"));
    }
    let find_database = |name: &str| {
        let matches: Vec<_> = databases.iter().filter(|(listed, _)| listed == name).collect();
        match matches.as_slice() {
            [(_, id)] => Ok(Some(id.as_str())),
            [] => Ok(None),
            _ => Err(refusal("/d1: multiple databases match one exact name")),
        }
    };
    let d1 = find_database(LEGACY)?;
    if d1.is_some_and(|id| id != LEGACY_D1)
        || databases.iter().any(|(name, id)| id == LEGACY_D1 && name != LEGACY)
    {
        return Err(refusal("/d1: name and ID do not match the deployed service"));
    }
    let production = bucket(api, BUCKET).await?.ok_or_else(|| refusal("/production_bucket: missing"))?;
    let unrelated = find_database(SURVIVING_D1)?.ok_or_else(|| refusal("/unrelated_d1: missing"))?;
    let mut resources = Object::new();
    resources.insert(&bucket_resource("{account}", LEGACY), "*");
    let exclusive = canonical(&Json::Object(resources));
    let read = permission_group_id(api, ITEM_READ).await?;
    let write = permission_group_id(api, ITEM_WRITE).await?;
    let mut tokens = BTreeSet::new();
    let mut other_tokens = BTreeSet::new();
    for seen in read_tokens(api).await? {
        let exclusive_access = matches!(seen.policies.as_slice(), [(effect, target, ids)]
            if effect == "allow" && target == &exclusive
                && !ids.is_empty() && ids.iter().all(|id| id == &read || id == &write));
        let selected = if seen.id != token && exclusive_access { &mut tokens } else { &mut other_tokens };
        if !lower_hex(&seen.id, 32) || !selected.insert(seen.id) {
            return Err(refusal("/exclusive_token_ids: invalid or repeated ID in Cloudflare listing"));
        }
    }
    if !tokens.is_disjoint(&other_tokens) {
        return Err(refusal("/exclusive_token_ids: conflicting policies for one token ID"));
    }
    Ok((Inventory {
        account,
        head: head.to_owned(),
        resources: [
            deployed_worker.unwrap_or_else(|| "absent".to_owned()),
            d1.map_or_else(|| "absent".to_owned(), identity),
            bucket(api, LEGACY).await?.unwrap_or_else(|| "absent".to_owned()),
        ],
        survivors: [production, identity(unrelated)],
        tokens,
    }, other_tokens))
}

async fn worker(api: &Cloudflare) -> Result<Option<String>, EvidenceError> {
    let listing = "/accounts/{account}/workers/scripts";
    let at = At::new(api, listing);
    let response = api.v4(Method::Get, listing, None, false).await?
        .ok_or_else(|| refusal("/worker: missing Worker listing"))?;
    let scripts = response.as_array().ok_or_else(|| at.shape("/result", "expected an array"))?;
    let mut worker_identity = None;
    for (pointer, script) in at.elements(scripts, "/result")? {
        match at.text(script, &pointer, "id")?.as_str() {
            RESTORE => return Err(refusal("/restore_test: a previously absent Worker now exists")),
            LEGACY if worker_identity.is_some() => return Err(refusal("/worker: repeated Worker ID")),
            LEGACY => {
                worker_identity = Some(at.text(script, &pointer, "modified_on")?);
            }
            _ => {}
        }
    }
    let Some(generation) = worker_identity else { return Ok(None) };
    let path = format!("{listing}/{LEGACY}/settings");
    let value = api.v4(Method::Get, &path, None, false).await?
        .ok_or_else(|| refusal("/worker: missing settings for the listed Worker"))?;
    let at = At::new(api, &path);
    let bindings = at.list(at.root(&value)?, "/result", "bindings")?;
    let mut bound_d1 = None;
    let mut bound_bucket = None;
    for (location, binding) in at.elements(bindings, "/result/bindings")? {
        let name = at.text(binding, &location, "name")?;
        let previous = match name.as_str() {
            "EVIDENCE_DB" => bound_d1.replace(at.text(binding, &location, "type")? == "d1"
                && at.text(binding, &location, "database_id")? == LEGACY_D1),
            "EVIDENCE_BUCKET" => bound_bucket.replace(at.text(binding, &location, "type")? == "r2_bucket"
                && at.text(binding, &location, "bucket_name")? == LEGACY),
            _ => None,
        };
        if previous.is_some() {
            return Err(refusal("/worker: duplicate service binding"));
        }
    }
    if bound_d1 != Some(true) || bound_bucket != Some(true) {
        return Err(refusal("/worker: deployed bindings do not prove ownership"));
    }
    Ok(Some(identity(&format!("{generation}\n{}", canonical(&value)))))
}

async fn bucket(api: &Cloudflare, name: &str) -> Result<Option<String>, EvidenceError> {
    let path = format!("/accounts/{{account}}/r2/buckets/{name}");
    let Some(value) = api.v4(Method::Get, &path, None, true).await? else { return Ok(None) };
    let at = At::new(api, &path);
    let entry = at.root(&value)?;
    if at.text(entry, "/result", "name")? != name || at.text(entry, "/result", "jurisdiction")? != "default" {
        return Err(refusal("/bucket: name or jurisdiction differs from the exact target"));
    }
    Ok(Some(identity(&at.text(entry, "/result", "creation_date")?)))
}

async fn databases(api: &Cloudflare) -> Result<Vec<(String, String)>, EvidenceError> {
    let mut databases = Vec::new();
    for page in 1..=50 {
        let path = format!("/accounts/{{account}}/d1/database?page={page}&per_page=100");
        let at = At::new(api, &path);
        let response = api.v4(Method::Get, &path, None, false).await?
            .ok_or_else(|| refusal("/d1: missing database list"))?;
        let list = response.as_array().ok_or_else(|| at.shape("/result", "expected an array"))?;
        for (location, item) in at.elements(list, "/result")? {
            databases.push((at.text(item, &location, "name")?, at.text(item, &location, "uuid")?));
        }
        if list.len() < 100 {
            return Ok(databases);
        }
    }
    Err(refusal("/d1: database listing exceeded its page limit"))
}

fn verify(current: &Inventory, expected: &Inventory, other_tokens: &BTreeSet<String>) -> Result<(), EvidenceError> {
    if current.head != expected.head || current.account != expected.account || current.survivors != expected.survivors {
        return Err(refusal("/: admitted head, account, or survivor changed"));
    }
    for (field, (live, pinned)) in ["worker", "d1", "bucket"].iter()
        .zip(current.resources.iter().zip(&expected.resources))
    {
        if live != pinned && live != "absent" {
            return Err(refusal(&format!("/{field}: current identity differs from the protected inventory")));
        }
    }
    if !expected.tokens.is_disjoint(other_tokens) {
        return Err(refusal("/exclusive_token_ids: a pinned token changed scope"));
    }
    if !current.tokens.is_subset(&expected.tokens) {
        return Err(refusal("/exclusive_token_ids: a token was added after inventory"));
    }
    Ok(())
}

/// Inspect the exact legacy resources with an independently authenticated
/// retirement credential. A mismatch or missing production resource refuses.
pub async fn inventory(api: &Cloudflare, head: &str) -> Result<Inventory, EvidenceError> {
    if !lower_hex(head, 40) {
        return Err(refusal("/head: expected a full lowercase main SHA"));
    }
    let token = account_grants(api, CAPABILITIES).await?;
    let (inventory, _) = inspect(api, head, &token).await?;
    if inventory.resources[2] != "absent" {
        object_keys(api).await?;
    }
    Ok(inventory)
}

/// Reconcile a current inventory with a pinned one, allowing prior deletions.
pub async fn verify_inventory(api: &Cloudflare, head: &str, expected: &Inventory) -> Result<Inventory, EvidenceError> {
    let token = account_grants(api, CAPABILITIES).await?;
    let (current, other_tokens) = inspect(api, head, &token).await?;
    verify(&current, expected, &other_tokens)?;
    Ok(current)
}

fn encoded_key(key: &str) -> Result<String, EvidenceError> {
    if key.split('/').any(|part| matches!(part, "." | "..")) {
        return Err(refusal("/bucket/objects: key has a dot path segment"));
    }
    let mut path = String::new();
    for byte in key.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~') {
            path.push(char::from(byte));
        } else {
            use std::fmt::Write as _;
            let _ = write!(&mut path, "%{byte:02X}");
        }
    }
    Ok(path)
}

async fn object_keys(api: &Cloudflare) -> Result<Vec<String>, EvidenceError> {
    let at = At::new(api, OBJECTS);
    let response = api.v4(Method::Get, OBJECTS, None, false).await?
        .ok_or_else(|| refusal("/bucket/objects: missing object list"))?;
    let list = response.as_array().ok_or_else(|| at.shape("/result", "expected an object array"))?;
    at.elements(list, "/result")?.into_iter().map(|(location, item)| {
        encoded_key(&at.text(item, &location, "key")?)
    }).collect()
}

struct Audit<'a> {
    api: &'a Cloudflare,
    journal: Journal,
    now: u64,
}

impl Audit<'_> {
    async fn delete(&mut self, path: &str, kind: &str, id: &str) -> Result<(), EvidenceError> {
        self.entry("delete-started", kind, id)?;
        let deleted = self.api.envelope(Method::Delete, path, None, true).await;
        self.entry(match &deleted {
            Ok(Some(_)) => "deleted",
            Ok(None) => "already-absent",
            Err(_) => "unconfirmed",
        }, kind, id)?;
        deleted.map(|_| ())
    }

    fn entry(&mut self, outcome: &str, kind: &str, id: &str) -> Result<(), EvidenceError> {
        self.journal.append(&Entry {
            time: self.now,
            command: "operator retire-worker-store apply".to_owned(),
            outcome: outcome.to_owned(),
            resources: vec![format!("{kind}:{id}")],
            result: Json::Null,
        }, &[self.api.credentials().account_id()])
    }
}

/// Recheck the pinned identities, journal each deletion before sending it,
/// and verify the survivors after the legacy resources are gone.
pub async fn apply(
    api: &Cloudflare, head: &str, expected: &Inventory, path: &Path, now: u64,
) -> Result<Inventory, EvidenceError> {
    let token = account_grants(api, CAPABILITIES).await?;
    let (current, other_tokens) = inspect(api, head, &token).await?;
    verify(&current, expected, &other_tokens)?;
    if current.resources[2] != "absent" {
        object_keys(api).await?;
    }
    let mut audit = Audit { api, journal: Journal::open(path)?, now };
    if current.resources[0] != "absent" {
        if worker(api).await?.as_ref() != Some(&current.resources[0]) {
            return Err(refusal("/worker: identity changed during apply"));
        }
        audit.delete(&format!("/accounts/{{account}}/workers/scripts/{LEGACY}"), "worker", LEGACY).await?;
    }
    if current.resources[1] != "absent" {
        audit.delete(&format!("/accounts/{{account}}/d1/database/{LEGACY_D1}"), "d1", LEGACY_D1).await?;
    }
    for id in &current.tokens {
        audit.delete(&format!("/accounts/{{account}}/tokens/{id}"), "token", id).await?;
    }
    if current.resources[2] != "absent" {
        for _ in 0..1000 {
            if bucket(api, LEGACY).await?.as_ref() != Some(&current.resources[2]) {
                return Err(refusal("/bucket: identity changed during apply"));
            }
            let keys = object_keys(api).await?;
            if keys.is_empty() {
                break;
            }
            for key in keys {
                audit.delete(&format!("{OBJECTS}/{key}"), "object", &identity(&key)).await?;
            }
        }
        if !object_keys(api).await?.is_empty() {
            return Err(refusal("/bucket/objects: remaining objects prevent bucket deletion"));
        }
        if bucket(api, LEGACY).await?.as_ref() != Some(&current.resources[2]) {
            return Err(refusal("/bucket: identity changed before deletion"));
        }
        audit.delete(LEGACY_BUCKET, "bucket", LEGACY).await?;
    }
    let (result, other_tokens) = inspect(api, head, &token).await?;
    verify(&result, expected, &other_tokens)?;
    if result.resources.iter().any(|live| live != "absent") || !result.tokens.is_empty() {
        return Err(refusal("/: legacy targets remain after apply"));
    }
    Ok(result)
}
