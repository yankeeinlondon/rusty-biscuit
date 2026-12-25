//! Lexical binding checks shared by documentation examples and opt-in research prompts.

pub(crate) fn assert_bindings(artifacts: impl IntoIterator<Item = (&'static str, &'static str)>) {
    for (path, text) in artifacts {
        let markdown = darkmatter::markdown::Markdown::try_from_content(text.to_owned())
            .unwrap_or_else(|error| panic!("{path}: {error}"));
        let frontmatter = serde_json::Value::Object(markdown.frontmatter().as_map().iter()
            .map(|(key, value)| (key.clone(), value.clone())).collect());
        let lifecycle = claudine::composition::lifecycle::parse_lifecycle_config(
            &frontmatter, std::path::Path::new(path),
        ).unwrap_or_else(|error| panic!("{path}: {error}"));
        let body = format!("{}\n{}", markdown.content(), frontmatter.get("prompt").and_then(serde_json::Value::as_str).unwrap_or(""));
        claudine::composition::lifecycle::bindings::reject_removed_sequence_reads(
            std::path::Path::new(path),
            claudine::composition::lifecycle::bindings::AuthoredDocument {
                frontmatter: &frontmatter, body: &body, body_line_offset: 0,
            }, None, Some(&lifecycle),
        ).unwrap_or_else(|error| panic!("{path}: {error}"));
    }
}
