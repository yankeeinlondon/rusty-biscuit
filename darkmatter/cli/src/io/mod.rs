//! Shared file-input helpers used by every subcommand.

use crate::request::MdRequest;
use biscuit_file::{FileReference, FileReferenceError, FileResolutionContext, ResolutionFailure};
use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::status::StatusState;
use biscuit_terminal::components::status_block::StatusBlock;
use biscuit_terminal::errors::{BlockError, ErrorHeader, StatusBlockExt};
use color_eyre::eyre::{Context, Report, Result, eyre};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::expression::{Diagnostic, ReferenceDetails, Severity};
use darkmatter::markdown::compose::report_diagnostics::INPUT_READ_CODE;
use darkmatter::markdown::errors::{resolution_failure_name, resolution_failure_row};
use std::io::{self, IsTerminal, Read};
use std::path::{Path, PathBuf};

/// Loads markdown from a file path or stdin.
///
/// A path opens through [`open_argument`], so `@`, `&`, `^`, `~`, and
/// `{{VAR}}` arguments work and malformed reference syntax is refused. `-` (or
/// no path with piped input) reads stdin and builds no context.
pub fn load_markdown(path: Option<&PathBuf>, request: &MdRequest) -> Result<Markdown> {
    Ok(load_document(path, request)?.0)
}

/// [`load_markdown`], also returning the file the argument resolved to
/// (`None` for stdin).
pub fn load_document(
    path: Option<&PathBuf>,
    request: &MdRequest,
) -> Result<(Markdown, Option<PathBuf>)> {
    let (markdown, opened) = load_opened_document(path, request)?;
    Ok((markdown, opened.map(OpenedArgument::into_path)))
}

/// [`load_document`], keeping the opened argument (`None` for stdin), whose
/// opening spelling derives the document's own context.
pub fn load_opened_document(
    path: Option<&PathBuf>,
    request: &MdRequest,
) -> Result<(Markdown, Option<OpenedArgument>)> {
    if let Some(p) = path {
        if p.to_str() == Some("-") {
            // Explicit stdin marker
            Ok((read_from_stdin()?, None))
        } else {
            let opened = open_argument(p, request)?;
            let markdown = Markdown::try_from(opened.path())
                .wrap_err_with(|| format!("Failed to read file: {:?}", opened.path()))?;
            Ok((markdown, Some(opened)))
        }
    } else {
        // No path provided - check if stdin has data
        if io::stdin().is_terminal() {
            // Interactive terminal - no input available
            Err(eyre!("No input file provided. Use `md --help` for usage."))
        } else {
            // Piped input available
            Ok((read_from_stdin()?, None))
        }
    }
}

/// Reads an already-resolved Markdown file while retaining its exact UTF-8
/// source.
///
/// For commands that must write back without losing authored formatting. The
/// returned [`Markdown`] is parsed from the same text returned to the caller.
pub fn read_markdown_text(resolved: &Path) -> Result<(String, Markdown)> {
    let source = std::fs::read_to_string(resolved)
        .wrap_err_with(|| format!("Failed to read file: {:?}", resolved))
        .map_err(|error| DocumentInputFailure::wrap(error, Some(resolved)))?;
    let captured = simplified_schema::resolve::buffers::ReadSource {
        bytes: source.as_bytes().into(), modified: None,
    };
    let markdown = Markdown::from_read_source(resolved, &captured)
        .wrap_err_with(|| format!("Failed to read file: {:?}", resolved))?;
    Ok((source, markdown))
}

/// A read or parse failure from an authored input. The wrapper admits it to
/// terminal finding delivery while preserving the error chain and the
/// message the data output projects, including any later caller context.
#[derive(Debug)]
pub(crate) struct DocumentInputFailure {
    error: Report,
    /// The file that was read; `None` is standard input.
    path: Option<PathBuf>,
    diagnostics: std::sync::OnceLock<Vec<darkmatter::findings::Diagnostic>>,
}

impl DocumentInputFailure {
    pub(crate) fn wrap(error: Report, path: Option<&Path>) -> Report {
        Self { error, path: path.map(Path::to_path_buf), diagnostics: std::sync::OnceLock::new() }.into()
    }

    pub(crate) fn diagnostics(&self, message: &str) -> Vec<darkmatter::findings::Diagnostic> {
        self.diagnostics.get_or_init(|| {
            let mut records = darkmatter::markdown::compose::report_diagnostics::error_diagnostics(self.error.as_ref());
            if let Some(io) = self.error.chain().find_map(|cause| cause.downcast_ref::<std::io::Error>()) {
                for record in &mut records {
                    if record.event.occurrence().is_none() {
                        record.message = message.to_owned();
                        let mut detail = serde_json::json!({
                            "reason": "document_input_read", "operation": "read",
                            "io_kind": darkmatter::user_events::execution::io_kind_token(io.kind()), "os_error": io.to_string(),
                        });
                        match &self.path {
                            Some(path) => detail["path"] = biscuit_file::to_forward_slash_string(path).into(),
                            None => detail["stream"] = "stdin".into(),
                        }
                        darkmatter::user_events::document::attach(record, "system/file/not-readable", detail, true);
                    }
                }
            }
            records
        }).clone()
    }
}

impl std::fmt::Display for DocumentInputFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.error, f)
    }
}

impl std::error::Error for DocumentInputFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.error.as_ref())
    }
}

/// A source-file argument opened through the reference grammar: the
/// reference as the caller spelled it and the file it resolved to.
#[derive(Debug, Clone)]
pub struct OpenedArgument {
    reference: FileReference,
    path: PathBuf,
}

impl OpenedArgument {
    /// The argument as parsed, the opening spelling a document context
    /// derives from (a quoted `~/…` or `{{VAR}}/…` supplies its tree root).
    pub fn reference(&self) -> &FileReference {
        &self.reference
    }

    /// The file the argument resolved to.
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn into_path(self) -> PathBuf {
        self.path
    }

    /// The context the opened document resolves its own references against
    /// ([`MdRequest::document_context`] with this opening spelling).
    ///
    /// ## Errors
    ///
    /// Returns the context builder's error.
    pub fn document_context(&self, request: &MdRequest) -> Result<FileResolutionContext> {
        request.document_context(Some(&self.reference), &self.path)
    }
}

/// Opens a source-file argument: every `md` reader of a file the caller names
/// goes through here (or [`resolve_file_path`] for a context of its own).
///
/// The argument is parsed before any context is built or any file is
/// touched, so malformed reserved syntax (a bare `@`, `&`, or `^`, or the
/// removed `!` sigil) is refused as `InvalidReference` even when a file of
/// that literal name exists; spell such a file `./@`.
///
/// ## Errors
///
/// A [`DocumentArgumentError`] carrying the failure class when the argument
/// is not valid reference syntax, fails to resolve, or matches no file; the
/// launch context builder's error when it cannot be built.
pub fn open_argument(raw_path: &Path, request: &MdRequest) -> Result<OpenedArgument> {
    let reference = parse_argument(raw_path)?;
    let path = resolve_reference(raw_path, &reference, request.launch_context()?)?;
    Ok(OpenedArgument { reference, path })
}

/// Parses a file argument with the shared reference grammar.
///
/// ## Errors
///
/// A [`DocumentArgumentError`] of class `InvalidReference` for text that is
/// not a file reference, or an argument that is not valid Unicode.
pub fn parse_argument(raw_path: &Path) -> Result<FileReference> {
    // A lossy spelling would name another file; an unrepresentable argument
    // is refused instead.
    let Some(raw) = raw_path.to_str() else {
        let written = raw_path.to_string_lossy().into_owned();
        let source = FileReferenceError::InvalidSyntax(format!("`{written}` is not valid Unicode"));
        return Err(DocumentArgumentError::new(written, source).into());
    };
    FileReference::new(raw).map_err(|source| DocumentArgumentError::new(raw.to_string(), source).into())
}

/// Resolves a file argument through biscuit-file's `FileReference` system in
/// `context`.
///
/// `@`, `&`, `^`, `~`, `{{VAR}}`, and relative forms resolve exactly as they
/// would in a document opened at the context's directory, so a relative
/// argument may not climb out of the launch repository (`InvalidReference`);
/// an absolute path may name any file. There is no plain-path fallback: text
/// that is not valid reference syntax is `InvalidReference`.
///
/// ## Errors
///
/// Returns a [`DocumentArgumentError`] carrying the failure class when the
/// argument does not parse, fails to resolve, or matches no file.
pub fn resolve_file_path(raw_path: &Path, context: &FileResolutionContext) -> Result<PathBuf> {
    let reference = parse_argument(raw_path)?;
    resolve_reference(raw_path, &reference, context)
}

fn resolve_reference(
    raw_path: &Path,
    reference: &FileReference,
    context: &FileResolutionContext,
) -> Result<PathBuf> {
    let argument = || raw_path.to_string_lossy().into_owned();
    match reference.resolve_in_context(context) {
        Ok(Some(path)) => Ok(path),
        Ok(None) => Err(DocumentArgumentError::no_match(argument()).into()),
        Err(source) => Err(DocumentArgumentError::new(argument(), source).into()),
    }
}

/// A file argument that did not resolve to a file.
///
/// Rendered as an error block whose `failure` row names the
/// [`ResolutionFailure`] class (see `darkmatter/docs/errors/file-reference-failures.md`).
#[derive(Debug)]
pub struct DocumentArgumentError {
    argument: String,
    failure: ResolutionFailure,
    source: Option<FileReferenceError>,
    /// The style setter the argument was probably meant to be.
    setter_hint: Option<String>,
    event: darkmatter::user_events::catalog::EventAttachment,
}

impl std::fmt::Display for DocumentArgumentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = format!("Failed to load file: {:?}", self.argument);
        f.write_str(&darkmatter::markdown::errors::with_glob_hint(message, self.failure, &self.argument))?;
        match &self.setter_hint {
            Some(setter) => write!(f, "; to set a style, write `{setter}`"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for DocumentArgumentError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source.as_ref().map(|source| source as &(dyn std::error::Error + 'static))
    }
}

impl DocumentArgumentError {
    /// The error for `argument`, classed by `source`.
    pub fn new(argument: String, source: FileReferenceError) -> Self {
        Self { argument, failure: source.resolution_failure(), source: Some(source), setter_hint: None, event: Default::default() }
    }

    /// This error with `setter` suggested: the argument looks like a
    /// misspelled style setter (`stlye.ul.x=4`).
    #[must_use]
    pub fn with_setter_hint(mut self, setter: String) -> Self {
        self.setter_hint = Some(setter);
        self
    }

    /// A reference that resolved without error but matched no file.
    pub fn no_match(argument: String) -> Self {
        Self { argument, failure: ResolutionFailure::NoMatch, source: None, setter_hint: None, event: Default::default() }
    }

    /// Preserve the resolver verdict when the argument supplies a schema.
    /// Only a no-match verdict has no underlying resolver error.
    pub(crate) fn into_schema_error(self) -> simplified_schema::SchemaError {
        match self.source {
            Some(source) => simplified_schema::SchemaError::Unresolved { reference: self.argument, source: Box::new(source), site: None },
            None => simplified_schema::SchemaError::NoMatch { reference: self.argument, bare_name: false, site: None },
        }
    }

    /// The failure class.
    pub fn resolution_failure(&self) -> ResolutionFailure {
        self.failure
    }

    /// The record a data output reports: the argument as written, with its class.
    pub fn diagnostic(&self) -> Diagnostic {
        let mut diagnostic = crate::output::output_diagnostic(INPUT_READ_CODE, Severity::Error, &self.to_string());
        diagnostic.reference_details = Some(ReferenceDetails {
            reference: Some(self.argument.clone()),
            failure: Some(resolution_failure_name(self.failure).to_string()),
            ..ReferenceDetails::default()
        });
        let code = match self.failure {
            ResolutionFailure::NoMatch => "parameters/missing-file",
            ResolutionFailure::Io => "system/file/not-readable",
            ResolutionFailure::InvalidReference | ResolutionFailure::MissingContext | ResolutionFailure::UnsupportedRemote => "parameters/malformed-path",
        };
        self.event.get_or_init(|| {
            let mut detail = serde_json::json!({
                "reason": "document_argument", "reference": self.argument,
                "failure": resolution_failure_name(self.failure), "via": "caller",
            });
            // The resolver's refusal as its variant token and the name it
            // proves, with the operating system's own words quoted.
            match &self.source {
                Some(FileReferenceError::MissingEnvironmentVariable { name }) if code != "system/file/not-readable" => {
                    detail["resolver"] = "missing_environment_variable".into();
                    detail["variable"] = name.clone().into();
                }
                Some(FileReferenceError::Io { source, .. } | FileReferenceError::CurrentDirectory(source)) if code == "system/file/not-readable" => {
                    detail["os_error"] = source.to_string().into();
                }
                _ => {}
            }
            // An unreadable file's template words no spelling advice.
            if code == "system/file/not-readable" {
            } else if let Some(setter) = &self.setter_hint {
                detail["setter"] = setter.clone().into();
            } else if self.failure.glob_hint(&self.argument).is_some() {
                detail["literal_glob"] = true.into();
            }
            darkmatter::user_events::document::attach(&mut diagnostic, code, detail, true);
            diagnostic.event.occurrence().expect("argument failure captured").clone()
        });
        diagnostic.event = self.event.clone();
        diagnostic
    }

    /// [`Self::diagnostic`] as a terminal entry shows it: the failure class
    /// as a display note. Only a terminal sees it; a data output reports
    /// [`Self::diagnostic`].
    pub fn entry(&self) -> Diagnostic {
        let mut entry = self.diagnostic();
        // The class is a note here, so it is not also a resolver row.
        entry.reference_details = None;
        entry = entry.with_display_note(format!("failure: {}", resolution_failure_name(self.failure)));
        darkmatter::user_events::document::refresh(&mut entry);
        entry
    }

    fn hint(&self) -> String {
        if let Some(setter) = &self.setter_hint {
            format!("To set a style, write the setter `{setter}`.")
        } else if let Some(glob_hint) = self.failure.glob_hint(&self.argument) {
            glob_hint.to_string()
        } else if self.failure == ResolutionFailure::InvalidReference {
            "A relative path stays inside the repository; a file whose name starts with `@`, `&`, `^`, or `!` is spelled with `./` (`./@`).".to_string()
        } else {
            "Check the path, or the sigil: `@` magic, `&` repository root, `^` repository-scoped.".to_string()
        }
    }
}

impl BlockError for DocumentArgumentError {
    fn status_block(&self, _term: &biscuit_terminal::terminal::Terminal) -> StatusBlock {
        let mut body = vec![Prose::new(format!(
            "The argument <cyan>{}</cyan> did not resolve to a file.",
            Prose::escape_text(&self.argument)
        ))];
        if let Some(source) = &self.source {
            body.push(Prose::new(Prose::escape_text_outside_code_spans(&source.to_string())));
        }
        body.push(resolution_failure_row(self.failure));
        StatusBlock::new(StatusState::Error)
            .error_header(ErrorHeader::new("FileReferenceError", "file argument not resolved"))
            .body(body)
            .hint(self.hint())
    }
}

/// An opened document that a route can only inspect inside a repository
/// (`md schema triggers`) lies in none. Its class is `MissingContext`.
#[derive(Debug)]
pub struct DocumentOutsideRepository {
    pub document: PathBuf,
}

impl std::fmt::Display for DocumentOutsideRepository {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "no repository boundary found for `{}`", self.document.display())
    }
}

impl std::error::Error for DocumentOutsideRepository {}

impl BlockError for DocumentOutsideRepository {
    fn status_block(&self, _term: &biscuit_terminal::terminal::Terminal) -> StatusBlock {
        StatusBlock::new(StatusState::Error)
            .error_header(ErrorHeader::new("FileReferenceError", "document outside every repository"))
            .body(vec![
                Prose::new(format!(
                    "No repository contains <cyan>{}</cyan>.",
                    Prose::escape_text(&self.document.display().to_string())
                )),
                resolution_failure_row(ResolutionFailure::MissingContext),
            ])
            .hint("Trigger schemas are discovered within a repository.")
    }
}

/// Views `err` as one of the CLI's own [`BlockError`] types.
pub fn as_block_error<'a>(
    err: &'a (dyn std::error::Error + 'static),
) -> Option<&'a (dyn BlockError + 'static)> {
    err.downcast_ref::<DocumentArgumentError>()
        .map(|error| error as &(dyn BlockError + 'static))
        .or_else(|| {
            err.downcast_ref::<DocumentOutsideRepository>()
                .map(|error| error as &(dyn BlockError + 'static))
        })
        .or_else(|| {
            err.downcast_ref::<crate::collection_failure::CollectionFailure>()
                .map(|error| error as &(dyn BlockError + 'static))
        })
}

/// Reads an invocation's document text from its accepted stdin input.
pub(crate) fn read_stdin_text() -> Result<String> {
    let mut buffer = String::new();
    io::stdin()
        .read_to_string(&mut buffer)
        .wrap_err("Failed to read from stdin")
        .map_err(|error| DocumentInputFailure::wrap(error, None))?;
    Ok(buffer)
}

fn read_from_stdin() -> Result<Markdown> {
    Markdown::try_from_content(read_stdin_text()?).map_err(Into::into)
}

#[cfg(test)]
mod tests;
