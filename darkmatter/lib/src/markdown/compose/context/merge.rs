//! Merge logic for user-defined `ctx` with runtime `ctx`.

use serde_json::{Map, Value};
use thiserror::Error;

use super::diagnostics::ContextMergeDiagnostic;

/// Error returned when user ctx is invalid and `allow_override` is false.
#[derive(Debug, Error)]
pub enum CtxMergeError {
    /// Document defines `ctx` as a non-object value.
    #[error("document `ctx` must be a JSON object, but found {kind}")]
    InvalidUserCtx {
        /// The JSON type of the invalid ctx value.
        kind: String,
    },
}

impl biscuit_terminal::errors::BlockError for CtxMergeError {
    fn status_block(
        &self,
        _term: &biscuit_terminal::terminal::Terminal,
    ) -> biscuit_terminal::components::status_block::StatusBlock {
        use biscuit_terminal::components::prose::{LineBreaks, Prose};
        use biscuit_terminal::components::status::StatusState;
        use biscuit_terminal::components::status_block::StatusBlock;
        use biscuit_terminal::errors::{ErrorHeader, StatusBlockExt};

        let block = match self {
            CtxMergeError::InvalidUserCtx { kind } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("CtxMergeError", "invalid user ctx"))
                .body(Prose::new(format!(
                    "<dim>Found:</dim> {kind}\n<dim>Expected:</dim> JSON object"
                )).with_line_breaks(LineBreaks::Hard)),
        };
        self.remedy().apply(block)
    }
}

impl CtxMergeError {
    /// The one next step for this failure: what its status block shows as
    /// its hint and its record carries as `hint`.
    pub fn remedy(&self) -> crate::markdown::errors::Remedy {
        match self {
            CtxMergeError::InvalidUserCtx { .. } => crate::markdown::errors::Remedy::fix(
                "frontmatter `ctx:` must be a mapping, or pass `--allow-override` to ignore it",
            ),
        }
    }
}

/// Result of merging user ctx with runtime ctx.
#[derive(Debug)]
pub struct CtxMergeResult {
    /// The merged ctx value (always an object).
    pub merged_ctx: Value,
    /// Diagnostics emitted during the merge.
    pub diagnostics: Vec<ContextMergeDiagnostic>,
}

/// Merges user-defined `ctx` with runtime `ctx`.
///
/// ## Merge policy
///
/// 1. No user `ctx` → insert runtime `ctx` directly. No diagnostics.
/// 2. User `ctx` is an object → deep-merge user into runtime (runtime wins on collision).
///    Emits `UserCtxMerged { colliding_keys }`.
/// 3. User `ctx` is not an object:
///    - `allow_override = false` → returns `Err(InvalidUserCtx)`
///    - `allow_override = true` → uses runtime ctx, emits `InvalidUserCtxReplaced`
pub fn merge_ctx(
    user_ctx: Option<&Value>,
    runtime_ctx: Value,
    allow_override: bool,
) -> Result<CtxMergeResult, CtxMergeError> {
    let mut diagnostics = Vec::new();

    let merged = match user_ctx {
        None | Some(Value::Null) => {
            // No user ctx: use runtime directly
            runtime_ctx
        }
        Some(Value::Object(user_obj)) => {
            // User ctx is an object: deep-merge (runtime wins on collision)
            let runtime_obj = match &runtime_ctx {
                Value::Object(m) => m.clone(),
                _ => Map::new(),
            };

            let colliding_keys: Vec<String> = user_obj
                .keys()
                .filter(|k| runtime_obj.contains_key(*k))
                .cloned()
                .collect();

            // Deep merge: start with user ctx as base, overlay runtime
            let merged = crate::markdown::compose::context::effective_state::deep_merge(
                &Value::Object(user_obj.clone()),
                &Value::Object(runtime_obj),
                crate::markdown::compose::context::effective_state::ConflictWinner::Overlay,
            );

            diagnostics.push(ContextMergeDiagnostic::UserCtxMerged { colliding_keys });

            merged
        }
        Some(other) => {
            if !allow_override {
                return Err(CtxMergeError::InvalidUserCtx {
                    kind: json_type_name(other).to_string(),
                });
            }
            diagnostics.push(ContextMergeDiagnostic::InvalidUserCtxReplaced);
            runtime_ctx
        }
    };

    Ok(CtxMergeResult {
        merged_ctx: merged,
        diagnostics,
    })
}

pub(crate) fn json_type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn runtime_ctx() -> Value {
        json!({
            "today": "2024-06-15",
            "year": "2024",
            "os": "macOS"
        })
    }

    #[test]
    fn no_user_ctx_returns_runtime() {
        let result = merge_ctx(None, runtime_ctx(), false).unwrap();
        assert_eq!(result.merged_ctx, runtime_ctx());
        assert!(result.diagnostics.is_empty());
    }

    #[test]
    fn null_user_ctx_returns_runtime() {
        let result = merge_ctx(Some(&Value::Null), runtime_ctx(), false).unwrap();
        assert_eq!(result.merged_ctx, runtime_ctx());
        assert!(result.diagnostics.is_empty());
    }

    #[test]
    fn user_object_no_collisions() {
        let user = json!({"custom_key": "custom_value"});
        let result = merge_ctx(Some(&user), runtime_ctx(), false).unwrap();

        let merged = result.merged_ctx.as_object().unwrap();
        assert_eq!(merged.get("custom_key"), Some(&json!("custom_value")));
        assert_eq!(merged.get("today"), Some(&json!("2024-06-15")));

        assert_eq!(
            result.diagnostics,
            vec![ContextMergeDiagnostic::UserCtxMerged {
                colliding_keys: vec![]
            }]
        );
    }

    #[test]
    fn user_object_with_collisions_runtime_wins() {
        let user = json!({"today": "overridden", "custom": "value"});
        let result = merge_ctx(Some(&user), runtime_ctx(), false).unwrap();

        let merged = result.merged_ctx.as_object().unwrap();
        // Runtime wins on collision
        assert_eq!(merged.get("today"), Some(&json!("2024-06-15")));
        // User non-colliding key preserved
        assert_eq!(merged.get("custom"), Some(&json!("value")));

        assert_eq!(
            result.diagnostics,
            vec![ContextMergeDiagnostic::UserCtxMerged {
                colliding_keys: vec!["today".to_string()]
            }]
        );
    }

    #[test]
    fn user_string_without_override_errors() {
        let user = json!("hello");
        let result = merge_ctx(Some(&user), runtime_ctx(), false);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.to_string().contains("string"));
    }

    #[test]
    fn user_string_with_override_warns() {
        let user = json!("hello");
        let result = merge_ctx(Some(&user), runtime_ctx(), true).unwrap();
        assert_eq!(result.merged_ctx, runtime_ctx());
        assert_eq!(
            result.diagnostics,
            vec![ContextMergeDiagnostic::InvalidUserCtxReplaced]
        );
    }

    #[test]
    fn user_array_without_override_errors() {
        let user = json!([1, 2, 3]);
        let result = merge_ctx(Some(&user), runtime_ctx(), false);
        assert!(result.is_err());
    }

    #[test]
    fn user_array_with_override_warns() {
        let user = json!([1, 2, 3]);
        let result = merge_ctx(Some(&user), runtime_ctx(), true).unwrap();
        assert_eq!(result.merged_ctx, runtime_ctx());
        assert_eq!(
            result.diagnostics,
            vec![ContextMergeDiagnostic::InvalidUserCtxReplaced]
        );
    }

    #[test]
    fn deep_merge_nested_user_ctx() {
        let user = json!({
            "meta": {
                "author": "Alice",
                "version": "1.0"
            },
            "custom": "value"
        });
        let runtime = json!({
            "today": "2024-06-15",
            "meta": {
                "version": "2.0",
                "generated": true
            }
        });
        let result = merge_ctx(Some(&user), runtime, false).unwrap();

        let merged = result.merged_ctx.as_object().unwrap();
        // User non-colliding key preserved
        assert_eq!(merged.get("custom"), Some(&json!("value")));
        // Runtime top-level key present
        assert_eq!(merged.get("today"), Some(&json!("2024-06-15")));
        // Nested deep merge: user's "author" preserved, runtime's "version" wins
        let meta = merged.get("meta").unwrap().as_object().unwrap();
        assert_eq!(meta.get("author"), Some(&json!("Alice")));
        assert_eq!(meta.get("version"), Some(&json!("2.0")));
        assert_eq!(meta.get("generated"), Some(&json!(true)));
    }
}
