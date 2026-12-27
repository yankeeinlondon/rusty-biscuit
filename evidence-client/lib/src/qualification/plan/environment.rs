//! The execution contract of each environment a plan names, read from its
//! `environments`, `reporting_environments`, and `lint_suppliers` records
//! (`environments.json` version 3).
//!
//! An environment's record says whether it runs only archives
//! (`capabilities.archive_only`) and which record builds for it
//! (`native_key`); the build settings, target, and tools are the building
//! record's. A test proof's platform, tools, and build settings are compared
//! with this contract field by field (see `evidence-client/docs/qualification.md`).
//!
//! The reader is not a validator: `schema.py` validates the records. A
//! record this reader cannot derive a contract from yields an `Err` reason
//! for that environment, so a proof on it is never credited.

use std::collections::BTreeMap;

use crate::canonical::{Json, Object, canonical, identity};

/// What an attempt on one environment must have matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionContract {
    pub environment: String,
    /// Tests run only from a verified, relocated archive.
    pub archive_only: bool,
    /// Classified by the environment's identity: the `wsl2-` environments.
    pub wsl2: bool,
    /// `linux`, `macos`, or `windows`, from the building record's target.
    pub os: String,
    pub architecture: String,
    pub target: String,
    pub profile: String,
    /// The building record's `rustflags`, split on whitespace.
    pub rustflags: Vec<String>,
    /// SHA-256 identity of the canonical JSON of the building record's
    /// `cargo_config` list; a proof records the same identity.
    pub config_sha256: String,
    pub linker: String,
    /// An exact version, or `latest`: any recorded version satisfies it.
    pub nextest: String,
    /// The environment provisions Node and pnpm (`capabilities.node_pnpm`
    /// is `true`), so a cell there uses the `node-22` and `pnpm-10` runner
    /// tools its package declares.
    pub node_pnpm: bool,
}

/// Every named record's contract, or why it has none. The first record of a
/// name wins, so an environment the plan schedules or reports on is never
/// described by its `lint_suppliers` record.
pub(super) fn read(root: &Object) -> BTreeMap<String, Result<ExecutionContract, String>> {
    let mut records: BTreeMap<String, &Object> = BTreeMap::new();
    for name in ["environments", "reporting_environments", "lint_suppliers"] {
        for item in root.get(name).and_then(Json::as_array).unwrap_or(&[]) {
            if let Some(record) = item.as_object()
                && let Some(name) = record.get("name").and_then(Json::as_str)
            {
                records.entry(name.to_owned()).or_insert(record);
            }
        }
    }
    records
        .iter()
        .map(|(name, record)| (name.clone(), contract(name, record, &records)))
        .collect()
}

fn text<'a>(object: &'a Object, name: &str) -> Option<&'a str> {
    object.get(name).and_then(Json::as_str)
}

fn build(record: &Object) -> Option<&Object> {
    record.get("build").and_then(Json::as_object)
}

fn contract(name: &str, record: &Object, records: &BTreeMap<String, &Object>) -> Result<ExecutionContract, String> {
    let missing = |field: &str| format!("the plan's {name} environment record has no {field}");
    let capabilities = record.get("capabilities").and_then(Json::as_object);
    let archive_only = capabilities
        .and_then(|capabilities| capabilities.get("archive_only"))
        .and_then(Json::as_bool)
        .ok_or_else(|| missing("boolean capabilities.archive_only"))?;
    // A gap record (`{available: false, …}`) is not provisioning.
    let node_pnpm = capabilities
        .and_then(|capabilities| capabilities.get("node_pnpm"))
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let native_key = text(record, "native_key").ok_or_else(|| missing("native_key"))?;
    let builder = records
        .get(native_key)
        .ok_or_else(|| format!("the plan's {name} environment builds on {native_key}, which the plan carries no record for"))?;
    let producer = build(builder).ok_or_else(|| format!("the plan's {native_key} environment record has no build"))?;
    let field = |object: &Object, field: &str, owner: &str| {
        text(object, field)
            .map(str::to_owned)
            .ok_or_else(|| format!("the plan's {owner} environment record has no build.{field}"))
    };
    let target = field(producer, "target", native_key)?;
    let os = if target.contains("-windows-") {
        "windows"
    } else if target.contains("-apple-darwin") {
        "macos"
    } else if target.contains("-linux-") {
        "linux"
    } else {
        return Err(format!("the plan's {native_key} build target {target:?} names no known operating system"));
    };
    let own = build(record);
    let runtime = |object: Option<&Object>| {
        object
            .and_then(|build| build.get("runtime"))
            .and_then(Json::as_object)
            .and_then(|runtime| text(runtime, "arch"))
            .map(str::to_owned)
    };
    let architecture = runtime(own).or_else(|| runtime(Some(producer))).ok_or_else(|| missing("build.runtime.arch"))?;
    let nextest = own
        .and_then(|build| text(build, "nextest"))
        .or_else(|| text(producer, "nextest"))
        .map(str::to_owned)
        .ok_or_else(|| missing("build.nextest"))?;
    let config = producer
        .get("cargo_config")
        .filter(|config| config.as_array().is_some())
        .ok_or_else(|| format!("the plan's {native_key} environment record has no build.cargo_config list"))?;
    Ok(ExecutionContract {
        environment: name.to_owned(),
        archive_only,
        wsl2: name.starts_with("wsl2-"),
        os: os.to_owned(),
        architecture,
        profile: field(producer, "profile", native_key)?,
        rustflags: field(producer, "rustflags", native_key)?.split_whitespace().map(str::to_owned).collect(),
        config_sha256: identity(&canonical(config)),
        linker: field(producer, "linker", native_key)?,
        target,
        nextest,
        node_pnpm,
    })
}
