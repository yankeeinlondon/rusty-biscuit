//! F2/L1: the real Darkmatter producers of `command/*`, `changes/*`, and `output/*` send a typed
//! `reason` token and only the facts their producer index claims, and the
//! shipped templates render them without the fallback message.

use std::sync::Arc;

use darkmatter::effects::EffectError;
use darkmatter::markdown::MarkdownError;
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::compose::setters::SetterFailure;
use darkmatter::user_events::UserEvent;
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;

const FALLBACK: &str = "The message for this event could not be prepared.";

/// The first classified record of `error`, checked against `producer`'s
/// claim, with its code and token, and rendered by its own template.
fn proven(producer: &str, error: &(dyn std::error::Error + 'static), code: &str, reason: &str) -> (EventOccurrence, Arc<UserEvent>) {
    let records = error_diagnostics(error);
    let occurrence = records.iter().find_map(|record| record.event.occurrence().cloned())
        .unwrap_or_else(|| panic!("{error} has no occurrence: {records:#?}"));
    assert_eq!(occurrence.facts().classification.as_str(), code, "{error}");
    assert_eq!(occurrence.facts().detail()["reason"], reason, "{error}: {:#?}", occurrence.facts().detail());
    check_occurrence(producer, &occurrence).unwrap_or_else(|mismatch| panic!("{error}: {mismatch}"));
    let event = occurrence.finished();
    assert_ne!(event.title(), code, "the title fell back to the bare code");
    assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
    assert!(!event.message().contains(&error.to_string()), "the native message is quoted: {}", event.message());
    (occurrence, event)
}

#[test]
fn a_post_effect_url_the_parser_refuses_quotes_only_the_parser() {
    let parse = url::Url::parse("not a url").unwrap_err();
    let (occurrence, event) = proven("darkmatter.execution.results", &EffectError::InvalidUrl(parse), "command/malformed-url", "invalid_url");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["operation"], "post");
    assert_eq!(detail["parser_message"], parse.to_string());
    assert!(event.message().contains("The URL of a post effect cannot be read"), "{}", event.message());
}

#[test]
fn a_post_effect_to_an_unsupported_scheme_names_the_scheme_and_url() {
    let error = EffectError::Network {
        url: "ftp://example.com/hook".into(),
        source: biscuit_file::FetchError::UnsupportedScheme("ftp".into()),
    };
    let (occurrence, event) = proven("darkmatter.execution.results", &error, "command/malformed-url", "unsupported_scheme");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["scheme"].as_str(), detail["url"].as_str()), (Some("ftp"), Some("ftp://example.com/hook")));
    assert!(detail.get("failure").is_none(), "{detail:#?}");
    assert_eq!(event.title(), "Unsupported URL Scheme: ftp");
}

#[test]
fn strict_render_refusals_send_the_renderer_operands() {
    use renderable::browser::{FeatureResolveError, PageFeature};
    use renderable::target::RenderTarget;
    use renderable::tree::RenderError;
    let cases = [
        (RenderError::Unsupported { label: "raw HTML block".into() }, "render_unsupported"),
        (RenderError::LossyRejected { message: "the table's column spans".into() }, "render_lossy"),
        (RenderError::FeatureResolution(FeatureResolveError::UnresolvedFeature { feature: PageFeature::DarkMode, target: RenderTarget::Browser }),
            "feature_unresolved"),
        (RenderError::FeatureResolution(FeatureResolveError::HeadRequired { feature: PageFeature::DarkMode, target: RenderTarget::Browser }),
            "feature_head_required"),
    ];
    for (error, reason) in cases {
        let (occurrence, event) = proven("darkmatter.execution.results", &MarkdownError::RenderTree(error), "output/invalid-value", reason);
        let detail = occurrence.facts().detail();
        match reason {
            "render_unsupported" => assert!(event.message().contains("raw HTML block"), "{}", event.message()),
            "render_lossy" => assert_eq!(detail["renderer_message"], "the table's column spans"),
            _ => assert_eq!((detail["feature"].as_str(), detail["target"].as_str()), (Some(PageFeature::DarkMode.name()), Some("browser"))),
        }
    }
}

#[test]
fn a_setter_value_with_a_duplicate_key_names_the_key() {
    let error = MarkdownError::Setter {
        argument: "style={ width: 4, width: 6 }".into(), path: "style".into(), reason: "duplicate key `width` in the value".into(),
        failure: Box::new(SetterFailure::Value(simplified_schema::SetterValueError::DuplicateKey { key: "width".into() })),
        document: Some("child.md".into()),
    };
    let (occurrence, event) = proven("darkmatter.document_events.setters", &error, "command/malformed", "duplicate_key");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["key"].as_str(), detail["property"].as_str(), detail["via"].as_str()), (Some("width"), Some("style"), Some("setter")));
    assert_eq!(event.title(), "Duplicate Key in Setter: width");
}
