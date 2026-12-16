//! Shared helpers used across the compose pipeline that are not stages
//! themselves: path abbreviation, git-root discovery, reference-target
//! location, and pre-effective-state frontmatter preparation.
//!
//! These are re-exported from `compose/mod.rs` so in-crate callers continue to
//! reach them as `compose::<name>`.

use super::Markdown;
use super::context;
use super::value_origin::{
    DataPaths, FrontmatterProvenance, OverrideOrigin, SourceTier, Supplier, ValuePathSegment, ValueSource, ValueSources,
};

use serde_json::Value;
use std::path::{Path, PathBuf};
use tracing::trace;

/// Shorten an absolute path for display in diagnostics.
///
/// Tries to make the path relative to the git repo root discovered by
/// walking up from the file's parent directory. Falls back to `~/…` when
/// the path is under `home` (the request's home directory), or the absolute
/// path otherwise.
pub(crate) fn abbreviate_path(path: &Path, home: Option<&Path>) -> String {
    // Try git repo root first (walk up looking for .git)
    if let Some(root) = find_git_root_from(path)
        && let Ok(rel) = path.strip_prefix(&root)
    {
        return rel.display().to_string();
    }

    // Fall back to ~/… for paths under HOME
    if let Some(home) = home
        && let Ok(rel) = path.strip_prefix(home)
    {
        return format!("~/{}", rel.display());
    }

    path.display().to_string()
}

/// Walk up from `start` toward the filesystem root looking for a `.git` entry,
/// returning the directory that contains it.
///
/// The search begins at `start` itself: a file `start` simply has no `.git`
/// child, so its parent is examined on the next iteration. This deliberately
/// avoids branching on an `is_dir()` probe of `start` — under heavy parallel
/// filesystem load that stat can fail transiently, and skipping `start` would
/// then let a `.git` in a shared ancestor (e.g. `$TMPDIR`) hijack the resolved
/// root. Checking `start.join(".git")` first keeps a pinned repo root
/// (including a tempdir with its own `.git` marker) authoritative.
pub fn find_git_root_from(start: &Path) -> Option<PathBuf> {
    let mut dir = start.to_path_buf();
    loop {
        if dir.join(".git").exists() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// Helper to find target range within content.
pub(crate) fn find_target_range(
    content: &str,
    record: &crate::markdown::reference::ReferenceRecord,
    raw_target: &str,
) -> Option<(usize, usize)> {
    let span = &record.origin.span;
    if span.end > content.len() {
        trace!(
            "find_target_range: span.end {} > content.len {}",
            span.end,
            content.len()
        );
        return None;
    }
    let outer_text = &content[span.clone()];

    // An HTML target lives only in the value of its own attribute: `data-src`
    // can hold the same text, and a rewrite there would leave `src` unchanged.
    if let Some(attr_name) = get_attribute_name_for_syntax(&record.origin.syntax)
        && let Some(value) = crate::markdown::reference::html::attribute_value_range(outer_text, attr_name)
    {
        let value_text = &outer_text[value.clone()];
        let encoded = html_escape::encode_quoted_attribute(raw_target);
        for candidate in [raw_target, encoded.as_ref()] {
            if let Some(idx) = value_text.find(candidate) {
                let start = span.start + value.start + idx;
                trace!(
                    "find_target_range: attribute match for '{}' in {:?} at {}",
                    raw_target, record.origin.syntax, start
                );
                return Some((start, start + candidate.len()));
            }
        }
    }

    // Fallback: search for raw target string with context check
    let mut start_idx = 0;
    while let Some(idx) = outer_text[start_idx..].find(raw_target) {
        let actual_idx = start_idx + idx;

        if actual_idx > 0 {
            let prev_char = outer_text[..actual_idx].chars().next_back();
            trace!(
                "find_target_range: found '{}' at {}, prev_char: {:?}",
                raw_target, actual_idx, prev_char
            );
            if matches!(prev_char, Some('(' | '=' | '"' | '\'' | '<')) {
                let start = span.start + actual_idx;
                let end = start + raw_target.len();
                return Some((start, end));
            }
        } else {
            trace!("find_target_range: found '{}' at 0", raw_target);
            // Edge case: if raw_target is the exact span, match it.
            let start = span.start + actual_idx;
            let end = start + raw_target.len();
            return Some((start, end));
        }

        start_idx = actual_idx + 1;
    }
    trace!(
        "find_target_range: failed to find '{}' in '{}'",
        raw_target, outer_text
    );
    None
}

/// Maps a ReferenceSyntax to its target attribute name for HTML-aware matching.
fn get_attribute_name_for_syntax(
    syntax: &crate::markdown::reference::ReferenceSyntax,
) -> Option<&'static str> {
    use crate::markdown::reference::ReferenceSyntax;
    match syntax {
        ReferenceSyntax::HtmlAnchor | ReferenceSyntax::HtmlLinkTag => Some("href"),
        ReferenceSyntax::HtmlImage
        | ReferenceSyntax::HtmlVideoTag
        | ReferenceSyntax::HtmlAudioTag
        | ReferenceSyntax::HtmlSourceTag
        | ReferenceSyntax::HtmlIframeTag
        | ReferenceSyntax::HtmlScriptTag => Some("src"),
        _ => None,
    }
}

/// Applies pre-effective-state frontmatter preparation shared by runtime
/// compose and shell-command discovery.
///
/// This mutates frontmatter with inherited and external-state defaults, the
/// directive `set` overlay's origin, authored `--set` overrides, and data
/// overrides using the
/// same rules the real compose pipeline uses. Setters come later: reading them
/// needs the schemas this preparation feeds, so each caller follows with
/// [`apply_setter_plan`](super::setters::apply_setter_plan).
///
/// ## Returns
///
/// The frontmatter's provenance: which leaves are data, and the authored text
/// of every other top-level string before any scan. The authored text is the
/// only input to the whole-value `$( … )` shell decision (R1.2).
pub(crate) fn prepare_frontmatter_for_compose(
    markdown: &mut Markdown,
    options: &crate::markdown::compose::ComposeRequest,
) -> FrontmatterProvenance {
    let mut data = options.inherited_origin.frontmatter_data.clone();

    // A key the including directive's `set` wrote is its, not the child's.
    let overlaid: Vec<String> = markdown
        .frontmatter()
        .as_map()
        .keys()
        .filter(|key| options.inherited_origin.frontmatter_data.is_data_key(key))
        .cloned()
        .collect();
    for key in &overlaid {
        markdown.record_value_supplier(key, Supplier::directive_set());
    }
    let document = options.source_file_resolution_context();
    for key in &overlaid {
        let source = ValueSource::new(SourceTier::Input, Supplier::directive_set(), document.clone());
        markdown.record_value_source(vec![ValuePathSegment::Key(key.clone())], source);
    }
    // A leaf the `set` wrote below a key the child also writes is its too,
    // so a file the setter copied there reaches the child.
    let nested: Vec<Vec<ValuePathSegment>> = options
        .inherited_origin
        .frontmatter_data
        .paths()
        .filter(|path| match path.first() {
            Some(ValuePathSegment::Key(key)) => path.len() > 1 && !overlaid.contains(key),
            _ => false,
        })
        .cloned()
        .collect();
    for path in nested {
        let source = ValueSource::new(SourceTier::Input, Supplier::directive_set(), document.clone());
        markdown.record_value_source(path, source);
    }

    // A caller's live state, then the state of the including document (or
    // `--state`): the nearer source fills a gap first.
    if let Some(inherited) = options.inherited_frontmatter.as_ref() {
        let fallback = ValueSource::new(SourceTier::Inherited, Supplier::including_document(), document.clone());
        merge_underlay(markdown, &mut data, &inherited.values, OverrideOrigin::Data, |path| {
            inherited.sources.source_at(path).cloned().unwrap_or_else(|| fallback.clone()).at_tier(SourceTier::Inherited)
        }, Some(&inherited.sources));
    }
    if let Some(external) = options.external_state.as_ref().and_then(Value::as_object) {
        // A child's external state is what its including document composed.
        let supplier = match options.inherited_origin.external_state {
            OverrideOrigin::Data => Supplier::including_document(),
            OverrideOrigin::Authored => Supplier::external_state(),
        };
        // Darkmatter holds no finer origin for ambient state, so a file
        // reference in it resolves as the receiving document's own.
        let source = ValueSource::new(SourceTier::Inherited, supplier, document.clone());
        merge_underlay(markdown, &mut data, external, options.inherited_origin.external_state, |_| source.clone(), None);
    }

    // Apply set overrides: unconditionally overwrite frontmatter keys.
    // The winner of each overridden key is recorded here, where it is
    // chosen, so no later reader has to guess it from the key's name.
    let named = |key: &str, default: fn() -> Supplier| options.value_suppliers.get(key).cloned().unwrap_or_else(default);
    let launch = super::context::options::caller_origin(options.resolution_context(), options.file_ref_fallback_dir.as_deref());
    let written_in = |key: &str| options.caller_input_records().get(key).map_or_else(|| launch.clone(), |record| record.origin().clone());
    let tier = |key: &str, default: SourceTier| options.value_tiers.get(key).copied().unwrap_or(default);
    if let Some(overrides) = options.set_overrides.as_ref().and_then(Value::as_object) {
        for (key, value) in overrides {
            markdown.frontmatter_mut().as_map_mut().insert(key.clone(), value.clone());
            let supplier = named(key, Supplier::set_override);
            markdown.record_value_supplier(key, supplier.clone());
            markdown.record_value_source(
                vec![ValuePathSegment::Key(key.clone())],
                ValueSource::new(tier(key, SourceTier::Invocation), supplier, written_in(key)),
            );
            data.clear_key(key);
        }
    }
    if let Some(overrides) = options.data_overrides.as_ref().and_then(Value::as_object) {
        for (key, value) in overrides {
            markdown.frontmatter_mut().as_map_mut().insert(key.clone(), value.clone());
            let supplier = named(key, Supplier::data_override);
            markdown.record_value_supplier(key, supplier.clone());
            markdown.record_value_source(
                vec![ValuePathSegment::Key(key.clone())],
                ValueSource::new(tier(key, SourceTier::Input), supplier, written_in(key)),
            );
            data.mark_key(key);
        }
    }

    let authored = markdown
        .frontmatter()
        .as_map()
        .iter()
        .filter(|(key, _)| !data.is_data_key(key))
        .filter_map(|(key, value)| value.as_str().map(|s| (key.clone(), s.to_string())))
        .collect();
    let mut provenance = FrontmatterProvenance::new(authored, data);
    for key in markdown.supplied_keys() {
        provenance.mark_supplied(key);
    }
    provenance
}

/// Fills each [`data_defaults`](crate::markdown::compose::ComposeOptions::with_data_defaults)
/// key the document left absent or `null` once every defined input applied:
/// external state, overrides, and setters, so it runs after
/// [`apply_setter_plan`](super::setters::apply_setter_plan) and before the
/// caller projection reads the frontmatter. A taken value is data, never
/// scanned, and stays data when a prepared copy of the document is prepared
/// again (the pre-approval gate collects commands from one).
///
/// Returns the records of the defaults taken, whose origins resolve the file
/// references in them.
pub(crate) fn apply_data_defaults(
    markdown: &mut Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    provenance: &mut FrontmatterProvenance,
) -> crate::markdown::compose::CallerInputRecords {
    let mut winners = crate::markdown::compose::CallerInputRecords::new();
    for (key, record) in &options.data_defaults {
        if record.raw().is_null() {
            continue;
        }
        if markdown.frontmatter().as_map().get(key).is_some_and(|value| !value.is_null()) {
            let taken_earlier = markdown.value_sources().and_then(|sources| sources.source_of(key)).is_some_and(|source| {
                source.tier() == SourceTier::DataDefault && source.context() == record.origin()
            });
            if taken_earlier {
                provenance.set_authored_source(key, None);
                provenance.data_mut().mark_key(key);
                provenance.mark_supplied(key);
            }
            continue;
        }
        markdown.frontmatter_mut().as_map_mut().insert(key.clone(), record.raw().clone());
        markdown.record_value_supplier(key, Supplier::data_default());
        markdown.record_value_source(
            vec![ValuePathSegment::Key(key.clone())],
            ValueSource::new(SourceTier::DataDefault, Supplier::data_default(), record.origin().clone()),
        );
        provenance.data_mut().mark_key(key);
        provenance.mark_supplied(key);
        winners.insert(key.clone(), record.clone());
    }
    winners
}

/// Merges `underlay` beneath the document's frontmatter: the one merge every
/// inherited input goes through. The document is the base, so its values win
/// and its keys keep their positions; a key it left absent or `null` takes the
/// underlay's value, at every depth of a mapping both hold
/// ([`context::effective_state::deep_merge`]).
///
/// Each value taken is recorded with `source_of(path)`, and `carried` adds the
/// sources recorded below a taken subtree, which a sender's own inherited
/// leaves keep. `origin` says whether the values taken are data.
fn merge_underlay(
    markdown: &mut Markdown,
    data: &mut DataPaths,
    underlay: &serde_json::Map<String, Value>,
    origin: OverrideOrigin,
    source_of: impl Fn(&[ValuePathSegment]) -> ValueSource,
    carried: Option<&ValueSources>,
) {
    let mut taken = Vec::new();
    for (key, value) in underlay {
        let current = markdown.frontmatter().as_map().get(key);
        let path = vec![ValuePathSegment::Key(key.clone())];
        // The underlay wins only a value the document left absent or
        // `null`: a whole key, or one below a mapping both write.
        if !value.is_null() && current.is_none_or(Value::is_null) {
            markdown.record_value_supplier(key, source_of(&path).supplier().clone());
            taken.push(path);
        } else if current.is_none_or(Value::is_null) && markdown.value_supplier(key).is_none() {
            // A `null` met by the document's own `null` (or absence) is the
            // caller's value for the key as much as the document's, so it is
            // recorded as the caller's: a prompt's launch placeholder is only
            // a `null` that no caller passed. The nearer underlay keeps it.
            markdown.record_value_supplier(key, source_of(&path).supplier().clone());
            taken.push(path);
        } else if let Some(current) = current {
            let mut filled = Vec::new();
            filled_leaves(value, current, &mut path.clone(), &mut filled);
            for path in filled {
                markdown.record_value_supplier_at(path.clone(), source_of(&path).supplier().clone());
                taken.push(path);
            }
        }
    }
    for path in taken {
        markdown.record_value_source(path.clone(), source_of(&path));
        for (below, source) in carried.into_iter().flat_map(|sources| sources.below(&path)) {
            markdown.record_value_source(below.to_vec(), source.clone().at_tier(SourceTier::Inherited));
        }
    }
    let external = Value::Object(underlay.clone());
    let recorded = markdown.value_sources().cloned();
    let fm = markdown.frontmatter_mut().as_map_mut();
    let current = Value::Object(fm.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    if origin == OverrideOrigin::Data {
        mark_external_leaves(data, &mut Vec::new(), &external, &current);
        if let Some(recorded) = recorded.as_deref() {
            mark_taken_leaves(data, &mut Vec::new(), &external, &current, &|path| recorded.source_at(path) == Some(&source_of(path)));
        }
    }
    // The document is the base so its authored keys keep their positions;
    // underlay-only keys are appended.
    let merged = context::effective_state::deep_merge(&current, &external, context::effective_state::ConflictWinner::Base);
    if let Value::Object(map) = merged {
        *fm = map.into_iter().collect();
    }
}

/// The inherited strings `markdown` holds that another file's context wrote,
/// read from its recorded sources. One the document's own context wrote needs
/// no origin: it resolves as the document's.
pub(crate) fn inherited_leaves(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
) -> Vec<super::value_origin::InheritedLeaf> {
    fn walk(
        value: &Value,
        path: &mut Vec<ValuePathSegment>,
        sources: &ValueSources,
        document: &biscuit_file::FileResolutionContext,
        bound: &crate::markdown::compose::FileValueBindings,
        leaves: &mut Vec<super::value_origin::InheritedLeaf>,
    ) {
        match value {
            Value::String(_) => {
                // A bound leaf is always the sender's, even one written in
                // this document's own folder: its spelling names the file
                // the sender selected, not a lookup from here.
                let files = bound.select(path);
                if let Some(source) = sources.source_at(path)
                    && source.tier() == SourceTier::Inherited
                    && (source.context() != document || !files.is_empty())
                {
                    leaves.push(super::value_origin::InheritedLeaf {
                        path: path.clone(), raw: value.clone(), origin: source.context().clone(), files,
                    });
                }
            }
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    path.push(ValuePathSegment::Index(index));
                    walk(item, path, sources, document, bound, leaves);
                    path.pop();
                }
            }
            Value::Object(members) => {
                for (key, member) in members {
                    path.push(ValuePathSegment::Key(key.clone()));
                    walk(member, path, sources, document, bound, leaves);
                    path.pop();
                }
            }
            _ => {}
        }
    }
    let mut leaves = Vec::new();
    if options.inherited_frontmatter.is_none() {
        return leaves;
    }
    let Some(sources) = markdown.value_sources() else {
        return leaves;
    };
    let document = options.source_file_resolution_context();
    // A pass over a document this request already projected (the pre-approval
    // walk re-composes it) reads the spelling the first projection wrote, so
    // the leaf keeps the binding that spelling names; resolving the spelling
    // again from its supplier's folder would select a different entry.
    let mut bound = options.file_values.clone();
    for (path, file) in options.inherited_file_values.iter() {
        bound.insert(path.to_vec(), file.clone());
    }
    for (key, value) in markdown.frontmatter().as_map() {
        walk(value, &mut vec![ValuePathSegment::Key(key.clone())], sources, &document, &bound, &mut leaves);
    }
    leaves
}

/// The paths below `path` whose value the external-state deep merge fills
/// from `external` into the mapping `current` holds.
fn filled_leaves(
    external: &Value,
    current: &Value,
    path: &mut Vec<ValuePathSegment>,
    filled: &mut Vec<Vec<ValuePathSegment>>,
) {
    let (Value::Object(external), Value::Object(current)) = (external, current) else {
        return;
    };
    for (key, value) in external {
        path.push(ValuePathSegment::Key(key.clone()));
        match current.get(key) {
            None | Some(Value::Null) if !value.is_null() => filled.push(path.clone()),
            Some(current) => filled_leaves(value, current, path, filled),
            None => {}
        }
        path.pop();
    }
}

/// Marks each leaf the external-state deep merge takes from `external` rather
/// than from `current` (see [`context::effective_state::deep_merge`]: the
/// document wins, and `null` or a missing key falls back to the external value).
fn mark_external_leaves(
    data: &mut DataPaths,
    path: &mut Vec<ValuePathSegment>,
    external: &Value,
    current: &Value,
) {
    match (external, current) {
        (Value::Object(external), Value::Object(current)) => {
            for (key, external_value) in external {
                path.push(ValuePathSegment::Key(key.clone()));
                match current.get(key) {
                    None => data.mark(path.clone()),
                    Some(current_value) => {
                        mark_external_leaves(data, path, external_value, current_value)
                    }
                }
                path.pop();
            }
        }
        (_, Value::Null) if !external.is_null() => data.mark(path.clone()),
        _ => {}
    }
}

/// Marks each leaf `current` already holds that an earlier preparation of the
/// same document took from `external`, as `took` reads from the sources that
/// preparation recorded.
///
/// The pre-approval gate collects commands from a prepared copy of the root.
/// Preparing that copy again finds no gap to fill, so without this an
/// inherited `$( … )` string would read as text the document wrote.
fn mark_taken_leaves(
    data: &mut DataPaths,
    path: &mut Vec<ValuePathSegment>,
    external: &Value,
    current: &Value,
    took: &impl Fn(&[ValuePathSegment]) -> bool,
) {
    match (external, current) {
        (Value::Object(external), Value::Object(current)) => {
            for (key, external_value) in external {
                if let Some(current_value) = current.get(key) {
                    path.push(ValuePathSegment::Key(key.clone()));
                    mark_taken_leaves(data, path, external_value, current_value, took);
                    path.pop();
                }
            }
        }
        _ if !external.is_null() && !path.is_empty() && took(path) => data.mark(path.clone()),
        _ => {}
    }
}

#[cfg(test)]
mod resolution_context_tests {
    //! Shared-fixture parity for the single seam every document-backed
    //! Darkmatter surface routes through.
    //!
    //! Transclusion, expression `file(...)`, schema `file(...)`, and local link
    //! resolution all derive their [`FileResolutionContext`] from the request's
    //! context for the authoring source and resolve through
    //! [`FileReference::resolve_in_context`]. Cross-surface parity is therefore a
    //! property of that one derivation: given the same base/source/repository
    //! inputs, every surface produces the identical context and resolution.
    //! Proving the seam document-first on a real collision fixture proves the
    //! shared contract for all of them at Level 1, where the resolution semantics
    //! live; only the terminal *rendering* of a failure needs Level 2.

    use biscuit_file::FileResolutionContext;
    use biscuit_file::FileReference;
    use std::fs;

    #[test]
    fn seam_resolves_implicit_document_first_and_explicit_source_only() {
        let repo = tempfile::TempDir::new().unwrap();
        let root = repo.path();
        // `find_git_root_from` only needs a `.git` marker, matching the other
        // in-crate resolution tests.
        fs::create_dir_all(root.join(".git")).unwrap();

        // A name-collision: the same file exists at the repository root and under
        // the authoring document's directory, so precedence is observable.
        fs::write(root.join("notes.md"), b"repo").unwrap();
        let base = root.join("prompts");
        fs::create_dir_all(&base).unwrap();
        fs::write(base.join("notes.md"), b"source decoy").unwrap();

        let request = FileResolutionContext::new(&base).with_repository_root(root);
        let ctx: FileResolutionContext = request.for_source(base.join("router.md"));

        // Implicit bare reference: the source candidate wins over the repository
        // twin. Canonicalize both sides so an explicit `.` path component or a
        // `/var`->`/private/var` tempdir symlink cannot mask the anchor identity.
        let implicit = FileReference::new("notes.md")
            .unwrap()
            .resolve_in_context(&ctx)
            .unwrap()
            .map(|p| p.canonicalize().unwrap());
        assert_eq!(
            implicit,
            Some(base.join("notes.md").canonicalize().unwrap()),
            "every surface sharing this seam resolves implicit references \
             document-first",
        );

        // Explicit `./` reference: pinned to the source directory, no fallback.
        let explicit = FileReference::new("./notes.md")
            .unwrap()
            .resolve_in_context(&ctx)
            .unwrap()
            .map(|p| p.canonicalize().unwrap());
        assert_eq!(
            explicit,
            Some(base.join("notes.md").canonicalize().unwrap()),
            "the explicit form stays source-relative across every surface",
        );
    }

    #[test]
    fn seam_resolves_package_reference_from_captured_area_before_repository() {
        let repo = tempfile::TempDir::new().unwrap();
        let root = repo.path();
        let package_area = root.join("darkmatter");
        let base = package_area.join("docs");
        fs::create_dir_all(&base).unwrap();
        fs::write(root.join("shared.md"), b"repository decoy").unwrap();
        fs::write(package_area.join("shared.md"), b"package").unwrap();

        let request = FileResolutionContext::new(&base)
            .with_repository_root(root)
            .with_package_area(&package_area);
        let ctx = request.for_source(base.join("guide.md"));
        let resolved = FileReference::new("^shared.md")
            .unwrap()
            .resolve_in_context(&ctx)
            .unwrap();

        assert_eq!(resolved, Some(package_area.join("shared.md")));
    }
}
