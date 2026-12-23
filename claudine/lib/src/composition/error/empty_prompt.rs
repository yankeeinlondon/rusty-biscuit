use darkmatter::findings::EmptyBodyCause;
use renderable::markdown::code_span;
use std::path::Path;

/// The construct a chained prompt's empty body is fixed in: the prompt
/// file's body, which a `prompt:` reference (or the invocation) named.
#[must_use]
pub fn prompt_body() -> darkmatter::findings::AuthoredConstruct {
    darkmatter::findings::AuthoredConstruct::Host(crate::composition::sequence::ExecutableField::Prompt.construct())
}

/// The input that supplied an inline prompt which composed to nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlinePromptInput {
    /// The prompt document's own frontmatter.
    Frontmatter {
        /// One-based line and column of the value in the original document.
        position: Option<(usize, usize)>,
    },
    /// A value supplied with the caller's setters or collected at launch.
    Caller,
    /// An effective task or runtime override whose particular supplier is unknown.
    Overlay,
    /// A `with:` a lifecycle action (`proxy`, `prep`, `retry`) supplied.
    LifecycleOverlay,
    /// The task's `with.prompt` value, when the passive check can identify it.
    TaskWith,
}

impl InlinePromptInput {
    /// The snake_case token a `body/empty` event names this input by.
    #[must_use]
    pub fn token(self) -> &'static str {
        match self {
            Self::Frontmatter { .. } => "frontmatter",
            Self::Caller => "caller",
            Self::Overlay => "overlay",
            Self::LifecycleOverlay => "lifecycle_overlay",
            Self::TaskWith => "task_with",
        }
    }

    /// The established cause and the edit appropriate to the winning input.
    /// Block lines refer to the extracted prompt, whose text can span or fold
    /// YAML lines and can also come from outside the document.
    #[must_use]
    pub fn finding_text(self, cause: &EmptyBodyCause) -> (String, String) {
        let (subject, edit) = match self {
            Self::Frontmatter { .. } => ("inline prompt in frontmatter `prompt:`", "frontmatter `prompt:`"),
            Self::Caller => ("caller-supplied inline prompt", "the supplied `prompt=` or `--set` value"),
            Self::Overlay => ("inline prompt supplied by an overlay", "the supplying overlay's `prompt` value"),
            Self::LifecycleOverlay => ("inline prompt supplied by a lifecycle overlay", "the lifecycle overlay's `prompt` value"),
            Self::TaskWith => ("inline prompt supplied by `with.prompt`", "the task's `with.prompt` value"),
        };
        let (reason, hint) = match cause {
            EmptyBodyCause::AuthoredEmpty => ("is empty".to_string(), format!("write prompt text in {edit}")),
            EmptyBodyCause::Whitespace => ("contains only whitespace".to_string(), format!("write prompt text in {edit}")),
            EmptyBodyCause::ExcludedBlocks { blocks } => {
                let conditions = blocks.iter().map(|block| {
                    format!("{} (line {} of the inline prompt)", code_span(&block.condition), block.line)
                }).collect::<Vec<_>>().join(", ");
                (
                    format!("rendered to nothing because every block's condition was false: {conditions}"),
                    format!("supply values that satisfy a block condition, or add unconditional text in {edit}"),
                )
            }
            EmptyBodyCause::EmptyRendered => (
                "rendered to nothing".to_string(),
                format!("write prompt text in {edit}"),
            ),
        };
        (format!("The {subject} {reason}."), hint)
    }
}

/// The compact failure used by sequence task outcomes and lifecycle `err.message`.
pub(super) fn empty_prompt_message(
    path: &Path,
    inline_input: Option<InlinePromptInput>,
    cause: &EmptyBodyCause,
    provided_overrides: &[String],
) -> String {
    let file = biscuit_file::to_forward_slash_string(path);
    let supplied = if provided_overrides.is_empty() {
        String::new()
    } else {
        format!(" (provided: {})", provided_overrides.join(", "))
    };
    let Some(input) = inline_input else {
        let location = match cause.authored_position() {
            Some((line, column)) => format!("{file}:{line}:{column}"),
            None => file,
        };
        return format!(
            "composed prompt body is empty for {location}{supplied}: {}. To continue, {}.",
            cause.phrase(),
            cause.hint(prompt_body()),
        );
    };
    let location = match input {
        InlinePromptInput::Frontmatter { position: Some((line, column)) } => format!("{file}:{line}:{column}"),
        _ => file,
    };
    let (message, hint) = input.finding_text(cause);
    format!("{message} Composition of {location}{supplied} stopped. To continue, {hint}.")
}
