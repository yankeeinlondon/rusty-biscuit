use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tree_sitter::Language;

use super::DiagnosticMetadata;

/// The grammar `$grammar` as `Some` when the `$feature` Cargo feature is on,
/// else `None`; the grammar crate is never named in a build without it.
macro_rules! grammar {
    ($feature:literal, $grammar:expr) => {{
        #[cfg(feature = $feature)]
        let grammar: Option<Language> = Some($grammar.into());
        #[cfg(not(feature = $feature))]
        let grammar: Option<Language> = None;
        grammar
    }};
}
use super::schema_v2::SymbolScope;

/// Programming languages supported by tree-hugger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProgrammingLanguage {
    Rust,
    JavaScript,
    TypeScript,
    Go,
    Python,
    Java,
    Php,
    Perl,
    Bash,
    Zsh,
    C,
    Cpp,
    CSharp,
    Swift,
    Scala,
    Lua,
}

impl ProgrammingLanguage {
    /// Every language, in the order extensions are matched.
    pub const ALL: &[Self] = &[
        Self::Rust,
        Self::JavaScript,
        Self::TypeScript,
        Self::Go,
        Self::Python,
        Self::Java,
        Self::Php,
        Self::Perl,
        Self::Bash,
        Self::Zsh,
        Self::C,
        Self::Cpp,
        Self::CSharp,
        Self::Swift,
        Self::Scala,
        Self::Lua,
    ];

    /// Returns a human-readable name for the language.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::JavaScript => "JavaScript",
            Self::TypeScript => "TypeScript",
            Self::Go => "Go",
            Self::Python => "Python",
            Self::Java => "Java",
            Self::Php => "PHP",
            Self::Perl => "Perl",
            Self::Bash => "Bash",
            Self::Zsh => "Zsh",
            Self::C => "C",
            Self::Cpp => "C++",
            Self::CSharp => "C#",
            Self::Swift => "Swift",
            Self::Scala => "Scala",
            Self::Lua => "Lua",
        }
    }

    /// Returns the query folder name used by tree-sitter.
    pub fn query_name(&self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::JavaScript => "javascript",
            Self::TypeScript => "typescript",
            Self::Go => "go",
            Self::Python => "python",
            Self::Java => "java",
            Self::Php => "php",
            Self::Perl => "perl",
            Self::Bash => "bash",
            Self::Zsh => "zsh",
            Self::C => "c",
            Self::Cpp => "cpp",
            Self::CSharp => "c_sharp",
            Self::Swift => "swift",
            Self::Scala => "scala",
            Self::Lua => "lua",
        }
    }

    /// Returns file extensions associated with the language.
    pub fn extensions(&self) -> &'static [&'static str] {
        match self {
            Self::Rust => &["rs"],
            Self::JavaScript => &["js", "jsx", "mjs", "cjs"],
            Self::TypeScript => &["ts", "tsx", "mts", "cts"],
            Self::Go => &["go"],
            Self::Python => &["py"],
            Self::Java => &["java"],
            Self::Php => &["php", "phtml", "php3", "php4", "php5"],
            Self::Perl => &["pl", "pm", "t"],
            Self::Bash => &["sh", "bash"],
            Self::Zsh => &["zsh"],
            Self::C => &["c", "h"],
            Self::Cpp => &["cc", "cpp", "cxx", "hpp", "hh", "hxx"],
            Self::CSharp => &["cs"],
            Self::Swift => &["swift"],
            Self::Scala => &["scala", "sc"],
            Self::Lua => &["lua"],
        }
    }

    /// Maps a file extension to a supported language.
    pub fn from_extension(extension: &str) -> Option<Self> {
        let ext = extension.to_ascii_lowercase();

        Self::ALL.iter().copied().find(|language| {
            language
                .extensions()
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(&ext))
        })
    }

    /// Detects the language from a filesystem path.
    pub fn from_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?;
        Self::from_extension(extension)
    }

    /// The tree-hugger Cargo feature that compiles this language's grammar
    /// in (`lang-rust`, `lang-csharp`, …).
    pub fn cargo_feature(&self) -> &'static str {
        match self {
            Self::Rust => "lang-rust",
            Self::JavaScript => "lang-javascript",
            Self::TypeScript => "lang-typescript",
            Self::Go => "lang-go",
            Self::Python => "lang-python",
            Self::Java => "lang-java",
            Self::Php => "lang-php",
            Self::Perl => "lang-perl",
            Self::Bash => "lang-bash",
            Self::Zsh => "lang-zsh",
            Self::C => "lang-c",
            Self::Cpp => "lang-cpp",
            Self::CSharp => "lang-csharp",
            Self::Swift => "lang-swift",
            Self::Scala => "lang-scala",
            Self::Lua => "lang-lua",
        }
    }

    /// Whether this build carries the language's grammar. Recognition
    /// ([`Self::from_path`]) does not depend on it.
    pub fn grammar_available(&self) -> bool {
        self.tree_sitter_language().is_ok()
    }

    /// Returns the tree-sitter language definition.
    ///
    /// ## Errors
    ///
    /// [`GrammarUnavailable`] when the build omits the language's
    /// `lang-<name>` feature.
    pub fn tree_sitter_language(&self) -> Result<Language, GrammarUnavailable> {
        let grammar = match self {
            Self::Rust => grammar!("lang-rust", tree_sitter_rust::LANGUAGE),
            Self::JavaScript => grammar!("lang-javascript", tree_sitter_javascript::LANGUAGE),
            Self::TypeScript => grammar!("lang-typescript", tree_sitter_typescript::LANGUAGE_TYPESCRIPT),
            Self::Go => grammar!("lang-go", tree_sitter_go::LANGUAGE),
            Self::Python => grammar!("lang-python", tree_sitter_python::LANGUAGE),
            Self::Java => grammar!("lang-java", tree_sitter_java::LANGUAGE),
            Self::Php => grammar!("lang-php", tree_sitter_php::LANGUAGE_PHP),
            Self::Perl => grammar!("lang-perl", tree_sitter_perl::LANGUAGE),
            Self::Bash => grammar!("lang-bash", tree_sitter_bash::LANGUAGE),
            Self::Zsh => grammar!("lang-zsh", tree_sitter_zsh::LANGUAGE),
            Self::C => grammar!("lang-c", tree_sitter_c::LANGUAGE),
            Self::Cpp => grammar!("lang-cpp", tree_sitter_cpp::LANGUAGE),
            Self::CSharp => grammar!("lang-csharp", tree_sitter_c_sharp::LANGUAGE),
            Self::Swift => grammar!("lang-swift", tree_sitter_swift::LANGUAGE),
            Self::Scala => grammar!("lang-scala", tree_sitter_scala::LANGUAGE),
            Self::Lua => grammar!("lang-lua", tree_sitter_lua::LANGUAGE),
        };
        grammar.ok_or(GrammarUnavailable { language: *self })
    }

    /// Returns true for all current programming-language variants.
    ///
    /// This predicate future-proofs against markup or data grammars
    /// (e.g. CSS, HTML) that may be added later.
    pub fn is_programming_language(&self) -> bool {
        // Every supported grammar today is a programming language.
        true
    }

    /// Returns all supported languages.
    pub fn all() -> Vec<Self> {
        vec![
            Self::Rust,
            Self::JavaScript,
            Self::TypeScript,
            Self::Go,
            Self::Python,
            Self::Java,
            Self::Php,
            Self::Perl,
            Self::Bash,
            Self::Zsh,
            Self::C,
            Self::Cpp,
            Self::CSharp,
            Self::Swift,
            Self::Scala,
            Self::Lua,
        ]
    }

    /// Returns the tree-sitter language for an extension; `None` for an
    /// unrecognized extension and for a language whose grammar this build
    /// omits.
    pub fn tree_sitter_language_for_extension(extension: &str) -> Option<Language> {
        let language = Self::from_extension(extension)?;
        language
            .grammar_for_path(Path::new("file").with_extension(extension).as_path())
            .ok()
            .map(|(grammar, _)| grammar)
    }

    /// Returns the tree-sitter grammar and a stable grammar identifier for this
    /// language given a path, preferring an extension-specific grammar when the
    /// path's extension maps to this same language.
    ///
    /// This keeps grammar selection correct when a language is forced: forcing
    /// `TypeScript` on a `.tsx` file still selects the TSX grammar (id `"tsx"`)
    /// rather than the plain TypeScript grammar. When the extension maps to a
    /// different language (or is absent), the forced language's default grammar
    /// is used and the identifier is the language's query name.
    ///
    /// The identifier is unique per grammar variant across all languages.
    ///
    /// ## Errors
    ///
    /// [`GrammarUnavailable`] when the build omits the language's grammar.
    pub fn grammar_for_path(&self, path: &Path) -> Result<(Language, &'static str), GrammarUnavailable> {
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.to_ascii_lowercase());

        // TSX is the only grammar that diverges from its language's default.
        if *self == Self::TypeScript && extension.as_deref() == Some("tsx") {
            let tsx = grammar!("lang-typescript", tree_sitter_typescript::LANGUAGE_TSX);
            return tsx.map(|grammar| (grammar, "tsx")).ok_or(GrammarUnavailable { language: *self });
        }

        Ok((self.tree_sitter_language()?, self.query_name()))
    }

    /// Detects the language and tree-sitter grammar for a file; `None` for
    /// an unrecognized extension and for a language whose grammar this
    /// build omits ([`Self::from_path`] still recognizes the latter).
    pub fn detect(path: &Path) -> Option<(Self, Language)> {
        let extension = path.extension()?.to_str()?;
        let language = Self::from_extension(extension)?;
        let tree_sitter_language = Self::tree_sitter_language_for_extension(extension)?;

        Some((language, tree_sitter_language))
    }
}

/// A recognized language whose grammar this build does not carry: its
/// `lang-<name>` Cargo feature (see [`ProgrammingLanguage::cargo_feature`])
/// is off. The file is still recognized; it cannot be parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the {language} grammar is not compiled into this build (tree-hugger feature `{feature}`)", feature = language.cargo_feature())]
pub struct GrammarUnavailable {
    pub language: ProgrammingLanguage,
}

impl fmt::Display for ProgrammingLanguage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

/// Categorizes a discovered symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SymbolKind {
    Function,
    Method,
    Constructor,
    Type,
    TypeAlias,
    Class,
    Interface,
    Enum,
    EnumVariant,
    Trait,
    Module,
    Namespace,
    Variable,
    Parameter,
    Field,
    Property,
    Macro,
    Constant,
    Unknown,
}

/// Access declared or implicitly assigned to a declaration.
///
/// Mirrors the v2 `VisibilityLevel` one-to-one; its `Unknown` level is
/// represented as `None` wherever an `Option<Visibility>` is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Visibility {
    /// Public access (e.g., `public` in Java/C#/TS, `pub` in Rust)
    Public,
    /// Protected access (e.g., `protected` in Java/C#/TS)
    Protected,
    /// Private access (e.g., `private` in Java/C#/TS)
    Private,
    /// Assembly or module access (e.g., `internal` in C# and Swift)
    Internal,
    /// Package access (e.g., the Java default, Swift `package`)
    Package,
    /// Crate access (e.g., Rust `pub(crate)`)
    Crate,
    /// Visible only within the declaring file or module (e.g., Swift
    /// `fileprivate`, C `static` linkage)
    ModulePrivate,
    /// C# `protected internal`
    ProtectedInternal,
    /// C# `private protected`
    PrivateProtected,
}

impl fmt::Display for Visibility {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Public => "public",
            Self::Protected => "protected",
            Self::Private => "private",
            Self::Internal => "internal",
            Self::Package => "package",
            Self::Crate => "crate",
            Self::ModulePrivate => "module-private",
            Self::ProtectedInternal => "protected internal",
            Self::PrivateProtected => "private protected",
        };
        formatter.write_str(label)
    }
}

impl SymbolKind {
    /// Returns true for function-like symbols.
    pub fn is_function(self) -> bool {
        matches!(self, Self::Function | Self::Method | Self::Constructor)
    }

    /// Returns true for type-like symbols.
    pub fn is_type(self) -> bool {
        matches!(
            self,
            Self::Type
                | Self::TypeAlias
                | Self::Class
                | Self::Interface
                | Self::Enum
                | Self::Trait
        )
    }

    /// Returns true for class-like symbols that can have members.
    pub fn is_class(self) -> bool {
        matches!(self, Self::Class | Self::Type)
    }
}

impl fmt::Display for SymbolKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Function => "function",
            Self::Method => "method",
            Self::Constructor => "constructor",
            Self::Type => "type",
            Self::TypeAlias => "type alias",
            Self::Class => "class",
            Self::Interface => "interface",
            Self::Enum => "enum",
            Self::EnumVariant => "enum variant",
            Self::Trait => "trait",
            Self::Module => "module",
            Self::Namespace => "namespace",
            Self::Variable => "variable",
            Self::Parameter => "parameter",
            Self::Field => "field",
            Self::Property => "property",
            Self::Macro => "macro",
            Self::Constant => "constant",
            Self::Unknown => "unknown",
        };
        formatter.write_str(label)
    }
}

/// Severity levels for diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

/// A source code range with line/column and byte offsets.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeRange {
    pub start_line: usize,
    pub start_column: usize,
    pub end_line: usize,
    pub end_column: usize,
    pub start_byte: usize,
    pub end_byte: usize,
}

/// Context for displaying diagnostic source location.
///
/// Stores the line text and underline position for rendering diagnostics
/// with visual markers pointing to the problematic code.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceContext {
    /// The full line of source text containing the diagnostic.
    pub line_text: String,
    /// Zero-based column offset where the underline starts.
    pub underline_column: usize,
    /// Length of the underline (matched text).
    pub underline_length: usize,
}

/// A code block captured from a file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeBlock {
    pub range: CodeRange,
    pub snippet: Option<String>,
}

/// Information about a function or method parameter.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParameterInfo {
    /// The parameter name.
    pub name: String,
    /// The type annotation, if present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_annotation: Option<String>,
    /// The default value expression, if present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_value: Option<String>,
    /// Whether this is a variadic/rest parameter.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_variadic: bool,
}

impl ParameterInfo {
    /// Creates a new parameter with only a name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            type_annotation: None,
            default_value: None,
            is_variadic: false,
        }
    }

    /// Creates a new parameter with a name and type.
    pub fn with_type(name: impl Into<String>, type_annotation: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            type_annotation: Some(type_annotation.into()),
            default_value: None,
            is_variadic: false,
        }
    }
}

/// Signature information for functions and methods.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionSignature {
    /// The list of parameters.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<ParameterInfo>,
    /// The return type, if present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub return_type: Option<String>,
    /// Whether this is a static method or associated function; a copy of
    /// `SymbolInfo::is_static` for the same declaration.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_static: bool,
}

impl Default for FunctionSignature {
    fn default() -> Self {
        Self::new()
    }
}

impl FunctionSignature {
    /// Creates an empty function signature.
    pub fn new() -> Self {
        Self {
            parameters: Vec::new(),
            return_type: None,
            is_static: false,
        }
    }

    /// Returns true if the signature has no information.
    pub fn is_empty(&self) -> bool {
        self.parameters.is_empty() && self.return_type.is_none() && !self.is_static
    }
}

/// Information about a struct or class field.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldInfo {
    /// The field name.
    pub name: String,
    /// The type annotation, if present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_annotation: Option<String>,
    /// Documentation comment for the field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc_comment: Option<String>,
    /// Access level; `None` when unknown. Copied from the standalone
    /// `Field`/`Property`/`Constant` symbol of the same name and container
    /// when one exists, so it agrees with that symbol's `visibility`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visibility: Option<Visibility>,
    /// Member usable without an instance; copied like `visibility` from the
    /// standalone symbol's `is_static`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_static: bool,
}

impl FieldInfo {
    /// Creates a new field with only a name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            type_annotation: None,
            doc_comment: None,
            visibility: None,
            is_static: false,
        }
    }

    /// Creates a new field with a name and type.
    pub fn with_type(name: impl Into<String>, type_annotation: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            type_annotation: Some(type_annotation.into()),
            doc_comment: None,
            visibility: None,
            is_static: false,
        }
    }
}

/// Information about an enum variant.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VariantInfo {
    /// The variant name.
    pub name: String,
    /// For tuple variants, the field types.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tuple_fields: Vec<String>,
    /// For struct variants, the named fields.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub struct_fields: Vec<FieldInfo>,
    /// The explicit value as written (`2` in `B = 2`); `None` when the
    /// variant states none.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub discriminant: Option<String>,
    /// Documentation comment for the variant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc_comment: Option<String>,
}

impl VariantInfo {
    /// Creates a unit variant (no payload).
    pub fn unit(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            tuple_fields: Vec::new(),
            struct_fields: Vec::new(),
            discriminant: None,
            doc_comment: None,
        }
    }

    /// Creates a tuple variant with field types.
    pub fn tuple(name: impl Into<String>, fields: Vec<String>) -> Self {
        Self {
            name: name.into(),
            tuple_fields: fields,
            struct_fields: Vec::new(),
            discriminant: None,
            doc_comment: None,
        }
    }

    /// Creates a struct variant with named fields.
    pub fn with_fields(name: impl Into<String>, fields: Vec<FieldInfo>) -> Self {
        Self {
            name: name.into(),
            tuple_fields: Vec::new(),
            struct_fields: fields,
            discriminant: None,
            doc_comment: None,
        }
    }
}

/// Metadata for type definitions (structs, enums, interfaces, etc.).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypeMetadata {
    /// For structs/classes: the list of fields.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldInfo>,
    /// For enums: the list of variants.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<VariantInfo>,
    /// Generic type parameters (e.g., T, U in Container<T, U>).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub type_parameters: Vec<String>,
}

impl Default for TypeMetadata {
    fn default() -> Self {
        Self::new()
    }
}

impl TypeMetadata {
    /// Creates empty type metadata.
    pub fn new() -> Self {
        Self {
            fields: Vec::new(),
            variants: Vec::new(),
            type_parameters: Vec::new(),
        }
    }

    /// Returns true if the metadata has no information.
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.variants.is_empty() && self.type_parameters.is_empty()
    }
}

/// A symbol extracted from a file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolInfo {
    pub name: String,
    pub kind: SymbolKind,
    /// Item, member or local, decided by the nearest semantic declaration.
    pub scope: SymbolScope,
    /// The in-file qualified name ([`IdentityFacet::qualified_name`](super::IdentityFacet::qualified_name));
    /// the v2 adapter reads an empty one as `name`.
    pub qualified_name: String,
    /// [`IdentityFacet::is_namespace_rooted`](super::IdentityFacet::is_namespace_rooted).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_namespace_rooted: bool,
    pub range: CodeRange,
    pub language: ProgrammingLanguage,
    pub file: PathBuf,
    /// Immediate containing symbol/entity, when available (e.g., class, trait, impl).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container_name: Option<String>,
    /// Kind of the containing symbol/entity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container_kind: Option<SymbolKind>,
    /// Documentation comment associated with the symbol.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc_comment: Option<String>,
    /// Access declared or implicitly assigned to this declaration; `None`
    /// when the level is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<Visibility>,
    /// Member usable without an instance (static method/field, Python
    /// `@classmethod`, Swift `class` member). Never set for storage or
    /// linkage `static`, which is `is_static_storage`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_static: bool,
    /// Storage or linkage `static` (Rust `static` items, C/C++ file-scope and
    /// function-local `static`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_static_storage: bool,
    /// Declared `async` (Rust, JavaScript, TypeScript, Python, C#, Swift).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_async: bool,
    /// Function/method signature information.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<FunctionSignature>,
    /// Type metadata (fields, variants, etc.) for type-like symbols.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_metadata: Option<TypeMetadata>,
}

/// An imported symbol reference.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportSymbol {
    /// The local name used in the file (the name you write when referencing the import).
    pub name: String,
    /// The original name from the source module (before aliasing).
    /// If not aliased, this is the same as `name`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_name: Option<String>,
    /// The alias if the import was renamed (e.g., `foo as bar` has alias `bar`).
    /// Only present when an explicit alias was used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
    pub range: CodeRange,
    /// The range of the full import statement (used for grouping).
    #[serde(skip)]
    pub statement_range: Option<CodeRange>,
    pub language: ProgrammingLanguage,
    pub file: PathBuf,
    /// The source module path (e.g., `"fs"`, `"typing"`, `"std::io"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Whether a `syntax` or `declared` re-export entry forwards this import
    /// (e.g. Rust `pub use`), making it part of the public API rather than a
    /// local-only import. Re-exports are "used" by being exported, so the
    /// `unused-import` rule must not flag them. Decided from the file's
    /// re-export report, never from the import's name.
    #[serde(skip)]
    pub is_reexport: bool,
}

/// A reference to a symbol (identifier usage).
///
/// Represents a usage of an identifier in the code, distinct from its definition.
/// Used for semantic analysis to track which symbols are actually used.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReferencedSymbol {
    /// The name of the referenced identifier.
    pub name: String,
    /// The location of this reference in the source.
    pub range: CodeRange,
    /// The programming language of the file.
    pub language: ProgrammingLanguage,
    /// The file containing this reference.
    pub file: PathBuf,
    /// Whether this is a qualified reference (e.g., `foo.bar`, `module::symbol`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_qualified: bool,
    /// The qualifier prefix for qualified references (e.g., `foo` in `foo.bar`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qualifier: Option<String>,
}

/// A lint diagnostic captured from the source file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LintDiagnostic {
    pub message: String,
    pub range: CodeRange,
    pub severity: DiagnosticSeverity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// Source context for displaying the diagnostic with visual markers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<SourceContext>,
    /// Diagnostic metadata for policy and display.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<DiagnosticMetadata>,
}

/// A syntax diagnostic derived from parse errors.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntaxDiagnostic {
    pub message: String,
    pub range: CodeRange,
    pub severity: DiagnosticSeverity,
    /// Source context for displaying the diagnostic with visual markers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<SourceContext>,
    /// Diagnostic metadata for policy and display.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<DiagnosticMetadata>,
}

/// Categorizes the source of a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiagnosticKind {
    /// Pattern-based lint rules (e.g., unwrap-call, debugger-statement).
    Lint,
    /// Semantic analysis rules (e.g., undefined-symbol, unused-import).
    Semantic,
    /// Syntax errors from tree-sitter parsing.
    Syntax,
}

impl fmt::Display for DiagnosticKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Lint => "lint",
            Self::Semantic => "semantic",
            Self::Syntax => "syntax",
        };
        formatter.write_str(label)
    }
}

/// A unified diagnostic combining lint, semantic, and syntax issues.
///
/// Provides a single type for all diagnostic output, with a `kind` field
/// to distinguish the source. Use `TreeFile::diagnostics()` to retrieve
/// all diagnostics in this unified format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    /// The category of this diagnostic.
    pub kind: DiagnosticKind,
    /// A human-readable description of the issue.
    pub message: String,
    /// The source location of the diagnostic.
    pub range: CodeRange,
    /// The severity level (Info, Warning, Error).
    pub severity: DiagnosticSeverity,
    /// The rule identifier (only present for Lint diagnostics).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// Source context for displaying the diagnostic with visual markers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<SourceContext>,
    /// Diagnostic metadata for policy and display.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<DiagnosticMetadata>,
}

impl Diagnostic {
    /// Creates a diagnostic from a lint diagnostic.
    ///
    /// Semantic rules (undefined-symbol, unused-symbol, unused-import, dead-code,
    /// undefined-module) are categorized as `DiagnosticKind::Semantic`, while
    /// pattern-based rules use `DiagnosticKind::Lint`.
    pub fn from_lint(lint: LintDiagnostic) -> Self {
        let kind = match lint.rule.as_deref() {
            Some("undefined-symbol")
            | Some("unused-symbol")
            | Some("unused-import")
            | Some("dead-code")
            | Some("undefined-module") => DiagnosticKind::Semantic,
            _ => DiagnosticKind::Lint,
        };

        Self {
            kind,
            message: lint.message,
            range: lint.range,
            severity: lint.severity,
            rule: lint.rule,
            context: lint.context,
            metadata: lint.metadata,
        }
    }

    /// Creates a diagnostic from a syntax diagnostic.
    pub fn from_syntax(syntax: SyntaxDiagnostic) -> Self {
        Self {
            kind: DiagnosticKind::Syntax,
            message: syntax.message,
            range: syntax.range,
            severity: syntax.severity,
            rule: None,
            context: syntax.context,
            metadata: syntax.metadata,
        }
    }
}

/// JSON-serializable summary for a single file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileSummary {
    pub file: PathBuf,
    pub language: ProgrammingLanguage,
    pub hash: String,
    pub symbols: Vec<SymbolInfo>,
    pub imports: Vec<ImportSymbol>,
    pub exports: Vec<SymbolInfo>,
    pub locals: Vec<SymbolInfo>,
    pub lint: Vec<LintDiagnostic>,
    pub syntax: Vec<SyntaxDiagnostic>,
}

/// JSON-serializable summary for a package run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageSummary {
    pub root_dir: PathBuf,
    pub language: ProgrammingLanguage,
    pub files: Vec<FileSummary>,
}
