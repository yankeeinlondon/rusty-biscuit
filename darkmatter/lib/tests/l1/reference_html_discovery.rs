//! Which HTML and CSS references the graph discovers, and where it says each
//! one is: every shape of a tag reaches validation, wherever its attributes or
//! body fall across lines.

use std::path::{Path, PathBuf};

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{ComposeOperation, ComposeOptions, ComposeReport};
use darkmatter::markdown::reference::validate::{
    ReferenceIssue, ReferenceIssueCode, ReferenceSeverity, ReferenceValidationOptions,
    ReferenceValidationReport,
};
use darkmatter::markdown::reference::{
    ImportReference, ReferenceGraphOptions, ReferenceKind, ReferenceSyntax, ReferenceTarget, extract_document_references,
};

fn graph_options(dir: &Path) -> ReferenceGraphOptions {
    ReferenceGraphOptions::with_compose(&crate::request_support::request_at(dir, ComposeOptions::new()))
}

/// A document in a fresh directory, validated. The directory is returned to
/// keep it alive.
fn validated(text: &str) -> (tempfile::TempDir, ReferenceValidationReport) {
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "doc.md", text);
    let report = validate(&path);
    (dir, report)
}

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    path
}

fn validate(path: &Path) -> ReferenceValidationReport {
    let options = ReferenceValidationOptions::with_graph(graph_options(path.parent().unwrap()));
    Markdown::try_from(path).unwrap().validate_references(options).unwrap()
}

fn errors(report: &ReferenceValidationReport) -> Vec<&ReferenceIssue> {
    report.issues.iter().filter(|issue| issue.severity == ReferenceSeverity::Error).collect()
}

/// `text` reports one missing target: `target`, written as `syntax`, at
/// `(line, column)`.
#[track_caller]
fn assert_one_missing(text: &str, target: &str, syntax: ReferenceSyntax, position: (usize, usize)) {
    let (_dir, report) = validated(text);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{text:?}: {errors:#?}");
    let issue = errors[0];
    assert_eq!(issue.code, ReferenceIssueCode::MissingLocalTarget, "{text:?}");
    assert_eq!(issue.reference_display, target, "{text:?}");
    assert_eq!(issue.origin.syntax, syntax, "{text:?}");
    let authored = issue.origin.authored.as_ref().expect("an authored position");
    assert_eq!((authored.line, authored.column), position, "{text:?}");
}

/// One `#[test]` per shape, so a failing shape names itself.
macro_rules! missing_target_rows {
    ($($name:ident: $text:expr, $target:expr, $syntax:ident, $position:expr;)+) => {
        $(
            #[test]
            fn $name() {
                assert_one_missing($text, $target, ReferenceSyntax::$syntax, $position);
            }
        )+
    };
}

missing_target_rows! {
    anchor_on_one_line: "<a href=\"./gone.md\">text</a>\n", "./gone.md", HtmlAnchor, (1, 1);
    anchor_attribute_on_next_line: "Intro\n\n<a\n  href=\"./gone.md\">text</a>\n", "./gone.md", HtmlAnchor, (3, 1);
    image_on_one_line: "<img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (1, 1);
    image_attribute_on_next_line: "<img\n src=\"./gone.png\">\n", "./gone.png", HtmlImage, (1, 1);
    image_after_text_on_its_line: "Look: <img\n src=\"./gone.png\">\n", "./gone.png", HtmlImage, (1, 7);
    script_on_one_line: "<script src=\"./gone.js\"></script>\n", "./gone.js", HtmlScriptTag, (1, 1);
    script_attribute_on_next_line: "<script\n  src=\"./gone.js\"></script>\n", "./gone.js", HtmlScriptTag, (1, 1);
    stylesheet_on_one_line: "<link rel=\"stylesheet\" href=\"./gone.css\">\n", "./gone.css", HtmlLinkTag, (1, 1);
    stylesheet_attribute_on_next_line: "<link\n  rel=\"stylesheet\"\n  href=\"./gone.css\">\n", "./gone.css", HtmlLinkTag, (1, 1);
    css_import_inline: "<style>@import \"./gone.css\";</style>\n", "./gone.css", CssAtImport, (1, 8);
    css_import_multiline: "<style>\nbody { color: red; }\n@import \"./gone.css\";\n</style>\n", "./gone.css", CssAtImport, (3, 1);
    css_import_after_multiline_open_tag: "<style\n  media=\"print\">@import \"./gone.css\";\n</style>\n", "./gone.css", CssAtImport, (2, 17);
    css_import_after_closing_tag_lookalike: "<style>\n/* </b> */\n@import \"./gone.css\";\n</style>\n", "./gone.css", CssAtImport, (3, 1);
    css_import_in_unclosed_style: "<style>\n@import \"./gone.css\";\n", "./gone.css", CssAtImport, (2, 1);
    css_import_in_running_text: "Text <style>@import \"./gone.css\";</style>\n", "./gone.css", CssAtImport, (1, 13);
    font_face_inline: "<style>@font-face { src: url(\"./gone.woff2\"); }</style>\n", "./gone.woff2", CssFontFaceSrc, (1, 26);
    font_face_multiline: "<style>\n@font-face {\n  font-family: \"F\";\n  src: url(\"./gone.woff2\") format(\"woff2\");\n}\n</style>\n", "./gone.woff2", CssFontFaceSrc, (4, 8);
    font_face_unquoted_url: "<style>\n@font-face {\n  src: url(./gone.woff2);\n}\n</style>\n", "./gone.woff2", CssFontFaceSrc, (3, 8);
    font_face_inside_media_query: "<style>\n@media print {\n  @font-face { src: url(\"./gone.woff2\"); }\n}\n</style>\n", "./gone.woff2", CssFontFaceSrc, (3, 21);
    video_on_one_line: "<video src=\"./gone.mp4\"></video>\n", "./gone.mp4", HtmlVideoTag, (1, 1);
    video_attribute_on_next_line: "<video\n  src=\"./gone.mp4\"></video>\n", "./gone.mp4", HtmlVideoTag, (1, 1);
    audio_on_one_line: "<audio src=\"./gone.mp3\"></audio>\n", "./gone.mp3", HtmlAudioTag, (1, 1);
    audio_attribute_on_next_line: "<audio\n  src=\"./gone.mp3\"></audio>\n", "./gone.mp3", HtmlAudioTag, (1, 1);
    source_on_one_line: "<source src=\"./gone.ogg\">\n", "./gone.ogg", HtmlSourceTag, (1, 1);
    source_attribute_on_next_line: "<source\n  src=\"./gone.ogg\">\n", "./gone.ogg", HtmlSourceTag, (1, 1);
    source_nested_in_video: "<video controls>\n  <source\n    src=\"./gone.mp4\">\n</video>\n", "./gone.mp4", HtmlSourceTag, (2, 3);
    iframe_on_one_line: "<iframe src=\"./gone.html\"></iframe>\n", "./gone.html", HtmlIframeTag, (1, 1);
    iframe_attribute_on_next_line: "<iframe\n  src=\"./gone.html\"></iframe>\n", "./gone.html", HtmlIframeTag, (1, 1);

    image_inside_another_tag_on_its_line: "<p><img src=\"./gone.png\"></p>\n", "./gone.png", HtmlImage, (1, 4);
    uppercase_tag_and_attribute: "<IMG SRC=\"./gone.png\">\n", "./gone.png", HtmlImage, (1, 1);
    unquoted_attribute: "<img src=gone.png>\n", "gone.png", HtmlImage, (1, 1);
    whitespace_around_a_target: "<img src=\" ./gone.png \">\n", "./gone.png", HtmlImage, (1, 1);
    tab_after_tag_name: "<img\tsrc=\"./gone.png\">\n", "./gone.png", HtmlImage, (1, 1);
    value_on_the_line_after_its_equals: "<img src =\n  \"./gone.png\">\n", "./gone.png", HtmlImage, (1, 1);
    greater_than_in_earlier_attribute: "<img alt=\"a > b\"\n  src=\"./gone.png\">\n", "./gone.png", HtmlImage, (1, 1);

    image_in_block_quote: "> <img\n>  src=\"./gone.png\">\n", "./gone.png", HtmlImage, (1, 3);
    second_tag_line_in_block_quote: "> <div>\n> <img src=\"./gone.png\">\n> </div>\n", "./gone.png", HtmlImage, (2, 3);
    css_in_block_quote: "> <style>\n> @import \"./gone.css\";\n> </style>\n", "./gone.css", CssAtImport, (2, 3);
    font_face_in_list_item: "- <style>\n  @font-face {\n    src: url(\"./gone.woff\");\n  }\n  </style>\n", "./gone.woff", CssFontFaceSrc, (3, 10);
    crlf_line_endings: "<div>\r\n<img\r\n src=\"./gone.png\">\r\n</div>\r\n", "./gone.png", HtmlImage, (2, 1);
    crlf_css_body: "<style>\r\n\r\n@import \"./gone.css\";\r\n</style>\r\n", "./gone.css", CssAtImport, (3, 1);
    column_counts_characters_not_bytes: "<div>é <img src=\"./gone.png\"></div>\n", "./gone.png", HtmlImage, (1, 8);
    after_frontmatter: "---\ntitle: t\n---\n\n<img\n src=\"./gone.png\">\n", "./gone.png", HtmlImage, (5, 1);
}

#[test]
fn each_tag_on_a_line_is_its_own_reference_with_its_own_position() {
    let (_dir, report) = validated("<div><img src=\"./one.png\"> <img\n  src=\"./two.png\"></div>\n");
    let found: Vec<_> = errors(&report)
        .iter()
        .map(|issue| {
            let authored = issue.origin.authored.as_ref().unwrap();
            (issue.reference_display.clone(), authored.line, authored.column)
        })
        .collect();
    assert_eq!(found, [("./one.png".to_string(), 1, 6), ("./two.png".to_string(), 1, 28)]);
}

#[test]
fn every_css_target_of_a_block_keeps_its_own_position() {
    let (_dir, report) = validated(
        "<style>\n@import \"./one.css\";\n@font-face {\n  src: url(\"./two.woff\"),\n       url(\"./three.woff\");\n}\n</style>\n",
    );
    let mut found: Vec<_> = errors(&report)
        .iter()
        .map(|issue| {
            let authored = issue.origin.authored.as_ref().unwrap();
            (issue.reference_display.clone(), authored.line, authored.column)
        })
        .collect();
    found.sort_by_key(|(_, line, _)| *line);
    assert_eq!(
        found,
        [
            ("./one.css".to_string(), 2, 1),
            ("./two.woff".to_string(), 4, 8),
            ("./three.woff".to_string(), 5, 8),
        ]
    );
}

#[test]
fn a_meta_tag_is_one_inline_record_with_no_issue_in_either_shape() {
    for text in [
        "<meta name=\"author\" content=\"./not-a-file.md\">\n",
        "<meta\n  name=\"author\"\n  content=\"./not-a-file.md\">\n",
    ] {
        let (_dir, report) = validated(text);
        assert_eq!(report.issues.len(), 0, "{text:?}: {:#?}", report.issues);

        let records = extract_document_references(text).records;
        assert_eq!(records.len(), 1, "{text:?}");
        assert_eq!(records[0].kind, ReferenceKind::MetaTag);
        assert!(matches!(records[0].target, ReferenceTarget::Inline));
        assert_eq!(records[0].attributes["content"], "./not-a-file.md");
    }
}

#[test]
fn markdown_links_and_images_are_found_by_their_own_extraction() {
    assert_one_missing("[text](./gone.md)\n", "./gone.md", ReferenceSyntax::MarkdownLink, (1, 1));
    assert_one_missing("![text](./gone.png)\n", "./gone.png", ReferenceSyntax::MarkdownImage, (1, 1));
}

#[test]
fn existing_targets_pass_in_every_multiline_shape() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["a.md", "b.png", "c.js", "d.css", "e.woff", "f.mp4", "g.mp3", "h.ogg", "i.html"] {
        write(dir.path(), name, "x");
    }
    let path = write(
        dir.path(),
        "doc.md",
        "<a\n href=\"./a.md\">a</a> <img\n src=\"./b.png\">\n\n<script\n src=\"./c.js\"></script>\n\n<link\n rel=\"stylesheet\" href=\"./d.css\">\n\n<style>\n@import \"./d.css\";\n@font-face {\n  src: url(\"./e.woff\");\n}\n</style>\n\n<video\n src=\"./f.mp4\"></video> <audio\n src=\"./g.mp3\"></audio>\n\n<source\n src=\"./h.ogg\">\n\n<iframe\n src=\"./i.html\"></iframe>\n",
    );

    let report = validate(&path);

    assert_eq!(report.issues.len(), 0, "{:#?}", report.issues);
    assert_eq!(report.references_valid, report.references_scanned);
    assert!(report.references_scanned >= 9, "{}", report.references_scanned);
}

/// Markup that looks like a reference but is not one: its tag is inert.
macro_rules! not_a_reference_rows {
    ($($name:ident: $text:expr;)+) => {
        $(
            #[test]
            fn $name() {
                let (_dir, report) = validated($text);
                assert_eq!(errors(&report).len(), 0, "{:#?}", report.issues);
            }
        )+
    };
}

not_a_reference_rows! {
    tag_in_one_line_comment: "<!-- <img src=\"./gone.png\"> -->\n";
    tag_on_its_own_line_of_a_multiline_comment: "<!--\n<img src=\"./gone.png\">\n-->\n";
    tag_in_a_fence: "```html\n<img\n src=\"./gone.png\">\n```\n";
    tag_in_inline_code: "`<img src=\"./gone.png\">`\n";
    tag_in_a_line_start_script_body: "<script>\nconst tag = '<img src=\"./gone.png\">';\n</script>\n";
    tag_in_a_script_body_after_prose: "Note: <script>const tag = '<img src=\"./gone.png\">';</script>\n";
    tag_in_a_style_comment: "<style>\n/* <img src=\"./gone.png\"> */\n</style>\n";
    import_in_a_css_comment: "<style>\n/* @import \"./gone.css\"; */\n</style>\n";
    tag_in_a_textarea: "<textarea>\n<img src=\"./gone.png\">\n</textarea>\n";
    attribute_named_like_the_target_with_a_prefix: "<img data-src=\"./gone.png\">\n";
    target_text_inside_another_attribute: "<img alt='src=\"./gone.png\"'>\n";
    closing_tag: "</img>\n";
    empty_media_target: "<iframe src=\"\"></iframe>\n\n<source\n  src=\" \">\n\n<video src=\"\"></video>\n";
    empty_anchor_target: "<a href=\"\">text</a>\n";
    tag_in_an_images_alt_text: "![before <img src=\"./gone.png\"> after](https://example.invalid/a.png)\n";
    tag_in_a_fence_after_an_uppercase_closing_tag: "<STYLE>\nb {}\n</STYLE>\n\n```html\n<img src=\"./gone.png\">\n```\n";
    tag_in_a_fence_after_another_elements_closing_tag: "<pre>\ntext\n</script>\n\n```html\n<img src=\"./gone.png\">\n```\n";
    tag_in_inline_code_after_a_crlf_uppercase_closing_tag: "<SCRIPT>\r\nx()\r\n</Script>\r\n\r\n`<img src=\"./gone.png\">`\r\n";

    // A raw block ends at its closing line whatever contains it.
    tag_in_a_fence_after_an_ordered_items_raw_block: "12. <STYLE>\n    b {}\n    </STYLE>\n\n    ```html\n    <img src=\"./gone.png\">\n    ```\n";
    tag_in_a_fence_after_a_task_items_raw_block: "- [ ] x\n\n  <STYLE>\n  b {}\n  </STYLE>\n\n  ```html\n  <img src=\"./gone.png\">\n  ```\n";
    tag_in_a_fence_after_a_footnotes_raw_block: "x[^1]\n\n[^1]: A note.\n\n    <STYLE>\n    b {}\n    </STYLE>\n\n    ```html\n    <img src=\"./gone.png\">\n    ```\n";
    tag_in_a_fence_after_a_raw_block_in_a_quote_in_a_list: "- > <STYLE>\n  > b {}\n  > </STYLE>\n  >\n  > ```html\n  > <img src=\"./gone.png\">\n  > ```\n";
    tag_in_a_fence_after_a_raw_block_in_a_list_in_a_quote: "> - <STYLE>\n>   b {}\n>   </STYLE>\n>\n>   ```html\n>   <img src=\"./gone.png\">\n>   ```\n";
    tag_in_a_fence_after_a_raw_block_in_nested_quotes: "> > <STYLE>\n> > b {}\n> > </STYLE>\n> >\n> > ```html\n> > <img src=\"./gone.png\">\n> > ```\n";
    tag_in_a_fence_after_a_raw_block_in_nested_lists: "- - <STYLE>\n    b {}\n    </STYLE>\n\n    ```html\n    <img src=\"./gone.png\">\n    ```\n";
    tag_in_a_fence_after_a_tab_indented_raw_block: "-\t<STYLE>\n\tb {}\n\t</STYLE>\n\n\t```html\n\t<img src=\"./gone.png\">\n\t```\n";
    tag_in_a_fence_after_an_indented_quoted_raw_block: ">   <STYLE>\n> b {}\n> </STYLE>\n>\n> ```html\n> <img src=\"./gone.png\">\n> ```\n";
    tag_in_a_fence_after_a_quoted_mixed_case_closing_tag: "> <Style>\n> b {}\n> </sTYLE>\n>\n> ```html\n> <img src=\"./gone.png\">\n> ```\n";
    tag_in_a_fence_after_another_elements_quoted_closing_tag: "> <style>\n> b {}\n> </pre>\n>\n> ```html\n> <img src=\"./gone.png\">\n> ```\n";
    tag_in_a_fence_after_another_elements_listed_closing_tag: "- <pre>\n  text\n  </Textarea>\n\n  ```html\n  <img src=\"./gone.png\">\n  ```\n";
    tag_in_a_fence_after_a_quoted_raw_block_on_one_line: "> <STYLE>b {}</STYLE>\n>\n> ```html\n> <img src=\"./gone.png\">\n> ```\n";
    tag_in_a_fence_after_a_quoted_closing_tag_in_the_openers_attribute: "> <pre title=\"</SCRIPT>\">\n>\n> ```html\n> <img src=\"./gone.png\">\n> ```\n";
    tag_in_a_fence_after_a_crlf_quoted_raw_block: "> <STYLE>\r\n> b {}\r\n> </STYLE>\r\n>\r\n> ```html\r\n> <img src=\"./gone.png\">\r\n> ```\r\n";
    tag_in_a_fence_after_a_crlf_listed_raw_block: "- <STYLE>\r\n  b {}\r\n  </STYLE>\r\n\r\n  ```html\r\n  <img src=\"./gone.png\">\r\n  ```\r\n";
    tag_in_a_fence_after_two_quoted_raw_blocks: "> <STYLE>\n> b {}\n> </STYLE>\n>\n> <PRE>\n> x\n> </PRE>\n>\n> ```html\n> <img src=\"./gone.png\">\n> ```\n";
    tag_in_a_fence_after_a_raw_block_holding_a_processing_instruction: "> <PRE>\n> <?php é ?>\n> </PRE>\n>\n> ```html\n> <img src=\"./gone.png\">\n> ```\n";
    tag_in_a_fence_after_a_raw_block_interrupting_a_quoted_paragraph: "> text\n> <STYLE>\n> </STYLE>\n> ```html\n> <img src=\"./gone.png\">\n> ```\n";
    tag_in_a_tilde_fence_after_a_quoted_uppercase_block: "> <STYLE>\n> b {}\n> </STYLE>\n>\n> ~~~html\n> <img src=\"./gone.png\">\n> ~~~\n";
    tag_in_indented_code_after_a_quoted_uppercase_block: "> <STYLE>\n> b {}\n> </STYLE>\n>\n>     <img src=\"./gone.png\">\n";
    tag_in_indented_code_after_a_listed_uppercase_block: "- <PRE>\n  t\n  </PRE>\n\n      <img src=\"./gone.png\">\n";
    tag_in_inline_code_after_a_quoted_uppercase_block: "> <STYLE>\n> b {}\n> </STYLE>\n>\n> `<img src=\"./gone.png\">`\n";
    tag_in_inline_code_after_a_listed_uppercase_block: "- <STYLE>\n  b {}\n  </STYLE>\n\n  `<img src=\"./gone.png\">`\n";

    // A definition on one side of a raw block makes an image of its use on the other.
    tag_in_alt_text_whose_definition_precedes_an_uppercase_block: "[r]: https://example.invalid/a.png\n\n<STYLE>\nb {}\n</STYLE>\n\n![a <img src=\"./gone.png\">][r]\n";
    tag_in_alt_text_whose_definition_follows_an_uppercase_block: "![a <img src=\"./gone.png\">][r]\n\n<STYLE>\nb {}\n</STYLE>\n\n[r]: https://example.invalid/a.png\n";
    tag_in_alt_text_after_a_quoted_uppercase_block_and_definition: "> <STYLE>\n> b {}\n> </STYLE>\n>\n> [r]: https://example.invalid/a.png\n\n![a <img src=\"./gone.png\">][r]\n";
    tag_in_alt_text_before_a_quoted_uppercase_block_and_definition: "![a <img src=\"./gone.png\">][r]\n\n> <STYLE>\n> b {}\n> </STYLE>\n>\n> [r]: https://example.invalid/a.png\n";
}

/// Targets that are not local files: a media record of these must not read as
/// a missing file, and nothing here may touch the network.
macro_rules! non_file_target_rows {
    ($($name:ident: $text:expr;)+) => {
        $(
            #[test]
            fn $name() {
                let (_dir, report) = validated($text);
                assert_eq!(report.references_scanned, 1, "{:#?}", report);
                assert_eq!(errors(&report).len(), 0, "{:#?}", report.issues);
                assert!(
                    report.issues.iter().all(|issue| issue.code != ReferenceIssueCode::MissingLocalTarget),
                    "{:#?}",
                    report.issues
                );
            }
        )+
    };
}

non_file_target_rows! {
    video_remote_url: "<video\n src=\"https://example.invalid/a.mp4\"></video>\n";
    audio_protocol_relative_url: "<audio\n src=\"//example.invalid/a.mp3\"></audio>\n";
    source_data_uri: "<source\n src=\"data:audio/ogg;base64,AAAA\">\n";
    iframe_about_blank: "<iframe\n src=\"about:blank\"></iframe>\n";
    video_blob_url: "<video src=\"blob:https://example.invalid/1\"></video>\n";
    anchor_javascript_url: "<a href=\"javascript:void(0)\">x</a>\n";
}

#[test]
fn a_media_fragment_does_not_hide_a_present_target() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.mp4", "x");
    let path = write(dir.path(), "doc.md", "<video\n src=\"./a.mp4#t=10\"></video>\n");

    let report = validate(&path);

    assert_eq!(report.issues.len(), 0, "{:#?}", report.issues);
    assert_eq!(report.references_valid, 1);
}

#[test]
fn a_fragment_only_media_target_is_a_fragment_not_a_file() {
    let records = extract_document_references("<iframe\n src=\"#top\"></iframe>\n").records;
    assert_eq!(records.len(), 1);
    assert!(matches!(records[0].target, ReferenceTarget::Fragment { .. }), "{:#?}", records[0]);
}

#[test]
fn a_child_documents_recovered_records_reach_the_graph_and_the_report() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "sub/child.md",
        "<img\n src=\"./gone.png\">\n\n<style>\n@import \"./gone.css\";\n</style>\n\n<video src=\"./gone.mp4\"></video>\n",
    );
    let root = write(dir.path(), "root.md", "::file sub/child.md\n");

    let graph = Markdown::try_from(root.as_path()).unwrap().reference_graph(graph_options(dir.path())).unwrap();
    let report = validate(&root);

    let kinds: Vec<_> = graph.iter().flat_map(|node| node.local_references.records.iter().map(|r| r.kind)).collect();
    for kind in [ReferenceKind::Image, ReferenceKind::CssImport, ReferenceKind::HtmlVideo] {
        assert!(kinds.contains(&kind), "{kind:?} missing from {kinds:?}");
    }
    let found: Vec<_> = errors(&report)
        .iter()
        .map(|issue| {
            assert_eq!(issue.included_via.len(), 1, "{issue:#?}");
            let authored = issue.origin.authored.as_ref().unwrap();
            (issue.reference_display.clone(), authored.line, authored.column)
        })
        .collect();
    assert_eq!(
        found,
        [
            ("./gone.png".to_string(), 1, 1),
            ("./gone.css".to_string(), 5, 1),
            ("./gone.mp4".to_string(), 8, 1),
        ]
    );
}

#[test]
fn document_extraction_spans_index_the_text_it_was_given() {
    let body = "> <img\n>  src=\"./a.png\">\n\n<style>\n@import \"./b.css\";\n</style>\n\n<video\n src=\"./c.mp4\"></video>\n";

    let records = extract_document_references(body).records;

    let text_of = |target: &str| {
        let record = records.iter().find(|record| record.target.raw() == Some(target)).unwrap();
        (&body[record.origin.span.clone()], record.origin.line)
    };
    assert_eq!(text_of("./a.png"), ("<img\n>  src=\"./a.png\">", 1));
    assert_eq!(text_of("./b.css"), ("@import \"./b.css\"", 5));
    assert_eq!(text_of("./c.mp4"), ("<video\n src=\"./c.mp4\">", 8));
}

#[test]
fn single_document_accessors_see_multiline_blocks_and_tags() {
    let markdown = Markdown::new(
        "<style>\n@import \"./a.css\";\n@font-face {\n  src: url(\"./b.woff\");\n}\n</style>\n\n<script>\nconsole.log(1);\n</script>\n\n<script\n src=\"./c.js\"></script>\n\n<meta\n name=\"author\"\n content=\"Ken\">\n",
    );

    let inline_css = markdown.inline_css().unwrap();
    assert_eq!(inline_css.len(), 1);
    assert!(inline_css[0].css_content.contains("@font-face"), "{:?}", inline_css[0].css_content);
    assert_eq!(markdown.css_imports().unwrap()[0].record.target.raw(), Some("./a.css"));
    assert_eq!(markdown.font_imports().unwrap()[0].record.target.raw(), Some("./b.woff"));
    assert_eq!(markdown.inline_scripts().unwrap()[0].script_content, "\nconsole.log(1);\n");
    assert_eq!(markdown.script_imports().unwrap()[0].record.target.raw(), Some("./c.js"));
    assert_eq!(markdown.meta_tags().unwrap().get("author").unwrap().as_str(), "Ken");
}

#[test]
fn setting_a_meta_tag_replaces_a_multiline_tag_with_a_quoted_greater_than() {
    let mut markdown = Markdown::new("<meta content=\"a > b\"\n  name=\"author\">\n");

    let replaced = markdown.set_meta_tag("author", "Ken");

    assert_eq!(replaced, 1);
    assert_eq!(markdown.content(), "<meta name=\"author\" content=\"Ken\">\n");
}

#[test]
fn composing_keeps_a_transcluded_multiline_tags_target_correct() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "sub/a.png", "x");
    write(dir.path(), "sub/b.mp4", "x");
    write(dir.path(), "sub/child.md", "<img\n src=\"./a.png\">\n\n<video\n src=\"./b.mp4\"></video>\n");
    let root = write(dir.path(), "root.md", "::file sub/child.md\n");
    let request = crate::request_support::request_at(dir.path(), ComposeOptions::new().with_source_file(&root));

    let (composed, _report) = Markdown::try_from(root.as_path()).unwrap().compose_with(&request).unwrap();

    let content = composed.content();
    assert!(content.contains("src=\"sub/a.png\"") || content.contains("src=\"./sub/a.png\""), "{content}");
    assert!(content.contains("src=\"sub/b.mp4\"") || content.contains("src=\"./sub/b.mp4\""), "{content}");
}

#[test]
fn composing_rewrites_the_target_attribute_not_one_sharing_its_value() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "sub/a.png", "x");
    write(dir.path(), "sub/b.png", "x");
    write(
        dir.path(),
        "sub/child.md",
        "<img data-src=\"./a.png\" src=\"./a.png\">\n\n<img data-src=\"./b.png\" SRC = \"./b.png\">\n",
    );
    let root = write(dir.path(), "root.md", "::file sub/child.md\n");
    let request = crate::request_support::request_at(dir.path(), ComposeOptions::new().with_source_file(&root));

    let (composed, _report) = Markdown::try_from(root.as_path()).unwrap().compose_with(&request).unwrap();

    let content = composed.content();
    assert!(content.contains("data-src=\"./a.png\""), "{content}");
    assert!(content.contains("data-src=\"./b.png\""), "{content}");
    assert!(content.contains(" src=\"sub/a.png\"") || content.contains(" src=\"./sub/a.png\""), "{content}");
    assert!(content.contains("SRC = \"sub/b.png\"") || content.contains("SRC = \"./sub/b.png\""), "{content}");
}

/// `text` holds exactly the records `kinds` names, in order, and none of them
/// reports an issue.
#[track_caller]
fn assert_only_records(text: &str, kinds: &[ReferenceKind]) {
    let found: Vec<_> = extract_document_references(text).records.iter().map(|record| record.kind).collect();
    assert_eq!(found, kinds, "{text:?}");
    let (_dir, report) = validated(text);
    assert_eq!(report.issues.len(), 0, "{text:?}: {:#?}", report.issues);
    assert_eq!(report.references_scanned, kinds.len(), "{text:?}");
}

macro_rules! inert_text_rows {
    ($($name:ident: $text:expr => [$($kind:ident),*];)+) => {
        $(
            #[test]
            fn $name() {
                assert_only_records($text, &[$(ReferenceKind::$kind),*]);
            }
        )+
    };
}

inert_text_rows! {
    script_body_as_a_block: "<script><img src=\"./not-a-resource.png\"></script>\n" => [InlineScript];
    script_body_after_prose: "Note: <script><img src=\"./not-a-resource.png\"></script>\n" => [InlineScript];
    style_body_as_a_block: "<style><img src=\"./not-a-resource.png\"></style>\n" => [InlineCss];
    style_body_after_prose: "Note: <style><img src=\"./not-a-resource.png\"></style>\n" => [InlineCss];
    style_comment_as_a_block: "<style>/* <img src=\"./not-a-resource.png\"> */</style>\n" => [InlineCss];
    style_comment_after_prose: "Note: <style>/* <img src=\"./not-a-resource.png\"> */</style>\n" => [InlineCss];
    textarea_body_as_a_block: "<textarea><img src=\"./not-a-resource.png\"></textarea>\n" => [];
    textarea_body_after_prose: "Note: <textarea><img src=\"./not-a-resource.png\"></textarea>\n" => [];
    title_body_as_a_block: "<title><img src=\"./not-a-resource.png\"></title>\n" => [];
    title_body_after_prose: "Note: <title><img src=\"./not-a-resource.png\"></title>\n" => [];
    xmp_body_at_line_start: "<xmp><img src=\"./not-a-resource.png\"></xmp>\n" => [];
    xmp_body_after_prose: "Note: <xmp><img src=\"./not-a-resource.png\"></xmp>\n" => [];
    iframe_body_as_a_block: "<iframe><img src=\"./not-a-resource.png\"></iframe>\n" => [];
    iframe_body_after_prose: "Note: <iframe><img src=\"./not-a-resource.png\"></iframe>\n" => [];
    noembed_body_at_line_start: "<noembed><img src=\"./not-a-resource.png\"></noembed>\n" => [];
    noembed_body_after_prose: "Note: <noembed><img src=\"./not-a-resource.png\"></noembed>\n" => [];
    noframes_body_as_a_block: "<noframes><img src=\"./not-a-resource.png\"></noframes>\n" => [];
    noframes_body_after_prose: "Note: <noframes><img src=\"./not-a-resource.png\"></noframes>\n" => [];

    textarea_holding_an_anchor: "Note: <textarea><a href=\"./missing.md\">Example</a></textarea>\n" => [];
    textarea_holding_an_image: "Note: <textarea><img src=\"./missing.png\"></textarea>\n" => [];
    textarea_holding_a_script: "Note: <textarea><script src=\"./missing.js\"></script></textarea>\n" => [];
    textarea_holding_a_stylesheet: "Note: <textarea><link rel=\"stylesheet\" href=\"./missing.css\"></textarea>\n" => [];
    textarea_holding_a_video: "Note: <textarea><video src=\"./missing.mp4\"></video></textarea>\n" => [];
    textarea_holding_an_audio: "Note: <textarea><audio src=\"./missing.mp3\"></audio></textarea>\n" => [];
    textarea_holding_a_source: "Note: <textarea><source src=\"./missing.ogg\"></textarea>\n" => [];
    textarea_holding_an_iframe: "Note: <textarea><iframe src=\"./missing.html\"></iframe></textarea>\n" => [];
    textarea_holding_a_meta: "Note: <textarea><meta name=\"description\" content=\"example\"></textarea>\n" => [];
    textarea_holding_a_style_with_css_targets: "Note: <textarea><style>@import \"./missing.css\"; @font-face { src: url(\"./missing.woff\"); }</style></textarea>\n" => [];
    textarea_holding_a_markdown_link: "Note: <textarea>[example](./missing.md)</textarea>\n" => [];
    textarea_holding_a_markdown_image: "Note: <textarea>![example](./missing.png)</textarea>\n" => [];

    script_at_line_start_stays_clean: "<script>const label = '<a href=\"./draft.md\">Draft</a>';</script>\n" => [InlineScript];
    script_in_inline_code_stays_clean: "`<script>const label = '<a href=\"./draft.md\">Draft</a>';</script>`\n" => [];
    script_in_a_fence_stays_clean: "```html\n<script>const label = '<a href=\"./draft.md\">Draft</a>';</script>\n```\n" => [];

    opener_in_a_heading: "# Note <textarea>\n\n<img src=\"./gone.png\">\n\n</textarea>\n" => [];
    opener_in_a_table_cell: "| a |\n|---|\n| x <title><img src=\"./gone.png\"></title> |\n" => [];
    mixed_case_tags: "Note: <TEXTAREA><img src=\"./gone.png\"></TextArea >\n" => [];
    closer_in_inline_code_does_not_close: "Note: <textarea>`</textarea>`<img src=\"./gone.png\"></textarea>\n" => [];
    closer_in_a_fence_does_not_close: "Note: <textarea>\n\n```\n</textarea>\n```\n\n<img src=\"./gone.png\">\n\n</textarea>\n" => [];
    body_across_paragraphs: "Note: <textarea>\n\n[a](./a.md)\n\n<img src=\"./b.png\">\n\n![c](./c.png)\n\n</textarea>\n" => [];
    body_on_block_quote_lines: "> Note: <textarea>[a](./a.md)\n> <img src=\"./b.png\">\n> </textarea>\n" => [];
    crlf_body: "Note: <textarea>[a](./a.md)\r\n<img src=\"./b.png\">\r\n</textarea>\r\n" => [];
    tag_of_an_unclosed_block_element_stays_in_its_node: "<title><img src=\"./gone.png\">\n" => [];

    quoted_uppercase_style_body: "> <STYLE>\n> /* <img src=\"./gone.png\"> */\n> </STYLE>\n>\n> `<img src=\"./gone.png\">`\n" => [InlineCss];
    listed_uppercase_script_body: "- <SCRIPT>\n  '<img src=\"./gone.png\">'\n  </SCRIPT>\n\n  `<img src=\"./gone.png\">`\n" => [InlineScript];
    quoted_uppercase_textarea_body: "> <TEXTAREA>\n> <img src=\"./gone.png\">\n> </TEXTAREA>\n>\n> `<img src=\"./gone.png\">`\n" => [];
    closer_in_inline_code_after_a_quoted_uppercase_block_does_not_close: "> <PRE><textarea>\n> </PRE>\n>\n> `</textarea>` <img src=\"./gone.png\">\n\n</textarea>\n" => [];
}

missing_target_rows! {
    css_import_beside_a_comment_after_prose: "Note: <style>/* <img src=\"./gone.png\"> */ @import \"./gone.css\";</style>\n", "./gone.css", CssAtImport, (1, 43);
    css_import_on_a_block_quote_line_after_prose: "> Note: <style>\n> @import \"./gone.css\";\n> </style>\n", "./gone.css", CssAtImport, (2, 3);
    frame_target_after_prose_with_a_body: "Note: <iframe src=\"./gone.html\">[a](./a.md)</iframe>\n", "./gone.html", HtmlIframeTag, (1, 7);

    escaped_opener_leaves_a_later_tag_active: "Note: \\<textarea><img src=\"./gone.png\"></textarea>\n", "./gone.png", HtmlImage, (1, 18);
    opener_in_inline_code_leaves_a_later_tag_active: "`<textarea>` <img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (1, 14);
    closer_only_in_a_fence_leaves_later_text_active: "Note: <title>\n\n```\n</title>\n```\n\n[x](./gone.md)\n", "./gone.md", MarkdownLink, (7, 1);
    unclosed_opener_after_prose_leaves_a_later_link_active: "Use <title> here.\n\n[active](./gone.md)\n", "./gone.md", MarkdownLink, (3, 1);
    unclosed_opener_after_prose_leaves_a_later_tag_active: "Use <title> here <img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (1, 18);
    unclosed_block_opener_leaves_the_next_block_active: "<title><img src=\"./inert.png\">\n\n[active](./gone.md)\n", "./gone.md", MarkdownLink, (3, 1);
    link_that_starts_before_the_opener_stays: "[a <textarea> b](./gone.md) </textarea>\n", "./gone.md", MarkdownLink, (1, 1);

    tag_after_the_closer_in_its_block: "Note: <title>a\n\n<div></title><img src=\"./gone.png\"></div>\n", "./gone.png", HtmlImage, (3, 14);
    tag_before_the_closer_in_its_block_is_inert: "Note: <title>a\n\n<div><img src=\"./inert.png\"></title><img src=\"./gone.png\"></div>\n", "./gone.png", HtmlImage, (3, 37);
    tag_after_the_closer_on_a_later_line: "Note: <textarea>\n\n<div>\n</textarea><img\n src=\"./gone.png\">\n</div>\n", "./gone.png", HtmlImage, (4, 12);
    link_after_a_multi_paragraph_body: "Note: <textarea>\n\n[a](./a.md)\n\n</textarea>\n\n[d](./gone.md)\n", "./gone.md", MarkdownLink, (7, 1);
    tag_after_a_block_quote_body: "> Note: <textarea>[a](./a.md)\n> <img src=\"./b.png\">\n> </textarea>\n\n<img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (5, 1);
    link_after_a_crlf_body: "Note: <textarea><img src=\"./a.png\">\r\n</textarea>\r\n[x](./gone.md)\r\n", "./gone.md", MarkdownLink, (3, 1);
    tag_after_an_uppercase_closing_tag_and_a_fence: "<STYLE>\nb {}\n</STYLE>\n\n```\nx\n```\n\n<img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (9, 1);
    tag_after_two_uppercase_blocks: "<STYLE>a {}</STYLE>\n\n<PRE>\nx\n</PRE>\n\n<img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (7, 1);
    tag_after_a_quoted_uppercase_block_and_a_fence: "> <STYLE>\n> b {}\n> </STYLE>\n>\n> ```\n> x\n> ```\n>\n> <img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (9, 3);
    tag_after_a_listed_uppercase_block_and_a_fence: "- <STYLE>\n  b {}\n  </STYLE>\n\n  ```\n  x\n  ```\n\n  <img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (9, 3);
    tag_after_a_fence_holding_a_lowercase_closer: "> <STYLE>\n> b {}\n> </STYLE>\n>\n> ```html\n> <style>x</style>\n> ```\n>\n> <img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (9, 3);
    tag_after_a_fence_holding_an_unclosed_textarea: "> <STYLE>\n> b {}\n> </STYLE>\n>\n> ```html\n> <textarea>\n> ```\n>\n> <img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (9, 3);
    tag_after_a_listed_fence_holding_a_lowercase_closer: "- <SCRIPT>\n  x()\n  </SCRIPT>\n\n  ```html\n  <script>x</script>\n  ```\n\n  <img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (9, 3);
    tag_on_a_lazy_line_after_a_quoted_uppercase_block: "> <STYLE>\n> b {}\n> </STYLE>\n> para\n    <img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (5, 5);
    tag_after_a_quoted_uppercase_textarea: "> <TEXTAREA>\n> x\n> </TEXTAREA>\n>\n> `x` <img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (5, 7);
    tag_after_the_quote_holding_an_uppercase_block: "> <STYLE>\n> b {}\n> </STYLE>\n\n<img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (5, 1);
    tag_on_the_line_under_a_quoted_uppercase_block: "> <STYLE>\n> é ü?>\n> </STYLE> é\n> x <img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (4, 5);
    css_import_in_a_quoted_uppercase_style: "> <STYLE>\n> @import \"./gone.css\";\n> </STYLE>\n>\n> `</style>`\n", "./gone.css", CssAtImport, (2, 3);
    tag_after_two_raw_elements: "Note: <textarea>[a](./a.md)</textarea> and <title>[b](./b.md)</title> <img src=\"./gone.png\">\n", "./gone.png", HtmlImage, (1, 71);
}

#[test]
fn a_script_opened_after_prose_is_one_record_holding_its_whole_body() {
    let text = "Note: <script>const label = '<a href=\"./draft.md\">Draft</a>';</script>\n";

    let (_dir, report) = validated(text);

    assert_eq!(report.references_scanned, 1, "{report:#?}");
    assert_eq!(report.issues.len(), 0, "{:#?}", report.issues);
    let markdown = Markdown::new(text);
    let scripts = markdown.inline_scripts().unwrap();
    assert_eq!(scripts.len(), 1);
    assert_eq!(scripts[0].script_content, "const label = '<a href=\"./draft.md\">Draft</a>';");
}

#[test]
fn a_closer_in_a_code_span_does_not_cut_a_raw_body_short() {
    let style = "Note: <style>`</style>` @import \"./gone.css\"; </style>\n";
    assert_one_missing(style, "./gone.css", ReferenceSyntax::CssAtImport, (1, 25));

    let scripts = Markdown::new("Note: <script>`</script>` tail();</script>\n").inline_scripts().unwrap();
    assert_eq!(scripts.len(), 1);
    assert_eq!(scripts[0].script_content, "`</script>` tail();");
}

#[test]
fn a_tag_after_a_closer_on_a_long_body_line_stays_active_in_every_accessor() {
    let markdown = Markdown::new("Note: <textarea>\n\nlonger body text </textarea> <img src=\"./real.png\">\n");

    assert_eq!(markdown.inline_html_image_references().len(), 1);
}

#[test]
fn a_css_comments_tag_is_inert_while_its_import_stays_in_every_accessor() {
    let markdown = Markdown::new("Note: <style>/* <img src=\"./gone.png\"> */ @import \"./gone.css\";</style>\n");

    assert_eq!(markdown.css_imports().unwrap()[0].record.target.raw(), Some("./gone.css"));
    assert!(markdown.inline_html_image_references().is_empty());
}

#[test]
fn active_tags_after_prose_each_keep_their_own_position() {
    let (_dir, report) = validated("Text <a href=\"./gone.md\"><img src=\"./gone.png\"></a>\n");

    let found: Vec<_> = errors(&report)
        .iter()
        .map(|issue| {
            let authored = issue.origin.authored.as_ref().unwrap();
            (issue.reference_display.clone(), authored.line, authored.column)
        })
        .collect();
    assert_eq!(found, [("./gone.md".to_string(), 1, 6), ("./gone.png".to_string(), 1, 26)]);
}

#[test]
fn public_accessors_do_not_read_raw_text_as_references() {
    for text in [
        "Note: <textarea><a href=\"./a.md\">a</a><img src=\"./b.png\">[c](./c.md)![d](./d.png)<meta name=\"author\" content=\"Ken\"></textarea>\n",
        "<textarea><a href=\"./a.md\">a</a><img src=\"./b.png\">[c](./c.md)![d](./d.png)<meta name=\"author\" content=\"Ken\"></textarea>\n",
    ] {
        let markdown = Markdown::new(text);

        assert!(markdown.links().is_empty(), "{text:?}");
        assert!(markdown.image_references().is_empty(), "{text:?}");
        assert!(markdown.inline_html_links().is_empty(), "{text:?}");
        assert!(markdown.inline_html_image_references().is_empty(), "{text:?}");
        assert!(markdown.meta_tags().unwrap().is_empty(), "{text:?}");
    }
}

#[test]
fn public_accessors_keep_what_is_outside_raw_text() {
    let markdown = Markdown::new(
        "Note: <textarea>[c](./c.md)</textarea> [e](./e.md) ![f](./f.png) <a href=\"./g.md\">g</a> <img src=\"./h.png\">\n",
    );

    let hrefs: Vec<_> = markdown.links().iter().map(|link| link.href().to_string()).collect();
    let html_hrefs: Vec<_> = markdown.inline_html_links().iter().map(|link| link.href().to_string()).collect();
    assert_eq!(hrefs, ["./e.md"]);
    assert_eq!(markdown.image_references().len(), 1);
    assert_eq!(html_hrefs, ["./g.md"]);
    assert_eq!(markdown.inline_html_image_references().len(), 1);
}

#[test]
fn setting_a_meta_tag_leaves_one_in_raw_text_or_code_alone() {
    for text in [
        "Note: <textarea><meta name=\"author\" content=\"old\"></textarea>\n",
        "<textarea><meta name=\"author\" content=\"old\"></textarea>\n",
        "```html\n<meta name=\"author\" content=\"old\">\n```\n",
    ] {
        let mut markdown = Markdown::new(text);

        let replaced = markdown.set_meta_tag("author", "Ken");

        assert_eq!(replaced, 0, "{text:?}");
        assert!(markdown.content().starts_with(text), "{}", markdown.content());
        assert!(markdown.content().ends_with("<meta name=\"author\" content=\"Ken\">\n"), "{}", markdown.content());
    }
}

#[test]
fn a_file_directive_in_a_raw_body_is_still_a_composition_directive() {
    let (_dir, report) = validated("Note: <textarea>\n::file ./gone.md\n</textarea>\n");

    assert_eq!(errors(&report).len(), 1, "{:#?}", report.issues);
    assert_eq!(errors(&report)[0].reference_display, "./gone.md");
}

#[test]
fn composing_leaves_a_code_sample_after_an_uppercase_closing_tag_alone() {
    for container in [Container::Top, Container::Quote, Container::List] {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "sub/a.png", "x");
        let sample = "<img src=\"./a.png\">\n```";
        let child = container.around(&format!("<STYLE>\nb {{}}\n</STYLE>\n\n```html\n{sample}\n\n<img src=\"./a.png\">\n"));
        let sample = container.around(sample);
        // The sample's first line carries a list's continuation indent, not its marker.
        let sample = sample.trim_start_matches("- ").trim_end();
        write(dir.path(), "sub/child.md", &child);
        let root = write(dir.path(), "root.md", "::file sub/child.md\n");
        let request = crate::request_support::request_at(dir.path(), ComposeOptions::new().with_source_file(&root));

        let (composed, _report) = Markdown::try_from(root.as_path()).unwrap().compose_with(&request).unwrap();

        let content = composed.content();
        assert!(content.contains(sample), "{container:?}: {content}");
        let active = content.split(sample).nth(1).unwrap();
        assert!(active.contains("sub/a.png") && !active.contains("\"./a.png\""), "{container:?}: {content}");
    }
}

#[test]
fn composing_rewrites_active_targets_and_leaves_raw_text_bytes_alone() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "sub/a.png", "x");
    write(dir.path(), "sub/b.md", "x");
    write(dir.path(), "sub/c.js", "x");
    let inert = "<textarea><img src=\"./a.png\">[b](./b.md)</textarea>";
    write(
        dir.path(),
        "sub/child.md",
        &format!("Note: {inert} <img src=\"./a.png\"> [b](./b.md) <script src=\"./c.js\"></script>\n"),
    );
    let root = write(dir.path(), "root.md", "::file sub/child.md\n");
    let request = crate::request_support::request_at(dir.path(), ComposeOptions::new().with_source_file(&root));

    let (composed, _report) = Markdown::try_from(root.as_path()).unwrap().compose_with(&request).unwrap();

    let content = composed.content();
    assert!(content.contains(inert), "{content}");
    let active = content.split("</textarea>").nth(1).unwrap();
    assert!(!active.contains("\"./a.png\""), "{content}");
    assert!(active.contains("sub/a.png"), "{content}");
    assert!(active.contains("sub/b.md"), "{content}");
    assert!(active.contains("sub/c.js"), "{content}");
}

// ── Raw blocks in containers ───────────────────────────────────────
//
// CommonMark ends a `<style>`, `<script>`, `<pre>`, or `<textarea>` block at
// the first line holding any of their closing tags, in any case. The fenced
// sample after such a block is never a reference, the tag after the fence
// always is, and the two must be told apart by every reader.

const RAW_ELEMENTS: [&str; 4] = ["style", "script", "pre", "textarea"];

#[derive(Debug, Clone, Copy)]
enum Container {
    Top,
    Quote,
    List,
}

impl Container {
    /// `body`, whose lines end in LF, inside the container.
    fn around(self, body: &str) -> String {
        let (first, rest) = match self {
            Self::Top => ("", ""),
            Self::Quote => ("> ", "> "),
            Self::List => ("- ", "  "),
        };
        let line = |(index, line): (usize, &str)| {
            let prefix = if index == 0 { first } else { rest };
            format!("{prefix}{line}").trim_end().to_string() + "\n"
        };
        body.lines().enumerate().map(line).collect()
    }
}

/// A raw `element` block, a fence holding `sample`, then `active`.
fn sample_after_raw_block(container: Container, element: &str, sample: &str, active: &str) -> String {
    container.around(&format!("<{element}>\nbody\n</{element}>\n\n```html\n{sample}\n```\n\n{active}\n"))
}

fn html_image_sources(text: &str) -> Vec<String> {
    let images = Markdown::new(text).inline_html_image_references();
    images.iter().map(|image| image.src().unwrap_or_default().to_string()).collect()
}

#[track_caller]
fn assert_only_the_active_image(container: Container, element: &str) {
    let sample = "<img src=\"./sample.png\">";
    let active = "<img src=\"./active.png\">";
    let text = sample_after_raw_block(container, element, sample, active);

    for text in [text.clone(), text.replace('\n', "\r\n")] {
        let records = extract_document_references(&text).records;
        let slices: Vec<_> = records
            .iter()
            .filter(|record| record.kind == ReferenceKind::Image)
            .map(|record| (record.target.raw(), &text[record.origin.span.clone()], record.origin.line))
            .collect();
        assert_eq!(slices, [(Some("./active.png"), active, 9)], "{text:?}");
        let block = match element.to_ascii_lowercase().as_str() {
            "style" => Some(ReferenceKind::InlineCss),
            "script" => Some(ReferenceKind::InlineScript),
            _ => None,
        };
        let others: Vec<_> = records.iter().map(|record| record.kind).filter(|kind| *kind != ReferenceKind::Image).collect();
        assert_eq!(others, Vec::from_iter(block), "{text:?}");

        assert_eq!(html_image_sources(&text), ["./active.png"], "{text:?}");
    }
}

/// One `#[test]` per container and element, so a failing pair names itself.
macro_rules! raw_block_rows {
    ($($name:ident: $container:ident, $element:expr;)+) => {
        $(
            #[test]
            fn $name() {
                assert_only_the_active_image(Container::$container, $element);
            }
        )+
    };
}

raw_block_rows! {
    quoted_uppercase_style: Quote, "STYLE";
    quoted_uppercase_script: Quote, "SCRIPT";
    quoted_uppercase_pre: Quote, "PRE";
    quoted_uppercase_textarea: Quote, "TEXTAREA";
    listed_uppercase_style: List, "STYLE";
    listed_uppercase_script: List, "SCRIPT";
    listed_uppercase_pre: List, "PRE";
    listed_uppercase_textarea: List, "TEXTAREA";
    top_level_uppercase_style: Top, "STYLE";
    top_level_uppercase_script: Top, "SCRIPT";
    top_level_uppercase_pre: Top, "PRE";
    top_level_uppercase_textarea: Top, "TEXTAREA";
}

#[test]
fn lowercase_raw_blocks_leave_only_the_active_image_in_every_container() {
    for container in [Container::Top, Container::Quote, Container::List] {
        for element in RAW_ELEMENTS {
            assert_only_the_active_image(container, element);
        }
    }
}

/// `(tag, its syntax)` for each kind of tag the graph reads, with `target` as
/// its destination.
fn graph_tags(target: &str) -> [(String, ReferenceSyntax); 10] {
    [
        (format!("<a href=\"{target}\">x</a>"), ReferenceSyntax::HtmlAnchor),
        (format!("<img src=\"{target}\">"), ReferenceSyntax::HtmlImage),
        (format!("<video src=\"{target}\"></video>"), ReferenceSyntax::HtmlVideoTag),
        (format!("<audio src=\"{target}\"></audio>"), ReferenceSyntax::HtmlAudioTag),
        (format!("<source src=\"{target}\">"), ReferenceSyntax::HtmlSourceTag),
        (format!("<iframe src=\"{target}\"></iframe>"), ReferenceSyntax::HtmlIframeTag),
        (format!("<script src=\"{target}\"></script>"), ReferenceSyntax::HtmlScriptTag),
        (format!("<link rel=\"stylesheet\" href=\"{target}\">"), ReferenceSyntax::HtmlLinkTag),
        ("<meta name=\"author\" content=\"Ada\">".to_string(), ReferenceSyntax::HtmlMetaTag),
        ("<style>b {color: red}</style>".to_string(), ReferenceSyntax::HtmlStyleTag),
    ]
}

#[test]
fn every_kind_of_tag_is_inert_in_a_fence_and_active_after_it() {
    for container in [Container::Quote, Container::List] {
        for (tag, syntax) in graph_tags("./sample.png") {
            let text = sample_after_raw_block(container, "STYLE", &tag, &tag);
            let after_fence = text.rfind("```").unwrap();

            let found: Vec<_> = extract_document_references(&text)
                .records
                .into_iter()
                .filter(|record| !text[record.origin.span.clone()].starts_with("<STYLE>"))
                .map(|record| (record.origin.syntax, record.origin.span.start))
                .collect();

            let start = after_fence + text[after_fence..].find(&tag).unwrap();
            assert_eq!(found, [(syntax, start)], "{text:?}");
        }
    }
}

/// Composes `text` as `root.md` in `dir` with one operation enabled.
fn compose_only(dir: &Path, text: &str, operation: ComposeOperation) -> (String, ComposeReport) {
    let root = write(dir, "root.md", text);
    let options = ComposeOptions::new().with_source_file(&root).only(&[operation]);
    let request = crate::request_support::request_at(dir, options);
    let (composed, report) = Markdown::try_from(root.as_path()).unwrap().compose_with(&request).unwrap();
    (composed.content().to_string(), report)
}

/// `operation` rewrites the tag after the fence and never the one inside it,
/// for each kind of tag whose target the link stages rewrite. The other kinds
/// are left alone in both places.
fn assert_only_the_active_tag_is_rewritten(
    dir: &Path,
    target: &str,
    operation: ComposeOperation,
    applied: fn(&ComposeReport) -> usize,
) {
    let cases = graph_tags(target);
    for container in [Container::Quote, Container::List] {
        for (tag, syntax) in &cases {
            let label = format!("{container:?} {tag}");
            let inert = sample_after_raw_block(container, "STYLE", tag, "end");
            let (content, report) = compose_only(dir, &inert, operation);
            assert_eq!(content, inert, "{label}");
            assert_eq!(applied(&report), 0, "{label}");

            let text = sample_after_raw_block(container, "STYLE", tag, tag);
            let rewritten = usize::from(!matches!(syntax, ReferenceSyntax::HtmlMetaTag | ReferenceSyntax::HtmlStyleTag));
            let (content, report) = compose_only(dir, &text, operation);
            assert_eq!(applied(&report), rewritten, "{label}: {content}");
            let unchanged = text.rfind("```").unwrap() + 3;
            assert_eq!(content[..unchanged], text[..unchanged], "{label}");
            assert_eq!(content[unchanged..].contains(tag.as_str()), rewritten == 0, "{label}: {content}");
        }
    }
}

#[test]
fn link_resolution_rewrites_the_tag_after_a_fence_not_the_sample_in_it() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "sample.png", "x");

    assert_only_the_active_tag_is_rewritten(dir.path(), "./sample.png", ComposeOperation::LinkResolve, |report| {
        report.link_resolves_applied
    });
}

#[test]
fn link_normalization_rewrites_the_tag_after_a_fence_not_the_sample_in_it() {
    let dir = tempfile::tempdir().unwrap();
    let target = biscuit_file::to_forward_slash_string(&write(dir.path(), "sample.png", "x"));

    assert_only_the_active_tag_is_rewritten(dir.path(), &target, ComposeOperation::LinkNormalization, |report| {
        report.link_normalizations_applied
    });
}

#[test]
fn one_kind_readers_leave_a_sample_after_a_contained_raw_block_alone() {
    for container in [Container::Quote, Container::List] {
        let read = |sample: &str, active: &str| Markdown::new(sample_after_raw_block(container, "PRE", sample, active));
        let raws = |imports: Vec<ImportReference>| -> Vec<String> {
            imports.iter().map(|import| import.record.target.raw().unwrap().to_string()).collect()
        };

        let markdown = read("<style>@import \"./s.css\"; @font-face { src: url(\"./s.woff\"); }</style>", "end");
        assert!(markdown.inline_css().unwrap().is_empty(), "{container:?}");
        assert!(markdown.css_imports().unwrap().is_empty(), "{container:?}");
        assert!(markdown.font_imports().unwrap().is_empty(), "{container:?}");

        let style = |name: &str| format!("<style>@import \"./{name}.css\"; @font-face {{ src: url(\"./{name}.woff\"); }}</style>");
        let markdown = read(&style("sample"), &style("active"));
        assert_eq!(markdown.inline_css().unwrap().len(), 1, "{container:?}");
        assert_eq!(raws(markdown.css_imports().unwrap()), ["./active.css"], "{container:?}");
        assert_eq!(raws(markdown.font_imports().unwrap()), ["./active.woff"], "{container:?}");

        let markdown = read("<script>sample()</script>", "<script>active()</script>");
        let scripts: Vec<_> = markdown.inline_scripts().unwrap().into_iter().map(|script| script.script_content).collect();
        assert_eq!(scripts, ["active()"], "{container:?}");

        let markdown = read("<script src=\"./s.js\"></script>", "<script src=\"./a.js\"></script>");
        assert_eq!(raws(markdown.script_imports().unwrap()), ["./a.js"], "{container:?}");

        let markdown = read("<a href=\"./s.md\">s</a>", "<a href=\"./a.md\">a</a>");
        let links: Vec<_> = markdown.inline_html_links().iter().map(|link| link.href().to_string()).collect();
        assert_eq!(links, ["./a.md"], "{container:?}");

        let markdown = read("<meta name=\"author\" content=\"sample\">", "<meta name=\"author\" content=\"active\">");
        let metas = markdown.meta_tags().unwrap();
        assert_eq!(metas.len(), 1, "{container:?}");
        assert_eq!(metas["author"].as_str(), "active", "{container:?}");
    }
}

#[test]
fn setting_a_meta_tag_skips_a_sample_after_a_contained_raw_block() {
    for container in [Container::Quote, Container::List] {
        let sample = "<meta name=\"author\" content=\"sample\">";
        let text = sample_after_raw_block(container, "STYLE", sample, "<meta name=\"author\" content=\"active\">");
        let mut markdown = Markdown::new(text.clone());
        assert_eq!(markdown.set_meta_tag("author", "Ada"), 1, "{container:?}");
        assert_eq!(markdown.content(), text.replace("\"active\"", "\"Ada\""), "{container:?}");

        let text = sample_after_raw_block(container, "STYLE", sample, "end");
        let mut markdown = Markdown::new(text.clone());
        assert_eq!(markdown.set_meta_tag("author", "Ada"), 0, "{container:?}");
        assert_eq!(markdown.content(), format!("{text}<meta name=\"author\" content=\"Ada\">\n"), "{container:?}");
    }
}

// ── Complete-record baselines ──────────────────────────────────────
//
// Each test pins everything the public readers return for one fixed document
// under `tests/fixtures/reference_hot_paths/`: every `ReferenceRecord` field,
// the whole `origin` including its byte span and the source text that span
// slices, and the `Markdown` link and image accessors. The production
// `Serialize` of a record omits spans, so it cannot serve as this baseline.
// A change to any of these outputs is a behavior change, never a fixture
// update.

/// Every field of every record `text` yields, then the four `Markdown`
/// accessors. Destructuring is exhaustive so a new field fails to compile here
/// instead of silently leaving the baseline.
fn reference_snapshot(text: &str) -> String {
    use std::fmt::Write as _;

    use darkmatter::markdown::reference::{ReferenceOrigin, ReferenceRecord};

    let mut out = String::new();
    let records = extract_document_references(text).records;
    writeln!(out, "records: {}", records.len()).unwrap();
    for (index, record) in records.iter().enumerate() {
        let ReferenceRecord { id, kind, target, origin, attributes } = record;
        let ReferenceOrigin { source, line, span, syntax, authored, section } = origin;
        writeln!(out, "[{index}] id: {id}").unwrap();
        writeln!(out, "    kind: {kind:?}").unwrap();
        writeln!(out, "    target: {target:?}").unwrap();
        writeln!(out, "    attributes: {}", serde_json::to_string(attributes).unwrap()).unwrap();
        writeln!(out, "    origin.source: {source:?}").unwrap();
        writeln!(out, "    origin.line: {line}").unwrap();
        writeln!(out, "    origin.span: {span:?}").unwrap();
        writeln!(out, "    origin.slice: {:?}", text.get(span.clone())).unwrap();
        writeln!(out, "    origin.syntax: {syntax:?}").unwrap();
        writeln!(out, "    origin.authored: {authored:?}").unwrap();
        writeln!(out, "    origin.section: {section:?}").unwrap();
    }
    let markdown = Markdown::new(text);
    let accessors: [(&str, Vec<String>); 4] = [
        ("links", markdown.links().iter().map(|link| format!("{link:?}")).collect()),
        ("image_references", markdown.image_references().iter().map(|image| format!("{image:?}")).collect()),
        ("inline_html_links", markdown.inline_html_links().iter().map(|link| format!("{link:?}")).collect()),
        (
            "inline_html_image_references",
            markdown.inline_html_image_references().iter().map(|image| format!("{image:?}")).collect(),
        ),
    ];
    for (name, items) in accessors {
        writeln!(out, "{name}: {}", items.len()).unwrap();
        for (index, item) in items.iter().enumerate() {
            writeln!(out, "[{index}] {item}").unwrap();
        }
    }
    out
}

/// `text`'s snapshot is exactly `expected`; on a mismatch the first differing
/// line is named before the full diff.
#[track_caller]
fn assert_reference_baseline(text: &str, expected: &str) {
    let actual = reference_snapshot(text);
    // A checkout that ignores `.gitattributes` may carry CRLF; every CR the
    // snapshot itself holds is escaped, so this cannot hide a difference.
    let expected = expected.replace("\r\n", "\n");
    if actual != expected {
        let first = actual.lines().zip(expected.lines()).position(|(a, e)| a != e);
        panic!(
            "reference baseline differs (first differing line: {:?})\n--- expected\n{expected}\n--- actual\n{actual}",
            first.map(|index| index + 1),
        );
    }
}

#[test]
fn baseline_multiple_tags_multiline_attributes_tables_and_footnotes() {
    let text = include_str!("../fixtures/reference_hot_paths/tags_tables_footnotes.md");
    let expected = include_str!("../fixtures/reference_hot_paths/tags_tables_footnotes.expected.txt");

    assert_reference_baseline(text, expected);
}

/// Stored with LF line ends (the repository normalizes text to LF), so the
/// test makes every line end CRLF itself.
#[test]
fn baseline_quoted_and_listed_html_with_crlf_and_non_ascii_text() {
    let text = include_str!("../fixtures/reference_hot_paths/quoted_listed_crlf.md").replace('\n', "\r\n");
    let expected = include_str!("../fixtures/reference_hot_paths/quoted_listed_crlf.expected.txt");

    assert_reference_baseline(&text, expected);
}

#[test]
fn baseline_style_imports_and_font_references() {
    let text = include_str!("../fixtures/reference_hot_paths/style_imports_fonts.md");
    let expected = include_str!("../fixtures/reference_hot_paths/style_imports_fonts.expected.txt");

    assert_reference_baseline(text, expected);
}

#[test]
fn baseline_raw_text_elements_spanning_nodes_and_paragraphs() {
    let text = include_str!("../fixtures/reference_hot_paths/raw_text_spans.md");
    let expected = include_str!("../fixtures/reference_hot_paths/raw_text_spans.expected.txt");

    assert_reference_baseline(text, expected);
}

#[test]
fn baseline_contained_raw_blocks() {
    let text = include_str!("../fixtures/reference_hot_paths/contained_raw_blocks.md").replace("\r\n", "\n");
    let expected = include_str!("../fixtures/reference_hot_paths/contained_raw_blocks.expected.txt");

    assert_reference_baseline(&text, expected);
}

#[test]
fn baseline_contained_raw_blocks_with_crlf() {
    let text = include_str!("../fixtures/reference_hot_paths/contained_raw_blocks.md");
    let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
    let expected = include_str!("../fixtures/reference_hot_paths/contained_raw_blocks_crlf.expected.txt");

    assert_reference_baseline(&text, expected);
}
