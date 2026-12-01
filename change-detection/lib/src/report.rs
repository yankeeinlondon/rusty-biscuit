//! The schema-version-1 change report.
//!
//! These types serialize to exactly the shape in
//! `change-detection/docs/change-report-v1.schema.json`; `report.md` beside
//! it explains every field. Every object is closed (`deny_unknown_fields`) so
//! a raw value, snippet, or clock cannot be added without a schema change.
//! Optional fields are omitted rather than written as `null`, except
//! [`TestChange::module_path`], whose `null` means "unknown".

use std::fmt;

use serde::de::{self, Deserializer};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};

/// The wire schema version.
pub const SCHEMA_VERSION: u32 = 1;

/// Bumped for any change to what the analyzer reports, even when the wire
/// schema stays compatible.
pub const ANALYZER_VERSION: u32 = 8;

/// How every digest in [`Comparison`] is computed (see `report.md`).
pub const IDENTITY_GENERATION: u32 = 1;

/// One advisory change report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub schema_version: u32,
    pub analyzer_version: u32,
    pub outcome: Outcome,
    pub comparison: Comparison,
    pub files: Vec<FileChange>,
    pub config_changes: Vec<ConfigChange>,
    pub declarations: Vec<Declaration>,
    pub dependency_changes: Vec<DependencyChange>,
    pub test_changes: Vec<TestChange>,
    pub relationships: Vec<Relationship>,
    pub limits: Vec<Limit>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Report {
    /// An empty report for `comparison` with the given outcome.
    pub fn empty(outcome: Outcome, comparison: Comparison) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            analyzer_version: ANALYZER_VERSION,
            outcome,
            comparison,
            files: Vec::new(),
            config_changes: Vec::new(),
            declarations: Vec::new(),
            dependency_changes: Vec::new(),
            test_changes: Vec::new(),
            relationships: Vec::new(),
            limits: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    /// Sort and deduplicate every collection by its full identity, so the
    /// same inputs serialize to byte-identical JSON.
    pub fn normalize(&mut self) {
        fn sort<T: Ord>(items: &mut Vec<T>) {
            items.sort();
            items.dedup();
        }
        sort(&mut self.files);
        sort(&mut self.config_changes);
        sort(&mut self.declarations);
        sort(&mut self.dependency_changes);
        sort(&mut self.test_changes);
        sort(&mut self.relationships);
        sort(&mut self.limits);
        sort(&mut self.diagnostics);
    }

    /// The process exit code the `change` command returns for this report:
    /// `0` for `completed`, `1` for `partial` or `failed`.
    pub fn exit_code(&self) -> i32 {
        match self.outcome {
            Outcome::Completed => 0,
            Outcome::Partial | Outcome::Failed => 1,
        }
    }

    /// Whether any diagnostic carries `code`.
    pub fn has_diagnostic(&self, code: DiagnosticCode) -> bool {
        self.diagnostics.iter().any(|diagnostic| diagnostic.code == code)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Completed,
    Partial,
    Failed,
}

// ---------------------------------------------------------------------------
// Scalars

/// A repository-relative Git path as raw bytes. Serializes as
/// `{"utf8": "..."}` when the bytes are valid UTF-8 and `{"hex": "..."}`
/// (lowercase) otherwise. Ordering is raw byte order.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GitPath(pub Vec<u8>);

impl GitPath {
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self {
        Self(bytes.into())
    }

    #[allow(missing_docs)]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The UTF-8 spelling, if the bytes are valid UTF-8.
    pub fn as_utf8(&self) -> Option<&str> {
        std::str::from_utf8(&self.0).ok()
    }

    /// A human-visible spelling: the UTF-8 text with control characters
    /// escaped, or `\xNN` escapes for bytes that are not UTF-8. Never
    /// contains a terminal control sequence.
    pub fn display_escaped(&self) -> String {
        let mut out = String::new();
        for chunk in self.0.utf8_chunks() {
            for ch in chunk.valid().chars() {
                if ch.is_control() {
                    out.extend(ch.escape_default());
                } else {
                    out.push(ch);
                }
            }
            for byte in chunk.invalid() {
                out.push_str(&format!("\\x{byte:02x}"));
            }
        }
        out
    }
}

impl fmt::Debug for GitPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "GitPath({:?})", self.display_escaped())
    }
}

impl From<&str> for GitPath {
    fn from(value: &str) -> Self {
        Self(value.as_bytes().to_vec())
    }
}

impl From<&[u8]> for GitPath {
    fn from(value: &[u8]) -> Self {
        Self(value.to_vec())
    }
}

impl Serialize for GitPath {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;
        match self.as_utf8() {
            Some(text) => map.serialize_entry("utf8", text)?,
            None => map.serialize_entry("hex", &hex_lower(&self.0))?,
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for GitPath {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        enum Raw {
            #[serde(rename = "utf8")]
            Utf8(String),
            #[serde(rename = "hex")]
            Hex(String),
        }
        match Raw::deserialize(deserializer)? {
            Raw::Utf8(text) => Ok(Self(text.into_bytes())),
            Raw::Hex(text) => {
                let bytes = parse_hex(&text).ok_or_else(|| de::Error::custom("invalid hex path"))?;
                if std::str::from_utf8(&bytes).is_ok() {
                    return Err(de::Error::custom("hex path is valid UTF-8; use utf8"));
                }
                Ok(Self(bytes))
            }
        }
    }
}

/// Lowercase hex of `bytes`.
pub(crate) fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn parse_hex(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || !text.len().is_multiple_of(2) || text.bytes().any(|b| b.is_ascii_uppercase()) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

/// A lowercase-hex BLAKE3 digest (64 characters).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Digest(pub String);

impl Digest {
    /// BLAKE3 of raw bytes.
    pub fn of_bytes(bytes: &[u8]) -> Self {
        Self(hex_lower(&biscuit_hash::blake3_hash_bytes(bytes)))
    }

    /// BLAKE3 of the key-order-insensitive canonical JSON of `value`.
    pub fn of_json(value: &serde_json::Value) -> Self {
        Self(biscuit_hash::blake3_hash_json(value))
    }
}

/// A lowercase-hex Git object ID.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GitOid(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Old,
    New,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideOrBoth {
    Old,
    New,
    Both,
}

impl From<Side> for SideOrBoth {
    fn from(side: Side) -> Self {
        match side {
            Side::Old => Self::Old,
            Side::New => Self::New,
        }
    }
}

/// One-based line and column (Unicode scalar values) plus the zero-based
/// UTF-8 byte offset.
///
/// For structured text (configuration and Markdown frontmatter) LF, CRLF,
/// and a lone CR each end one line ([`Position::at`]). Rust positions
/// follow rustc and count LF only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Position {
    pub line: u32,
    pub column: u32,
    pub byte: u64,
}

impl Position {
    /// The position of zero-based `byte` in `text`, where LF, CRLF (one
    /// break), and a lone CR each end a line. A `byte` past the end or
    /// inside a character is clamped to the preceding character boundary.
    /// A `byte` between the CR and LF of a CRLF is still on the CR's line,
    /// one column past the CR.
    pub fn at(text: &str, byte: usize) -> Self {
        let mut byte = byte.min(text.len());
        while !text.is_char_boundary(byte) {
            byte -= 1;
        }
        let bytes = text.as_bytes();
        let (mut line, mut line_start) = (1u32, 0);
        for at in memchr::memchr2_iter(b'\n', b'\r', &bytes[..byte]) {
            // A CR followed by LF is not a break itself; the LF ends the line.
            if bytes[at] == b'\r' && bytes.get(at + 1) == Some(&b'\n') {
                continue;
            }
            line += 1;
            line_start = at + 1;
        }
        let column = text[line_start..byte].chars().count() as u32 + 1;
        Self {
            line,
            column,
            byte: byte as u64,
        }
    }
}

/// A half-open span; `end` is absent when only a start is established.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub start: Position,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<Position>,
}

impl Span {
    /// The span of `start..end` (byte offsets) in `text`.
    pub fn of(text: &str, start: usize, end: usize) -> Self {
        Self {
            start: Position::at(text, start),
            end: Some(Position::at(text, end)),
        }
    }

    /// A start-only span at byte `start` of `text`.
    pub fn starting_at(text: &str, start: usize) -> Self {
        Self {
            start: Position::at(text, start),
            end: None,
        }
    }
}

/// An inclusive one-based line range on one side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineRange {
    pub side: Side,
    pub start_line: u32,
    pub end_line: u32,
}

// ---------------------------------------------------------------------------
// Entries and comparison

/// A Git leaf entry descriptor.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Entry {
    /// A regular file (`100644`, or `100755` when `executable`).
    Blob { executable: bool, digest: Digest },
    /// A symbolic link (`120000`); `digest` is over the link text.
    Symlink { digest: Digest },
    /// A submodule pointer (`160000`).
    Gitlink { commit: GitOid },
}

impl Entry {
    /// The Git mode string.
    pub fn mode(&self) -> &'static str {
        match self {
            Self::Blob { executable: false, .. } => "100644",
            Self::Blob { executable: true, .. } => "100755",
            Self::Symlink { .. } => "120000",
            Self::Gitlink { .. } => "160000",
        }
    }

    /// The entry type name used on the wire.
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Blob { .. } => "blob",
            Self::Symlink { .. } => "symlink",
            Self::Gitlink { .. } => "gitlink",
        }
    }

    /// Whether `other` is the same entry type (ignoring mode bits and content).
    pub fn same_type(&self, other: &Entry) -> bool {
        self.type_name() == other.type_name()
    }

    /// The content digest of a blob or symlink.
    pub fn digest(&self) -> Option<&Digest> {
        match self {
            Self::Blob { digest, .. } | Self::Symlink { digest } => Some(digest),
            Self::Gitlink { .. } => None,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEntry {
    #[serde(rename = "type")]
    kind: String,
    mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    digest: Option<Digest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    commit: Option<GitOid>,
}

impl Serialize for Entry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (digest, commit) = match self {
            Self::Blob { digest, .. } | Self::Symlink { digest } => (Some(digest.clone()), None),
            Self::Gitlink { commit } => (None, Some(commit.clone())),
        };
        RawEntry {
            kind: self.type_name().to_owned(),
            mode: self.mode().to_owned(),
            digest,
            commit,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Entry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawEntry::deserialize(deserializer)?;
        match (raw.kind.as_str(), raw.mode.as_str(), raw.digest, raw.commit) {
            ("blob", "100644", Some(digest), None) => Ok(Self::Blob { executable: false, digest }),
            ("blob", "100755", Some(digest), None) => Ok(Self::Blob { executable: true, digest }),
            ("symlink", "120000", Some(digest), None) => Ok(Self::Symlink { digest }),
            ("gitlink", "160000", None, Some(commit)) => Ok(Self::Gitlink { commit }),
            _ => Err(de::Error::custom("invalid entry descriptor")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonMode {
    Worktree,
    Staged,
    Commits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepositorySource {
    Caller,
    Local,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repository {
    pub source: RepositorySource,
    pub id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideKind {
    Commit,
    Empty,
    Index,
    Worktree,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapturedSide {
    pub kind: SideKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<GitOid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tree: Option<GitOid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index_head: Option<GitOid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inventory_id: Option<Digest>,
    pub complete: bool,
}

impl CapturedSide {
    /// A side of `kind` with nothing established yet.
    pub fn incomplete(kind: SideKind) -> Self {
        Self {
            kind,
            revision: None,
            commit: None,
            tree: None,
            index_head: None,
            inventory_id: None,
            complete: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestInputFactsSummary {
    pub supplied: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<Digest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    pub mode: ComparisonMode,
    pub identity_generation: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<Repository>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<CapturedSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<CapturedSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options_digest: Option<Digest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_input_facts: Option<TestInputFactsSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison_id: Option<Digest>,
}

impl Comparison {
    /// A comparison of `mode` with nothing captured yet.
    pub fn new(mode: ComparisonMode) -> Self {
        Self {
            mode,
            identity_generation: IDENTITY_GENERATION,
            repository: None,
            base: None,
            head: None,
            options_digest: None,
            test_input_facts: None,
            comparison_id: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Files

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Membership {
    Member,
    Standalone,
    Excluded,
    Unestablished,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Owner {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<GitPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_root: Option<GitPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    pub membership: Membership,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Owners {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old: Option<Owner>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<Owner>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Staging {
    pub staged: bool,
    pub unstaged: bool,
    pub untracked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent_to_add: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staged_entry: Option<Entry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnassignedRegion {
    OutsideDeclarations,
    RecoveredSyntax,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnassignedRange {
    pub side: Side,
    pub start_line: u32,
    pub end_line: u32,
    pub region: UnassignedRegion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Added,
    Deleted,
    Modified,
    Renamed,
    TypeChanged,
    UnchangedOnDisk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenameEvidence {
    IdenticalContent,
    IdenticalPointer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileAnalysis {
    Rust,
    Toml,
    Json,
    Yaml,
    MarkdownFrontmatter,
    FileLevel,
}

/// One changed path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_path: Option<GitPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_path: Option<GitPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_entry: Option<Entry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_entry: Option<Entry>,
    pub kind: FileKind,
    pub content_changed: bool,
    pub mode_changed: bool,
    pub type_changed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rename_evidence: Option<RenameEvidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staging: Option<Staging>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owners: Option<Owners>,
    pub analysis: FileAnalysis,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unassigned_ranges: Option<Vec<UnassignedRange>>,
}

impl FileChange {
    /// The path on `side`, if the row has one there.
    pub fn path(&self, side: Side) -> Option<&GitPath> {
        match side {
            Side::Old => self.old_path.as_ref(),
            Side::New => self.new_path.as_ref(),
        }
    }

    /// The entry on `side`, if the row has one there.
    pub fn entry(&self, side: Side) -> Option<&Entry> {
        match side {
            Side::Old => self.old_entry.as_ref(),
            Side::New => self.new_entry.as_ref(),
        }
    }

    /// The new path, falling back to the old one.
    pub fn any_path(&self) -> Option<&GitPath> {
        self.new_path.as_ref().or(self.old_path.as_ref())
    }
}

// ---------------------------------------------------------------------------
// Configuration

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigFormat {
    Toml,
    Json,
    Yaml,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueType {
    Null,
    Boolean,
    Integer,
    Float,
    String,
    Array,
    Mapping,
    OffsetDatetime,
    LocalDatetime,
    LocalDate,
    LocalTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigChangeKind {
    Added,
    Removed,
    ValueChanged,
    TypeChanged,
    BytesOnly,
}

/// One changed configuration key. Never carries a value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_path: Option<GitPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_path: Option<GitPath>,
    pub format: ConfigFormat,
    pub key: Vec<String>,
    pub change: ConfigChangeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_type: Option<ValueType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_type: Option<ValueType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_location: Option<Span>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_location: Option<Span>,
}

// ---------------------------------------------------------------------------
// Declarations and tests

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Container {
    pub kind: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacetFlags {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attributes: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub documentation: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeclarationChangeKind {
    Added,
    Removed,
    Modified,
    Unchanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Production,
    Test,
}

/// One Rust declaration on either side of a changed Rust file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_path: Option<GitPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_path: Option<GitPath>,
    pub change: DeclarationChangeKind,
    pub kind: String,
    pub name: String,
    pub containment: Vec<Container>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_span: Option<Span>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_span: Option<Span>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facets: Option<FacetFlags>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_text_changed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub possible_interface_change: Option<bool>,
    pub roles: Vec<Role>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_ranges: Option<Vec<LineRange>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    Lib,
    Bin,
    Test,
    Example,
    Bench,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestTarget {
    pub kind: TargetKind,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestChangeKind {
    Added,
    Removed,
    Modified,
}

/// A candidate test change from source. Paths identify the sides that
/// establish this record's placement.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_path: Option<GitPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_path: Option<GitPath>,
    pub change: TestChangeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    pub targets: Vec<TestTarget>,
    /// `None` serializes as `null`: the module path is unknown.
    pub module_path: Option<Vec<String>>,
    pub name: String,
}

// ---------------------------------------------------------------------------
// Dependencies

/// `true`, `false`, or `"unestablished"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tristate {
    True,
    False,
    Unestablished,
}

impl From<bool> for Tristate {
    fn from(value: bool) -> Self {
        if value { Self::True } else { Self::False }
    }
}

impl Serialize for Tristate {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::True => serializer.serialize_bool(true),
            Self::False => serializer.serialize_bool(false),
            Self::Unestablished => serializer.serialize_str("unestablished"),
        }
    }
}

impl<'de> Deserialize<'de> for Tristate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match serde_json::Value::deserialize(deserializer)? {
            serde_json::Value::Bool(true) => Ok(Self::True),
            serde_json::Value::Bool(false) => Ok(Self::False),
            serde_json::Value::String(text) if text == "unestablished" => Ok(Self::Unestablished),
            _ => Err(de::Error::custom("expected true, false, or \"unestablished\"")),
        }
    }
}

/// A dependency's effective feature list, or `"unestablished"` when a
/// written list (or one it is unioned with) was rejected, wholly or in part.
/// A partly valid list is never published as a complete one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeatureSelection {
    /// Sorted and deduplicated; empty when no features are selected.
    Known(Vec<String>),
    Unestablished,
}

impl Serialize for FeatureSelection {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Known(features) => features.serialize(serializer),
            Self::Unestablished => serializer.serialize_str("unestablished"),
        }
    }
}

impl<'de> Deserialize<'de> for FeatureSelection {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match serde_json::Value::deserialize(deserializer)? {
            serde_json::Value::String(text) if text == "unestablished" => Ok(Self::Unestablished),
            value @ serde_json::Value::Array(_) => serde_json::from_value(value).map(Self::Known).map_err(de::Error::custom),
            _ => Err(de::Error::custom("expected an array of strings or \"unestablished\"")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceClass {
    Registry,
    Git,
    PathInternal,
    PathExternal,
    Unresolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeclaredField {
    Package,
    Version,
    Source,
    Optional,
    DefaultFeatures,
    Features,
    Workspace,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InternalTarget {
    pub manifest: GitPath,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependencyFacts {
    pub package: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requirement: Option<String>,
    pub source_class: SourceClass,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_target: Option<InternalTarget>,
    pub optional: Tristate,
    pub default_features: Tristate,
    pub features: FeatureSelection,
    pub workspace_inherited: bool,
    pub declared_fields: Vec<DeclaredField>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DependencyScope {
    WorkspaceDefinition,
    Package,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DependencyTable {
    Normal,
    Dev,
    Build,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManifestChangeKind {
    Added,
    Removed,
    Modified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangedField {
    Package,
    Requirement,
    Source,
    Optional,
    DefaultFeatures,
    Features,
    WorkspaceInherited,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestDependencyChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_manifest: Option<GitPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_manifest: Option<GitPath>,
    pub scope: DependencyScope,
    pub table: DependencyTable,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub alias: String,
    pub change: ManifestChangeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_fields: Option<Vec<ChangedField>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old: Option<DependencyFacts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<DependencyFacts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_location: Option<Span>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_location: Option<Span>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LockSourceClass {
    Registry,
    Git,
    Local,
    Unresolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LockChangeKind {
    Added,
    Removed,
    VersionChanged,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockDependencyChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_path: Option<GitPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_path: Option<GitPath>,
    pub name: String,
    pub source_class: LockSourceClass,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locator: Option<String>,
    pub change: LockChangeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_version: Option<String>,
}

/// A manifest dependency declaration or a `Cargo.lock` package row.
// The variants serialize as flat objects tagged by `record`; boxing the
// larger one would only add an indirection to every record.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "record", rename_all = "snake_case")]
pub enum DependencyChange {
    Manifest(ManifestDependencyChange),
    Lock(LockDependencyChange),
}

// ---------------------------------------------------------------------------
// Relationships

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndpointType {
    Path,
    Declaration,
    Package,
    Document,
    Test,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    #[serde(rename = "type")]
    pub kind_of: EndpointType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<GitPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<GitPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Span>,
}

impl Endpoint {
    /// An endpoint of `kind_of` with no fields set.
    pub fn new(kind_of: EndpointType) -> Self {
        Self {
            kind_of,
            path: None,
            package: None,
            manifest: None,
            name: None,
            kind: None,
            location: None,
        }
    }

    /// A `path` endpoint.
    pub fn path(path: GitPath) -> Self {
        Self {
            path: Some(path),
            ..Self::new(EndpointType::Path)
        }
    }

    /// A `package` endpoint.
    pub fn package(package: impl Into<String>, manifest: GitPath) -> Self {
        Self {
            package: Some(package.into()),
            manifest: Some(manifest),
            ..Self::new(EndpointType::Package)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    FileLocal,
    CargoDeclared,
    DocumentationDeclared,
    TestInput,
    Candidate,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conditional {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optional: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<DependencyTable>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Scoped,
    NameOnly,
    Unresolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TestInputRule {
    #[serde(rename = "ci-test-inputs-v1")]
    CiTestInputsV1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceScope {
    Test,
    Binary,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<Confidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occurrence: Option<Span>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_exists_on_new_side: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<TestInputRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_line: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_scope: Option<ReferenceScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transclusion: Option<Vec<GitPath>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reexport: Option<bool>,
}

/// A directed possible effect on one side.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Relationship {
    pub origin: Origin,
    pub side: Side,
    pub from: Endpoint,
    pub to: Endpoint,
    pub via: Vec<Endpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conditional: Option<Conditional>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Evidence>,
}

// ---------------------------------------------------------------------------
// Limits and diagnostics

/// The analysis a limit or diagnostic belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Analysis {
    Capture,
    Config,
    Cargo,
    Source,
    Documentation,
    TestInput,
    Impact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimitCode {
    AnalysisLimitReached,
    UnsupportedLanguage,
    UnsupportedFormat,
    StructuredComparisonUnavailable,
    InvalidUtf8Source,
    AmbiguousDeclarationMatch,
    CrossFileReference,
    NameOnlyReference,
    UnresolvedReference,
    TraitDispatch,
    MacroExpansion,
    ConditionalCompilation,
    BuildScript,
    GeneratedCode,
    RuntimeInput,
    ModulePathUnknown,
    TargetUnknown,
    MembershipUnestablished,
    OwnershipAmbiguous,
    UnresolvedPathDependency,
    UnresolvedInheritance,
    ExternalDependency,
    LockResolutionUnestablished,
    TestInputFactsMissing,
    TestInputFactsStale,
    TestInputFactsIncomplete,
    TestInputFactsUnsupported,
    BlastRadiusUnresolved,
}

/// What the analysis could not establish.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limit {
    pub code: LimitCode,
    pub analysis: Analysis,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<SideOrBoth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<GitPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Endpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Span>,
}

impl Limit {
    /// A limit with no side, path, origin, or location.
    pub fn new(code: LimitCode, analysis: Analysis) -> Self {
        Self {
            code,
            analysis,
            side: None,
            path: None,
            origin: None,
            location: None,
        }
    }

    #[allow(missing_docs)]
    pub fn side(mut self, side: impl Into<SideOrBoth>) -> Self {
        self.side = Some(side.into());
        self
    }

    #[allow(missing_docs)]
    pub fn path(mut self, path: GitPath) -> Self {
        self.path = Some(path);
        self
    }

    #[allow(missing_docs)]
    pub fn origin(mut self, origin: Endpoint) -> Self {
        self.origin = Some(origin);
        self
    }

    #[allow(missing_docs)]
    pub fn location(mut self, location: Span) -> Self {
        self.location = Some(location);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticCode {
    NotARepository,
    WorktreeRequired,
    RevisionNotFound,
    RevisionNotCommit,
    IndexConflicted,
    IndexUnreadable,
    ObjectMissing,
    ObjectUnreadable,
    CaptureFailed,
    CaptureChanged,
    PinChanged,
    PathNotMaterializable,
    PathAmbiguous,
    GitlinkUnreadable,
    MalformedDocument,
    DuplicateKey,
    TrailingContent,
    UnsupportedTag,
    UnsupportedKeyType,
    MultipleDocuments,
    InvalidField,
    InvalidElement,
    LocatorOmitted,
    MembershipInvalid,
    MemberMissing,
    MemberGlobUnmatched,
    DuplicatePackage,
    ConflictingWorkspaceClaims,
    BlastRadiusInvalidEntry,
    KindInvalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
}

/// A problem found in an input. Never carries parser text, values, or source.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub severity: Severity,
    pub operation: Analysis,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<SideOrBoth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<GitPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Span>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<u32>,
}

impl Diagnostic {
    /// An `error` diagnostic with no side, path, location, field, or index.
    pub fn error(code: DiagnosticCode, operation: Analysis) -> Self {
        Self {
            code,
            severity: Severity::Error,
            operation,
            side: None,
            path: None,
            location: None,
            field: None,
            index: None,
        }
    }

    /// A `warning` diagnostic with no side, path, location, field, or index.
    pub fn warning(code: DiagnosticCode, operation: Analysis) -> Self {
        Self {
            severity: Severity::Warning,
            ..Self::error(code, operation)
        }
    }

    #[allow(missing_docs)]
    pub fn side(mut self, side: impl Into<SideOrBoth>) -> Self {
        self.side = Some(side.into());
        self
    }

    #[allow(missing_docs)]
    pub fn path(mut self, path: GitPath) -> Self {
        self.path = Some(path);
        self
    }

    #[allow(missing_docs)]
    pub fn location(mut self, location: Span) -> Self {
        self.location = Some(location);
        self
    }

    #[allow(missing_docs)]
    pub fn field(mut self, field: Vec<String>) -> Self {
        self.field = Some(field);
        self
    }

    #[allow(missing_docs)]
    pub fn index(mut self, index: u32) -> Self {
        self.index = Some(index);
        self
    }
}

#[cfg(test)]
mod tests;
