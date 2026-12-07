//! `md init`: create or complete the user configuration file and, with
//! `--repo`, the repository's.
//!
//! The work is [`darkmatter::config::init`]'s; this leaf picks the scopes,
//! checks the repository before anything is written, and reports each file
//! and what happened to it. User guide: `darkmatter/docs/cli/init.md`.

use crate::args::Cli;
use crate::output::command::{CommandRun, Completed, DataShape};
use crate::output::output_diagnostic;
use crate::output::report::ClassifiedFailure;
use crate::request::MdRequest;
use biscuit_terminal::components::list::UnorderedList;
use biscuit_terminal::components::prose::{LineBreaks, Prose};
use biscuit_terminal::components::renderable::TerminalRenderable as _;
use biscuit_terminal::output::{OutputTarget, WidthRequest};
use biscuit_terminal::terminal::Terminal;
use color_eyre::eyre::{Report, Result};
use darkmatter::config::init::{InitError, InitOptions, InitReport, init};
use darkmatter::config::schema::ConfigScope;
use darkmatter::markdown::compose::expression::{DiagnosticSource, Severity};
use darkmatter::markdown::compose::report_diagnostics::config_error_diagnostics;
use darkmatter::markdown::output::command::{CommandValue, prose_document};
use serde::Serialize;

/// `md init`'s data value.
#[derive(Debug, Clone, Serialize)]
struct InitValue {
    files: Vec<FileRow>,
    notices: Vec<NoticeRow>,
}

#[derive(Debug, Clone, Serialize)]
struct FileRow {
    path: String,
    scope: &'static str,
    action: &'static str,
}

#[derive(Debug, Clone, Serialize)]
struct NoticeRow {
    file: String,
    message: String,
}

/// Runs `md init`.
///
/// ## Errors
///
/// A usage error from `--width`; [`crate::output::report::ReportedExit`]
/// when the run failed or its result cannot be written; for a formatted
/// output, the setup error itself, for `main` to report.
pub(crate) fn run_init(repo: bool, inline: bool, output: OutputTarget, cli: &Cli, request: &MdRequest) -> Result<()> {
    let run = CommandRun::begin(
        output,
        cli.width,
        WidthRequest::Auto,
        cli.verbose,
        DataShape::typed(InitValue { files: Vec::new(), notices: Vec::new() }),
    )?;
    let result = initialize(repo, inline, request).map(|report| {
        let value = value_of(&report);
        let markdown = report_markdown(&value);
        let terminal_value = value.clone();
        Completed::success(
            CommandValue::new(value, prose_document(&markdown))
                .with_terminal(move |options| report_terminal(&terminal_value, &Terminal::from_output_options(options))),
        )
    });
    run.finish(result)
}

fn initialize(repo: bool, inline: bool, request: &MdRequest) -> Result<InitReport> {
    let options = InitOptions { inline };
    // The launch context names the repository, if any; `init` checks every
    // scope before it reads or writes a file, and the user scope reads only
    // the home.
    let context = request.launch_context()?;
    let scopes: &[ConfigScope] =
        if repo { &[ConfigScope::User, ConfigScope::Repository] } else { &[ConfigScope::User] };
    let outcome = init(context, scopes, options);
    outcome.map_err(failure)
}

/// The setup error with its records: the configuration's own located ones
/// for an invalid file, otherwise one `dm.config.not_saved` record.
fn failure(error: InitError) -> Report {
    let diagnostics = match &error {
        InitError::Invalid(config) => config_error_diagnostics(config),
        other => {
            let mut record = output_diagnostic(other.code(), Severity::Error, &other.to_string());
            let file = match other {
                InitError::Read { path, .. } => Some(path.clone()),
                _ => None,
            };
            record.source = file.map(|file| DiagnosticSource::file_only(Some(file)));
            let (code, detail) = match other {
                InitError::Read { path, source } => ("system/file/not-readable", serde_json::json!({
                    "reason": "config_init_read", "operation": "read", "path": biscuit_file::to_forward_slash_string(path),
                    "io_kind": darkmatter::user_events::execution::io_kind_token(source.kind()), "os_error": source.to_string(),
                })),
                InitError::Write(write) => ("system/file/not-writable", write_facts(write)),
                InitError::NoHome => ("config/invalid-value", serde_json::json!({"reason": "no_home_directory"})),
                InitError::NotARepository { .. } => ("config/invalid-value", serde_json::json!({"reason": "not_in_repository"})),
                // An invalid file reports its own problems above; a setup
                // refusal added without a classification here is a defect.
                _ => ("internal/bug", serde_json::json!({"invariant": "init_refusal_unclassified", "operation": "config_init"})),
            };
            darkmatter::user_events::document::attach(&mut record, code, detail, true);
            vec![record]
        }
    };
    ClassifiedFailure::located(Report::new(error), diagnostics)
}

/// Why the configuration writer saved nothing, as `write_failure`, with the
/// file it concerns and, for an I/O failure, the operating system's message.
fn write_facts(error: &darkmatter::config::write::ConfigWriteError) -> serde_json::Value {
    use darkmatter::config::write::ConfigWriteError;
    let mut detail = serde_json::json!({"reason": "config_write", "operation": "write", "write_failure": error.token()});
    let path = match error {
        ConfigWriteError::PathResolution { path, .. } | ConfigWriteError::Changed { path } | ConfigWriteError::UnsupportedEdit { path, .. }
        | ConfigWriteError::ValidationFailed { path, .. } | ConfigWriteError::Layout { path, .. }
        | ConfigWriteError::ConflictingChanges { path } => Some(path),
        ConfigWriteError::Io { path, source } | ConfigWriteError::ReplacementFailed { path, source, .. } => {
            detail["io_kind"] = darkmatter::user_events::execution::io_kind_token(source.kind()).into();
            detail["os_error"] = source.to_string().into();
            Some(path)
        }
        _ => None,
    };
    if let Some(path) = path { detail["path"] = biscuit_file::to_forward_slash_string(path).into(); }
    detail
}

fn value_of(report: &InitReport) -> InitValue {
    InitValue {
        files: report
            .files
            .iter()
            .map(|file| FileRow {
                path: file.path.display().to_string(),
                scope: match file.scope {
                    ConfigScope::User => "user",
                    ConfigScope::Repository => "repository",
                },
                action: file.action.as_str(),
            })
            .collect(),
        notices: report
            .notices
            .iter()
            .map(|notice| NoticeRow { file: notice.file.display().to_string(), message: notice.message.clone() })
            .collect(),
    }
}

fn status_line(file: &FileRow) -> String {
    let verb = match file.action {
        "created" => "Created",
        "updated" => "Updated",
        _ => "Unchanged",
    };
    format!("{verb} `{}` ({} configuration)", file.path, file.scope)
}

fn report_markdown(value: &InitValue) -> String {
    let mut out = String::new();
    for file in &value.files {
        out.push_str(&format!("- {}\n", status_line(file)));
    }
    for notice in &value.notices {
        out.push_str(&format!("\nNote: `{}`: {}\n", notice.file, notice.message));
    }
    out
}

fn report_terminal(value: &InitValue, terminal: &Terminal) -> String {
    let mut list = UnorderedList::empty();
    for file in &value.files {
        list.add(Prose::new(Prose::escape_text_outside_code_spans(&status_line(file))).with_line_breaks(LineBreaks::Hard));
    }
    let mut out = list.render(terminal).trim_end().to_string();
    for notice in &value.notices {
        let text = format!("<b>Note:</b> {}: {}", Prose::escape_text(&notice.file), Prose::escape_text(&notice.message));
        out.push_str("\n\n");
        out.push_str(&Prose::new(text).render(terminal));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_markdown_names_each_file_its_scope_and_what_happened() {
        let value = InitValue {
            files: vec![
                FileRow { path: "/h/.darkmatter.yaml".into(), scope: "user", action: "created" },
                FileRow { path: "/r/.darkmatter.yaml".into(), scope: "repository", action: "unchanged" },
            ],
            notices: vec![NoticeRow { file: "/h/.darkmatter.yaml".into(), message: "defaults used".into() }],
        };
        let markdown = report_markdown(&value);
        assert!(markdown.contains("- Created `/h/.darkmatter.yaml` (user configuration)"), "{markdown}");
        assert!(markdown.contains("- Unchanged `/r/.darkmatter.yaml` (repository configuration)"), "{markdown}");
        assert!(markdown.contains("Note: `/h/.darkmatter.yaml`: defaults used"), "{markdown}");
    }

    /// A missing configuration location is named by token, and the shipped
    /// template renders it without falling back.
    #[test]
    fn an_unavailable_location_is_a_typed_config_verdict() {
        let cases = [
            (InitError::NoHome, "no_home_directory"),
            (InitError::NotARepository { dir: std::path::PathBuf::from("/tmp/elsewhere") }, "not_in_repository"),
        ];
        for (error, reason) in cases {
            let records = crate::output::report::failure_diagnostics(&failure(error));
            let occurrence = records[0].event.occurrence().expect("a classified setup refusal");
            assert_eq!(occurrence.facts().classification.as_str(), "config/invalid-value");
            assert_eq!(occurrence.facts().detail()["reason"], reason);
            darkmatter::user_events::producer_contracts::check_occurrence("darkmatter.init_failure", occurrence)
                .unwrap_or_else(|mismatch| panic!("{mismatch}"));
            let event = occurrence.finished();
            assert_ne!(event.title(), "config/invalid-value");
            assert_ne!(event.message(), "The message for this event could not be prepared.", "{:#?}", event.facts());
        }
    }

    /// A setup read or write that failed sends the file, the writer's
    /// verdict token, and the operating system's message.
    #[test]
    fn setup_io_failures_send_typed_file_facts() {
        use darkmatter::config::write::ConfigWriteError;
        let denied = || std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied by fixture");
        let path = std::path::PathBuf::from("home/.darkmatter.yaml");
        let cases = [
            (InitError::Read { path: path.clone(), source: denied() }, "system/file/not-readable", "config_init_read", None),
            (InitError::Write(ConfigWriteError::Io { path: path.clone(), source: denied() }), "system/file/not-writable", "config_write", Some("io")),
            (InitError::Write(ConfigWriteError::Changed { path: path.clone() }), "system/file/not-writable", "config_write", Some("changed")),
        ];
        for (error, code, reason, write_failure) in cases {
            let native = error.to_string();
            let records = crate::output::report::failure_diagnostics(&failure(error));
            let occurrence = records[0].event.occurrence().expect("a classified setup failure");
            assert_eq!(occurrence.facts().classification.as_str(), code);
            darkmatter::user_events::producer_contracts::check_occurrence("darkmatter_cli.system_inputs", occurrence)
                .unwrap_or_else(|mismatch| panic!("{mismatch}"));
            let detail = occurrence.facts().detail();
            assert_eq!((detail["reason"].as_str(), detail["path"].as_str()), (Some(reason), Some("home/.darkmatter.yaml")), "{detail:#}");
            assert_eq!(detail.get("write_failure").and_then(serde_json::Value::as_str), write_failure, "{detail:#}");
            assert_eq!(detail.get("os_error").is_some(), write_failure != Some("changed"), "{detail:#}");
            let event = occurrence.finished();
            assert_ne!(event.title(), code);
            assert_ne!(event.message(), "The message for this event could not be prepared.", "{:#?}", event.facts());
            assert!(!event.message().contains(&native), "the native message is quoted: {}", event.message());
        }
    }
}
