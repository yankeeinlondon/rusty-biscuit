//! The files a publish writes, compiled into the binary, and the manifest
//! listing them.
//!
//! Claudine compiles in two inventories of the same files. The format 3
//! inventory ([`RegistrationInventory::claudine`]) publishes the sources of
//! `claudine/registration/` exactly. The format 4 inventory
//! ([`RegistrationInventory::claudine_lists`]) is the same bundle whose
//! `kind: sequence` definition also declares `list-rendering`, generated
//! here from the sequence reserved-key catalog ([`sequence_list_rendering`]),
//! so Darkmatter can render a `kind: sequence` file as a list. A format 3
//! reader refuses a format 4 manifest whole, so only an explicit publish
//! installs format 4; setup and doctor keep the installed format
//! ([`RegistrationInventory::retaining`]).

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::OnceLock;

use darkmatter::config::registration::{HOST_REGISTRATION_CODE, bundle::SnapshotRefusal};
use simplified_schema::member_envelope::{LIST_RENDERING_KEY, ListRendering};

use crate::composition::inventory::{self, MemberKind};
use crate::composition::sequence::removed::{RemovedOwner, removed_keys_of};
use crate::composition::sequence::reserved::{
    EXECUTABLE_KEYS, GENERATED_STATE_KEYS, ROOT_OVERLAY_KEYS, SEQUENCE_DECLARATION_KEYS, TASK_OPTION_KEYS,
    is_reserved_state_key,
};

use super::{HOST_ID, MANIFEST_FILE, TEMP_PREFIX};

/// What a published file is. [`Self::as_str`] is the spelling the
/// registration listing uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FileKind {
    /// The `darkmatter-host` manifest.
    Manifest,
    /// `kind: schema-trigger`.
    Trigger,
    /// `kind: schema` with only `types`.
    Library,
    /// `kind: yaml-schema`.
    YamlSchema,
    /// `kind: namespace-schema`.
    Namespace,
    /// `kind: expression-schema`: a host expression catalog.
    ExpressionSchema,
    /// `kind: mutation-schema`: a mutation catalog (recognized during source
    /// classification and refused for host publication).
    MutationSchema,
    /// A derived `.facts.json` companion for an `expression-schema` catalog.
    ExpressionFacts,
    /// The generated lifecycle artifact.
    Lifecycle,
}

impl FileKind {
    /// `manifest`, `schema-trigger`, `schema`, `yaml-schema`,
    /// `namespace-schema`, `expression-schema`, `mutation-schema`,
    /// `expression-facts`, or `lifecycle`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Manifest => "manifest",
            Self::Trigger => MemberKind::Trigger.as_str(),
            Self::Library => MemberKind::Library.as_str(),
            Self::YamlSchema => MemberKind::YamlSchema.as_str(),
            Self::Namespace => MemberKind::Namespace.as_str(),
            Self::ExpressionSchema => MemberKind::ExpressionSchema.as_str(),
            Self::MutationSchema => "mutation-schema",
            Self::ExpressionFacts => "expression-facts",
            Self::Lifecycle => "lifecycle",
        }
    }
}

impl From<MemberKind> for FileKind {
    fn from(kind: MemberKind) -> Self {
        match kind {
            MemberKind::Trigger => Self::Trigger,
            MemberKind::Library => Self::Library,
            MemberKind::YamlSchema => Self::YamlSchema,
            MemberKind::Namespace => Self::Namespace,
            MemberKind::ExpressionSchema => Self::ExpressionSchema,
        }
    }
}

/// One file of a [`RegistrationInventory`], with the exact bytes published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedFile {
    path: Cow<'static, str>,
    kind: FileKind,
    name: Option<Cow<'static, str>>,
    bytes: Cow<'static, [u8]>,
}

#[allow(missing_docs)]
impl PublishedFile {
    /// A file at `path` (relative to the output root, `/`-separated).
    #[must_use]
    pub fn new(
        path: impl Into<Cow<'static, str>>,
        kind: FileKind,
        name: Option<impl Into<Cow<'static, str>>>,
        bytes: impl Into<Cow<'static, [u8]>>,
    ) -> Self {
        Self { path: path.into(), kind, name: name.map(Into::into), bytes: bytes.into() }
    }

    /// Its path relative to the output root, written with `/`
    /// (`schemas/seq.yaml`).
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    #[must_use]
    pub const fn kind(&self) -> FileKind {
        self.kind
    }

    /// Its display `name`, when it declares one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Its text; every Claudine registration file is UTF-8.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        std::str::from_utf8(&self.bytes).ok()
    }
}

/// The manifest format of a fresh install, and of a publish that keeps an
/// installation whose format it cannot read: every supported Darkmatter
/// reader loads it.
pub const FRESH_FORMAT_VERSION: u64 = 3;

/// The manifest format whose `kind: sequence` definition declares
/// `list-rendering`; `claudine registrations publish` installs it. A reader
/// that supports only format 3 refuses the whole bundle.
pub const LIST_FORMAT_VERSION: u64 = 4;

/// The member that defines `kind: sequence`, which carries the generated
/// `list-rendering` in the format 4 inventory.
pub const SEQUENCE_KIND_MEMBER: &str = "schemas/formal-sequence-file.yaml";

/// The generated fields shared by every rendered list row (Darkmatter
/// generates them for a data read too); the other generated keys only a
/// sequence run supplies.
const SHARED_GENERATED_KEYS: [&str; 5] = ["id", "index", "count", "is_first", "is_last"];

/// The `$schema` check an inline nested sequence declares beside its list,
/// which `template` may not supply (`declarations.rs::template_shape`).
const CHECK_KEY: &str = "$schema";

/// The complete published set: the manifest, every member, and the
/// lifecycle artifact, sorted by [`PublishedFile::path`] (byte order).
///
/// The manifest is derived from the rest whenever the set changes, so it
/// always lists exactly the other files with their digests, under
/// [`Self::format_version`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationInventory {
    version: String,
    format_version: u64,
    files: Vec<PublishedFile>,
}

impl RegistrationInventory {
    /// The format 3 inventory compiled into this binary
    /// ([`crate::composition::inventory`]), verified once per process: what
    /// setup publishes into a fresh home.
    #[must_use]
    pub fn claudine() -> &'static Self {
        crate::composition::schema::bundle::compiled_fresh_profile();
        Self::compiled_claudine()
    }

    /// The format 4 inventory compiled into this binary: [`Self::claudine`]
    /// with the generated `list-rendering` on [`SEQUENCE_KIND_MEMBER`],
    /// verified once per process. `claudine registrations publish` installs
    /// it.
    ///
    /// The verification prepares the profile that
    /// [`crate::composition::schema::bundle::claudine_hosts`] serves, so it
    /// is done once whichever is asked first, and adds the YAML kind
    /// preparation and declared-type check that profile puts off.
    #[must_use]
    pub fn claudine_lists() -> &'static Self {
        crate::composition::schema::bundle::verified_compiled_profile();
        Self::compiled_claudine_lists()
    }

    /// The compiled inventory a publish that keeps the installed format
    /// writes (setup, doctor's repair): format 4 when `installed` is 4, and
    /// format 3 otherwise: a fresh install, a format 3 or cleanup-only
    /// format 2 manifest, or one whose format was not admitted.
    #[must_use]
    pub fn retaining(installed: Option<u64>) -> &'static Self {
        if installed == Some(LIST_FORMAT_VERSION) { Self::claudine_lists() } else { Self::claudine() }
    }

    /// The encoded inventory for fresh generation, which prepares directly
    /// from its sources and cannot consult Claudine's runtime payload cache.
    pub(crate) fn compiled_claudine() -> &'static Self {
        static INVENTORY: OnceLock<RegistrationInventory> = OnceLock::new();
        INVENTORY.get_or_init(|| {
            let sources = inventory::members()
                .iter()
                .map(|member| (Cow::Owned(member.bundle_path()), Cow::Borrowed(member.bytes())));
            let companions: [(Cow<'static, str>, Cow<'static, [u8]>); 0] = [];
            Self::encode_embedded_sources(
                env!("CARGO_PKG_VERSION"),
                sources,
                Cow::Borrowed(inventory::LIFECYCLE_ARTIFACT),
                companions,
            )
            .unwrap_or_else(|refusals| panic!("Claudine's compiled registration inventory must encode: {refusals:#?}"))
        })
    }

    /// [`Self::claudine_lists`] before verification.
    pub(crate) fn compiled_claudine_lists() -> &'static Self {
        static INVENTORY: OnceLock<RegistrationInventory> = OnceLock::new();
        INVENTORY.get_or_init(|| {
            let base = Self::compiled_claudine();
            let member = base
                .file(SEQUENCE_KIND_MEMBER)
                .unwrap_or_else(|| panic!("Claudine's inventory publishes `{SEQUENCE_KIND_MEMBER}`"));
            let bytes = with_list_rendering(member.bytes(), &sequence_list_rendering());
            let name = member.name().map(|name| Cow::Owned(name.to_string()));
            base.clone()
                .with_member(PublishedFile::new(member.path().to_string(), member.kind(), name, bytes))
                .with_format_version(LIST_FORMAT_VERSION)
        })
    }

    /// Builds and verifies an inventory from embedded YAML sources, the
    /// generated lifecycle artifact, and generated expression-facts companions
    /// keyed by derived published path (`schemas/project.facts.json`).
    ///
    /// Classifies each YAML source (including `expression-schema` and
    /// `mutation-schema`), derives the format 3 manifest, and validates the
    /// complete embedded bundle through Darkmatter's shared verified bundle
    /// preparation before returning.
    ///
    /// ## Errors
    ///
    /// Refuses a source using the reserved name `manifest.yaml` in any ASCII
    /// case. Other refusals come from Darkmatter's verified bundle preparation,
    /// including missing, stray, or stale companions and invalid catalogs.
    #[doc(hidden)]
    pub fn from_embedded_sources<S, C>(
        version: impl Into<String>,
        yaml_sources: S,
        lifecycle: impl Into<Cow<'static, [u8]>>,
        companions: C,
    ) -> Result<Self, Vec<SnapshotRefusal>>
    where
        S: IntoIterator<Item = (Cow<'static, str>, Cow<'static, [u8]>)>,
        C: IntoIterator<Item = (Cow<'static, str>, Cow<'static, [u8]>)>,
    {
        let inventory = Self::encode_embedded_sources(version, yaml_sources, lifecycle, companions)?;
        crate::composition::schema::bundle::profile_of(&inventory)?;
        Ok(inventory)
    }

    fn encode_embedded_sources<S, C>(
        version: impl Into<String>,
        yaml_sources: S,
        lifecycle: impl Into<Cow<'static, [u8]>>,
        companions: C,
    ) -> Result<Self, Vec<SnapshotRefusal>>
    where
        S: IntoIterator<Item = (Cow<'static, str>, Cow<'static, [u8]>)>,
        C: IntoIterator<Item = (Cow<'static, str>, Cow<'static, [u8]>)>,
    {
        let mut files: Vec<PublishedFile> = yaml_sources
            .into_iter()
            .map(|(path, bytes)| {
                let (kind, name) = classify_yaml_source(&bytes);
                PublishedFile::new(path, kind, name, bytes)
            })
            .collect();
        files.push(PublishedFile::new(
            inventory::LIFECYCLE_BUNDLE_PATH,
            FileKind::Lifecycle,
            None::<&'static str>,
            lifecycle,
        ));
        for (path, bytes) in companions {
            files.push(PublishedFile::new(path, FileKind::ExpressionFacts, None::<&'static str>, bytes));
        }
        if let Some(file) = files.iter().find(|file| file.path().eq_ignore_ascii_case(MANIFEST_FILE)) {
            let path = file.path();
            return Err(vec![SnapshotRefusal {
                event: Default::default(),
                code: HOST_REGISTRATION_CODE,
                message: format!("the embedded source `{path}` uses the reserved name `{MANIFEST_FILE}`"),
                reason: darkmatter::config::registration::RegistrationReason::ReservedMemberName { value: path.to_string() },
                file: PathBuf::from(format!("<{}>", inventory::BUNDLE_NAME)).join(path),
                line: None,
                column: None,
                line_prefix: None,
                related: Vec::new(),
                member: None,
                label: None,
                unsupported_format: None,
                dependencies: Vec::new(),
                candidates: Vec::new(),
            }]);
        }
        Ok(Self::from_members(version, files))
    }

    /// A format 3 inventory of `members` (anything but the manifest, which
    /// is derived) under host release `version`.
    #[must_use]
    pub fn from_members(version: impl Into<String>, members: impl IntoIterator<Item = PublishedFile>) -> Self {
        let mut inventory =
            Self { version: version.into(), format_version: FRESH_FORMAT_VERSION, files: members.into_iter().collect() };
        inventory.rebuild_manifest();
        inventory
    }

    /// This inventory with its manifest declaring `format_version`. The
    /// members are unchanged: whether they suit that format is
    /// Darkmatter's verification to decide.
    #[must_use]
    pub fn with_format_version(mut self, format_version: u64) -> Self {
        self.format_version = format_version;
        self.rebuild_manifest();
        self
    }

    /// This inventory under another host release.
    #[must_use]
    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self.rebuild_manifest();
        self
    }

    /// This inventory with `file` replacing the member at its path, or added.
    #[must_use]
    pub fn with_member(mut self, file: PublishedFile) -> Self {
        self.files.retain(|existing| existing.path != file.path);
        self.files.push(file);
        self.rebuild_manifest();
        self
    }

    /// This inventory without the member at `path`.
    #[must_use]
    pub fn without_member(mut self, path: &str) -> Self {
        self.files.retain(|existing| existing.path != path);
        self.rebuild_manifest();
        self
    }

    /// The host release the manifest records as `version`.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// The `format_version` the manifest declares.
    #[must_use]
    pub const fn format_version(&self) -> u64 {
        self.format_version
    }

    /// Every published file, the manifest included, in path order.
    #[must_use]
    pub fn files(&self) -> &[PublishedFile] {
        &self.files
    }

    /// The file published at `path` (`manifest.yaml`, `schemas/seq.yaml`).
    #[must_use]
    pub fn file(&self, path: &str) -> Option<&PublishedFile> {
        self.files.iter().find(|file| file.path == path)
    }

    /// The manifest.
    ///
    /// ## Panics
    ///
    /// Never: every constructor derives it.
    #[must_use]
    pub fn manifest(&self) -> &PublishedFile {
        self.file(MANIFEST_FILE).expect("every inventory derives its manifest")
    }

    /// Every file but the manifest, in path order.
    pub fn members(&self) -> impl Iterator<Item = &PublishedFile> {
        self.files.iter().filter(|file| file.kind != FileKind::Manifest)
    }

    fn rebuild_manifest(&mut self) {
        self.files.retain(|file| file.kind != FileKind::Manifest && file.path != MANIFEST_FILE);
        let text = manifest_text(&self.version, self.format_version, &self.files);
        self.files.push(PublishedFile::new(MANIFEST_FILE, FileKind::Manifest, None::<&'static str>, text.into_bytes()));
        self.files.sort_by(|left, right| left.path.cmp(&right.path));
    }

    /// The first path the publisher cannot write as given, and why.
    pub(super) fn invalid_path(&self) -> Option<(&str, String)> {
        let mut lifecycles = 0;
        for file in &self.files {
            if let Err(why) = portable_path(&file.path) {
                return Some((&file.path, why));
            }
            if file.kind == FileKind::Lifecycle {
                lifecycles += 1;
            }
            let nested = format!("{}/", file.path);
            if self.files.iter().any(|other| other.path.starts_with(&nested)) {
                return Some((&file.path, "is both a file and the folder of another file".to_string()));
            }
        }
        (lifecycles != 1).then(|| (MANIFEST_FILE, format!("lists {lifecycles} lifecycle artifacts; it lists one")))
    }
}

/// Classifies one YAML member's bytes into its inventory [`FileKind`] and
/// optional display `name`, recognizing both `expression-schema` and
/// `mutation-schema`. Full validation (including refusing `mutation-schema`)
/// runs through Darkmatter's shared bundle preparation.
fn classify_yaml_source(bytes: &[u8]) -> (FileKind, Option<Cow<'static, str>>) {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return (FileKind::Library, None);
    };
    if let Ok(admitted) = simplified_schema::member_envelope::admit_member_text(text) {
        return (admitted.kind.into(), admitted.name.map(Cow::Owned));
    }
    let kind = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(text)
        .ok()
        .and_then(|value| value.get("kind")?.as_str().map(str::to_string));
    let kind = match kind.as_deref() {
        Some("mutation-schema") => FileKind::MutationSchema,
        Some("expression-schema") => FileKind::ExpressionSchema,
        Some("schema-trigger") => FileKind::Trigger,
        Some("yaml-schema") => FileKind::YamlSchema,
        Some("namespace-schema") => FileKind::Namespace,
        _ => FileKind::Library,
    };
    let name = simplified_schema::member_envelope::declared_name(text).map(Cow::Owned);
    (kind, name)
}

/// The manifest of `format_version` for `members`: `files` lists every YAML
/// schema member in path order (excluding `lifecycle` and derived
/// `expression-facts` companions), `lifecycle` names the lifecycle artifact,
/// and `digests` hashes every member including derived companions by its
/// reference.
fn manifest_text(version: &str, format_version: u64, members: &[PublishedFile]) -> String {
    let reference = |file: &PublishedFile| quoted(&format!("./{}", file.path));
    let mut members: Vec<&PublishedFile> = members.iter().collect();
    members.sort_by(|left, right| left.path.cmp(&right.path));
    let files: String = members
        .iter()
        .filter(|file| !matches!(file.kind, FileKind::Lifecycle | FileKind::ExpressionFacts))
        .map(|file| format!("    - {}\n", reference(file)))
        .collect();
    let lifecycle = members
        .iter()
        .find(|file| file.kind == FileKind::Lifecycle)
        .map_or_else(|| quoted(&format!("./{}", inventory::LIFECYCLE_BUNDLE_PATH)), |file| reference(file));
    let digests: String = members
        .iter()
        .map(|file| format!("    {}: {}\n", reference(file), quoted(&blake3_hex(&file.bytes))))
        .collect();
    let files = if files.is_empty() { " []\n".to_string() } else { format!("\n{files}") };
    let states = if format_version == LIST_FORMAT_VERSION {
        let states = darkmatter::config::registration::MarkdownSequenceStates {
            action_keys: unique(EXECUTABLE_KEYS.iter().copied()),
            task_option_keys: unique(TASK_OPTION_KEYS.iter().copied().filter(|key| *key != "name")),
            errors: crate::diagnostics::markdown_state_errors(),
        };
        format!("markdown-sequence-states: {}\n", serde_json::to_string(&states).expect("state metadata serializes"))
    } else {
        String::new()
    };
    format!(
        "# Written by Claudine from the registration compiled into it, and rewritten when that changes; do not edit.\n\
         kind: darkmatter-host\n\
         format_version: {format_version}\n\
         host: {HOST_ID}\n\
         version: {version}\n\
         files:{files}\
         lifecycle: {lifecycle}\n\
         {states}\
         digests:\n{digests}",
        version = quoted(version),
    )
}

/// The `list-rendering` of `kind: sequence`, derived from the sequence
/// reserved-key catalog, so a row key is classified as the task parser
/// (`normalize.rs::parse_object_step`) and the template check
/// (`declarations.rs::template_shape`) classify it:
///
/// - **execution keys** are what the parser extracts as the task: every
///   executable and task option but `name`, which is row data;
/// - **reserved keys** are what it refuses as authored state and does not
///   extract (the generated fields, `seq`, and the retired task keys); an
///   overlay name that is also an executable or option (`group`, `loop`)
///   is extracted, so it is an execution key, never reserved;
/// - **execution-only keys** are the generated fields only a run supplies;
/// - **reserved template keys** are what a template may not supply beyond
///   the reserved keys: the declarations, the inline `$schema` check, and
///   the overlay names extracted as task keys.
#[must_use]
pub fn sequence_list_rendering() -> ListRendering {
    let execution: Vec<String> =
        unique(EXECUTABLE_KEYS.iter().chain(TASK_OPTION_KEYS).copied().filter(|key| *key != "name"));
    let is_execution = |key: &str| execution.iter().any(|execution| execution == key);
    let reserved: Vec<String> = unique(
        GENERATED_STATE_KEYS
            .iter()
            .chain(ROOT_OVERLAY_KEYS)
            .chain(SEQUENCE_DECLARATION_KEYS)
            .copied()
            .filter(|key| is_reserved_state_key(key))
            .chain(removed_keys_of(RemovedOwner::Task))
            .filter(|key| !is_execution(key)),
    );
    let execution_only: Vec<String> =
        unique(GENERATED_STATE_KEYS.iter().copied().filter(|key| !SHARED_GENERATED_KEYS.contains(key)));
    let reserved_template: Vec<String> = unique(
        GENERATED_STATE_KEYS
            .iter()
            .chain(ROOT_OVERLAY_KEYS)
            .chain(SEQUENCE_DECLARATION_KEYS)
            .copied()
            .filter(|key| is_reserved_state_key(key))
            .chain([CHECK_KEY])
            .filter(|key| !reserved.iter().any(|reserved| reserved == key)),
    );
    ListRendering {
        rows_property: "sequence".to_string(),
        execution_keys: execution,
        reserved_keys: reserved,
        execution_only_keys: execution_only,
        reserved_template_keys: reserved_template,
    }
}

/// `keys` in first-seen order, each once.
fn unique<'a>(keys: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for key in keys {
        if !seen.iter().any(|seen| seen == key) {
            seen.push(key.to_string());
        }
    }
    seen
}

/// `source` (a `kind: yaml-schema` member's text) with `rendering` appended
/// as its top-level `list-rendering` mapping.
fn with_list_rendering(source: &[u8], rendering: &ListRendering) -> Vec<u8> {
    let list = |keys: &[String]| format!("[{}]", keys.iter().map(|key| quoted(key)).collect::<Vec<_>>().join(", "));
    let mut text = String::from_utf8_lossy(source).into_owned();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!(
        "# Generated by Claudine for its format 4 registration from the sequence reserved-key catalog.\n\
         {LIST_RENDERING_KEY}:\n\
         \x20   rows-property: {rows}\n\
         \x20   execution-keys: {execution}\n\
         \x20   reserved-keys: {reserved}\n\
         \x20   execution-only-keys: {execution_only}\n\
         \x20   reserved-template-keys: {template}\n",
        rows = quoted(&rendering.rows_property),
        execution = list(&rendering.execution_keys),
        reserved = list(&rendering.reserved_keys),
        execution_only = list(&rendering.execution_only_keys),
        template = list(&rendering.reserved_template_keys),
    ));
    text.into_bytes()
}

/// The BLAKE3 hash of `bytes` as 64 lowercase hexadecimal digits.
pub(super) fn blake3_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    biscuit_hash::blake3_hash_bytes(bytes).iter().fold(String::with_capacity(64), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

/// A JSON double-quoted scalar, which YAML reads as the same string.
fn quoted(text: &str) -> String {
    serde_json::Value::String(text.to_string()).to_string()
}

/// Whether `path` is a relative `/`-separated path every supported file
/// system stores unchanged and Darkmatter's manifest reader accepts: names
/// of ASCII letters, digits, `.`, `_`, and `-`, none `.`/`..`, ending in
/// `.`, a Windows device name, or starting with [`TEMP_PREFIX`].
pub(super) fn portable_path(path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err("is empty".to_string());
    }
    for name in path.split('/') {
        if name.is_empty() || name == "." || name == ".." {
            return Err(format!("has the segment `{name}`"));
        }
        if !name.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')) {
            return Err(format!("`{name}` uses a character outside `A-Z`, `a-z`, `0-9`, `.`, `_`, and `-`"));
        }
        if name.ends_with('.') {
            return Err(format!("`{name}` ends with `.`, which Windows drops"));
        }
        let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ((stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.len() == 4
                && matches!(stem.as_bytes()[3], b'1'..=b'9'));
        if device {
            return Err(format!("`{name}` is a Windows device name"));
        }
        if name.starts_with(TEMP_PREFIX) {
            return Err(format!("`{name}` starts with the publisher's temporary prefix `{TEMP_PREFIX}`"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::composition::schema::bundle::{claudine_hosts, claudine_profile, profile_of};

    fn contains(keys: &[String], key: &str) -> bool {
        keys.iter().any(|listed| listed == key)
    }

    #[test]
    fn the_sequence_list_rendering_is_derived_from_the_reserved_key_catalog() {
        let rendering = sequence_list_rendering();
        assert_eq!(rendering.rows_property, "sequence");

        // Execution keys: what the task parser extracts, `name` excepted.
        for key in EXECUTABLE_KEYS.iter().chain(TASK_OPTION_KEYS) {
            assert_eq!(contains(&rendering.execution_keys, key), *key != "name", "{key}");
        }
        assert_eq!(rendering.execution_keys.len(), EXECUTABLE_KEYS.len() + TASK_OPTION_KEYS.len() - 1, "no duplicates");

        // Reserved keys: refused as authored state and never extracted, plus
        // the retired task keys.
        for key in GENERATED_STATE_KEYS.iter().chain(ROOT_OVERLAY_KEYS).chain(SEQUENCE_DECLARATION_KEYS) {
            let extracted = contains(&rendering.execution_keys, key);
            assert_eq!(contains(&rendering.reserved_keys, key), is_reserved_state_key(key) && !extracted, "{key}");
        }
        for key in removed_keys_of(RemovedOwner::Task) {
            assert!(contains(&rendering.reserved_keys, key), "the retired `{key}` is reserved");
        }
        assert!(
            rendering.execution_keys.iter().all(|key| !contains(&rendering.reserved_keys, key)),
            "execution and reserved keys are disjoint"
        );

        // Execution-only keys: the generated fields a data read never has.
        let shared: Vec<&str> = SHARED_GENERATED_KEYS.to_vec();
        for key in GENERATED_STATE_KEYS {
            assert_eq!(contains(&rendering.execution_only_keys, key), !shared.contains(key), "{key}");
        }
        assert!(rendering.execution_only_keys.iter().all(|key| contains(&rendering.reserved_keys, key)));

        // A template refuses exactly what `template_shape` refuses.
        let mut candidates: Vec<&str> =
            GENERATED_STATE_KEYS.iter().chain(ROOT_OVERLAY_KEYS).chain(SEQUENCE_DECLARATION_KEYS).copied().collect();
        candidates.extend([CHECK_KEY, "name", "prompt", "with", "anything"]);
        for key in candidates {
            let refused = contains(&rendering.reserved_keys, key) || contains(&rendering.reserved_template_keys, key);
            assert_eq!(refused, is_reserved_state_key(key) || key == CHECK_KEY, "{key}");
        }
        for key in SEQUENCE_DECLARATION_KEYS.iter().chain([&CHECK_KEY]) {
            assert!(contains(&rendering.reserved_template_keys, key), "{key}");
        }

        assert_eq!(rendering.execution_only_keys, ["sequence_id", "run_id", "previous", "next", "outputs"]);
        assert_eq!(rendering.reserved_template_keys, ["group", "loop", "$state", "template", "default-values", "$schema"]);
    }

    #[test]
    fn the_format_4_inventory_differs_only_by_the_generated_metadata_and_the_format() {
        let three = RegistrationInventory::compiled_claudine();
        let four = RegistrationInventory::compiled_claudine_lists();
        assert_eq!((three.format_version(), four.format_version()), (FRESH_FORMAT_VERSION, LIST_FORMAT_VERSION));
        let paths = |inventory: &RegistrationInventory| inventory.files().iter().map(|file| file.path().to_string()).collect::<Vec<_>>();
        assert_eq!(paths(three), paths(four));
        for (old, new) in three.files().iter().zip(four.files()) {
            let changed = [MANIFEST_FILE, SEQUENCE_KIND_MEMBER].contains(&old.path());
            assert_eq!(old != new, changed, "{}", old.path());
        }
        assert!(four.manifest().text().unwrap().contains("\nformat_version: 4\n"));
        assert!(three.manifest().text().unwrap().contains("\nformat_version: 3\n"));

        // The source member declares no metadata; the format 4 copy declares
        // exactly the derived rendering, admitted at format 4 only.
        let source = three.file(SEQUENCE_KIND_MEMBER).unwrap().text().unwrap();
        let generated = four.file(SEQUENCE_KIND_MEMBER).unwrap().text().unwrap();
        assert!(!source.contains(LIST_RENDERING_KEY));
        assert!(generated.starts_with(source));
        let admitted = simplified_schema::member_envelope::admit_member_text_in(generated, LIST_FORMAT_VERSION).unwrap();
        assert_eq!(admitted.list_rendering, Some(sequence_list_rendering()));
        assert!(simplified_schema::member_envelope::admit_member_text_in(generated, FRESH_FORMAT_VERSION).is_err());
    }

    #[test]
    fn the_in_process_host_knows_the_sequence_list_kind_and_format_3_declares_none() {
        assert_eq!(claudine_profile().snapshot().format_version(), LIST_FORMAT_VERSION);
        let [list] = claudine_profile().list_kinds() else { panic!("one list kind: {:#?}", claudine_profile().list_kinds()) };
        assert_eq!((list.kind.as_str(), list.source.path.as_str()), ("sequence", SEQUENCE_KIND_MEMBER));
        assert_eq!(*list.rendering, sequence_list_rendering());
        assert!(claudine_hosts().list_kind_names().contains("sequence"));
        assert_eq!(claudine_hosts().list_kind(&list.source).map(|found| found.kind.as_str()), Some("sequence"));

        let fresh = profile_of(RegistrationInventory::compiled_claudine()).expect("format 3 loads");
        assert_eq!(fresh.snapshot().format_version(), FRESH_FORMAT_VERSION);
        assert!(fresh.list_kinds().is_empty());
    }

    #[test]
    fn retaining_keeps_format_4_and_writes_format_3_for_anything_else() {
        assert_eq!(RegistrationInventory::retaining(Some(4)).format_version(), 4);
        for installed in [None, Some(2), Some(3), Some(5)] {
            assert_eq!(RegistrationInventory::retaining(installed).format_version(), 3, "{installed:?}");
        }
    }
}
