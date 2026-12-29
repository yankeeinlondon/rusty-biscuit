//! The one capability decision that selects the attempt-proof generations.
//!
//! Planning writes the default resolved-plan generation, captures write version-1 cell records,
//! and hosted jobs write version-1 envelopes until canonical main enables
//! more: its authority is `r2` and its trusted pin's compatibility document
//! advertises every [`REQUIRED_EXISTING`] and [`REQUIRED_INTRODUCED`]
//! generation. While main commits no pin, every client is built from a
//! checkout, so the running client's own capabilities stand in for the pin's. Once main enables them, a client that does not advertise them
//! itself is refused evidence credit and new writes rather than writing a
//! generation the pin has moved past. Compiling a candidate branch changes
//! only the runtime table, never main's pin, so it cannot activate anything.
//!
//! Every caller asks [`decide`] (directly, or through [`read_activation`]
//! or the `evidence-client activation` command); none re-derives the rule.
//! See `evidence-client/docs/cutover.md`.

use std::collections::BTreeMap;
use std::path::Path;

use crate::canonical::{Json, Object, Problem, child_pointer, load_strict};
use crate::contracts::{self, Generation};
use crate::keys::RepositoryContext;
use crate::migration::{
    Authority, AuthorityCache, AuthorityReading, AuthoritySource, MainAuthority, MainFileError, read_authority,
};
use crate::recording::capture::ProofWrites;

/// The trusted pin, read from canonical main at the commit the authority
/// was read from.
pub const PIN_PATH: &str = ".github/ci/evidence-client-pin.json";

/// A pin is a few kilobytes; this bounds what a reader loads.
pub const PIN_MAX_BYTES: usize = 64 * 1024;

/// Under `existing`: the plan generation the planner switches to.
pub const REQUIRED_EXISTING: &[Generation] =
    &[Generation { kind: "resolved-plan", version: contracts::REPORTING_PLAN_SCHEMA_VERSION }];

/// Under `introduced`: the proof records and the two transports that carry
/// them.
pub const REQUIRED_INTRODUCED: &[Generation] = &[
    Generation { kind: "cell_record", version: 2 },
    Generation { kind: "attempt_proof", version: 1 },
    Generation { kind: "inbox_submission", version: 2 },
    Generation { kind: "hosted_observation_envelope", version: 2 },
];

/// The `existing` and `introduced` generation tables of one compatibility
/// document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub existing: BTreeMap<String, u64>,
    pub introduced: BTreeMap<String, u64>,
}

impl Capabilities {
    /// What this build reads: `contracts::EXISTING` and `contracts::INTRODUCED`.
    pub fn runtime() -> Self {
        let table = |generations: &[Generation]| {
            generations.iter().map(|generation| (generation.kind.to_owned(), u64::from(generation.version))).collect()
        };
        Self { existing: table(contracts::EXISTING), introduced: table(contracts::INTRODUCED) }
    }

    /// Reads only `/compatibility/existing` and `/compatibility/introduced`
    /// from a strictly loaded pin; the setup action validates the rest of
    /// the pin. An empty table is valid and advertises nothing.
    ///
    /// # Errors
    ///
    /// A loader problem, or an `invalid-pin-capabilities` problem located at
    /// the first member that is not an object of kind to positive integer.
    pub fn from_pin(bytes: &[u8]) -> Result<Self, Problem> {
        let document = load_strict(bytes, PIN_MAX_BYTES)?;
        let invalid = |pointer: &str, message: &str| {
            Problem::new("invalid-pin-capabilities", pointer, format!("invalid-pin-capabilities: {message}"))
        };
        let root = document.as_object().ok_or_else(|| invalid("", "the pin must be an object"))?;
        let compatibility = root.get("compatibility").ok_or_else(|| invalid("/compatibility", "is required"))?;
        let compatibility = compatibility.as_object().ok_or_else(|| invalid("/compatibility", "must be an object"))?;
        let table = |name: &str| -> Result<BTreeMap<String, u64>, Problem> {
            let pointer = child_pointer("/compatibility", name);
            let members = compatibility.get(name).ok_or_else(|| invalid(&pointer, "is required"))?;
            let members = members.as_object().ok_or_else(|| invalid(&pointer, "must be an object"))?;
            let mut table = BTreeMap::new();
            for (kind, version) in members.iter() {
                let kind = kind.as_str().filter(|kind| !kind.is_empty())
                    .ok_or_else(|| invalid(&pointer, "has an empty or unrepresentable document kind"))?;
                let version = version.as_u64().filter(|version| *version >= 1)
                    .ok_or_else(|| invalid(&child_pointer(&pointer, kind), "must be a positive integer"))?;
                table.insert(kind.to_owned(), version);
            }
            Ok(table)
        };
        Ok(Self { existing: table("existing")?, introduced: table("introduced")? })
    }

    /// Each required generation this table does not advertise at exactly
    /// its version, as `section.kind N (found M|absent)`.
    pub fn missing(&self) -> Vec<String> {
        let mut missing = Vec::new();
        for (section, table, required) in
            [("existing", &self.existing, REQUIRED_EXISTING), ("introduced", &self.introduced, REQUIRED_INTRODUCED)]
        {
            for generation in required {
                let found = table.get(generation.kind).copied();
                if found != Some(u64::from(generation.version)) {
                    let found = found.map_or_else(|| "absent".to_owned(), |version| format!("found {version}"));
                    missing.push(format!("{section}.{} {} ({found})", generation.kind, generation.version));
                }
            }
        }
        missing
    }
}

/// What a caller learned about canonical main's pin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinReading {
    /// Main commits no pin.
    Absent,
    /// The pin was not read: the authority came from the offline cache, or
    /// main stopped answering between the two reads.
    Unread,
    Read(Capabilities),
    /// The pin exists but could not be read or its tables are malformed.
    Invalid(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationState {
    /// The previous generations: the plan without the reporting arrays, version-1 records and envelopes.
    Legacy,
    /// The attempt-proof generations: the reporting plan, version-2 records and envelopes.
    Active,
    /// Main may have moved past this client: no evidence credit and no new
    /// writes.
    Refused,
}

impl ActivationState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Legacy => "legacy",
            Self::Active => "active",
            Self::Refused => "refused",
        }
    }
}

/// Why [`decide`] chose its state; [`Self::as_str`] is the stable code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationReason {
    AuthorityNotes,
    AuthorityPaused,
    PinAbsent,
    PinUnread,
    PinInvalid,
    PinNotCapable,
    RuntimeNotCapable,
    Enabled,
}

impl ActivationReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AuthorityNotes => "authority-notes",
            Self::AuthorityPaused => "authority-paused",
            Self::PinAbsent => "pin-absent",
            Self::PinUnread => "pin-unread",
            Self::PinInvalid => "pin-invalid",
            Self::PinNotCapable => "pin-not-capable",
            Self::RuntimeNotCapable => "runtime-not-capable",
            Self::Enabled => "enabled",
        }
    }
}

/// One decision. `credit` and `writes` are this decision's restrictions
/// only; the authority's own refusals (`paused` refuses reuse and
/// publication) still apply on top of a `Legacy` decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activation {
    pub state: ActivationState,
    pub reason: ActivationReason,
    /// One sentence for a person; names no host path or credential.
    pub detail: String,
    pub authority: Authority,
}

impl Activation {
    /// The resolved-plan generation the planner writes.
    pub fn plan_generation(&self) -> u32 {
        match self.state {
            ActivationState::Active => contracts::REPORTING_PLAN_SCHEMA_VERSION,
            ActivationState::Legacy | ActivationState::Refused => contracts::RESOLVED_PLAN_SCHEMA_VERSION,
        }
    }

    pub fn proof_writes(&self) -> ProofWrites {
        match self.state {
            ActivationState::Active => ProofWrites::AttemptProof,
            ActivationState::Legacy | ActivationState::Refused => ProofWrites::Legacy,
        }
    }

    /// The `hosted emit --envelope-version` a hosted job passes.
    pub fn envelope_version(&self) -> u32 {
        match self.state {
            ActivationState::Active => 2,
            ActivationState::Legacy | ActivationState::Refused => 1,
        }
    }

    /// Why a refusal stops a push from storing anything, and what to do.
    pub fn refusal_advice(&self) -> String {
        match self.reason {
            ActivationReason::PinInvalid => format!(
                "main's settings on GitHub could not be used, so nothing can be stored yet ({}: {}); if GitHub refused the request, try again later or run `gh auth login`.",
                self.reason.as_str(), self.detail
            ),
            _ => format!(
                "this checkout's tools are too old to store results ({}: {}); update the branch from main.",
                self.reason.as_str(), self.detail
            ),
        }
    }

    /// False: no evidence is reused, so every planned cell executes.
    pub fn credit(&self) -> bool {
        self.state != ActivationState::Refused
    }

    /// False: nothing new is recorded, submitted, or published.
    pub fn writes(&self) -> bool {
        self.state != ActivationState::Refused
    }

    /// The `evidence-client activation` document. `proof_writes` uses the
    /// `capture finish --proof-writes` spelling.
    pub fn to_json(&self) -> Json {
        let proof_writes = match self.proof_writes() {
            ProofWrites::Legacy => "legacy",
            ProofWrites::AttemptProof => "attempt-proof",
        };
        let mut object = Object::new();
        object
            .insert("state", self.state.as_str())
            .insert("reason", self.reason.as_str())
            .insert("detail", Json::string(&self.detail))
            .insert("authority", self.authority.as_str())
            .insert("plan_generation", Json::uint(u64::from(self.plan_generation())))
            .insert("proof_writes", proof_writes)
            .insert("envelope_version", Json::uint(u64::from(self.envelope_version())))
            .insert("credit", Json::Bool(self.credit()))
            .insert("writes", Json::Bool(self.writes()));
        Json::Object(object)
    }
}

/// The activation rule. A generation is advertised only at
/// exactly the required version: a generation number names a contract, not
/// a minimum.
pub fn decide(authority: Authority, pin: &PinReading, runtime: &Capabilities) -> Activation {
    let decision = |state, reason, detail: String| Activation { state, reason, detail, authority };
    match authority {
        Authority::Notes => {
            return decision(ActivationState::Legacy, ActivationReason::AuthorityNotes,
                "the evidence authority is notes, so the previous generations stay in use".to_owned());
        }
        Authority::Paused => {
            return decision(ActivationState::Legacy, ActivationReason::AuthorityPaused,
                "the evidence authority is paused, so the previous generations stay in use".to_owned());
        }
        Authority::R2 => {}
    }
    let pinned = match pin {
        PinReading::Absent => {
            let missing = runtime.missing();
            return if missing.is_empty() {
                decision(ActivationState::Active, ActivationReason::PinAbsent,
                    "canonical main's authority is r2 and it pins no client release, so every client is built from its checkout".to_owned())
            } else {
                decision(ActivationState::Refused, ActivationReason::PinAbsent,
                    format!("canonical main pins no client release, and this client does not advertise {}", missing.join(", ")))
            };
        }
        PinReading::Unread => {
            return decision(ActivationState::Legacy, ActivationReason::PinUnread,
                "canonical main's pin was not read, so the previous generations stay in use".to_owned());
        }
        PinReading::Invalid(reason) => {
            return decision(ActivationState::Refused, ActivationReason::PinInvalid,
                format!("canonical main's pin is unreadable, so whether it enables the attempt-proof generations is unknown: {reason}"));
        }
        PinReading::Read(pinned) => pinned,
    };
    let missing = pinned.missing();
    if !missing.is_empty() {
        return decision(ActivationState::Legacy, ActivationReason::PinNotCapable,
            format!("canonical main's pin does not advertise {}", missing.join(", ")));
    }
    let missing = runtime.missing();
    if !missing.is_empty() {
        return decision(ActivationState::Refused, ActivationReason::RuntimeNotCapable,
            format!("canonical main's pin enables the attempt-proof generations and this client does not advertise {}", missing.join(", ")));
    }
    decision(ActivationState::Active, ActivationReason::Enabled,
        "canonical main's authority is r2 and its pin advertises the attempt-proof generations".to_owned())
}

/// Reads the authority, then main's pin at the same commit, and decides for
/// this build. The pin is read only for a live `r2` reading from canonical
/// main; an offline host that only has the cached reading stays legacy.
pub async fn read_activation(
    forge: &dyn MainAuthority,
    repository: &RepositoryContext,
    cache: Option<&AuthorityCache>,
) -> (AuthorityReading, Activation) {
    let reading = read_authority(forge, repository, cache).await;
    let pin = match (&reading.source, &reading.commit) {
        (AuthoritySource::CanonicalMain(_), Some(commit)) if reading.authority == Authority::R2 => {
            match forge.file(repository, commit, PIN_PATH).await {
                Ok(bytes) => match Capabilities::from_pin(&bytes) {
                    Ok(pinned) => PinReading::Read(pinned),
                    Err(problem) => PinReading::Invalid(format!("{PIN_PATH}: {problem}")),
                },
                Err(MainFileError::Missing(_)) => PinReading::Absent,
                Err(MainFileError::Disconnected(_)) => PinReading::Unread,
                Err(MainFileError::Invalid(reason)) => PinReading::Invalid(reason),
            }
        }
        _ => PinReading::Unread,
    };
    let activation = decide(reading.authority, &pin, &Capabilities::runtime());
    (reading, activation)
}

/// [`read_activation`] with the credentials and cache
/// [`crate::migration::github_authority`] uses.
pub async fn github_activation(
    env: impl Fn(&str) -> Option<String>,
    home: Option<&Path>,
) -> (AuthorityReading, Activation) {
    let repository = RepositoryContext::rusty_biscuit();
    match crate::migration::github_main(env, home) {
        Ok((forge, cache)) => read_activation(&forge, &repository, cache.as_ref()).await,
        Err(reason) => {
            let reading = AuthorityReading::unavailable(&repository, reason);
            let activation = decide(reading.authority, &PinReading::Unread, &Capabilities::runtime());
            (reading, activation)
        }
    }
}
