//! Link Resolve operation for the compose pipeline.
//!
//! Converts all local links in a document to absolute paths during the
//! Inline-Pre stage. This ensures that as documents are moved or transcluded,
//! their references remain valid until they are eventually normalized
//! back to portable forms in the Finalization stage.

use super::body_origin::{EditOrigin, TextEdit};
use crate::markdown::Markdown;
use crate::markdown::compose::{ComposeReport, ComposeSource};
use crate::markdown::reference::{
    ReferenceKind, ReferenceTarget,
    html::{COMPOSE_CLASSIFIERS, extract_html_groups},
    local::{extract_markdown_images_with_inert, extract_markdown_links_with_inert},
};
use crate::markdown::types::{MarkdownError, MarkdownResult};
use biscuit_file::try_forward_slash_string;
use std::path::Path;
use tracing::trace;

/// Resolves all local link targets (Markdown hyperlinks/images and
/// supported HTML embeds) to absolute paths.
///
/// ## Errors
///
/// [`MarkdownError::Transform`] when a resolved destination has no faithful
/// portable spelling (a Windows UNC, device, or unreducible verbatim path).
/// This stage runs before transclusion precisely to make child-relative links
/// absolute, so leaving the authored target in place would make it relative to
/// the root document afterwards and silently retarget the link — the reason
/// this is an error rather than the warn-and-preserve that
/// [`normalize_links`](super::link_normalization::normalize_links) applies
/// after transclusion.
#[cfg(test)]
pub fn link_resolve(
    markdown: &mut Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    report: &mut ComposeReport,
) -> MarkdownResult<()> {
    link_resolve_with_edits(markdown, options, report).map(drop)
}

/// [`link_resolve`], also returning the edits it made to the body, in order.
/// A rewritten target inside data stays data.
pub(crate) fn link_resolve_with_edits(
    markdown: &mut Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    report: &mut ComposeReport,
) -> MarkdownResult<Vec<TextEdit>> {
    let source = options.source.clone();
    let content = markdown.content();

    // 2.3 Extract local path references
    let (html_groups, inert) = extract_html_groups(content, &source, COMPOSE_CLASSIFIERS);
    let mut records = extract_markdown_links_with_inert(content, &source, &inert);
    records.extend(extract_markdown_images_with_inert(content, &source, &inert));
    records.extend(html_groups.into_iter().flatten());

    // 2.4 Filter to link-like references only
    // ReferenceKind::Hyperlink, ReferenceKind::Image cover most of them.
    // `<link>` tags yield CssImport/FontImport/Hyperlink.
    let mut to_resolve = Vec::new();
    trace!("Total records extracted: {}", records.len());
    for record in records {
        trace!(
            "Record kind: {:?}, target: {:?}",
            record.kind, record.target
        );
        match record.kind {
            ReferenceKind::Hyperlink
            | ReferenceKind::Image
            | ReferenceKind::HtmlVideo
            | ReferenceKind::HtmlAudio
            | ReferenceKind::HtmlSource
            | ReferenceKind::HtmlIframe
            | ReferenceKind::CssImport
            | ReferenceKind::ScriptImport
            | ReferenceKind::FontImport => {
                if let ReferenceTarget::LocalPath { .. } = &record.target {
                    to_resolve.push(record);
                }
            }
            _ => {}
        }
    }
    trace!("Records to resolve: {}", to_resolve.len());

    if to_resolve.is_empty() {
        return Ok(Vec::new());
    }

    // Sort by span start descending for safe in-place replacement
    to_resolve.sort_by_key(|r| std::cmp::Reverse(r.origin.span.start));

    let mut new_content = content.to_string();
    let mut applied_count = 0;
    let mut edits = Vec::new();

    let cwd = match &source {
        ComposeSource::File(path) => path.parent(),
        _ => None,
    };

    for record in to_resolve {
        let raw_target = match &record.target {
            ReferenceTarget::LocalPath { raw } => raw.to_string_lossy().to_string(),
            _ => continue,
        };

        // 2.5 Resolve to absolute path
        if let Some(abs_path) = resolve_absolute(&raw_target, cwd, options) {
            let Some(abs_path_str) = try_forward_slash_string(&abs_path) else {
                return Err(MarkdownError::NonPortableLink { reference: raw_target, resolved: abs_path });
            };

            // 2.6 Replace original link text with absolute path
            // We need to find the raw target string within the span.
            // For Markdown links [text](target), the target is at the end.
            // For HTML tags <tag attr="target">, it's inside the attribute.
            // The ReferenceRecord span is for the WHOLE tag/link.

            if let Some((start, end)) = super::find_target_range(&new_content, &record, &raw_target)
            {
                new_content.replace_range(start..end, &abs_path_str);
                edits.push(TextEdit {
                    range: start..end,
                    replacement_len: abs_path_str.len(),
                    origin: EditOrigin::Inherit,
                    bound: None,
                });
                applied_count += 1;
            }
        }
    }

    report.link_resolves_applied += applied_count;
    if applied_count > 0 {
        *markdown.content_mut() = new_content;
    }

    // Targets were rewritten end to start.
    edits.reverse();
    Ok(edits)
}

fn resolve_absolute(
    raw: &str,
    cwd: Option<&Path>,
    options: &crate::markdown::compose::ComposeRequest,
) -> Option<std::path::PathBuf> {
    if raw.starts_with("http://") || raw.starts_with("https://") {
        trace!("resolve_absolute: skipping HTTP(S) URL '{}'", raw);
        return None;
    }

    trace!("resolve_absolute called with raw: '{}'", raw);
    // A value that does not parse as a `FileReference` is not a resolvable
    // local path; leave the link untouched rather than fabricating a path.
    let file_ref = biscuit_file::FileReference::new(raw).ok()?;

    // Resolve through the shared document-backed context so relative and `@`
    // references anchor on the document directory (implicit paths
    // document-first then repository), never the ambient process CWD. Magic roots
    // live on the context, not on the reference. We intentionally do NOT use
    // resolve_relative here — link resolve's job is to produce absolute paths,
    // not make them relative again.
    let resolved = if cwd.is_some() {
        // The source's derived context, not `for_cwd(dir)`: `dir` is the
        // canonical source's parent, which may be spelled differently from
        // the tree the source was opened in.
        let resolution_ctx = options.source_file_resolution_context();
        // An existing target resolves to its matched path; a clean miss (a link
        // to a not-yet-created file) is absolutized to the FIRST shared
        // candidate — document-first for an implicit bare path — via the same
        // `FileReference` grammar execution uses, never a source-first
        // `dir.join(raw)` that would bypass shared classification. A hard
        // resolver failure (invalid context, missing anchor) leaves the link
        // untouched.
        match file_ref.resolve_in_context(&resolution_ctx) {
            Ok(Some(path)) => Some(path),
            Ok(None) => file_ref
                .candidate_plan(&resolution_ctx)
                .ok()
                .and_then(|plan| plan.into_iter().next())
                .map(|candidate| candidate.path().to_path_buf()),
            Err(_) => None,
        }
    } else {
        // A source with no document base (a string document) resolves from
        // the request directory: only an existing target can be absolutized;
        // a miss has no candidate anchor without a base.
        file_ref.resolve_in_context(options.resolution_context()).ok().flatten()
    };

    let resolved = resolved?;
    // `canonicalize` can fail on a resolved-but-since-removed (or not-yet-
    // created) path; the resolved absolute path is a correct fallback then.
    let result = biscuit_file::canonicalize_simplified(&resolved).ok().or(Some(resolved));
    trace!("resolve_absolute success: {:?}", result);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::compose::{ComposeOptions, ComposeReport, test_request, test_request_in};
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_link_resolve_markdown() {
        let dir = tempdir().unwrap();
        let file_a = dir.path().join("a.md");
        let file_b = dir.path().join("b.md");
        fs::write(&file_b, "target content").unwrap();

        let content = "[link](./b.md) and ![img](b.md)";
        let mut md = Markdown::new(content);
        let options = test_request(ComposeOptions::new().with_source_file(&file_a));
        let mut report = ComposeReport::new();

        link_resolve(&mut md, &options, &mut report).unwrap();

        let resolved_path =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&file_b).unwrap());
        assert!(md.content().contains(&format!("({})", resolved_path)));
        assert!(md.content().contains(&format!("({})", resolved_path)));
        assert_eq!(report.link_resolves_applied, 2);
    }

    #[test]
    #[serial_test::serial(darkmatter_file_cwd)]
    fn link_resolution_reuses_snapshot_home_for_nested_source() {
        let request = tempdir().unwrap();
        let nested = request.path().join("nested");
        let home = request.path().join("home");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir_all(&home).unwrap();
        let target = home.join("captured.md");
        fs::write(&target, "captured").unwrap();
        let ambient = tempdir().unwrap();
        let prior_home = std::env::var_os("HOME");

        let snapshot = biscuit_file::FileResolutionContext::new(request.path())
            .with_home_dir(&home);
        let options = test_request_in(
            ComposeOptions::new().with_source_file(nested.join("child.md")),
            snapshot,
        );
        let mut markdown = Markdown::new("[captured](~/captured.md)");
        let mut report = ComposeReport::new();
        // SAFETY: this test is serialized while mutating process-global state.
        unsafe { std::env::set_var("HOME", ambient.path()) };
        let result = link_resolve(&mut markdown, &options, &mut report);
        match prior_home {
            Some(value) => unsafe { std::env::set_var("HOME", value) },
            None => unsafe { std::env::remove_var("HOME") },
        }

        result.unwrap();
        let expected = biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&target).unwrap());
        assert!(
            markdown.content().contains(&expected),
            "{}",
            markdown.content(),
        );
        assert_eq!(report.link_resolves_applied, 1);
    }

    #[test]
    fn package_link_resolves_from_package_area_not_repository() {
        let dir = tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        gix::init(&root).unwrap();
        fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"darkmatter/lib\"]\nresolver = \"2\"\n",
        )
        .unwrap();
        let package_area = root.join("darkmatter");
        let member = package_area.join("lib");
        fs::create_dir_all(member.join("src")).unwrap();
        fs::create_dir_all(member.join("docs")).unwrap();
        fs::write(
            member.join("Cargo.toml"),
            "[package]\nname = \"fixture-darkmatter\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        )
        .unwrap();
        fs::write(member.join("src/lib.rs"), "").unwrap();
        fs::write(root.join("shared.md"), "repository decoy").unwrap();
        let package_target = package_area.join("shared.md");
        fs::write(&package_target, "package").unwrap();
        let source = member.join("docs/guide.md");
        let mut md = Markdown::new("[package](^shared.md)");
        let options = test_request(ComposeOptions::new().with_source_file(source));
        let mut report = ComposeReport::new();

        link_resolve(&mut md, &options, &mut report).unwrap();

        let expected =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&package_target).unwrap());
        assert!(
            md.content().contains(&expected),
            "{}",
            md.content(),
        );
        assert_eq!(report.link_resolves_applied, 1);
    }

    #[test]
    fn test_link_resolve_html() {
        let dir = tempdir().unwrap();
        let file_a = dir.path().join("a.md");
        let file_b = dir.path().join("b.md");
        fs::write(&file_b, "target content").unwrap();

        let content =
            r#"<a href="./b.md">link</a> and <img src="b.md"> and <iframe src="./b.md"></iframe>"#;
        let mut md = Markdown::new(content);
        let options = test_request(ComposeOptions::new().with_source_file(&file_a));
        let mut report = ComposeReport::new();

        link_resolve(&mut md, &options, &mut report).unwrap();

        let resolved_path =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&file_b).unwrap());
        assert!(md.content().contains(&format!("\"{}\"", resolved_path)));
        assert!(md.content().contains(&format!("\"{}\"", resolved_path)));
        assert!(md.content().contains(&format!("\"{}\"", resolved_path)));
        assert_eq!(report.link_resolves_applied, 3);
    }

    #[test]
    fn test_link_resolve_media() {
        let dir = tempdir().unwrap();
        let file_a = dir.path().join("a.md");
        let file_b = dir.path().join("movie.mp4");
        fs::write(&file_b, "video content").unwrap();

        let content = r#"<video src="./movie.mp4"></video><audio src="movie.mp4"></audio><source src="./movie.mp4">"#;
        let mut md = Markdown::new(content);
        let options = test_request(ComposeOptions::new().with_source_file(&file_a));
        let mut report = ComposeReport::new();

        link_resolve(&mut md, &options, &mut report).unwrap();

        let resolved_path =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&file_b).unwrap());
        assert!(md.content().contains(&format!("\"{}\"", resolved_path)));
        assert_eq!(report.link_resolves_applied, 3);
    }

    #[test]
    fn test_link_resolve_css_font_script() {
        let dir = tempdir().unwrap();
        let file_a = dir.path().join("a.md");
        let target_css = dir.path().join("styles.css");
        let target_font = dir.path().join("font.woff2");
        let target_script = dir.path().join("app.js");
        fs::write(&target_css, "body {}").unwrap();
        fs::write(&target_font, "binary...").unwrap();
        fs::write(&target_script, "console.log();").unwrap();

        let content = "<link rel=\"stylesheet\" href=\"./styles.css\">\n<link rel=\"preload\" as=\"font\" href=\"font.woff2\">\n<script src=\"./app.js\"></script>";

        let mut md = Markdown::new(content);
        let options = test_request(ComposeOptions::new().with_source_file(&file_a));
        let mut report = ComposeReport::new();

        link_resolve(&mut md, &options, &mut report).unwrap();

        let resolved_css =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&target_css).unwrap());
        let resolved_font =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&target_font).unwrap());
        let resolved_script =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&target_script).unwrap());

        assert!(
            md.content().contains(&format!("\"{}\"", resolved_css)),
            "CSS failed. Content: {}",
            md.content()
        );
        assert!(
            md.content().contains(&format!("\"{}\"", resolved_font)),
            "Font failed. Content: {}",
            md.content()
        );
        assert!(
            md.content().contains(&format!("\"{}\"", resolved_script)),
            "Script failed. Content: {}",
            md.content()
        );
        assert_eq!(report.link_resolves_applied, 3);
    }

    #[test]
    fn test_link_resolve_edge_cases() {
        let dir = tempdir().unwrap();
        let file_a = dir.path().join("a.md");
        let target_parens = dir.path().join("with (parens).md");
        let target_quotes = dir.path().join("single_quotes.md");
        let target_mixed = dir.path().join("mixed.md");
        let target_multi = dir.path().join("multi.md");

        fs::write(&target_parens, "").unwrap();
        fs::write(&target_quotes, "").unwrap();
        fs::write(&target_mixed, "").unwrap();
        fs::write(&target_multi, "").unwrap();

        // Targets appearing multiple times in the same span? Wait, the span is per element usually.
        // E.g., <a href='single_quotes.md' data-alt='single_quotes.md'>link</a>
        let content = "[link with parens](<./with (parens).md>)\n<img src='single_quotes.md'>\n<a href=\"mixed.md\" data-target='mixed.md'>mixed</a>\n<a href=\"multi.md\">multi.md is the target</a>";

        let mut md = Markdown::new(content);
        let options = test_request(ComposeOptions::new().with_source_file(&file_a));
        let mut report = ComposeReport::new();

        link_resolve(&mut md, &options, &mut report).unwrap();

        let resolved_parens =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&target_parens).unwrap());
        let resolved_quotes =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&target_quotes).unwrap());
        let resolved_mixed =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&target_mixed).unwrap());
        let resolved_multi =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&target_multi).unwrap());

        assert!(
            md.content().contains(&format!("(<{}>)", resolved_parens)),
            "Parens failed. Content: {}",
            md.content()
        );
        assert!(
            md.content().contains(&format!("'{}'", resolved_quotes)),
            "Quotes failed. Content: {}",
            md.content()
        );
        assert!(
            md.content().contains(&format!("\"{}\"", resolved_mixed)),
            "Mixed failed. Content: {}",
            md.content()
        );
        assert!(
            md.content().contains(&format!("\"{}\"", resolved_multi)),
            "Multi failed. Content: {}",
            md.content()
        );

        // Ensure "multi.md is the target" wasn't mangled, but the href was.
        assert!(
            md.content()
                .contains(&format!(">{} is the target</a>", "multi.md"))
        );

        // 4 elements
        assert_eq!(report.link_resolves_applied, 4);
    }

    #[test]
    fn test_link_resolve_non_existent() {
        let dir = tempdir().unwrap();
        let file_a = dir.path().join("a.md");
        fs::write(&file_a, "source").unwrap();

        // b.md does not exist
        let content = "[link](./b.md)";
        let mut md = Markdown::new(content);
        let options = test_request(ComposeOptions::new().with_source_file(&file_a));
        let mut report = ComposeReport::new();

        link_resolve(&mut md, &options, &mut report).unwrap();

        // `./b.md` is an EXPLICIT-relative reference: even missing, it is pinned
        // to the source directory (its sole shared candidate), so the absolute
        // shape is `<source_dir>/./b.md`. This flows through `FileReference`'s
        // candidate plan, not a private `dir.join(raw)` fallback.
        let joined = dir.path().join("./b.md");
        let resolved_path = biscuit_file::to_forward_slash_string(&joined);

        assert!(
            md.content().contains(&format!("({})", resolved_path)),
            "Non-existent failed. Content: {}",
            md.content()
        );
        assert_eq!(report.link_resolves_applied, 1);
    }

    /// A missing IMPLICIT bare reference is absolutized document-first — the
    /// same anchoring an existing implicit reference resolves with — rather than
    /// source-joined. This is the D2/D3 precedence: `link_resolve` no longer
    /// falls back to `source_dir.join(raw)` after a miss.
    #[test]
    fn test_link_resolve_non_existent_implicit_is_document_first() {
        let dir = tempdir().unwrap();
        // Plant a `.git` marker so the tempdir is a repository root distinct
        // from the nested document directory.
        std::fs::create_dir_all(dir.path().join(".git")).unwrap();
        let nested = dir.path().join("prompts");
        std::fs::create_dir_all(&nested).unwrap();
        let source = nested.join("a.md");
        std::fs::write(&source, "source").unwrap();

        // `missing.md` exists nowhere; as an implicit bare reference its shape
        // anchors on the source directory, not the repository root.
        let content = "[link](missing.md)";
        let mut md = Markdown::new(content);
        let options = test_request(ComposeOptions::new().with_source_file(&source));
        let mut report = ComposeReport::new();

        link_resolve(&mut md, &options, &mut report).unwrap();

        let repo_candidate = biscuit_file::to_forward_slash_string(&dir.path().join("missing.md"));
        let source_first = biscuit_file::to_forward_slash_string(&nested.join("missing.md"));
        assert!(
            md.content().contains(&format!("({source_first})")),
            "expected document-first shape {source_first}. Content: {}",
            md.content()
        );
        assert!(
            !md.content().contains(&format!("({repo_candidate})")),
            "must not repository-join a missing implicit reference. Content: {}",
            md.content()
        );
        assert_eq!(report.link_resolves_applied, 1);
    }

    #[test]
    fn test_link_resolve_wrong_attribute_not_replaced() {
        let dir = tempdir().unwrap();
        let file_a = dir.path().join("a.md");
        let logo = dir.path().join("logo.png");
        fs::write(&logo, "png").unwrap();

        // alt contains same path as src - should only replace src
        let content = r#"<img alt="logo.png" src="logo.png">"#;
        let mut md = Markdown::new(content);
        let options = test_request(ComposeOptions::new().with_source_file(&file_a));
        let mut report = ComposeReport::new();

        link_resolve(&mut md, &options, &mut report).unwrap();

        let resolved_path =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&logo).unwrap());

        // src should be resolved to absolute path
        assert!(
            md.content().contains(&format!("src=\"{}\"", resolved_path)),
            "src was not resolved. Content: {}",
            md.content()
        );
        // alt should remain unchanged
        assert!(
            md.content().contains(r#"alt="logo.png""#),
            "alt was incorrectly modified. Content: {}",
            md.content()
        );
        assert_eq!(report.link_resolves_applied, 1);
    }

    #[test]
    fn test_link_resolve_html_entity_in_attribute() {
        let dir = tempdir().unwrap();
        let file_a = dir.path().join("a.md");
        let target = dir.path().join("foo&bar.md");
        fs::write(&target, "content").unwrap();

        // HTML entity in href
        let content = r#"<a href="foo&amp;bar.md">link</a>"#;
        let mut md = Markdown::new(content);
        let options = test_request(ComposeOptions::new().with_source_file(&file_a));
        let mut report = ComposeReport::new();

        link_resolve(&mut md, &options, &mut report).unwrap();

        let resolved_path =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&target).unwrap());

        assert!(
            md.content().contains(&format!("\"{}\"", resolved_path)),
            "HTML entity link was not resolved. Content: {}",
            md.content()
        );
        assert_eq!(report.link_resolves_applied, 1);
    }

    #[test]
    fn test_link_resolve_nested_source_in_video() {
        let dir = tempdir().unwrap();
        let file_a = dir.path().join("a.md");
        let movie = dir.path().join("movie.mp4");
        fs::write(&movie, "video content").unwrap();

        // Nested source inside video tag
        let content = r#"<video><source src="./movie.mp4"></video>"#;
        let mut md = Markdown::new(content);
        let options = test_request(ComposeOptions::new().with_source_file(&file_a));
        let mut report = ComposeReport::new();

        link_resolve(&mut md, &options, &mut report).unwrap();

        let resolved_path =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&movie).unwrap());

        assert!(
            md.content().contains(&format!("\"{}\"", resolved_path)),
            "Nested source was not resolved. Content: {}",
            md.content()
        );
        assert_eq!(report.link_resolves_applied, 1);
    }

    #[test]
    fn test_link_resolve_html_spaced_attributes() {
        let dir = tempdir().unwrap();
        let file_a = dir.path().join("a.md");
        let file_b = dir.path().join("b.md");
        let file_movie = dir.path().join("movie.mp4");
        let file_css = dir.path().join("styles.css");
        fs::write(&file_b, "target content").unwrap();
        fs::write(&file_movie, "video content").unwrap();
        fs::write(&file_css, "body {}").unwrap();

        let content = r#"<a href = "./b.md">link</a> and <img src = "b.md"> and <video src = "./movie.mp4"></video> and <link href = "styles.css">"#;
        let mut md = Markdown::new(content);
        let options = test_request(ComposeOptions::new().with_source_file(&file_a));
        let mut report = ComposeReport::new();

        link_resolve(&mut md, &options, &mut report).unwrap();

        let resolved_b =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&file_b).unwrap());
        let resolved_movie =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&file_movie).unwrap());
        let resolved_css =
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&file_css).unwrap());

        assert!(
            md.content().contains(&format!("\"{}\"", resolved_b)),
            "Spaced href failed. Content: {}",
            md.content()
        );
        assert!(
            md.content().contains(&format!("\"{}\"", resolved_movie)),
            "Spaced video src failed. Content: {}",
            md.content()
        );
        assert!(
            md.content().contains(&format!("\"{}\"", resolved_css)),
            "Spaced link href failed. Content: {}",
            md.content()
        );
        assert_eq!(report.link_resolves_applied, 4);
    }

    /// A child-relative link whose document lives under a path with no faithful
    /// portable spelling must abort resolution, not survive it.
    ///
    /// The authored `./sibling.md` is only correct while the document stays put.
    /// This stage exists to absolutize it before transclusion moves the content
    /// under a root document, after which the same text names
    /// `<root>/sibling.md`. Returning `Ok` with the target untouched is
    /// therefore the failure this pins: the assertion on the unchanged content
    /// is what distinguishes an error from a silent retarget.
    ///
    /// The base directory is verbatim-with-a-literal-`.` rather than a UNC
    /// share so nothing here waits on SMB name resolution.
    #[cfg(windows)]
    #[test]
    fn declined_resolved_destination_errors_before_transclusion() {
        let content = "[sibling](./sibling.md)";
        let mut md = Markdown::new(content);
        let options = test_request_in(
            ComposeOptions::new().with_source_file(Path::new(r"\\?\C:\repo\.\docs\parent.md")),
            biscuit_file::FileResolutionContext::new(Path::new(r"\\?\C:\repo\.\docs")),
        );
        let mut report = ComposeReport::new();

        let err = link_resolve(&mut md, &options, &mut report).unwrap_err();

        assert!(
            matches!(
                &err,
                MarkdownError::NonPortableLink { reference, resolved }
                    if reference == "./sibling.md"
                        && resolved.to_string_lossy().contains(r"\\?\C:\repo\.\docs")
            ),
            "expected a nonportable link error naming the authored target and the declined resolution, got: {err:?}"
        );
        assert_eq!(md.content(), content);
        assert_eq!(report.link_resolves_applied, 0);
    }

    /// Only active destinations are rewritten: a tag in a raw-text body keeps
    /// every byte, and each edit names the authored target's own range.
    #[test]
    fn active_relative_html_destinations_are_rewritten_and_raw_text_tags_are_not() {
        let dir = tempdir().unwrap();
        let file_a = dir.path().join("a.md");
        let png = dir.path().join("b.png");
        let md_target = dir.path().join("b.md");
        fs::write(&png, "png").unwrap();
        fs::write(&md_target, "md").unwrap();
        let content = "Note: <textarea><img src=\"./b.png\"></textarea> <img src=\"./b.png\">\n\n<script>\nconst tag = '<a href=\"./b.md\">x</a>';\n</script>\n\n> <a\n>  href=\"./b.md\">quoted</a>\n";
        let mut md = Markdown::new(content);
        let options = test_request(ComposeOptions::new().with_source_file(&file_a));
        let mut report = ComposeReport::new();

        let edits = link_resolve_with_edits(&mut md, &options, &mut report).unwrap();

        let resolved = |path: &Path| {
            biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(path).unwrap())
        };
        let (png_abs, md_abs) = (resolved(&png), resolved(&md_target));
        assert_eq!(
            md.content(),
            format!(
                "Note: <textarea><img src=\"./b.png\"></textarea> <img src=\"{png_abs}\">\n\n<script>\nconst tag = '<a href=\"./b.md\">x</a>';\n</script>\n\n> <a\n>  href=\"{md_abs}\">quoted</a>\n"
            )
        );
        let png_at = content.rfind("./b.png").unwrap();
        let md_at = content.rfind("./b.md").unwrap();
        let ranges: Vec<_> = edits.iter().map(|edit| (edit.range.clone(), edit.replacement_len)).collect();
        assert_eq!(
            ranges,
            [(png_at..png_at + "./b.png".len(), png_abs.len()), (md_at..md_at + "./b.md".len(), md_abs.len())]
        );
        assert_eq!(report.link_resolves_applied, 2);
    }

    /// Each stage scans its own text once, whatever it rewrites: this one's
    /// edits change the text normalization reads.
    #[cfg(feature = "work-counters")]
    #[test]
    fn each_link_stage_scans_its_text_for_html_once() {
        use crate::work_counters::{Work, snapshot};

        let dir = tempdir().unwrap();
        fs::write(dir.path().join("b.png"), "png").unwrap();
        let options = test_request(ComposeOptions::new().with_source_file(dir.path().join("a.md")));
        for (content, scans) in [
            ("[l](./b.png) ![i](./b.png) <img src=\"./b.png\"> <a href=\"./b.png\">x</a>\n", 1),
            ("[l](./b.png) ![i](./b.png)\n", 0),
        ] {
            let mut md = Markdown::new(content);
            let mut report = ComposeReport::new();
            let before = snapshot();
            link_resolve_with_edits(&mut md, &options, &mut report).unwrap();
            let after_resolve = snapshot();
            assert_eq!(after_resolve.since(&before).get(Work::HtmlReferenceParse), scans, "resolve: {content}");
            assert!(report.link_resolves_applied >= 2, "{content}");
            super::super::link_normalization::normalize_links(&mut md, &options, &mut report).unwrap();
            assert_eq!(snapshot().since(&after_resolve).get(Work::HtmlReferenceParse), scans, "normalize: {content}");
        }
    }

    /// Masking a raw-text body keeps every offset: the length, each ASCII
    /// whitespace byte (CR and LF included), the tags, and the text outside
    /// the body are unchanged, and a multi-byte character becomes one `x` per
    /// byte. The link stages' spans index the unmasked text, so this is what
    /// lets a masked reader's offsets be used against it.
    #[test]
    fn masking_raw_text_bodies_preserves_offsets_and_whitespace() {
        let content = "Note: <textarea>é <img src=\"./a.png\">\r\n[b](./b.md)</textarea> <img src=\"./c.png\">\n";

        let masked = crate::markdown::reference::html::blank_raw_text_bodies(content);

        assert_eq!(
            masked,
            "Note: <textarea>xx xxxx xxxxxxxxxxxxxx\r\nxxxxxxxxxxx</textarea> <img src=\"./c.png\">\n"
        );
        assert_eq!(masked.len(), content.len());
        for (index, (original, blanked)) in content.bytes().zip(masked.bytes()).enumerate() {
            if original.is_ascii_whitespace() {
                assert_eq!(blanked, original, "whitespace at byte {index}");
            }
        }
    }

    #[test]
    fn test_link_resolve_preserves_http_urls() {
        let content = "[link](https://example.com/page) and ![img](http://cdn.example.com/img.png)";
        let mut md = Markdown::new(content);
        let options = test_request(ComposeOptions::new());
        let mut report = ComposeReport::new();

        link_resolve(&mut md, &options, &mut report).unwrap();

        assert!(
            md.content().contains("https://example.com/page"),
            "HTTPS URL was modified. Content: {}",
            md.content()
        );
        assert!(
            md.content().contains("http://cdn.example.com/img.png"),
            "HTTP URL was modified. Content: {}",
            md.content()
        );
        assert_eq!(report.link_resolves_applied, 0);
    }
}
