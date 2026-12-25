//! Claudine's registration, compiled into the binary, as a registered host.
//!
//! The registration inventory ([`crate::composition::inventory`], the files
//! of `claudine/registration/`) is the bundle Claudine publishes for
//! Darkmatter. In process, Claudine judges its documents with the same
//! bundle without reading the published copy: [`claudine_profile`] verifies
//! the compiled manifest and members from memory
//! ([`VerifiedSnapshot::from_embedded`]) and loads them as a registered host
//! profile ([`registration::load_embedded_deferred`]), the path an installed
//! registration takes except that the YAML kinds are prepared at their
//! first lookup and the declared-type check runs only where the inventory
//! is verified as a whole ([`verified_compiled_profile`]). Its triggers therefore layer as one checked host
//! layer, root unions included (`inline-composition.yaml`'s `prompt` /
//! `sections` arms), below every ordinary schema-root trigger, which keeps
//! its higher precedence. Its triggers' origins are
//! `embedded:claudine/schemas/<file>`; no host file is named. The bundle is
//! the format 4 inventory ([`RegistrationInventory::claudine_lists`]), so
//! `kind: sequence` is a registered list kind in process.
//!
//! The trigger payloads are served prepared from Claudine's shipped artifact
//! ([`super::shipped`]) while it is accepted, and prepared from the
//! compiled text otherwise. See `claudine/docs/topics/schemas.md`.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use darkmatter::config::registration::bundle::{SnapshotRefusal, VerifiedSnapshot};
use darkmatter::config::registration::{
    LoadedRegistrations, RegisteredHostProfile, RegisteredHosts, load_embedded, load_embedded_deferred, md_owned_names,
};
use darkmatter::markdown::schemas::{DarkmatterSchemas, EffectiveSchema};
use simplified_schema::SchemaOriginKind;
use simplified_schema::triggers::TriggerOrigin;
use simplified_schema::triggers::assemble::ResolvedPayload;

use crate::composition::inventory::{self, InventoryMember, MemberKind, members};
use crate::composition::registration::{MANIFEST_FILE, RegistrationInventory};

/// The bundle's name in origins, traces, and errors
/// (`embedded:claudine/schemas/…`).
pub const CLAUDINE_SCHEMA_BUNDLE_NAME: &str = inventory::BUNDLE_NAME;

const fn count_triggers() -> usize {
    let all = members();
    let (mut index, mut found) = (0, 0);
    while index < all.len() {
        if matches!(all[index].kind, MemberKind::Trigger) {
            found += 1;
        }
        index += 1;
    }
    found
}

const TRIGGER_COUNT: usize = count_triggers();

const fn trigger_files() -> [&'static str; TRIGGER_COUNT] {
    let all = members();
    let mut files = [""; TRIGGER_COUNT];
    let (mut index, mut next) = (0, 0);
    while index < all.len() {
        if matches!(all[index].kind, MemberKind::Trigger) {
            files[next] = all[index].path;
            next += 1;
        }
        index += 1;
    }
    files
}

const TRIGGER_FILES: [&str; TRIGGER_COUNT] = trigger_files();

/// The inventory paths of the trigger members (`composition.yaml`), in
/// inventory order.
pub const CLAUDINE_TRIGGER_FILES: &[&str] = &TRIGGER_FILES;

/// The registered profile of `inventory`, verified and prepared from its
/// bytes alone; payloads `prepared` serves (by trigger bundle path) are not
/// resolved again.
///
/// ## Errors
///
/// Every refusal registration reports for the bundle.
pub fn profile_of_with(
    inventory: &RegistrationInventory,
    prepared: &dyn Fn(&str) -> Option<ResolvedPayload>,
) -> Result<RegisteredHostProfile, Vec<SnapshotRefusal>> {
    let snapshot = snapshot_of(inventory).map_err(|refusal| vec![*refusal])?;
    load_embedded(snapshot, md_owned_names(), prepared)
}

/// [`profile_of_with`] preparing every payload from text: for an edited
/// inventory, such as a test's.
///
/// ## Errors
///
/// As [`profile_of_with`].
pub fn profile_of(inventory: &RegistrationInventory) -> Result<RegisteredHostProfile, Vec<SnapshotRefusal>> {
    profile_of_with(inventory, &|_| None)
}

/// The verified embedded snapshot of `inventory`.
///
/// ## Errors
///
/// The snapshot's refusal.
pub fn snapshot_of(inventory: &RegistrationInventory) -> Result<VerifiedSnapshot, Box<SnapshotRefusal>> {
    let members: BTreeMap<String, Arc<[u8]>> =
        inventory.members().map(|file| (file.path().to_string(), Arc::from(file.bytes()))).collect();
    VerifiedSnapshot::from_embedded(CLAUDINE_SCHEMA_BUNDLE_NAME, MANIFEST_FILE, inventory.manifest().bytes(), &members)
}

/// `profile` as the only registered host of a request.
#[must_use]
pub fn hosts_of(profile: RegisteredHostProfile) -> Arc<RegisteredHosts> {
    hosts_of_shared(Arc::new(profile))
}

fn hosts_of_shared(profile: Arc<RegisteredHostProfile>) -> Arc<RegisteredHosts> {
    let loaded = LoadedRegistrations { profiles: vec![profile], diagnostics: Vec::new(), watches: Vec::new() };
    Arc::new(RegisteredHosts::new(Arc::new(loaded)))
}

/// The profile of the compiled format 4 inventory, prepared once per
/// process: [`claudine_hosts`]' profile.
///
/// Preparing it is most of a short command's run, so it is loaded with
/// [`load_embedded_deferred`]: the YAML kinds are prepared when a document
/// first needs one, and the declared-type check, which
/// `claudine_schemas_embedded::the_compiled_profile_defers_nothing_that_refuses`
/// proves for the compiled bytes, is not repeated in every process.
/// [`verified_compiled_profile`] runs both.
///
/// ## Panics
///
/// When the compiled registration does not verify: a build defect the
/// registration tests catch.
pub(crate) fn compiled_profile() -> &'static Arc<RegisteredHostProfile> {
    static PROFILE: OnceLock<Arc<RegisteredHostProfile>> = OnceLock::new();
    PROFILE.get_or_init(|| {
        let inventory = RegistrationInventory::compiled_claudine_lists();
        let loaded = snapshot_of(inventory)
            .map_err(|refusal| vec![*refusal])
            .and_then(|snapshot| load_embedded_deferred(snapshot, md_owned_names(), &super::shipped::registered_payload));
        Arc::new(loaded.unwrap_or_else(|refusals| unverified(inventory, &refusals)))
    })
}

/// [`compiled_profile`] with everything it put off prepared and checked:
/// [`RegistrationInventory::claudine_lists`]' verification, for a command
/// that publishes, lists, or repairs the inventory.
///
/// ## Panics
///
/// As [`compiled_profile`].
pub(crate) fn verified_compiled_profile() -> &'static Arc<RegisteredHostProfile> {
    let profile = compiled_profile();
    match profile.deferred_refusals() {
        [] => profile,
        refusals => unverified(RegistrationInventory::compiled_claudine_lists(), refusals),
    }
}

fn unverified(inventory: &RegistrationInventory, refusals: &[SnapshotRefusal]) -> ! {
    panic!("Claudine's compiled format {} registration inventory must verify: {refusals:#?}", inventory.format_version())
}

/// The profile of the compiled format 3 inventory, prepared once per
/// process: [`RegistrationInventory::claudine`]'s verification. Only a
/// process that publishes, inspects, or repairs a format 3 installation
/// prepares it.
///
/// ## Panics
///
/// As [`compiled_profile`].
pub(crate) fn compiled_fresh_profile() -> &'static Arc<RegisteredHostProfile> {
    static PROFILE: OnceLock<Arc<RegisteredHostProfile>> = OnceLock::new();
    PROFILE.get_or_init(|| compiled_profile_of(RegistrationInventory::compiled_claudine()))
}

fn compiled_profile_of(inventory: &RegistrationInventory) -> Arc<RegisteredHostProfile> {
    profile_of_with(inventory, &super::shipped::registered_payload)
        .map(Arc::new)
        .unwrap_or_else(|refusals| unverified(inventory, &refusals))
}

/// The registered hosts of an in-process launch: Claudine's compiled format
/// 4 registration alone, built once per process, so in-process selection
/// knows the `sequence` list kind whatever is installed.
///
/// ## Panics
///
/// When the compiled registration does not load: a build defect the
/// registration tests catch.
pub fn claudine_hosts() -> &'static Arc<RegisteredHosts> {
    static HOSTS: OnceLock<Arc<RegisteredHosts>> = OnceLock::new();
    HOSTS.get_or_init(|| hosts_of_shared(Arc::clone(compiled_profile())))
}

/// Claudine's compiled format 4 registration as a registered host profile
/// ([`claudine_hosts`]'s one profile).
///
/// ## Panics
///
/// As [`claudine_hosts`].
pub fn claudine_profile() -> &'static Arc<RegisteredHostProfile> {
    static PROFILE: OnceLock<Arc<RegisteredHostProfile>> = OnceLock::new();
    PROFILE.get_or_init(|| {
        let hosts = claudine_hosts();
        match hosts.claims() {
            [darkmatter::config::registration::HostClaim::Agreed { profile, .. }] => Arc::clone(profile),
            other => panic!("Claudine's hosts hold one agreed claim, not {other:?}"),
        }
    })
}

/// `schemas` judging with Claudine's compiled registration as the
/// registered host layer, below the schema roots' triggers.
#[must_use]
pub fn with_claudine_registration(schemas: DarkmatterSchemas) -> DarkmatterSchemas {
    schemas.with_registered_hosts(Arc::clone(claudine_hosts()))
}

/// The inventory member of the trigger bundle path `path`
/// (`schemas/composition.yaml`).
#[must_use]
pub fn trigger_member(path: &str) -> Option<&'static InventoryMember> {
    let path = path.strip_prefix(inventory::MEMBER_FOLDER)?.strip_prefix('/')?;
    inventory::member(path).filter(|member| member.kind == MemberKind::Trigger)
}

/// Whether `property`'s winning declaration in `effective` is a Claudine
/// trigger declaration: the winner is a trigger of the registered Claudine
/// host layer, compiled in or installed.
///
/// The winner is Darkmatter's per-property origin: an authored `$schema`, or
/// a schema-root trigger, that redeclares the property takes it over, so
/// that declaration (and its cleanup policy) applies instead. A disk copy of
/// a Claudine registration file in a schema root is such an ordinary
/// trigger, never Claudine's.
#[must_use]
pub fn is_claudine_owned(effective: &EffectiveSchema, property: &str) -> bool {
    let Some(origin) = effective.origins.get(property) else {
        return false;
    };
    if origin.kind != SchemaOriginKind::Trigger {
        return false;
    }
    let Some(source) = origin.trigger_source() else {
        return false;
    };
    let layers = effective.layers();
    let Some(registered) = layers.registered.as_ref().filter(|registered| registered.host == crate::composition::registration::HOST_ID)
    else {
        return false;
    };
    // The registered host's triggers layer after the additive ones, in its
    // own order; an additive layer types a key without owning it.
    layers.triggers.iter().skip(layers.additive).take(registered.triggers.len()).any(|layered| *layered == source)
}
