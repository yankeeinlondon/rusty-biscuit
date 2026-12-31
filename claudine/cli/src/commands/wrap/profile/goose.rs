use claudine::provider::Provider;
use claudine::system_prompt::{PreparedSystemPrompt, SystemPromptMode};
use color_eyre::eyre::Result;
use std::path::Path;

use super::{PromptDelivery, WrapperProfile};
use crate::commands::wrap::resume::{Replay, ResumeOption, ResumeSettings};

pub(crate) struct GooseWrapper;

// CreateProcess allows 32,767 UTF-16 units including the executable path.
// Leave room for the executable, fixed flags, and process setup.
const INLINE_COMMAND_LIMIT: usize = 30_000;

fn inline_command_units(args: &[String], prompt: &str) -> usize {
    args.iter().map(String::as_str).chain(std::iter::once(prompt))
        .map(|arg| {
            let escapes = arg.bytes().filter(|byte| matches!(byte, b'"' | b'\\')).count();
            arg.encode_utf16().count() + escapes + 3
        })
        .sum()
}

impl WrapperProfile for GooseWrapper {
    fn provider(&self) -> Provider {
        Provider::Goose
    }

    fn apply_system_prompt(
        &self,
        prompt: &PreparedSystemPrompt,
        _interactive: bool,
        _cwd: &Path,
        _scoped_tmp: &Path,
    ) -> Result<crate::commands::wrap::system_prompt::SystemPromptApplication> {
        use crate::commands::wrap::system_prompt::SystemPromptApplication;

        let mut app = SystemPromptApplication::empty();
        match prompt.mode {
            SystemPromptMode::Append => {
                app.args.push("--system".to_string());
                app.args.push(prompt.composed_markdown.clone());
            }
            SystemPromptMode::Replace => {
                app.warnings.push(
                    "Goose does not support replace-mode system prompts; this flag was skipped"
                        .to_string(),
                );
            }
        }
        Ok(app)
    }

    fn apply_model(
        &self,
        _args: &mut Vec<String>,
        env_overrides: &mut Vec<(String, String)>,
        model: &str,
    ) -> Option<String> {
        // Goose selects models via the GOOSE_MODEL env var, not a CLI flag.
        // The typed catalog has no model-delivery-mechanism field, so this
        // override routes the provider's own selection through env. The
        // generic `MODEL` env var is Claudine's wrapper contract (templates,
        // hooks, reporting) and is exported alongside it.
        env_overrides.push(("GOOSE_MODEL".to_string(), model.to_string()));
        env_overrides.push(("MODEL".to_string(), model.to_string()));
        None
    }

    fn build_resume_args(&self, session_id: &str) -> Result<Vec<String>> {
        // Explicit `--session-id` is mandatory: plain `goose run --resume`
        // selects globally (not repo-scoped) and name-based selection can
        // drop the session's saved provider/model metadata
        // (session-resumption research, 2026-07-03). The `run` entrypoint is
        // included so `prompt_delivery` inserts `-t <prompt>` after it.
        Ok(vec![
            "goose".to_string(),
            "run".to_string(),
            "--resume".to_string(),
            "--session-id".to_string(),
            session_id.to_string(),
        ])
    }

    /// An explicit `--session-id` restores the session's saved provider and
    /// model, so the model flag is not repeated. `GOOSE_MODE` and
    /// `GOOSE_MODEL` reach the resumed launch through the child environment.
    fn resume_settings(&self) -> ResumeSettings {
        const OPTIONS: &[ResumeOption] = &[
            ResumeOption::value("--model", Replay::Retained),
            ResumeOption::value("--system", Replay::AfterTail),
        ];
        ResumeSettings {
            options: OPTIONS,
            prompt_record: None,
        }
    }

    fn prompt_delivery(
        &self,
        args: &[String],
        prompt: &str,
        non_interactive: bool,
    ) -> Result<PromptDelivery> {
        let run_at = args.iter().position(|a| a == "run");
        if non_interactive {
            if inline_command_units(args, prompt) > INLINE_COMMAND_LIMIT {
                let mut instructions = vec!["--instructions".to_string(), "-".to_string()];
                let index = match run_at {
                    Some(pos) => pos + 1,
                    None => {
                        instructions.insert(0, "run".to_string());
                        args.len()
                    }
                };
                return Ok(PromptDelivery::InsertArgsWithStdin {
                    index,
                    args: instructions,
                    prompt: prompt.to_string(),
                });
            }
            return Ok(match run_at {
                Some(pos) => PromptDelivery::InsertArgs {
                    index: pos + 1,
                    args: vec!["-t".to_string(), prompt.to_string()],
                },
                None => PromptDelivery::AppendArgs(vec![
                    "run".to_string(),
                    "-t".to_string(),
                    prompt.to_string(),
                ]),
            });
        }
        // Goose has no top-level prompt: an interactive session with a first
        // turn is `goose run --text <p> --interactive` ("continue in
        // interactive mode after processing initial input"). `run` leads the
        // argv so every other flag parses as a `run` option. Goose's clap
        // `--text` does not allow hyphen values, so a `-`-prefixed prompt
        // (a Markdown bullet) is attached as `--text=<p>`.
        let text = if prompt.starts_with('-') {
            vec![format!("--text={prompt}")]
        } else {
            vec!["--text".to_string(), prompt.to_string()]
        };
        let mut inserted = Vec::with_capacity(4);
        if run_at.is_none() {
            inserted.push("run".to_string());
        }
        let index = run_at.map_or(0, |pos| pos + 1);
        inserted.extend(text);
        inserted.push("--interactive".to_string());
        Ok(PromptDelivery::InsertArgs {
            index,
            args: inserted,
        })
    }
}
