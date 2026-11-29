//! Terminal rendering for the refusals a launch makes before it spawns the
//! provider: an interactive inline composition the provider cannot close, an
//! interactive session given a timeout, a forwarded provider argument that
//! does not fit the resolved provider, and a provider that needs a model.
//!
//! Each block states the refusal's message, then who supplied the setting it
//! names ([`SettingOrigin`]), and its hint is
//! [`CompositionError::launch_remedy`], which the dry run's row for the same
//! cause carries too. A sequence task's refusal is the same block, with the
//! task it belongs to ([`CompositionError::launch_block_in_task`]).

use super::super::*;
use super::{escape_prose_path, render_file_link, rows};
use renderable::markdown::code_span;

/// The sequence task a launch refusal belongs to, as its block names it.
#[derive(Debug, Clone, Copy)]
pub struct LaunchTask<'a> {
    /// The task's authored `name`, else its generated label.
    pub name: &'a str,
    /// Where the task sits under the sequence root (`sequence[0]`,
    /// `sequence[1].group.tasks[0]`).
    pub trail: &'a str,
    /// The prompt document the task launches.
    pub prompt: &'a std::path::Path,
}

impl CompositionError {
    /// The rendered block of a launch refusal raised by sequence task
    /// `task`: the refusal's own block, then the task and its prompt
    /// document, as plain text on a terminal without color. `None` when this
    /// error is not a launch refusal.
    #[must_use]
    pub fn launch_block_in_task(&self, task: LaunchTask<'_>, term: &Terminal) -> Option<String> {
        let refusal = self.presented();
        refusal.launch_remedy()?;
        let out = block(refusal, Some(task)).render(term);
        Some(if matches!(term.color_depth, biscuit_terminal::discovery::detection::ColorDepth::None) {
            biscuit_terminal::utils::escape_codes::strip_escape_codes(&out)
        } else {
            out
        })
    }
}

/// Render the [`StatusBlock`] for a launch refusal.
pub(super) fn status_block(err: &CompositionError) -> StatusBlock {
    block(err, None)
}

fn block(err: &CompositionError, task: Option<LaunchTask<'_>>) -> StatusBlock {
    let (headline, origins): (String, Vec<String>) = match err {
        CompositionError::InlineInteractiveUnsupported { provider, origin, .. } => (
            format!("{provider} cannot run an interactive inline composition"),
            origin.iter().map(|origin| origin_row("interactive", origin)).collect(),
        ),
        CompositionError::InteractiveTimeoutConflict { interactive_origin, timeout_origin, .. } => (
            "interactive session given a timeout".to_string(),
            interactive_origin
                .iter()
                .map(|origin| origin_row("interactive", origin))
                .chain(timeout_origin.iter().map(|origin| origin_row("timeout", origin)))
                .collect(),
        ),
        CompositionError::ProviderTailMismatch(mismatch) => {
            let spelling = match &mismatch.value {
                Some(value) => format!("{} {value}", mismatch.switch),
                None => mismatch.switch.clone(),
            };
            (
                format!("provider argument does not fit {}", mismatch.provider),
                // Only an argument forwarded before the first `--` is ever
                // read against a provider's switch types.
                vec![format!(
                    "<dim>argument:</dim> {} supplied by the command line, before `--`",
                    code_span(&spelling)
                )],
            )
        }
        CompositionError::ModelRequired { provider, provider_origin, .. } => (
            format!("{provider} needs a model"),
            provider_origin.iter().map(|origin| origin_row("provider", origin)).collect(),
        ),
        _ => unreachable!("the dispatcher routes only launch refusals here"),
    };
    let mut body = vec![rows(escape_prose_path(&err.to_string()))];
    if !origins.is_empty() {
        body.push(rows(origins.join("\n")));
    }
    if let Some(task) = task {
        body.push(rows(format!(
            "<dim>in:</dim> task {} ({})\n<dim>prompt:</dim> {}",
            escape_prose_path(task.name),
            escape_prose_path(task.trail),
            render_file_link(task.prompt)
        )));
    }
    let block = StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("CompositionError", &headline))
        .body(body);
    match err.launch_remedy() {
        Some(hint) => block.hint(hint),
        None => block,
    }
}

/// One `label:` row naming who supplied a setting: the document key at its
/// position, or the supplier.
fn origin_row(label: &str, origin: &SettingOrigin) -> String {
    match origin {
        SettingOrigin::Document { file, key, line, column } => {
            format!("<dim>{label}:</dim> from {} at {}:{line}:{column}", code_span(key), render_file_link(file))
        }
        SettingOrigin::Supplied { supplier } => {
            format!("<dim>{label}:</dim> supplied by {}", escape_prose_path(supplier))
        }
    }
}
