use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use claudine::composition::LaunchWorkspaceContext;
use claudine::provider::{SystemPromptDelivery, SystemPromptSpec};
use claudine::system_prompt::{
    ResolvedSystemPrompt, StandardPromptScope, SystemPromptMode, SystemPromptSource,
};
use color_eyre::eyre::Result;
use tempfile::{NamedTempFile, TempDir};

/// Artifacts that must remain alive until the child process exits.
///
/// The inner values are never read directly — they exist purely for RAII
/// cleanup (the `Drop` impl deletes the temp resource).
#[allow(dead_code)]
pub(crate) enum SystemPromptArtifact {
    TempFile(NamedTempFile),
    TempDir(TempDir),
}

impl std::fmt::Debug for SystemPromptArtifact {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SystemPromptArtifact::TempFile(tmp) => {
                f.debug_tuple("TempFile").field(&tmp.path()).finish()
            }
            SystemPromptArtifact::TempDir(tmp) => {
                f.debug_tuple("TempDir").field(&tmp.path()).finish()
            }
        }
    }
}

/// The result of applying a system prompt to a provider launch plan.
#[derive(Debug)]
pub(crate) struct SystemPromptApplication {
    /// Additional CLI args to append.
    pub args: Vec<String>,
    /// Additional or overridden env vars.
    pub env: Vec<(OsString, OsString)>,
    /// Temp resources that must outlive the child process.
    pub artifacts: Vec<SystemPromptArtifact>,
    /// Non-fatal warnings to display.
    pub warnings: Vec<String>,
}

impl SystemPromptApplication {
    pub fn empty() -> Self {
        Self {
            args: vec![],
            env: vec![],
            artifacts: vec![],
            warnings: vec![],
        }
    }
}

/// Human-readable description of where a system prompt came from.
pub(crate) fn describe_source(source: &SystemPromptSource) -> String {
    match source {
        SystemPromptSource::StandardDiscovered { path, scope } => {
            let scope_label = match scope {
                StandardPromptScope::Package => "package",
                StandardPromptScope::PackageArea => "package-area",
                StandardPromptScope::Repo => "repo",
                StandardPromptScope::User => "user",
                StandardPromptScope::CurrentDirectory => "cwd",
            };
            format!("{} ({})", biscuit_file::to_forward_slash_string(path), scope_label)
        }
        SystemPromptSource::ExplicitFile { path, mode } => {
            let mode_label = match mode {
                SystemPromptMode::Append => "append",
                SystemPromptMode::Replace => "replace",
            };
            format!(
                "{} (explicit {})",
                biscuit_file::to_forward_slash_string(path),
                mode_label
            )
        }
        SystemPromptSource::NonInteractiveFile { path, scope } => {
            let scope_label = match scope {
                StandardPromptScope::Package => "package",
                StandardPromptScope::PackageArea => "package-area",
                StandardPromptScope::Repo => "repo",
                StandardPromptScope::User => "user",
                StandardPromptScope::CurrentDirectory => "cwd",
            };
            format!(
                "{} (non-interactive {})",
                biscuit_file::to_forward_slash_string(path),
                scope_label
            )
        }
        SystemPromptSource::BuiltInNonInteractive => {
            "built-in non-interactive fallback".to_string()
        }
    }
}

/// Format the effective system prompt for dry-run output.
pub(crate) fn describe_effective(effective: &ResolvedSystemPrompt) -> Option<Vec<String>> {
    match effective {
        ResolvedSystemPrompt::None => None,
        ResolvedSystemPrompt::Disabled { source } => Some(vec![
            format!("source: {}", describe_source(source)),
            "status: disabled (empty body)".to_string(),
        ]),
        ResolvedSystemPrompt::Ready(prepared) => {
            let mode_label = match prepared.mode {
                SystemPromptMode::Append => "append",
                SystemPromptMode::Replace => "replace",
            };
            Some(vec![
                format!("source: {}", describe_source(&prepared.source)),
                format!("mode: {}", mode_label),
                prepared
                    .non_interactive_appendix
                    .as_ref()
                    .map(|appendix| {
                        format!(
                            "non-interactive appendix: {}",
                            describe_source(&appendix.source)
                        )
                    })
                    .unwrap_or_else(|| "non-interactive appendix: none".to_string()),
                format!(
                    "composed length: {} chars",
                    prepared.composed_markdown.len()
                ),
            ])
        }
    }
}

/// Resolve — and create — the directory where claudine should drop
/// transient per-invocation overlay files (system prompts, instruction
/// files, etc.). Always inside the user's trust boundary.
///
/// Also performs the best-effort `.gitignore` augmentation for that
/// directory. The two are derived from one branch on purpose: computing
/// them independently let the ignore entry name a directory that was
/// never created (a bare launch CWD got `.claudine-tmp` on disk but
/// `.claudine/tmp/` in `.gitignore`).
pub(crate) fn scoped_tmp_dir(launch_workspace: &LaunchWorkspaceContext) -> PathBuf {
    let (ignore_base, scoped, ignore_entry) = match &launch_workspace.repo_root {
        Some(root) => (
            root.as_path(),
            root.join(".claudine").join("tmp"),
            ".claudine/tmp/",
        ),
        None => {
            let cwd = launch_workspace.launch_cwd.as_path();
            (cwd, cwd.join(".claudine-tmp"), ".claudine-tmp/")
        }
    };

    let _ = std::fs::create_dir_all(&scoped);
    maybe_gitignore(ignore_base, ignore_entry);
    scoped
}

/// Create a named temp file inside the given base directory.
pub(crate) fn scoped_tempfile(base: &Path, prefix: &str) -> std::io::Result<NamedTempFile> {
    tempfile::Builder::new()
        .prefix(prefix)
        .suffix(".md")
        .tempfile_in(base)
}

/// Best-effort `.gitignore` augmentation.
///
/// When `base.join(".gitignore")` exists and doesn't already contain
/// `entry`, append the line.  Skip silently on failure (this is a
/// courtesy, not a contract).
///
/// `entry` is gitignore syntax, so it stays forward-slashed and
/// trailing-slashed on every host — it is not a filesystem path.
fn maybe_gitignore(base: &Path, entry: &str) {
    let gitignore = base.join(".gitignore");
    if !gitignore.is_file() {
        return;
    }

    let Ok(contents) = std::fs::read_to_string(&gitignore) else {
        return;
    };

    if contents.lines().any(|l| l.trim() == entry) {
        return;
    }

    let mut with_trailing = contents;
    if !with_trailing.ends_with('\n') {
        with_trailing.push('\n');
    }
    with_trailing.push_str(entry);
    with_trailing.push('\n');

    let _ = std::fs::write(&gitignore, with_trailing);
}

/// Hard cap for Codex append inline argv size (64 KiB).
const CODEX_INLINE_LIMIT_BYTES: usize = 64 * 1024;

#[derive(Debug, thiserror::Error)]
enum SystemPromptDeliveryError {
    #[error("could not {} system-prompt file at {}: {source}", .operation.as_str(), .path.display())]
    File {
        path: PathBuf,
        operation: SystemPromptFileOperation,
        #[source]
        source: std::io::Error,
    },
    #[error("codex append-system-prompt exceeds {}KB argv limit ({bytes}B); shrink the system prompt or use --replace-system-prompt instead", CODEX_INLINE_LIMIT_BYTES / 1024)]
    InlineTooLarge { bytes: usize },
}

#[derive(Debug, Clone, Copy)]
enum SystemPromptFileOperation {
    Read,
    Create,
    Write,
}

impl SystemPromptFileOperation {
    fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Create => "create",
            Self::Write => "write",
        }
    }
}

impl SystemPromptDeliveryError {
    fn occurrence(&self) -> darkmatter::user_events::catalog::EventOccurrence {
        use darkmatter::user_events::EventOrigin;
        use serde_json::json;

        let (code, detail, origin) = match self {
            Self::File { path, operation, source } => {
                let code = if source.kind() == std::io::ErrorKind::PermissionDenied {
                    "system/file/not-allowed"
                } else if matches!(operation, SystemPromptFileOperation::Read) {
                    "system/file/not-readable"
                } else {
                    "system/file/not-writable"
                };
                (code, json!({
                    "reason":"system_prompt_file", "path":biscuit_file::to_forward_slash_string(path),
                    "operation":operation.as_str(),
                    "io_kind":darkmatter::user_events::execution::io_kind_token(source.kind()),
                    "os_error":claudine::secrets::mask_secrets(&source.to_string()).into_owned(),
                }), EventOrigin::Environment)
            }
            Self::InlineTooLarge { bytes } => ("command/invalid-value", json!({
                "reason":"inline_system_prompt_too_large", "provider":"codex", "option":"--append-system-prompt",
                "count":bytes, "maximum":CODEX_INLINE_LIMIT_BYTES,
            }), EventOrigin::Caller),
        };
        crate::output::error_walker::capture_cli_error(code, detail, origin)
    }

    fn into_captured_report(self) -> color_eyre::eyre::Report {
        claudine::diagnostics::user_events::CapturedOccurrence::new(self.occurrence())
            .with_source(self).into()
    }
}

fn write_system_prompt_artifact(base: &Path, content: &str) -> Result<NamedTempFile> {
    let mut artifact = scoped_tempfile(base, "system-prompt-").map_err(|source| SystemPromptDeliveryError::File {
        path: base.to_path_buf(), operation: SystemPromptFileOperation::Create, source,
    }.into_captured_report())?;
    artifact.write_all(content.as_bytes()).map_err(|source| SystemPromptDeliveryError::File {
        path: artifact.path().to_path_buf(), operation: SystemPromptFileOperation::Write, source,
    }.into_captured_report())?;
    Ok(artifact)
}

/// Spec-driven system-prompt dispatcher.
///
/// Reads [`SystemPromptSpec`] and applies the correct delivery mechanism
/// per provider.  No HOME redirect for Gemini, Codex, or Qwen — those
/// providers have native non-HOME mechanisms.
pub(crate) fn apply_system_prompt_via_spec(
    spec: &SystemPromptSpec,
    mode: SystemPromptMode,
    interactive: bool,
    content: &str,
    real_provider_dir: Option<&Path>,
    scoped_tmp: &Path,
) -> Result<SystemPromptApplication> {
    let delivery_by_mode = match mode {
        SystemPromptMode::Append => &spec.append,
        SystemPromptMode::Replace => &spec.replace,
    };
    let delivery = if interactive {
        delivery_by_mode.interactive
    } else {
        delivery_by_mode.non_interactive
    };

    let mut app = SystemPromptApplication::empty();

    match delivery {
        SystemPromptDelivery::InlineFlag { flag } => {
            app.args.push(flag.to_string());
            app.args.push(content.to_string());
        }
        SystemPromptDelivery::FileFlag { flag } => {
            let tmp = write_system_prompt_artifact(scoped_tmp, content)?;
            app.args.push(flag.to_string());
            app.args.push(tmp.path().display().to_string());
            app.artifacts.push(SystemPromptArtifact::TempFile(tmp));
        }
        SystemPromptDelivery::EnvVarFile { env_var } => {
            let merged = if mode == SystemPromptMode::Append {
                if let Some(provider_dir) = real_provider_dir {
                    let existing = provider_dir.join("GEMINI.md");
                    if existing.is_file() {
                        let existing_content = std::fs::read_to_string(&existing)
                            .map_err(|source| SystemPromptDeliveryError::File {
                                path: existing, operation: SystemPromptFileOperation::Read, source,
                            }.into_captured_report())?;
                        format!("{}\n\n{}", existing_content.trim_end(), content)
                    } else {
                        content.to_string()
                    }
                } else {
                    content.to_string()
                }
            } else {
                content.to_string()
            };

            let tmp = write_system_prompt_artifact(scoped_tmp, &merged)?;
            app.env.push((
                OsString::from(env_var),
                OsString::from(tmp.path().display().to_string()),
            ));
            app.artifacts.push(SystemPromptArtifact::TempFile(tmp));
        }
        SystemPromptDelivery::ConfigKeyInline { flag, key } => {
            if content.len() > CODEX_INLINE_LIMIT_BYTES {
                return Err(SystemPromptDeliveryError::InlineTooLarge { bytes: content.len() }.into_captured_report());
            }
            let escaped = content.replace('"', "\\\"");
            app.args.push(flag.to_string());
            app.args.push(format!("{}=\"{}\"", key, escaped));
        }
        SystemPromptDelivery::ConfigKeyFile { flag, key } => {
            let tmp = write_system_prompt_artifact(scoped_tmp, content)?;
            app.args.push(flag.to_string());
            app.args.push(format!("{}={}", key, tmp.path().display()));
            app.artifacts.push(SystemPromptArtifact::TempFile(tmp));
        }
        SystemPromptDelivery::ShadowHomeFile { .. } => {
            app.warnings.push(
                "ShadowHomeFile delivery is no longer implemented; \
                 use a native provider mechanism instead"
                    .to_string(),
            );
        }
        SystemPromptDelivery::Custom(_tag) => {
            app.warnings.push(
                "Custom system-prompt delivery is not yet implemented for this provider"
                    .to_string(),
            );
        }
        SystemPromptDelivery::Unsupported => {
            app.warnings.push(format!(
                "{} system prompt is not supported for this provider",
                match mode {
                    SystemPromptMode::Append => "append",
                    SystemPromptMode::Replace => "replace",
                }
            ));
        }
    }

    Ok(app)
}

#[cfg(test)]
mod tests;
