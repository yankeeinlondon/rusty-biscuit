use claudine::provider::Provider;
use claudine::system_prompt::{PreparedSystemPrompt, SystemPromptMode};
use color_eyre::eyre::Result;
use std::path::Path;

use super::{PromptDelivery, WrapperProfile, has_flag, option_value, prompt_delivery_append_flags};
use crate::commands::wrap::resume::{Replay, ResumeOption, ResumeSettings};

pub(crate) struct QwenWrapper;

impl WrapperProfile for QwenWrapper {
    fn provider(&self) -> Provider {
        Provider::QwenCode
    }

    fn apply_yolo(
        &self,
        args: &mut Vec<String>,
        _env_overrides: &mut Vec<(String, String)>,
    ) -> Result<super::YoloOutcome> {
        // Qwen's catalog records the direct `--yolo` flag, but the runtime
        // also accepts `--approval-mode yolo`. Keep this override to reject
        // conflicting approval modes before appending the catalog flag.
        if let Some(value) = option_value(args, "--approval-mode")
            && !value.eq_ignore_ascii_case("yolo")
        {
            return Err(super::super::flags::WrapperArgumentError::ApprovalModeConflict {
                provider: self.provider(), value: value.to_string(),
            }.into_captured_report());
        }
        if !has_flag(args, "--yolo") {
            args.push("--yolo".to_string());
        }
        Ok(super::YoloOutcome::applied())
    }

    fn reject_direct_yolo(&self, args: &[String]) -> Result<()> {
        // Qwen's native YOLO flag is `--yolo`, which is extracted by Claudine's
        // flag extraction before reaching here. However, if the user passes
        // `--approval-mode yolo` directly, that should be rejected.
        if has_flag(args, "--approval-mode")
            && option_value(args, "--approval-mode").is_some_and(|v| v.eq_ignore_ascii_case("yolo"))
        {
            return Err(super::super::flags::WrapperArgumentError::DirectYolo {
                provider: self.provider(), argument: "--approval-mode yolo".into(),
            }.into());
        }
        Ok(())
    }

    fn apply_non_interactive_flags(&self, args: &mut [String]) -> Result<()> {
        super::apply::reject_interactive_prompt_flags(self.provider(), args)
    }

    fn apply_system_prompt(
        &self,
        prompt: &PreparedSystemPrompt,
        interactive: bool,
        _cwd: &Path,
        scoped_tmp: &Path,
    ) -> Result<crate::commands::wrap::system_prompt::SystemPromptApplication> {
        crate::commands::wrap::system_prompt::apply_system_prompt_via_spec(
            self.system_prompt_spec(),
            prompt.mode,
            interactive,
            &prompt.composed_markdown,
            None,
            scoped_tmp,
        )
    }

    fn apply_sandbox(&self, args: &mut Vec<String>) -> Option<String> {
        if !has_flag(args, "--sandbox") {
            args.push("--sandbox".to_string());
        }
        None
    }

    fn prompt_delivery(
        &self,
        _args: &[String],
        prompt: &str,
        non_interactive: bool,
    ) -> Result<PromptDelivery> {
        Ok(prompt_delivery_append_flags(
            prompt,
            non_interactive,
            "--prompt",
            "--prompt-interactive",
        ))
    }

    fn build_resume_args(&self, session_id: &str) -> Result<Vec<String>> {
        Ok(vec![
            "qwen".to_string(),
            "--resume".to_string(),
            session_id.to_string(),
        ])
    }

    /// Qwen resolves its flags at call time over the restored transcript, so
    /// every per-process setting is repeated.
    fn resume_settings(&self) -> ResumeSettings {
        const OPTIONS: &[ResumeOption] = &[
            ResumeOption::switch("--yolo", Replay::AfterTail),
            ResumeOption::value("--approval-mode", Replay::AfterTail),
            ResumeOption::value("--include-directories", Replay::AfterTail),
            ResumeOption::switch("--sandbox", Replay::AfterTail),
            ResumeOption::value("--model", Replay::AfterTail),
            ResumeOption::value("--output-format", Replay::AfterTail),
            ResumeOption::value("--input-format", Replay::AfterTail),
            ResumeOption::value("--append-system-prompt", Replay::AfterTail),
            ResumeOption::value("--system-prompt", Replay::AfterTail),
        ];
        ResumeSettings {
            options: OPTIONS,
            prompt_record: None,
        }
    }
}
