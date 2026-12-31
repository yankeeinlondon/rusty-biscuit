//! What the CLI writes: the stdout document, the `--plan-out` file, and
//! stderr diagnostics.

use std::io::Write;
use std::path::Path;

use ci_planner::PlanError;
use ci_planner::doc::{Json, compact};
use evidence_client::plan_contract::canonical_plan;

/// Prints `document` as `print(json.dumps(document, separators=(",", ":")))`
/// does: compact, members in insertion order, one trailing newline.
pub fn print_document(document: &Json) -> Result<(), PlanError> {
    let mut text = compact(document);
    text.push('\n');
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
        .map_err(|error| PlanError::runtime(format!("could not write stdout: {error}")))
}

/// Prints `text` and one trailing newline.
pub fn print_line(text: &str) -> Result<(), PlanError> {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.write_all(b"\n"))
        .and_then(|()| stdout.flush())
        .map_err(|error| PlanError::runtime(format!("could not write stdout: {error}")))
}

/// Writes `plan`'s canonical text (no trailing newline) to `path` by
/// same-directory atomic replacement: a reader sees the old file or the new
/// one, never a partial plan, and a failed write leaves the target as it was.
pub fn write_plan(path: &str, plan: &Json) -> Result<(), PlanError> {
    write_text(path, "the plan", &canonical_plan(plan))
}

/// Writes `text` (`what`, in the error) to `path` as [`write_plan`] does.
pub fn write_text(path: &str, what: &str, text: &str) -> Result<(), PlanError> {
    let target = Path::new(path);
    let directory = match target.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let failed = |error: std::io::Error| PlanError::runtime(format!("could not write {what} to {path}: {error}"));
    let mut file = tempfile::Builder::new()
        .prefix(".ci-planner-plan-")
        .tempfile_in(directory)
        .map_err(failed)?;
    file.write_all(text.as_bytes()).map_err(failed)?;
    file.as_file().sync_all().map_err(failed)?;
    file.persist(target).map_err(|error| failed(error.error))?;
    Ok(())
}

/// Reports a refusal on stderr; the exit status is the error's class.
pub fn report(error: &PlanError, usage: &str) {
    match error {
        PlanError::Usage(message) => eprintln!("{usage}\nci-planner: error: {message}"),
        PlanError::Runtime(message) => eprintln!("ci-planner: error: {message}"),
    }
}
