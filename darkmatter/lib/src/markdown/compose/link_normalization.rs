//! Link Normalization operation for the compose pipeline.
//!
//! Converts absolute destinations, including generated local `file:` URLs,
//! into portable references in the Finalization stage, through
//! [`biscuit_file::PortablePath`] and its default strategy. Runs only on the
//! root document.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::markdown::Markdown;
use crate::markdown::compose::{ComposeReport, ComposeWarning};
use crate::markdown::reference::{
    ReferenceKind, ReferenceSyntax, ReferenceTarget,
    html::{
        extract_html_audio, extract_html_iframes, extract_html_images, extract_html_link_tags,
        extract_html_links, extract_html_script_blocks, extract_html_sources,
        extract_html_videos,
    },
    local::{extract_markdown_images, extract_markdown_links},
};
use crate::markdown::types::MarkdownResult;
use crate::user_events::{Classification, classification::{Config, Link, System, SystemFile}};
use biscuit_file::{
    FileResolutionContext, Finding, PathIdentity, PortabilityPreference, PortablePath, PortablePathError,
    try_forward_slash_string,
};

const STAGE: &str = "link_normalization";

/// Splits a link destination into its path and the `#fragment`, `?query`, or
/// `:line` / `:line-line` suffix that stays with the link layer.
///
/// `destination` is the parsed destination, never raw Markdown, so the only
/// colon treated as a suffix is a trailing run of line digits: a Windows drive
/// colon (`C:/x.md`) is part of the path. The `?` of a verbatim `\\?\` prefix
/// is not a query.
fn split_suffix(destination: &str) -> (&str, &str) {
    let prefix_len = [r"\\?\", "//?/"]
        .iter()
        .find(|prefix| destination.starts_with(**prefix))
        .map_or(0, |prefix| prefix.len());
    let path_end = destination[prefix_len..]
        .find(['#', '?'])
        .map_or(destination.len(), |index| prefix_len + index);
    let path = &destination[..path_end];
    let line_start = path.rfind(':').filter(|&colon| {
        let mut lines = path[colon + 1..].splitn(2, '-');
        let is_line = |part: Option<&str>| {
            part.is_some_and(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        };
        is_line(lines.next()) && lines.next().is_none_or(|end| is_line(Some(end)))
    });
    let split = line_start.unwrap_or(path_end);
    (&destination[..split], &destination[split..])
}

/// Re-spells `target` under the context's own spelling of an anchor that
/// contains it.
///
/// [`link_resolve`](super::link_resolve) canonicalizes what it writes
/// (`/private/var/…` on macOS), while the context keeps the spelling the
/// request was opened with (`/var/…`). `PortablePath` compares paths
/// lexically, so without this a target inside the document's tree would look
/// unrelated to it.
fn in_context_spelling(target: &Path, ctx: &FileResolutionContext) -> PathBuf {
    let Ok(canonical_target) = std::fs::canonicalize(target) else {
        return target.to_path_buf();
    };
    let canonical_target = PathIdentity::new(&canonical_target);
    let anchors = [Some(ctx.base_dir()), Some(ctx.cwd()), ctx.repository_root(), ctx.home_dir()];
    for anchor in anchors.into_iter().flatten() {
        if PathIdentity::new(target).starts_with(&PathIdentity::new(anchor)) {
            return target.to_path_buf();
        }
        let Ok(canonical_anchor) = std::fs::canonicalize(anchor) else {
            continue;
        };
        if let Some(rest) = canonical_target.strip_prefix(&PathIdentity::new(&canonical_anchor)) {
            return rest.iter().fold(anchor.to_path_buf(), |path, name| path.join(name));
        }
    }
    target.to_path_buf()
}

/// The spelling Darkmatter writes for a `PortablePath` result.
///
/// A composed document is Darkmatter source again, and composing it would
/// evaluate a leading `{{VAR}}` as an expression. The literal form
/// `{{{VAR}}}` composes back to `{{VAR}}`, which link resolution then reads as
/// the environment anchor, so a compose of the output reproduces it.
fn compose_spelling(reference: &str, strategy: &PortabilityPreference) -> String {
    if *strategy == PortabilityPreference::EnvRootedPath
        && let Some(rest) = reference.strip_prefix("{{")
        && let Some((name, tail)) = rest.split_once("}}")
    {
        return format!("{{{{{{{name}}}}}}}{tail}");
    }
    reference.to_string()
}

/// Normalizes absolute paths and local `file:` URLs into portable references.
///
/// This operation is the inverse of [`link_resolve`](super::link_resolve::link_resolve).
/// It runs during the Finalization phase on the root document only, with the
/// root document's file-resolution context, so relative results are relative
/// to the composed document wherever the link was authored.
///
/// Each absolute destination goes through `PortablePath` with the default
/// strategy: a verified bare tree-root path, a nearby relative link, then the
/// repository root (`&`), a
/// portable environment variable, the home directory (`~`), and the absolute
/// path last. Portable variables are those the request environment's
/// `PORTABLE_ENV_VARIABLES` declares plus
/// [`ComposeOptions::with_portable_env`]; there is no built-in set.
///
/// A `#fragment`, `?query`, or `:line` suffix is split off first and
/// reattached. Relative and sigil destinations are left alone: link
/// resolution already made every destination it could resolve absolute.
///
/// A destination is left byte-identical, with a warning, when evaluation fails
/// or when only the absolute fallback matched. The absolute-fallback warning
/// says the composed document still links to a path tied to this host (or, for
/// a Windows UNC, device, or unreducible verbatim path, that it has no faithful
/// portable spelling); [`ComposeOptions::with_absolute_fallback_warning`]
/// turns it off. This stage runs after transclusion, so preserving authored
/// text cannot retarget the link, unlike
/// [`link_resolve`](super::link_resolve::link_resolve), which errors instead.
pub fn normalize_links(
    markdown: &mut Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    report: &mut ComposeReport,
) -> MarkdownResult<()> {
    let source = options.source.clone();
    let content = markdown.content();

    let mut records = Vec::new();
    records.extend(extract_markdown_links(content, &source));
    records.extend(extract_markdown_images(content, &source));
    records.extend(extract_html_links(content, &source));
    records.extend(extract_html_images(content, &source));
    records.extend(extract_html_videos(content, &source));
    records.extend(extract_html_audio(content, &source));
    records.extend(extract_html_sources(content, &source));
    records.extend(extract_html_iframes(content, &source));
    records.extend(extract_html_link_tags(content, &source));
    records.extend(extract_html_script_blocks(content, &source));

    let mut to_normalize = Vec::new();
    for record in records {
        let Some(destination) = record.target.raw().map(str::to_string) else {
            continue;
        };
        let path_text = split_suffix(&destination).0;
        let target = match &record.target {
            ReferenceTarget::LocalPath { .. } if Path::new(path_text).is_absolute() => {
                PathBuf::from(path_text)
            }
            ReferenceTarget::OtherScheme { scheme, .. } if scheme == "file" => {
                let Some(path) = url::Url::parse(path_text)
                    .ok()
                    .and_then(|url| url.to_file_path().ok())
                else {
                    continue;
                };
                // A decoded filename must not become a link-layer suffix.
                if let Some(text) = try_forward_slash_string(&path)
                    && split_suffix(&text).0 != text
                {
                    let reason = format!("the destination {destination} was left as a file URL because its filename contains link-suffix syntax");
                    report.add_warning(preserved_destination_warning(
                        &destination, reason, "filename_suffix",
                    ));
                    continue;
                }
                path
            }
            _ => continue,
        };
        match record.kind {
            ReferenceKind::Hyperlink
            | ReferenceKind::Image
            | ReferenceKind::HtmlVideo
            | ReferenceKind::HtmlAudio
            | ReferenceKind::HtmlSource
            | ReferenceKind::HtmlIframe
            | ReferenceKind::ScriptImport
            | ReferenceKind::CssImport
            | ReferenceKind::FontImport => to_normalize.push((record, destination, target)),
            _ => {}
        }
    }

    if to_normalize.is_empty() {
        return Ok(());
    }

    // Sort by span start descending for safe in-place replacement
    to_normalize.sort_by_key(|(r, _, _)| std::cmp::Reverse(r.origin.span.start));

    // One context for the whole document: the request's, derived for the
    // source. `PortablePath` never captures process state itself.
    let ctx = options.source_file_resolution_context();
    let mut new_content = content.to_string();
    let mut applied_count = 0;
    let mut reported_names = BTreeSet::new();

    for (record, destination, target) in to_normalize {
        let (path_text, suffix) = split_suffix(&destination);
        let target = in_context_spelling(&target, &ctx);
        let portable = PortablePath::from_path(target)
            .with_portable_env(options.portable_env.iter().cloned())
            .with_ctx(&ctx);

        let result = match portable.file_reference() {
            Ok(result) => result,
            Err(error) => {
                report_invalid_names(error.findings(), &mut reported_names, report);
                let headline = error.to_string();
                let headline = headline.lines().next().unwrap_or_default();
                let reason = format!("the destination {destination} was left exactly as authored: {headline}");
                report.add_warning(normalization_failure_warning(&destination, reason, &error));
                continue;
            }
        };
        report_invalid_names(result.findings(), &mut reported_names, report);

        // Preserve the authored absolute spelling, including a file URL.
        if *result.strategy() == PortabilityPreference::AbsolutePath {
            if options.absolute_fallback_warning {
                report.add_warning(absolute_fallback_warning(&destination, path_text));
            }
            continue;
        }

        let mut replacement = format!(
            "{}{suffix}",
            compose_spelling(result.reference().raw(), result.strategy())
        );
        if let Some((start, end)) = super::find_target_range(&new_content, &record, &destination) {
            // A decoded file URL can introduce whitespace or delimiters into a
            // destination that was safe to write without angle brackets.
            if matches!(record.target, ReferenceTarget::OtherScheme { .. })
                && matches!(
                    record.origin.syntax,
                    ReferenceSyntax::MarkdownLink | ReferenceSyntax::MarkdownImage
                )
                && new_content.as_bytes().get(start.wrapping_sub(1)) != Some(&b'<')
                && replacement.chars().any(|ch| {
                    ch.is_ascii_whitespace() || matches!(ch, '(' | ')' | '<' | '>')
                })
            {
                replacement = format!("<{}>", replacement.replace('<', "\\<").replace('>', "\\>"));
            }
            new_content.replace_range(start..end, &replacement);
            applied_count += 1;
        }
    }

    report.link_normalizations_applied += applied_count;
    if applied_count > 0 {
        *markdown.content_mut() = new_content;
    }

    Ok(())
}

/// The warning for a destination that kept its absolute path because no
/// portable reference reaches it.
fn absolute_fallback_warning(destination: &str, path_text: &str) -> ComposeWarning {
    let (reason, token) = if try_forward_slash_string(Path::new(path_text)).is_none() {
        (format!(
            "the destination {destination} has no faithful portable spelling and no relative, repository, environment, or home reference reaches it; it was left exactly as authored."
        ), "no_faithful_spelling")
    } else {
        (format!(
            "no relative, repository, environment, or home reference reaches the destination {destination}, so it was left as an absolute path and the composed document still contains a link tied to this host."
        ), "no_portable_anchor")
    };
    preserved_destination_warning(destination, reason, token)
}

/// `reason` stays the compatibility warning's sentence; the event carries
/// only the typed `token`.
fn preserved_destination_warning(destination: &str, reason: String, token: &str) -> ComposeWarning {
    let detail = serde_json::json!({
        "reason": token, "reference": destination, "consequence": "preserved",
    });
    ComposeWarning::new(STAGE, reason).with_event_facts(Classification::Link(Link::NotPortable), detail)
}

fn normalization_failure_warning(destination: &str, reason: String, error: &PortablePathError) -> ComposeWarning {
    use PortablePathError::*;
    let mut detail = serde_json::json!({
        "reason": reason, "reference": destination, "consequence": "preserved",
    });
    let code = match error {
        // The probe's message is the operating system's.
        ProbeFailed { error: probe, .. } | CwdUnavailable(probe) => {
            detail = serde_json::json!({
                "reason": if matches!(error, ProbeFailed { .. }) { "probe_failed" } else { "cwd_unavailable" },
                "reference": destination, "operation": "probe", "path": biscuit_file::to_forward_slash_string(&probe.path),
                "io_kind": crate::user_events::execution::io_kind_token(probe.kind), "os_error": probe.message,
            });
            Classification::System(System::File(SystemFile::NotReadable))
        }
        RepositoryDiscoveryFailed { .. } => {
            detail = serde_json::json!({"reason": "repository_discovery_failed", "reference": destination, "operation": "probe"});
            Classification::System(System::File(SystemFile::NotReadable))
        }
        InvalidConfiguration(problem) => {
            let detail = serde_json::json!({
                "reason": configuration_problem_token(problem), "reference": destination, "consequence": "preserved",
            });
            return ComposeWarning::new(STAGE, reason).with_event_facts(Classification::Config(Config::InvalidValue), detail);
        }
        InvalidTarget { reason: problem, .. } => {
            detail["reason"] = match problem {
                biscuit_file::InvalidTarget::Relative => "relative_target",
                biscuit_file::InvalidTarget::ForeignAbsolute => "foreign_absolute_target",
            }.into();
            Classification::Link(Link::Malformed)
        }
        NoStrategyMatched { .. } | UnresolvableInput { .. }
        | NormalizationUnsupported { .. } | UnrenderableTarget { .. } => {
            detail["reason"] = match error {
                NoStrategyMatched { .. } => "no_strategy_matched",
                UnresolvableInput { .. } => "unresolvable_input",
                NormalizationUnsupported { .. } => "normalization_unsupported",
                _ => "unrenderable_target",
            }.into();
            Classification::Link(Link::NotPortable)
        }
    };
    ComposeWarning::new(STAGE, reason).with_event_facts(code, detail)
}

/// The native variant of a caller's invalid portable-path configuration.
fn configuration_problem_token(problem: &biscuit_file::ConfigurationProblem) -> &'static str {
    use biscuit_file::ConfigurationProblem::*;
    match problem {
        ContextWithCwd => "context_with_cwd",
        ContextWithBaseDir => "context_with_base_dir",
        RelativeDirectory { .. } => "relative_directory",
        BaseDirNotRepositoryRoot { .. } => "base_dir_not_repository_root",
        CwdOutsideBaseDir { .. } => "cwd_outside_base_dir",
        InvalidContext(_) => "invalid_context",
        InvalidFilter { .. } => "invalid_filter",
    }
}

/// Warns once per invalid `PORTABLE_ENV_VARIABLES` / `with_portable_env` name.
///
/// Other findings are not repeated here: a missing or non-file target is
/// reference validation's to report.
fn report_invalid_names(
    findings: &[Finding],
    reported: &mut BTreeSet<String>,
    report: &mut ComposeReport,
) {
    for finding in findings {
        if let Finding::InvalidPortableVariableName { name } = finding
            && reported.insert(name.clone())
        {
            let reason = format!(
                "{name} is not a valid portable variable name (A-Z, 0-9, and _ only); it was ignored."
            );
            let detail = serde_json::json!({
                "reason": "invalid_portable_variable_name", "name": name, "consequence": "ignored",
            });
            report.add_warning(ComposeWarning::new(STAGE, reason)
                .with_event_facts(Classification::Config(Config::InvalidValue), detail));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::compose::{
        ComposeOptions, ComposeReport, ComposeRequest, test_request, test_request_in,
    };
    use std::collections::HashMap;
    use std::fs;
    use tempfile::tempdir;

    fn options_with_repo(source: &Path) -> ComposeRequest {
        let repo = source
            .ancestors()
            .find(|path| path.join(".git").exists())
            .expect("test repository root");
        let base = source.parent().expect("source parent");
        let context = biscuit_file::FileResolutionContext::new(base)
            .with_repository_root(repo);
        test_request_in(ComposeOptions::new().with_source_file(source), context)
    }

    /// A request snapshot outside any repository whose `cwd` is a directory
    /// that is neither the target's nor an ancestor of it, so no relative
    /// preference can claim a target under `root`.
    fn detached_options(root: &Path, env: HashMap<String, String>) -> ComposeRequest {
        let elsewhere = root.join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        let snapshot = biscuit_file::FileResolutionContext::new(&elsewhere)
            .without_home_dir()
            .with_env(env);
        test_request_in(ComposeOptions::new(), snapshot)
    }

    /// A variable's value as a user would export it. A canonical Windows path
    /// is verbatim (`\\?\C:\…`), and `{{VAR}}/rest` cannot resolve under a
    /// verbatim value (see the `os` skill, Windows path spelling).
    fn env_value(path: &Path) -> String {
        biscuit_file::to_forward_slash_string(path)
    }

    fn normalize(content: &str, options: &ComposeRequest) -> (String, ComposeReport) {
        let mut md = Markdown::new(content);
        let mut report = ComposeReport::new();
        normalize_links(&mut md, options, &mut report).unwrap();
        (md.content().to_string(), report)
    }

    fn link_warnings(report: &ComposeReport) -> Vec<&str> {
        report
            .warnings
            .iter()
            .filter(|warning| warning.stage == STAGE)
            .map(|warning| warning.message.as_str())
            .collect()
    }

    fn link_event(report: &ComposeReport, code: &str) -> std::sync::Arc<crate::user_events::UserEvent> {
        let warnings: Vec<_> = report.warnings.iter().filter(|warning| warning.stage == STAGE).collect();
        assert_eq!(warnings.len(), 1, "{report:?}");
        let event = crate::markdown::compose::report_diagnostics::warning_diagnostic(warnings[0])
            .user_event().expect("normalization warning retains its verdict");
        assert_eq!(event.facts().classification.as_str(), code);
        assert_eq!(event.severity(), crate::user_events::EventSeverity::Warn);
        if code.starts_with("link/") {
            let occurrence = crate::user_events::catalog::EventOccurrence::new(event.facts().clone()).unwrap();
            crate::user_events::producer_contracts::check_occurrence("darkmatter.link_normalization.links", &occurrence)
                .unwrap_or_else(|mismatch| panic!("{mismatch}"));
            assert_ne!(event.message(), "The message for this event could not be prepared.", "{:#?}", event.facts());
        }
        event
    }

    /// A destination that is not absolute on this host keeps its spelling, and
    /// the event names the typed reason, never the normalizer's sentence.
    #[test]
    fn a_relative_normalization_target_is_a_typed_malformed_link() {
        let error = PortablePathError::InvalidTarget { target: PathBuf::from("notes.md"), reason: biscuit_file::InvalidTarget::Relative };
        let warning = normalization_failure_warning("notes.md", error.to_string(), &error);
        let event = crate::markdown::compose::report_diagnostics::warning_diagnostic(&warning).user_event().unwrap();
        assert_eq!(event.facts().classification.as_str(), "link/malformed");
        assert_eq!(event.facts().detail()["reason"], "relative_target");
        crate::user_events::producer_contracts::check_occurrence("darkmatter.link_normalization.links",
            &crate::user_events::catalog::EventOccurrence::new(event.facts().clone()).unwrap()).unwrap();
        assert!(!event.message().contains(&error.to_string()), "{}", event.message());
    }

    /// A repository with `docs/source.md` and the named files under `assets/`.
    struct RepoFixture {
        _dir: tempfile::TempDir,
        repo: PathBuf,
        source: PathBuf,
    }

    impl RepoFixture {
        fn new(assets: &[&str]) -> Self {
            let dir = tempdir().unwrap();
            let repo = dir.path().join("repo");
            fs::create_dir_all(repo.join(".git")).unwrap();
            fs::create_dir_all(repo.join("docs")).unwrap();
            fs::create_dir_all(repo.join("assets")).unwrap();
            let source = repo.join("docs").join("source.md");
            fs::write(&source, "").unwrap();
            for asset in assets {
                fs::write(repo.join("assets").join(asset), "x").unwrap();
            }
            Self { _dir: dir, repo, source }
        }

        /// The destination `link_resolve` writes: canonical, portable text.
        fn absolute(&self, relative: &str) -> String {
            let path = relative.split('/').fold(self.repo.clone(), |path, name| path.join(name));
            biscuit_file::to_forward_slash_string(&fs::canonicalize(path).unwrap())
        }
    }

    #[test]
    fn a_peer_directory_target_prefers_the_bare_root_spelling() {
        let fixture = RepoFixture::new(&["image.png"]);
        let content = format!("![img]({})\n", fixture.absolute("assets/image.png"));

        let (output, report) = normalize(&content, &options_with_repo(&fixture.source));

        assert_eq!(output, "![img](assets/image.png)\n");
        assert_eq!(report.link_normalizations_applied, 1);
        assert!(link_warnings(&report).is_empty(), "{:?}", report.warnings);
    }

    #[test]
    fn local_file_urls_become_portable_without_losing_spaces_or_suffixes() {
        let fixture = RepoFixture::new(&["image name.png"]);
        let target = url::Url::from_file_path(fixture.repo.join("assets/image name.png")).unwrap();
        let content = format!("[image]({target}#details)\n[web](https://example.com/image.png)\n");

        let (output, report) = normalize(&content, &options_with_repo(&fixture.source));

        assert_eq!(output, "[image](<assets/image name.png#details>)\n[web](https://example.com/image.png)\n");
        assert_eq!(
            extract_markdown_links(&output, &crate::markdown::compose::ComposeSource::Unknown).len(),
            2
        );
        assert_eq!(report.link_normalizations_applied, 1);
        assert!(link_warnings(&report).is_empty(), "{:?}", report.warnings);
    }

    #[test]
    fn local_file_urls_preserve_encoded_filename_delimiters() {
        let fixture = RepoFixture::new(&["section#one.md"]);
        let target = url::Url::from_file_path(fixture.repo.join("assets/section#one.md")).unwrap();
        let content = format!("[section]({target})\n");

        let (output, report) = normalize(&content, &options_with_repo(&fixture.source));

        assert_eq!(output, content);
        assert_eq!(report.link_normalizations_applied, 0);
        assert_eq!(link_warnings(&report).len(), 1);
        let event = link_event(&report, "link/not-portable");
        assert_eq!(event.facts().detail()["reference"], target.as_str());
        assert_eq!(event.facts().detail()["reason"], "filename_suffix");
        assert_eq!(event.facts().detail()["consequence"], "preserved");
    }

    /// The document's own directory is the route's origin, whatever the
    /// document's name looks like: an extensionless source (`docs/README`)
    /// is not a directory, and a dotted directory name (`v1.2`) is not a file.
    /// The bare repository-root spelling is independent of source depth.
    #[test]
    fn a_distant_target_in_the_repository_is_repository_rooted() {
        let fixture = RepoFixture::new(&["image.png"]);
        let docs = fixture.repo.join("docs").join("v1.2");
        fs::create_dir_all(&docs).unwrap();

        for source_name in ["README", "guide.md"] {
            let source_file = docs.join(source_name);
            fs::write(&source_file, "").unwrap();
            let content = format!("![img]({})\n", fixture.absolute("assets/image.png"));

            let (output, report) = normalize(&content, &options_with_repo(&source_file));

            assert_eq!(output, "![img](assets/image.png)\n", "source {source_name}");
            assert_eq!(report.link_normalizations_applied, 1, "source {source_name}");
        }
    }

    /// An absolute destination in a raw-text body is text: it keeps every
    /// byte while the same destination on an active tag is normalized.
    #[test]
    fn a_raw_text_contained_tag_keeps_its_absolute_destination() {
        let fixture = RepoFixture::new(&["image.png"]);
        let absolute = fixture.absolute("assets/image.png");
        let inert = format!("<textarea><img src=\"{absolute}\"></textarea>");
        let content = format!("Note: {inert} <img src=\"{absolute}\">\n");

        let (output, report) = normalize(&content, &options_with_repo(&fixture.source));

        assert_eq!(output, format!("Note: {inert} <img src=\"assets/image.png\">\n"));
        assert_eq!(report.link_normalizations_applied, 1);
    }

    #[test]
    fn deep_and_same_directory_targets() {
        let fixture = RepoFixture::new(&[]);
        let docs = fixture.repo.join("docs").join("deep").join("nested").join("dir");
        let images = fixture.repo.join("assets").join("images");
        fs::create_dir_all(&docs).unwrap();
        fs::create_dir_all(&images).unwrap();
        let source_file = docs.join("source.md");
        fs::write(&source_file, "").unwrap();
        fs::write(images.join("image.png"), "png").unwrap();
        fs::write(docs.join("sibling.md"), "md").unwrap();
        let content = format!(
            "[img]({})\n[sibling]({})",
            fixture.absolute("assets/images/image.png"),
            fixture.absolute("docs/deep/nested/dir/sibling.md"),
        );

        let (output, report) = normalize(&content, &options_with_repo(&source_file));

        assert_eq!(output, "[img](assets/images/image.png)\n[sibling](docs/deep/nested/dir/sibling.md)");
        assert_eq!(report.link_normalizations_applied, 2);
    }

    #[test]
    fn a_target_under_home_is_home_rooted() {
        let home = biscuit_file::home_dir().expect("Has home dir");
        let target = home.join("some_file.txt");
        let content = format!("[file]({})\n", biscuit_file::to_forward_slash_string(&target));

        let (output, report) = normalize(&content, &test_request(ComposeOptions::new()));

        assert_eq!(output, "[file](~/some_file.txt)\n");
        assert_eq!(report.link_normalizations_applied, 1);
    }

    /// The written spelling is the triple-brace literal: a composed document
    /// is Darkmatter source again, and `{{{VAR}}}` composes back to the
    /// `{{VAR}}` anchor link resolution reads.
    #[test]
    fn a_declared_portable_variable_is_written_as_an_interpolation_literal() {
        let dir = tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let project = root.join("project");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("config.json"), "{}").unwrap();
        let env = HashMap::from([(
            "PROJECT_ROOT".to_string(),
            env_value(&project),
        )]);
        let content = format!(
            "<a href=\"{}\">config</a>\n",
            biscuit_file::to_forward_slash_string(&project.join("config.json"))
        );

        let options = detached_options(&root, env).derive(|options| options.with_portable_env(["PROJECT_ROOT"]));
        let (output, report) = normalize(&content, &options);

        assert_eq!(output, "<a href=\"{{{PROJECT_ROOT}}}/config.json\">config</a>\n");
        assert_eq!(report.link_normalizations_applied, 1);
        assert!(link_warnings(&report).is_empty(), "{:?}", report.warnings);
    }

    /// `PROJECT_ROOT` and `DOCS_BASE` were built-in anchors once; now a
    /// variable is portable only when something declares it.
    #[test]
    fn no_variable_is_portable_unless_declared() {
        let dir = tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let project = root.join("project");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("config.json"), "{}").unwrap();
        let value = env_value(&project);
        let env = HashMap::from([
            ("PROJECT_ROOT".to_string(), value.clone()),
            ("DOCS_BASE".to_string(), value),
        ]);
        let destination = biscuit_file::to_forward_slash_string(&project.join("config.json"));
        let content = format!("[config]({destination})\n");

        let (output, report) = normalize(&content, &detached_options(&root, env));

        assert_eq!(output, content, "the absolute fallback rewrites nothing");
        assert_eq!(report.link_normalizations_applied, 0);
        let warnings = link_warnings(&report);
        assert_eq!(warnings.len(), 1, "only the absolute-fallback warning: {warnings:?}");
        assert!(warnings[0].contains("tied to this host"), "{warnings:?}");
    }

    /// `PORTABLE_ENV_VARIABLES` is read from the request's captured
    /// environment, not the process, and joins the option's names.
    #[test]
    fn the_captured_environment_declares_and_supplies_variables() {
        let dir = tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let config = root.join("config");
        let notes = root.join("notes");
        fs::create_dir_all(&config).unwrap();
        fs::create_dir_all(&notes).unwrap();
        fs::write(config.join("a.json"), "{}").unwrap();
        fs::write(notes.join("b.md"), "").unwrap();
        let env = HashMap::from([
            ("PORTABLE_ENV_VARIABLES".to_string(), " CAPTURED_ROOT , bad-name".to_string()),
            ("CAPTURED_ROOT".to_string(), env_value(&config)),
            ("NOTES".to_string(), env_value(&notes)),
        ]);
        let content = format!(
            "[a]({})\n[b]({})\n",
            biscuit_file::to_forward_slash_string(&config.join("a.json")),
            biscuit_file::to_forward_slash_string(&notes.join("b.md")),
        );

        let options = detached_options(&root, env).derive(|options| options.with_portable_env(["NOTES"]));
        let (output, report) = normalize(&content, &options);

        assert_eq!(output, "[a]({{{CAPTURED_ROOT}}}/a.json)\n[b]({{{NOTES}}}/b.md)\n");
        assert_eq!(report.link_normalizations_applied, 2);
        let warnings = link_warnings(&report);
        assert_eq!(warnings.len(), 1, "one warning per invalid name: {warnings:?}");
        assert!(warnings[0].contains("bad-name"), "{warnings:?}");
        let event = link_event(&report, "config/invalid-value");
        assert_eq!(event.facts().detail()["name"], "bad-name");
        assert_eq!(event.facts().detail()["consequence"], "ignored");
        let warning = report.warnings.iter().find(|warning| warning.stage == STAGE).unwrap();
        assert_config_producer_proven(warning, "invalid_portable_variable_name");
    }

    fn assert_config_producer_proven(warning: &ComposeWarning, reason: &str) {
        let record = crate::markdown::compose::report_diagnostics::warning_diagnostic(warning);
        let occurrence = record.event.occurrence().expect("a classified normalization warning");
        assert_eq!(occurrence.facts().detail()["reason"], reason);
        crate::user_events::producer_contracts::check_occurrence("darkmatter.link_normalization", occurrence)
            .unwrap_or_else(|mismatch| panic!("{mismatch}"));
        let event = occurrence.finished();
        assert_ne!(event.title(), "config/invalid-value", "the title fell back to the bare code");
        assert_ne!(event.message(), "The message for this event could not be prepared.", "{:#?}", event.facts());
    }

    /// A caller's invalid portable-path configuration keeps the link and
    /// names the configuration problem by token.
    #[test]
    fn an_invalid_portable_configuration_preserves_the_link_with_a_typed_reason() {
        let error = PortablePathError::InvalidConfiguration(biscuit_file::ConfigurationProblem::ContextWithCwd);
        let warning = normalization_failure_warning("./notes.md", error.to_string(), &error);
        assert_config_producer_proven(&warning, "context_with_cwd");
        let record = crate::markdown::compose::report_diagnostics::warning_diagnostic(&warning);
        let detail = record.event.occurrence().unwrap().facts().detail().clone();
        assert_eq!(detail["reference"], "./notes.md");
        assert_eq!(detail["consequence"], "preserved");
    }

    #[test]
    fn the_deepest_portable_variable_wins() {
        let dir = tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let parent = root.join("parent");
        let child = parent.join("child");
        fs::create_dir_all(&child).unwrap();
        fs::write(child.join("config.json"), "{}").unwrap();
        let env = HashMap::from([
            ("USER".to_string(), env_value(&parent)),
            ("USER_NAME".to_string(), env_value(&child)),
        ]);
        let content = format!(
            "[config]({})",
            biscuit_file::to_forward_slash_string(&child.join("config.json"))
        );

        let options = detached_options(&root, env).derive(|options| options.with_portable_env(["USER", "USER_NAME"]));
        let (output, _) = normalize(&content, &options);

        assert_eq!(output, "[config]({{{USER_NAME}}}/config.json)");
    }

    #[test]
    fn css_font_and_script_destinations_normalize() {
        let fixture = RepoFixture::new(&["styles.css", "font.woff2", "app.js"]);
        let content = format!(
            "<link rel=\"stylesheet\" href=\"{}\">\n<link rel=\"preload\" as=\"font\" href=\"{}\">\n<script src=\"{}\"></script>",
            fixture.absolute("assets/styles.css"),
            fixture.absolute("assets/font.woff2"),
            fixture.absolute("assets/app.js"),
        );

        let (output, report) = normalize(&content, &options_with_repo(&fixture.source));

        assert_eq!(
            output,
            "<link rel=\"stylesheet\" href=\"assets/styles.css\">\n<link rel=\"preload\" as=\"font\" href=\"assets/font.woff2\">\n<script src=\"assets/app.js\"></script>"
        );
        assert_eq!(report.link_normalizations_applied, 3);
    }

    #[test]
    fn angle_bracket_and_quoted_destinations_keep_their_delimiters() {
        let dir = tempdir().unwrap();
        let repo = dir.path().join("repo");
        fs::create_dir_all(repo.join(".git")).unwrap();
        let source_file = repo.join("source.md");
        fs::write(&source_file, "").unwrap();
        fs::write(repo.join("with (parens).md"), "").unwrap();
        fs::write(repo.join("single_quotes.md"), "").unwrap();
        let abs_parens = fs::canonicalize(repo.join("with (parens).md")).unwrap();
        let abs_quotes = fs::canonicalize(repo.join("single_quotes.md")).unwrap();
        let content = format!(
            "[link](<{}>)\n<img src='{}'>\n<a href=\"{}\" data-alt='{}'>link</a>",
            biscuit_file::to_forward_slash_string(&abs_parens),
            biscuit_file::to_forward_slash_string(&abs_quotes),
            biscuit_file::to_forward_slash_string(&abs_quotes),
            biscuit_file::to_forward_slash_string(&abs_quotes)
        );

        let (output, report) = normalize(&content, &options_with_repo(&source_file));

        assert_eq!(
            output,
            format!(
                "[link](<with (parens).md>)\n<img src='single_quotes.md'>\n<a href=\"single_quotes.md\" data-alt='{}'>link</a>",
                biscuit_file::to_forward_slash_string(&abs_quotes)
            ),
            "only destinations change; a data attribute is not a link"
        );
        assert_eq!(report.link_normalizations_applied, 3);
    }

    #[test]
    fn spaced_html_attributes_normalize() {
        let fixture = RepoFixture::new(&["image.png", "movie.mp4", "styles.css"]);
        let content = format!(
            "<a href = \"{}\">link</a>\n<img src = \"{}\">\n<video src = \"{}\"></video>\n<link href = \"{}\">",
            fixture.absolute("assets/image.png"),
            fixture.absolute("assets/image.png"),
            fixture.absolute("assets/movie.mp4"),
            fixture.absolute("assets/styles.css"),
        );

        let (output, report) = normalize(&content, &options_with_repo(&fixture.source));

        assert_eq!(
            output,
            "<a href = \"assets/image.png\">link</a>\n<img src = \"assets/image.png\">\n<video src = \"assets/movie.mp4\"></video>\n<link href = \"assets/styles.css\">"
        );
        assert_eq!(report.link_normalizations_applied, 4);
    }

    /// The suffix layer stays in Darkmatter: each suffix is split from the
    /// parsed destination and reattached to the portable reference.
    #[test]
    fn fragment_query_and_line_suffixes_are_reattached() {
        let fixture = RepoFixture::new(&["x.md", "x.rs"]);
        let x_md = fixture.absolute("assets/x.md");
        let x_rs = fixture.absolute("assets/x.rs");
        let content = format!(
            "[a]({x_md}#install)\n[b]({x_md}?plain=1)\n[c]({x_rs}:42)\n[d]({x_rs}:3-7)\n[e]({x_md}?q=1#frag)\n"
        );

        let (output, report) = normalize(&content, &options_with_repo(&fixture.source));

        assert_eq!(
            output,
            "[a](assets/x.md#install)\n[b](assets/x.md?plain=1)\n[c](assets/x.rs:42)\n[d](assets/x.rs:3-7)\n[e](assets/x.md?q=1#frag)\n"
        );
        assert_eq!(report.link_normalizations_applied, 5);
    }

    #[test]
    fn split_suffix_only_takes_trailing_line_numbers_after_a_colon() {
        assert_eq!(split_suffix("/a/x.md#h"), ("/a/x.md", "#h"));
        assert_eq!(split_suffix("/a/x.md?q#h"), ("/a/x.md", "?q#h"));
        assert_eq!(split_suffix("/a/x.rs:42"), ("/a/x.rs", ":42"));
        assert_eq!(split_suffix("/a/x.rs:3-7"), ("/a/x.rs", ":3-7"));
        assert_eq!(split_suffix("/a/x.rs:42#h"), ("/a/x.rs", ":42#h"));
        // Not line suffixes: a drive colon, a non-numeric tail, an open range.
        assert_eq!(split_suffix("C:/a/x.md"), ("C:/a/x.md", ""));
        assert_eq!(split_suffix("/a/b:c.md"), ("/a/b:c.md", ""));
        assert_eq!(split_suffix("/a/x.rs:3-"), ("/a/x.rs:3-", ""));
        assert_eq!(split_suffix("/a/x.rs:"), ("/a/x.rs:", ""));
        // A verbatim prefix's `?` is not a query.
        assert_eq!(split_suffix(r"\\?\C:\a\x.md"), (r"\\?\C:\a\x.md", ""));
        assert_eq!(split_suffix(r"\\?\C:\a\x.md#h"), (r"\\?\C:\a\x.md", "#h"));
        assert_eq!(split_suffix(r"\\?\C:\a\x.rs:9"), (r"\\?\C:\a\x.rs", ":9"));
        assert_eq!(split_suffix("//?/C:/a/x.md?q"), ("//?/C:/a/x.md", "?q"));
    }

    /// Normalizing an already-normalized document changes nothing.
    #[test]
    fn normalizing_twice_changes_nothing_the_second_time() {
        let fixture = RepoFixture::new(&["image.png", "x.md"]);
        let content = format!(
            "![img]({})\n[x]({}#h)\n",
            fixture.absolute("assets/image.png"),
            fixture.absolute("assets/x.md"),
        );
        let options = options_with_repo(&fixture.source);

        let (once, _) = normalize(&content, &options);
        let (twice, report) = normalize(&once, &options);

        assert_eq!(once, "![img](assets/image.png)\n[x](assets/x.md#h)\n");
        assert_eq!(twice, once);
        assert_eq!(report.link_normalizations_applied, 0);
    }

    /// A relative or sigil destination is what link resolution could not make
    /// absolute; normalization has no target for it and leaves it alone.
    #[test]
    fn relative_and_sigil_destinations_are_left_alone() {
        let fixture = RepoFixture::new(&["image.png"]);
        let content = "[a](../assets/image.png)\n[b](&assets/image.png)\n[c](~/x.md)\n[d](missing.md)\n";

        let (output, report) = normalize(content, &options_with_repo(&fixture.source));

        assert_eq!(output, content);
        assert_eq!(report.link_normalizations_applied, 0);
        assert!(link_warnings(&report).is_empty(), "{:?}", report.warnings);
    }

    /// A target outside the fallback tree, with no home or portable
    /// environment anchor, so only the absolute fallback reaches it. Returns
    /// the temporary directory, the options, and the destination text.
    fn absolute_only_fixture() -> (tempfile::TempDir, ComposeRequest, String) {
        let dir = tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let other = root.join("other");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("x.md"), "").unwrap();
        let destination = biscuit_file::to_forward_slash_string(&other.join("x.md"));
        (dir, detached_options(&root, HashMap::new()), destination)
    }

    /// Every destination form normalization rewrites, around one absolute
    /// destination `{}`.
    const DESTINATION_FORMS: [(&str, &str); 11] = [
        ("markdown link", "[x]({})\n"),
        ("markdown image", "![x]({})\n"),
        ("html link", "<a href=\"{}\">x</a>\n"),
        ("html image", "<img src=\"{}\">\n"),
        ("video", "<video src=\"{}\"></video>\n"),
        ("audio", "<audio src=\"{}\"></audio>\n"),
        ("media source", "<source src=\"{}\">\n"),
        ("iframe", "<iframe src=\"{}\"></iframe>\n"),
        ("script", "<script src=\"{}\"></script>\n"),
        ("stylesheet", "<link rel=\"stylesheet\" href=\"{}\">\n"),
        ("font", "<link rel=\"preload\" as=\"font\" href=\"{}\">\n"),
    ];

    /// A target nothing portable reaches keeps its absolute destination, and
    /// the report says the document still holds a host-tied link, whichever
    /// form carries the destination.
    #[test]
    fn the_absolute_fallback_keeps_every_destination_form_and_warns() {
        let (_dir, options, destination) = absolute_only_fixture();

        for (label, form) in DESTINATION_FORMS {
            let content = form.replace("{}", &destination);

            let (output, report) = normalize(&content, &options);

            assert_eq!(output, content, "{label}: destination was rewritten");
            assert_eq!(report.link_normalizations_applied, 0, "{label}");
            let warnings = link_warnings(&report);
            assert_eq!(warnings.len(), 1, "{label}: {warnings:?}");
            assert!(warnings[0].contains("tied to this host"), "{label}: {warnings:?}");
            assert!(warnings[0].contains(&destination), "{label}: {warnings:?}");
            let event = link_event(&report, "link/not-portable");
            assert_eq!(event.facts().detail()["reference"], destination, "{label}");
            assert_eq!(event.facts().detail()["reason"], "no_portable_anchor", "{label}");
            assert_eq!(event.facts().detail()["consequence"], "preserved", "{label}");
        }
    }

    #[test]
    fn a_suppressed_absolute_fallback_warning_keeps_the_destination_silently() {
        let (_dir, options, destination) = absolute_only_fixture();
        let options = options.derive(|options| options.with_absolute_fallback_warning(false));

        for (label, form) in DESTINATION_FORMS {
            let content = form.replace("{}", &destination);

            let (output, report) = normalize(&content, &options);

            assert_eq!(output, content, "{label}: destination was rewritten");
            assert_eq!(report.link_normalizations_applied, 0, "{label}");
            assert!(link_warnings(&report).is_empty(), "{label}: {:?}", report.warnings);
        }
    }

    /// A probe failure (here a path through a regular file) is never read as
    /// a missing file: the destination is kept and the failure reported.
    #[cfg(unix)]
    #[test]
    fn an_evaluation_failure_keeps_the_destination_and_warns() {
        let fixture = RepoFixture::new(&["image.png"]);
        let destination = format!("{}/x.md", fixture.absolute("assets/image.png"));
        let content = format!("[x]({destination})\n");

        let (output, report) = normalize(&content, &options_with_repo(&fixture.source));

        assert_eq!(output, content);
        assert_eq!(report.link_normalizations_applied, 0);
        let warnings = link_warnings(&report);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("left exactly as authored"), "{warnings:?}");
        assert!(warnings[0].contains(&destination), "{warnings:?}");
        let event = link_event(&report, "system/file/not-readable");
        assert_eq!(event.facts().detail()["reference"], destination);
        let detail = event.facts().detail();
        assert_eq!((detail["reason"].as_str(), detail["operation"].as_str()), (Some("probe_failed"), Some("probe")));
        assert_eq!(detail["io_kind"], "not_a_directory");
        assert!(detail["os_error"].as_str().is_some_and(|text| !text.is_empty()), "{detail:#?}");
        assert!(detail.get("consequence").is_none(), "{detail:#?}");
        crate::user_events::producer_contracts::check_occurrence("darkmatter.link_normalization.system",
            &crate::user_events::catalog::EventOccurrence::new(event.facts().clone()).unwrap()).unwrap();
        assert!(event.message().contains("left exactly as written"), "{}", event.message());
        assert!(!event.message().contains("left exactly as authored"), "the native sentence is not quoted: {}", event.message());
    }

    /// A canonical destination (`/private/var/…` on macOS) still routes from a
    /// context spelled the way the request was opened (`/var/…`).
    #[test]
    fn a_canonical_destination_routes_from_a_lexical_context() {
        let fixture = RepoFixture::new(&["image.png"]);
        let lexical = fixture.repo.join("assets").join("image.png");
        let canonical = fixture.absolute("assets/image.png");
        let options = options_with_repo(&fixture.source);

        for destination in [canonical, biscuit_file::to_forward_slash_string(&lexical)] {
            let (output, _) = normalize(&format!("![i]({destination})"), &options);
            assert_eq!(output, "![i](assets/image.png)", "{destination}");
        }
    }

    #[test]
    fn remote_urls_are_not_touched() {
        let content = "[link](https://example.com/page) and ![img](http://cdn.example.com/img.png)";

        let (output, report) = normalize(content, &test_request(ComposeOptions::new()));

        assert_eq!(output, content);
        assert_eq!(report.link_normalizations_applied, 0);
    }

    /// Every way a verbatim component stops meaning itself, in the spelling an
    /// author can actually put in a document.
    ///
    /// Which names survive losing `\\?\` is `biscuit-file`'s rule (its
    /// `survives_without_verbatim_prefix` tests cover each one); these
    /// fixtures prove the rule reaches this stage through every anchor.
    #[cfg(windows)]
    fn unsafe_component_fixtures() -> Vec<(&'static str, String)> {
        vec![
            ("literal dot", ".".to_string()),
            ("literal dot-dot", "..".to_string()),
            ("reserved DOS name", "CON".to_string()),
            ("reserved DOS name with extension", "com1.txt".to_string()),
            ("trailing dot", "trailing.".to_string()),
            ("trailing space", "trailing ".to_string()),
            ("invalid Win32 character", "a*b".to_string()),
            // 128 astral scalar values are 256 UTF-16 units, which is what
            // Windows measures.
            ("overlong in UTF-16 units", "🦀".repeat(128)),
        ]
    }

    /// Normalizes `content` and asserts the destination survived
    /// byte-identical with a preservation warning.
    #[cfg(windows)]
    fn assert_preserved_with_warning(content: &str, options: &ComposeRequest, label: &str) {
        let (output, report) = normalize(content, options);

        assert_eq!(output, content, "{label}: destination was rewritten");
        assert_eq!(report.link_normalizations_applied, 0, "{label}");
        assert!(
            link_warnings(&report)
                .iter()
                .any(|warning| warning.contains("left exactly as authored")),
            "{label}: expected a preservation warning, got: {:?}",
            report.warnings
        );
    }

    /// A Windows snapshot outside any repository whose `cwd` is a directory
    /// beside `root`'s contents, so only the named anchor can claim a target.
    #[cfg(windows)]
    fn env_options(root: &Path) -> ComposeRequest {
        let env = HashMap::from([(
            "PROJECT_ROOT".to_string(),
            env_value(root),
        )]);
        detached_options(root, env).derive(|options| options.with_portable_env(["PROJECT_ROOT"]))
    }

    /// As [`env_options`], but the anchor is the home directory.
    #[cfg(windows)]
    fn home_options(home: &Path) -> ComposeRequest {
        let elsewhere = home.join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        let snapshot = biscuit_file::FileResolutionContext::new(&elsewhere)
            .with_home_dir(home)
            .with_env(HashMap::new());
        test_request_in(ComposeOptions::new(), snapshot)
    }

    /// Rewriting `\\?\C:\…\repo\assets\.\image.png` relative to a document
    /// inside the repository would drop the namespace and, once re-read as an
    /// ordinary path, the literal `.` directory: a different location. Every
    /// category must survive byte-identical instead, with a warning.
    #[cfg(windows)]
    #[test]
    fn repo_anchor_preserves_every_unsafe_category() {
        // One repository and request for every category: only the
        // destination differs between them.
        let fixture = RepoFixture::new(&[]);
        // `canonicalize` yields the verbatim spelling on Windows, so the
        // destination below is a genuine descendant of the repository root.
        let verbatim_repo = fs::canonicalize(&fixture.repo).unwrap();
        let options = options_with_repo(&fixture.source);
        for (label, unsafe_name) in unsafe_component_fixtures() {
            let destination =
                format!(r"{}\assets\{unsafe_name}\image.png", verbatim_repo.display());
            assert!(
                try_forward_slash_string(Path::new(&destination)).is_none(),
                "{label}: fixture must be one `dunce` declines"
            );

            let content = format!("<img src=\"{destination}\">\n");
            assert_preserved_with_warning(&content, &options, label);
        }
    }

    /// The other half of the same rule: an anchored descendant whose only
    /// problem is length still normalizes, end to end.
    #[cfg(windows)]
    #[test]
    fn anchored_over_max_path_destination_still_normalizes() {
        let fixture = RepoFixture::new(&[]);
        let verbatim_repo = fs::canonicalize(&fixture.repo).unwrap();
        let long_name = "a".repeat(250);
        let destination = format!(r"{}\assets\{long_name}\image.png", verbatim_repo.display());
        assert!(
            try_forward_slash_string(Path::new(&destination)).is_none(),
            "fixture must exceed MAX_PATH or it proves nothing"
        );

        let content = format!("<img src=\"{destination}\">\n");
        // The source in the same long-name spelling as the destination: the
        // Windows runner's temp directory is the 8.3 `RUNNER~1`, which
        // `canonicalize` expands, and a short-name repository root would not
        // anchor the destination.
        let source = biscuit_file::canonicalize_simplified(&fixture.source).unwrap();
        let (output, report) = normalize(&content, &options_with_repo(&source));

        assert_eq!(output, format!("<img src=\"../assets/{long_name}/image.png\">\n"));
        assert_eq!(report.link_normalizations_applied, 1);
    }

    #[cfg(windows)]
    #[test]
    fn env_anchor_preserves_every_unsafe_category() {
        let dir = tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let options = env_options(&root);
        for (label, unsafe_name) in unsafe_component_fixtures() {
            let destination = format!(r"{}\docs\{unsafe_name}\f.md", root.display());
            assert!(
                try_forward_slash_string(Path::new(&destination)).is_none(),
                "{label}: fixture must be one `dunce` declines"
            );

            let content = format!("<a href=\"{destination}\">f</a>\n");
            assert_preserved_with_warning(&content, &options, label);
        }
    }

    #[cfg(windows)]
    #[test]
    fn home_anchor_preserves_every_unsafe_category() {
        let dir = tempdir().unwrap();
        let home = fs::canonicalize(dir.path()).unwrap();
        let options = home_options(&home);
        for (label, unsafe_name) in unsafe_component_fixtures() {
            let destination = format!(r"{}\docs\{unsafe_name}\f.md", home.display());
            assert!(
                try_forward_slash_string(Path::new(&destination)).is_none(),
                "{label}: fixture must be one `dunce` declines"
            );

            let content = format!("<a href=\"{destination}\">f</a>\n");
            assert_preserved_with_warning(&content, &options, label);
        }
    }

    /// The success control for [`env_anchor_preserves_every_unsafe_category`]:
    /// without it the gate cannot be told apart from a blanket refusal to
    /// anchor anything `try_forward_slash_string` declined.
    #[cfg(windows)]
    #[test]
    fn env_anchored_over_max_path_destination_still_normalizes() {
        let dir = tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let long_name = "a".repeat(250);
        let destination = format!(r"{}\docs\{long_name}\f.md", root.display());
        assert!(
            try_forward_slash_string(Path::new(&destination)).is_none(),
            "fixture must exceed MAX_PATH or it proves nothing"
        );

        let content = format!("<a href=\"{destination}\">f</a>\n");
        let (output, report) = normalize(&content, &env_options(&root));

        assert_eq!(
            output,
            format!("<a href=\"{{{{{{PROJECT_ROOT}}}}}}/docs/{long_name}/f.md\">f</a>\n")
        );
        assert_eq!(report.link_normalizations_applied, 1);
    }

    /// The success control for [`home_anchor_preserves_every_unsafe_category`].
    #[cfg(windows)]
    #[test]
    fn home_anchored_over_max_path_destination_still_normalizes() {
        let dir = tempdir().unwrap();
        let home = fs::canonicalize(dir.path()).unwrap();
        let long_name = "a".repeat(250);
        let destination = format!(r"{}\docs\{long_name}\f.md", home.display());
        assert!(
            try_forward_slash_string(Path::new(&destination)).is_none(),
            "fixture must exceed MAX_PATH or it proves nothing"
        );

        let content = format!("<a href=\"{destination}\">f</a>\n");
        let (output, report) = normalize(&content, &home_options(&home));

        assert_eq!(output, format!("<a href=\"~/docs/{long_name}/f.md\">f</a>\n"));
        assert_eq!(report.link_normalizations_applied, 1);
    }

    /// Finalization runs after transclusion, so an authored destination it
    /// cannot portabilize is left exactly as written and reported: the
    /// warn-and-preserve half of the stage-specific policy whose other half is
    /// `link_resolve`'s error.
    ///
    /// The fixture is an HTML anchor because CommonMark consumes the backslash
    /// escapes in a Markdown destination. It is a verbatim path rather than a
    /// UNC one because probing `\\server\share` blocks on SMB name resolution
    /// for tens of seconds.
    #[cfg(windows)]
    #[test]
    fn declined_absolute_destination_is_preserved_and_warned() {
        let dir = tempdir().unwrap();
        let options = detached_options(dir.path(), HashMap::new());
        let content = "<a href=\"\\\\?\\C:\\repo\\.\\docs\\f.md\">f</a>\n";

        let (output, report) = normalize(content, &options);

        assert_eq!(output, content);
        assert_eq!(report.link_normalizations_applied, 0);
        assert!(
            link_warnings(&report)
                .iter()
                .any(|warning| warning.contains(r"\\?\C:\repo\.\docs\f.md")),
            "expected a preserved-destination warning, got: {:?}",
            report.warnings
        );
    }
}
