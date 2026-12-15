//! The CLI's runner for lifecycle `prep` targets.
//!
//! A `prep` call runs its target as an invocation of its own, in this
//! process, through the same entry points `claudine compose`,
//! `inline-compose`, and `sequence` use: the target is read, schema-checked,
//! approved, and run with its own `initialize`, runtime layer, and output.
//! The caller's provider and approval flags carry over; its loop, sequence,
//! and group roots do not. The target receives the inputs the call captured,
//! as any child document does: the invocation's setters, the call's `with:`
//! anchored at the document that authored the `prep`, and the caller's state
//! beneath the target's own frontmatter.
//!
//! The runner is installed per thread by the top-level composition commands
//! ([`install_for`]); the library refuses a `prep` on a thread without one.

use claudine::diagnostics::DiagnosticSnapshotExt;
use std::sync::Arc;

use claudine::composition::lifecycle::prep::{self, PrepCall, PrepFailure, PrepRunner, PrepScope};
use claudine::diagnostics::DiagnosticSnapshot;

use super::compose::{CompositionKind, SharedComposeArgs};

/// Runs `prep` targets with the flags of the command that installed it.
pub(crate) struct CliPrepRunner {
    shared: SharedComposeArgs,
    verbose: u8,
}

/// Install the `prep` target runner for this command on the current thread.
pub(crate) fn install_for(shared: &SharedComposeArgs, verbose: u8) -> PrepScope {
    prep::install(Arc::new(CliPrepRunner { shared: shared.clone(), verbose }))
}

/// How a target runs.
enum TargetKind {
    Sequence,
    Document(CompositionKind),
}

impl PrepRunner for CliPrepRunner {
    fn run(&self, call: &PrepCall<'_>) -> Result<(), PrepFailure> {
        let resolved = claudine::composition::resolve_call_target(call.target, call.target_file, call.caller, call.file_resolution_context)
            .map_err(|error| failure(&color_eyre::eyre::Report::from(error)))?;
        let target = biscuit_file::canonicalize_simplified(&resolved).unwrap_or(resolved);
        let _call = prep::enter_call(call, &target).map_err(|error| failure(&color_eyre::eyre::Report::from(error)))?;
        let kind = target_kind(&target).map_err(|error| failure(&error))?;
        let mut shared = self.shared.clone();
        // The target's inputs are the ones the call captured; the command's
        // own setters are among them, at the priority the caller read them.
        shared.set = None;
        shared.handed = Some(Arc::clone(call.inputs));
        shared.caller_arguments = Default::default();
        let file = biscuit_file::to_forward_slash_string(&target);
        let status = match kind {
            TargetKind::Sequence => super::sequence::run_sequence_target(shared, file, self.verbose),
            TargetKind::Document(kind) => {
                super::compose::prep::run_composition_inner(shared, vec![file], self.verbose, None, kind)
            }
        };
        match status {
            Ok(0) => Ok(()),
            Ok(code) => Err(PrepFailure {
                message: format!("it exited with status {code}"),
                exit_code: Some(code),
                snapshot: None,
                event: Default::default(),
            }),
            Err(error) => Err(failure(&error)),
        }
    }
}

fn failure(error: &color_eyre::eyre::Report) -> PrepFailure {
    PrepFailure {
        event: claudine::diagnostics::user_events::selected(error.as_ref()).map(Into::into).unwrap_or_default(),
        message: error.to_string(),
        exit_code: None,
        snapshot: DiagnosticSnapshot::select(error.as_ref()).map(Box::new),
    }
}

/// Classify a resolved target by what it declares: a sequence document (or a
/// YAML sequence file) runs as `claudine sequence` does, a document whose
/// frontmatter `prompt:` is a string as `inline-compose`, any other document
/// as `compose`.
fn target_kind(path: &std::path::Path) -> color_eyre::eyre::Result<TargetKind> {
    if claudine::composition::is_yaml_source(path) {
        return Ok(TargetKind::Sequence);
    }
    let markdown = darkmatter::markdown::Markdown::try_from(path).map_err(|error| {
        color_eyre::eyre::Report::new(error).wrap_err(format!("could not read `prep` target {}", path.display()))
    })?;
    let frontmatter = markdown.frontmatter().as_map();
    // A `kind: group` file is a container too; the sequence entry point
    // names it if it cannot run on its own.
    if frontmatter.contains_key("sequence") || frontmatter.get("kind").and_then(serde_json::Value::as_str) == Some("group") {
        return Ok(TargetKind::Sequence);
    }
    Ok(match frontmatter.get("prompt") {
        Some(serde_json::Value::String(_)) => TargetKind::Document(CompositionKind::Inline),
        _ => TargetKind::Document(CompositionKind::Direct),
    })
}
