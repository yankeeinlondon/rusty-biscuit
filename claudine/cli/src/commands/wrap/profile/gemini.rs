use claudine::invocation_context::EnvBaseline;
use claudine::provider::{OverlayResourceClass, Provider};
use claudine::provider_overlay::{OverlayMaterialization, OverlayPlan};
use claudine::system_prompt::{PreparedSystemPrompt, SystemPromptMode};
use color_eyre::eyre::{Result, bail};
use std::path::Path;

use super::{
    PromptDelivery, WrapperProfile, has_any_flag, has_flag, option_value,
    prompt_delivery_append_flags,
};
use crate::commands::wrap::resume::{Replay, ResumeOption, ResumeSettings};
use std::io::Write;

pub(crate) struct GeminiWrapper;

impl WrapperProfile for GeminiWrapper {
    fn provider(&self) -> Provider {
        Provider::Gemini
    }

    fn apply_yolo(
        &self,
        args: &mut Vec<String>,
        _env_overrides: &mut Vec<(String, String)>,
    ) -> Result<super::YoloOutcome> {
        // Gemini accepts both `--approval-mode yolo` and
        // `--approval-mode=yolo`, while the typed catalog only records the
        // native setting. Keep this override to preserve conflict checks for
        // existing separated-value argv.
        let flag = "--approval-mode";
        let value = "yolo";
        let aliases: &[&str] = &["--yolo", "-y"];

        if has_any_flag(args, flag, aliases) {
            if let Some(existing) = option_value(args, flag)
                && !existing.eq_ignore_ascii_case(value)
            {
                return Err(super::super::flags::WrapperArgumentError::ApprovalModeConflict {
                    provider: self.provider(), value: existing.to_string(),
                }.into_captured_report());
            }
            return Ok(super::YoloOutcome::applied());
        }

        args.push(flag.to_string());
        args.push(value.to_string());
        Ok(super::YoloOutcome::applied())
    }

    fn reject_direct_yolo(&self, args: &[String]) -> Result<()> {
        let flag = "--approval-mode";
        let aliases: &[&str] = &["--yolo", "-y"];
        if has_any_flag(args, flag, aliases)
            && option_value(args, flag).is_some_and(|v| v.eq_ignore_ascii_case("yolo"))
        {
            bail!(
                "do not pass <blue>{flag} yolo</blue> directly to claudine gemini; \
                 use Claudine's <blue>--yolo</blue> or <blue>-y</blue> switches instead. \
                 Claudine uses this CLI convention for all agents it provides a wrapper to."
            );
        }
        Ok(())
    }

    fn overlay_strategy(&self, plan: &mut OverlayPlan, _env: &EnvBaseline) -> Result<()> {
        let (Some(source_root), Some(visible_root)) =
            (plan.source_root(), plan.provider_visible_root())
        else {
            return Ok(());
        };
        let (source_root, visible_root) = (source_root.to_path_buf(), visible_root.to_path_buf());

        // `GEMINI_CLI_HOME` relocates OAuth tokens and server enablement along
        // with settings, so both sidecars have to exist as real files beside
        // the overlay's `settings.json` — under the `.gemini` child of the
        // selector's value, not beside it.
        for (name, class) in [
            ("mcp-server-enablement.json", OverlayResourceClass::Config),
            ("mcp-oauth-tokens.json", OverlayResourceClass::Auth),
        ] {
            plan.materialize(OverlayMaterialization::file(
                source_root.join(name),
                visible_root.join(name),
                class,
            ));
        }

        Ok(())
    }

    fn prepare_captured_output(&self, args: &mut Vec<String>) {
        // Use stream-json so we can reliably separate the assistant
        // response from hook logs, skill conflict notices, and other
        // noise that Gemini dumps to stdout.
        if !has_flag(args, "-o") && !has_flag(args, "--output-format") {
            args.push("--output-format".to_string());
            args.push("stream-json".to_string());
        }
    }

    fn parse_captured_output(&self, raw: &str) -> String {
        // Extract assistant content from stream-json lines.
        // Each line is a JSON object; we want {"type":"message","role":"assistant","content":"..."}
        let mut result = String::new();
        for line in raw.lines() {
            let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
                continue;
            };
            if value.get("role").and_then(|v| v.as_str()) == Some("assistant")
                && let Some(content) = value.get("content").and_then(|v| v.as_str())
            {
                result.push_str(content);
            }
        }
        result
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
        let real_provider_dir = biscuit_file::home_dir().map(|h| h.join(".gemini"));
        crate::commands::wrap::system_prompt::apply_system_prompt_via_spec(
            self.system_prompt_spec(),
            prompt.mode,
            interactive,
            &prompt.composed_markdown,
            real_provider_dir.as_deref(),
            scoped_tmp,
        )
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
        // Full session IDs are Gemini's first-class resume selector;
        // `--resume latest` / numeric indexes are human conveniences and
        // unsafe for automation (session-resumption research, 2026-07-03).
        Ok(vec![
            "gemini".to_string(),
            "--resume".to_string(),
            session_id.to_string(),
        ])
    }

    /// `--resume` shares the launch's option surface. The system prompt
    /// travels in `GEMINI_SYSTEM_MD` through the child environment.
    fn resume_settings(&self) -> ResumeSettings {
        const OPTIONS: &[ResumeOption] = &[
            ResumeOption::value("--approval-mode", Replay::AfterTail),
            ResumeOption::value("--include-directories", Replay::AfterTail),
            ResumeOption::value("--model", Replay::AfterTail),
            ResumeOption::value("--output-format", Replay::AfterTail),
            ResumeOption::value("--allowed-mcp-server-names", Replay::AfterTail),
        ];
        ResumeSettings {
            options: OPTIONS,
            prompt_record: None,
        }
    }
}
