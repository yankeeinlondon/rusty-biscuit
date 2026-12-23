//! The finished dry run and its two output forms.

use super::*;
use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::prelude::TerminalRenderable;

#[derive(serde::Serialize)]
pub(super) struct ModelPreview {
    pub(super) task: String,
    pub(super) provider: claudine::provider::Provider,
    pub(super) model: String,
    pub(super) source: String,
}

/// `finding` as Claudine delivers it: its occurrence (and immediate cause)
/// attributed to Claudine, whichever library classified it.
fn attributed(finding: &Diagnostic) -> Diagnostic {
    let mut finding = finding.clone();
    if let Some(occurrence) = finding.event.occurrence() {
        finding.event = claudine::diagnostics::user_events::attributed(occurrence).into();
    }
    finding
}

/// The finished dry run.
pub(crate) struct Outcome {
    pub(super) file: Option<PathBuf>,
    pub(super) report: FindingReport,
    pub(super) previews: Vec<String>,
    pub(super) tasks: usize,
    pub(super) models: Vec<ModelPreview>,
}

impl Outcome {
    /// The machine-readable diagnostics and predicted model choices.
    pub(crate) fn envelope(&self) -> Value {
        let counts = self.report.counts();
        serde_json::json!({
            "file": self.file.as_deref().map(to_forward_slash_string),
            "outcome": if self.report.has_problems() { "failure" } else { "success" },
            "diagnostics": self.report.diagnostics().into_iter().map(attributed).collect::<Vec<_>>(),
            "summary": counts,
            "models": self.models,
        })
    }

    /// The human report, ending in a newline.
    pub(crate) fn human(&self, styled: bool, launch_dir: Option<&Path>) -> String {
        let term = if styled {
            crate::log::stderr_terminal()
        } else {
            let mut plain = biscuit_terminal::terminal::Terminal::new_optimistic(80);
            plain.color_depth = biscuit_terminal::discovery::detection::ColorDepth::None;
            plain.is_tty = false;
            plain.osc_link_support = false;
            plain
        };
        let layout = HumanLayout { width: Some(term.width()), launch_dir: launch_dir.map(Path::to_path_buf) };
        let title = match &self.file {
            Some(file) => format!("Dry run of {} (no commands run)", shown(file, launch_dir)),
            None => "Dry run (no commands run)".to_string(),
        };
        let mut out = format!("{title}\n\n");
        let body = self.report.render_human_with_timestamps(&term, &layout, true);
        if !body.is_empty() {
            out.push_str(&body);
            out.push_str("\n\n");
        }
        for model in &self.models {
            let line = format!("{} uses {} model {} ({})", model.task, model.provider, model.model, model.source);
            out.push_str(&Prose::new(Prose::escape_text(&line)).render(&term));
            out.push('\n');
        }
        if !self.models.is_empty() {
            out.push('\n');
        }
        out.push_str(&self.summary_line());
        out.push('\n');
        out
    }

    pub(super) fn summary_line(&self) -> String {
        let counts = self.report.counts();
        let not_run =
            self.report.diagnostics().iter().filter(|diagnostic| diagnostic.code == NOT_CHECKED_CODE).count();
        format!(
            "Dry run found {} and {}; {} not run. Previewed {} of {}.",
            plural(counts.errors, "error"),
            plural(counts.warnings, "warning"),
            plural(not_run, "check"),
            self.previews.len(),
            plural(self.tasks, "task"),
        )
    }
}

pub(super) fn plural(count: usize, noun: &str) -> String {
    if count == 1 { format!("1 {noun}") } else { format!("{count} {noun}s") }
}

pub(super) fn shown(path: &Path, launch_dir: Option<&Path>) -> String {
    darkmatter::findings::launch_relative(path, launch_dir)
}
