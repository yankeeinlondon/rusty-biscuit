//! Frontmatter-to-plan parser for harness configuration.
//!
//! Accepts timeout-related keys and builds a typed [`HarnessPlan`].

use std::convert::Infallible;
use std::path::Path;
use std::time::Duration;

use serde_json::{Map, Value};
use tracing::debug;

use crate::harness::error::HarnessError;
use crate::harness::model::HarnessPlan;
use crate::harness::timeout::{format_duration, parse_timeout};

/// Harness-relevant frontmatter keys.
const HARNESS_KEYS: &[&str] = &[
    "timeout",
    "step_timeout",
    "timeout_warn",
    "step_timeout_warn",
];

/// Check whether composed frontmatter contains any harness-relevant keys.
///
/// Returns `true` if any of `timeout`, `step_timeout`, `timeout_warn`, or
/// `step_timeout_warn` is present.
pub fn has_harness_properties(frontmatter: &Value) -> bool {
    let Some(obj) = frontmatter.as_object() else {
        return false;
    };
    obj.keys().any(|key| HARNESS_KEYS.contains(&key.as_str()))
}

/// Parse one harness duration without making any assumptions about its peers.
///
/// An omitted value contributes no duration. An explicit null, a non-string,
/// or an invalid duration is a refusal attributed to `key`.
///
/// ## Errors
///
/// Returns the field's shape or duration error.
pub fn parse_harness_duration(
    value: Option<&Value>,
    key: &str,
    source_path: &Path,
) -> Result<Option<Duration>, HarnessError> {
    value.map(|value| {
        let raw = value.as_str().ok_or_else(|| HarnessError::InvalidFrontmatter {
            source_path: source_path.to_path_buf(),
            property: key.to_string(),
            detail: format!("{key} must be a string (e.g. \"30s\", \"5m\")"),
        })?;
        parse_timeout(raw, source_path)
    }).transpose()
}

/// Independent results from checking known harness durations.
pub struct HarnessDurationChecks {
    /// A parsed wall-clock timeout, even if another check refused.
    pub timeout: Option<Duration>,
    /// A parsed silence timeout, even if another check refused.
    pub step_timeout: Option<Duration>,
    /// Each refusal in validation order, paired with the field it judges.
    pub refusals: Vec<(&'static str, HarnessError)>,
}

/// Check every known duration and check a relationship only when both of
/// its operands parsed. Omit unresolved values when passing frontmatter.
pub fn check_harness_durations(frontmatter: &Map<String, Value>, source_path: &Path) -> HarnessDurationChecks {
    let mut refusals = Vec::new();
    let plan = match read_harness_plan(frontmatter, source_path, |key, error| {
        refusals.push((key, error));
        Ok::<(), Infallible>(())
    }) {
        Ok(plan) => plan,
        Err(never) => match never {},
    };
    HarnessDurationChecks { timeout: plan.timeout, step_timeout: plan.step_timeout, refusals }
}

/// Retain where `text` wrote the duration `error` refuses, so a real run
/// shows the value a dry run shows. `text` is the document `frontmatter`
/// was composed from, and `supplied` the top-level keys the run layered
/// over it.
///
/// Unchanged for any other failure, for a key in `supplied`, and unless
/// `text` writes under that key the very string `frontmatter` holds: a
/// duration a setter, an expression, or a lifecycle action produced has no
/// site in the document.
#[must_use]
pub fn locate_timeout_refusal(
    error: HarnessError,
    frontmatter: &Value,
    text: &str,
    supplied: &std::collections::BTreeSet<String>,
) -> HarnessError {
    use darkmatter::user_events::source::{CapturedSite, authored_path};

    let HarnessError::InvalidTimeout { source_path, raw, detail, site: None } = error else {
        return error;
    };
    let site = frontmatter.as_object().and_then(|frontmatter| {
        // The first refusal in validation order is the one the parse returned.
        let (key, _) = check_harness_durations(frontmatter, &source_path).refusals.into_iter().next()?;
        let held = frontmatter.get(key)?.as_str()?;
        if supplied.contains(key) {
            return None;
        }
        let source: std::sync::Arc<str> = std::sync::Arc::from(text);
        let written = CapturedSite::frontmatter_property(None, std::sync::Arc::clone(&source), &authored_path(key)?)?;
        let lexical = written.value_text()?;
        let start = written.marked().end.checked_sub(lexical.len())?;
        let unquoted = ['"', '\'']
            .into_iter()
            .find_map(|quote| lexical.strip_prefix(quote)?.strip_suffix(quote))
            .unwrap_or(lexical);
        if unquoted != held || source.get(start..written.marked().end) != Some(lexical) {
            return None;
        }
        CapturedSite::authored_text(Some(source_path.clone()), source, start..start).map(std::sync::Arc::new)
    });
    HarnessError::InvalidTimeout { source_path, raw, detail, site }
}

/// Parse composed frontmatter into a [`HarnessPlan`].
///
/// ## Errors
///
/// Returns the first structural or semantic refusal in validation order.
pub fn parse_harness_plan(
    frontmatter: &Value,
    source_path: &Path,
) -> Result<HarnessPlan, HarnessError> {
    let obj = frontmatter
        .as_object()
        .ok_or_else(|| HarnessError::InvalidFrontmatter {
            source_path: source_path.to_path_buf(),
            property: "(root)".to_string(),
            detail: "frontmatter must be an object".to_string(),
        })?;
    let plan = read_harness_plan(obj, source_path, |_, error| Err(error))?;
    debug!(
        source = %source_path.display(),
        timeout_secs = plan.timeout.map(|d| d.as_secs()),
        "parsed harness plan",
    );
    Ok(plan)
}

/// The live launcher stops at the first refusal. The passive check retains
/// later evidence by returning success from its refusal handler.
fn read_harness_plan<E, F>(
    frontmatter: &Map<String, Value>,
    source_path: &Path,
    mut refuse: F,
) -> Result<HarnessPlan, E>
where
    F: FnMut(&'static str, HarnessError) -> Result<(), E>,
{
    let read = |key: &'static str, refuse: &mut F| match parse_harness_duration(frontmatter.get(key), key, source_path) {
        Ok(duration) => Ok(duration),
        Err(error) => {
            refuse(key, error)?;
            Ok(None)
        }
    };

    let timeout = read("timeout", &mut refuse)?;
    let step_timeout = read("step_timeout", &mut refuse)?;
    if let (Some(step), Some(total)) = (step_timeout, timeout)
        && step > total
    {
        refuse("step_timeout", HarnessError::InvalidTimeout {
            source_path: source_path.to_path_buf(),
            raw: format_duration(step),
            detail: format!(
                "step_timeout ({}) must not exceed timeout ({})",
                format_duration(step),
                format_duration(total),
            ),
            site: None,
        })?;
    }

    let timeout_warn = read("timeout_warn", &mut refuse)?;
    let step_timeout_warn = read("step_timeout_warn", &mut refuse)?;
    if let (Some(warn), Some(hard)) = (timeout_warn, timeout)
        && warn >= hard
        && let Err(error) = refuse("timeout_warn", warning_refusal(source_path, "timeout_warn", warn, "timeout", hard))
    {
        tracing::error!(
            source_path = %source_path.display(),
            timeout_warn_secs = warn.as_secs(),
            timeout_secs = hard.as_secs(),
            "preflight rejection: timeout_warn must be less than timeout",
        );
        return Err(error);
    }
    if let (Some(warn), Some(hard)) = (step_timeout_warn, step_timeout)
        && warn >= hard
        && let Err(error) = refuse("step_timeout_warn", warning_refusal(source_path, "step_timeout_warn", warn, "step_timeout", hard))
    {
        tracing::error!(
            source_path = %source_path.display(),
            step_timeout_warn_secs = warn.as_secs(),
            step_timeout_secs = hard.as_secs(),
            "preflight rejection: step_timeout_warn must be less than step_timeout",
        );
        return Err(error);
    }

    Ok(HarnessPlan {
        source_path: source_path.to_path_buf(),
        timeout,
        step_timeout,
        timeout_warn,
        step_timeout_warn,
    })
}

fn warning_refusal(source_path: &Path, key: &str, warning: Duration, hard_key: &str, hard: Duration) -> HarnessError {
    let warning = format_duration(warning);
    let hard = format_duration(hard);
    let detail = format!("{key} ({warning}) must be less than {hard_key} ({hard})");
    HarnessError::InvalidTimeout {
        source_path: source_path.to_path_buf(),
        raw: warning,
        detail,
        site: None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use serde_json::json;

    use super::*;

    fn test_source_path() -> PathBuf {
        PathBuf::from("/tmp/test-prompt.md")
    }

    fn bare_plan(source_path: &Path) -> HarnessPlan {
        HarnessPlan {
            source_path: source_path.to_path_buf(),
            timeout: None,
            step_timeout: None,
            timeout_warn: None,
            step_timeout_warn: None,
        }
    }

    #[test]
    fn direct_bare_plan_unchanged() {
        let source = test_source_path();
        let plan = bare_plan(&source);

        assert_eq!(plan.timeout, None);
        assert_eq!(plan.step_timeout, None);
        assert_eq!(plan.timeout_warn, None);
        assert_eq!(plan.step_timeout_warn, None);
    }

    #[test]
    fn stall_timeout_is_not_a_frontmatter_property() {
        let source = test_source_path();
        let frontmatter_value = json!({ "stall_timeout": "1s" });

        assert!(!has_harness_properties(&frontmatter_value));
        let plan = parse_harness_plan(&frontmatter_value, &source).unwrap();
        assert_eq!(plan.timeout, None);
        assert_eq!(plan.step_timeout, None);
    }

    #[test]
    fn parses_timeouts() {
        let source = test_source_path();
        let frontmatter_value = json!({
            "timeout": "5m",
            "step_timeout": "30s",
            "timeout_warn": "1m",
            "step_timeout_warn": "10s",
        });

        let plan = parse_harness_plan(&frontmatter_value, &source)
            .expect("timeouts should parse");
        assert_eq!(plan.timeout, Some(std::time::Duration::from_secs(300)));
        assert_eq!(plan.step_timeout, Some(std::time::Duration::from_secs(30)));
        assert_eq!(plan.timeout_warn, Some(std::time::Duration::from_secs(60)));
        assert_eq!(plan.step_timeout_warn, Some(std::time::Duration::from_secs(10)));
    }

    #[test]
    fn rejects_step_timeout_greater_than_timeout() {
        let source = test_source_path();
        let frontmatter_value = json!({
            "timeout": "30s",
            "step_timeout": "1m",
        });

        let err = parse_harness_plan(&frontmatter_value, &source).unwrap_err();
        assert!(
            matches!(err, HarnessError::InvalidTimeout { .. }),
            "expected InvalidTimeout, got {err:?}"
        );
    }

    #[test]
    fn rejects_warn_equal_to_hard_timeout() {
        let source = test_source_path();
        let frontmatter_value = json!({
            "timeout": "30s",
            "timeout_warn": "30s",
        });

        let err = parse_harness_plan(&frontmatter_value, &source).unwrap_err();
        assert!(
            matches!(err, HarnessError::InvalidTimeout { .. }),
            "expected InvalidTimeout, got {err:?}"
        );
    }

    #[test]
    fn a_bad_duration_leaves_independent_durations_and_relationships() {
        let source = test_source_path();
        let frontmatter = json!({
            "timeout": "banana",
            "step_timeout": "30s",
            "timeout_warn": "1h",
            "step_timeout_warn": "30s",
        });
        let checks = check_harness_durations(frontmatter.as_object().unwrap(), &source);
        assert_eq!(checks.timeout, None);
        assert_eq!(checks.step_timeout, Some(Duration::from_secs(30)));
        assert!(matches!(&checks.refusals[..], [
            ("timeout", HarnessError::InvalidTimeout { raw, .. }),
            ("step_timeout_warn", HarnessError::InvalidTimeout { detail, .. }),
        ] if raw == "banana" && detail == "step_timeout_warn (30s) must be less than step_timeout (30s)"));
    }

    #[test]
    fn the_full_plan_keeps_the_existing_first_refusal() {
        let source = test_source_path();
        let frontmatter = json!({
            "timeout": "25s",
            "step_timeout": "30s",
            "timeout_warn": "banana",
            "step_timeout_warn": null,
        });
        let checks = check_harness_durations(frontmatter.as_object().unwrap(), &source);
        assert_eq!(checks.timeout, Some(Duration::from_secs(25)));
        assert_eq!(checks.step_timeout, Some(Duration::from_secs(30)));
        assert!(matches!(&checks.refusals[..], [
            ("step_timeout", HarnessError::InvalidTimeout { detail, .. }),
            ("timeout_warn", HarnessError::InvalidTimeout { raw, .. }),
            ("step_timeout_warn", HarnessError::InvalidFrontmatter { property, .. }),
        ] if detail == "step_timeout (30s) must not exceed timeout (25s)" && raw == "banana" && property == "step_timeout_warn"));
        let error = parse_harness_plan(&frontmatter, &source).unwrap_err();
        assert_eq!(error.to_string(), checks.refusals[0].1.to_string());
    }

    /// The line and caret column of the site `text` gives the refusal of
    /// `frontmatter`, when it gives one.
    fn located(frontmatter: Value, text: &str, supplied: &[&str]) -> Option<(usize, usize)> {
        let source = PathBuf::from("doc.md");
        let error = parse_harness_plan(&frontmatter, &source).unwrap_err();
        let supplied = supplied.iter().map(|key| key.to_string()).collect();
        let HarnessError::InvalidTimeout { site, .. } = locate_timeout_refusal(error, &frontmatter, text, &supplied) else {
            panic!("a timeout refusal");
        };
        let site = site?;
        assert_eq!(site.file(), Some(source.as_path()));
        Some((site.line(), site.source()[..site.caret()?].rsplit('\n').next()?.chars().count() + 1))
    }

    #[test]
    fn a_refused_duration_is_located_at_the_value_the_document_wrote() {
        assert_eq!(located(json!({"timeout": "nope"}), "---\nagent: x\ntimeout: nope\n---\nBody.\n", &[]), Some((3, 10)));
        assert_eq!(located(json!({"timeout": "5 parsecs"}), "---\ntimeout: \"5 parsecs\"\n---\n", &[]), Some((2, 10)));
    }

    #[test]
    fn a_refused_relationship_is_located_at_the_key_it_refuses() {
        let text = "---\ntimeout: 1m\nstep_timeout: 5m\n---\n";
        assert_eq!(located(json!({"timeout": "1m", "step_timeout": "5m"}), text, &[]), Some((3, 15)));
    }

    #[test]
    fn a_duration_the_document_did_not_write_has_no_site() {
        let text = "---\ntimeout: 5m\n---\nBody.\n";
        assert_eq!(located(json!({"timeout": "nope"}), text, &["timeout"]), None, "a supplied key");
        assert_eq!(located(json!({"timeout": "nope"}), text, &[]), None, "another string than the text writes");
        assert_eq!(located(json!({"timeout": "nope"}), "Body.\n", &[]), None, "no frontmatter");
    }
}
