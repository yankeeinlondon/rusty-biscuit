//! Authored positions for one report pass. Whole-document and selected-row
//! key verdicts share a schema projection. Other diagnostics retain their
//! exact lexical or projected YAML tokens and JSON value positions.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use biscuit_file::json_lines::JsonLineRecord;
use biscuit_file::serde_yaml_ng;
use biscuit_file::yaml::{YamlLocations, YamlPathSegment};
use biscuit_file::{JsonLocations, SourcePositions};
use claudine::composition::sequence::data::SourceFormat;
use claudine::composition::sequence::preflight::CheckedSource;
use darkmatter::markdown::MappingOrders;
use simplified_schema::{PositionMap, ValidationProblem};

use darkmatter::findings::{Diagnostic, DiagnosticExcerpt};

use super::{Check, DiagnosticSource, composition};

/// Each file's retained source, and the authored line of every position a
/// pass proved in it, which its report shows under the finding located there.
#[derive(Default)]
pub(super) struct Locations(RefCell<HashMap<PathBuf, Option<SourceLocations>>>, RefCell<HashMap<(PathBuf, usize, usize), DiagnosticExcerpt>>);

impl Locations {
    /// The authored line at `finding`'s location, when the check proved
    /// that position in source it retained. A supplied, inserted, or other
    /// producer's position gets none.
    pub(super) fn proven_excerpt(&self, finding: &Diagnostic) -> Option<DiagnosticExcerpt> {
        let source = finding.source.as_ref().filter(|source| !source.inserted)?;
        let key = (source.file.clone()?, source.line?, source.column?);
        self.1.borrow().get(&key).cloned()
    }

    pub(super) fn observed(&self, file: &Path, source: &CheckedSource<'_>) {
        self.0.borrow_mut().entry(file.to_path_buf()).or_default().get_or_insert_with(|| {
            let mut positions = SourceLocations::new(source.text, source.markdown.is_some(), Some(source.orders));
            positions.json_lines = source.json_lines.cloned();
            positions.yaml = source.yaml.cloned();
            positions
        });
    }
}

struct SourceLocations {
    text: Arc<str>,
    markdown: bool,
    orders: Option<Arc<MappingOrders>>,
    coordinates: OnceCell<SourcePositions<Arc<str>>>,
    json: OnceCell<Option<JsonLocations>>,
    json_lines: Option<Arc<[JsonLineRecord]>>,
    schema: OnceCell<PositionMap>,
    yaml: Option<Arc<serde_yaml_ng::Value>>,
    lexical: OnceCell<LexicalYaml>,
}

struct LexicalYaml {
    span: std::ops::Range<usize>,
    index: YamlLocations<Arc<str>>,
    parsed: OnceCell<Option<serde_yaml_ng::Value>>,
}

impl SourceLocations {
    fn new(text: &str, markdown: bool, orders: Option<&MappingOrders>) -> Self {
        Self {
            text: Arc::from(text), markdown, orders: orders.cloned().map(Arc::new), coordinates: OnceCell::new(), json: OnceCell::new(),
            json_lines: None, schema: OnceCell::new(), yaml: None, lexical: OnceCell::new(),
        }
    }

    fn coordinates(&self, offset: usize) -> Option<(usize, usize)> {
        self.coordinates.get_or_init(|| SourcePositions::new(Arc::clone(&self.text))).position(offset)
    }

    /// The position of byte `offset` and the authored line holding it, the
    /// caret at that byte.
    fn located(&self, file: &Path, offset: usize) -> Option<Located> {
        let (line, column) = self.coordinates(offset)?;
        let excerpt = DiagnosticExcerpt::at_offset(Some(file.to_path_buf()), &self.text, offset, line, column).map(|excerpt| {
            if self.markdown {
                excerpt.retaining(&self.text, offset..offset)
            } else {
                let site = darkmatter::user_events::source::CapturedSite::data_text(Some(file.to_path_buf()), Arc::clone(&self.text), offset..offset);
                excerpt.with_site(site)
            }
        });
        Some(Located { line, column, excerpt })
    }

    fn json(&self, file: &Path, format: SourceFormat) -> Option<&JsonLocations> {
        self.json.get_or_init(|| {
            #[cfg(feature = "test-fixtures")]
            claudine::composition::source_open_log::record_position_preparation(file);
            let _ = file;
            match format {
                SourceFormat::Json | SourceFormat::Json5 => JsonLocations::json5(&self.text),
                SourceFormat::LineDelimited => match &self.json_lines {
                    Some(records) => JsonLocations::json_line_records(&self.text, records),
                    None => JsonLocations::json_lines(&self.text),
                },
                SourceFormat::Yaml => None,
            }
        }).as_ref()
    }

    fn schema(&self, file: &Path) -> PositionMap {
        self.schema.get_or_init(|| {
            #[cfg(feature = "test-fixtures")]
            claudine::composition::source_open_log::record_position_preparation(file);
            let _ = file;
            let Some(orders) = &self.orders else { return PositionMap::new() };
            let (text, span, fallback_line) = if self.markdown {
                let Ok(Some(block)) = biscuit_file::frontmatter::extract_frontmatter_block(&self.text) else {
                    return PositionMap::new();
                };
                (Arc::clone(&self.text), block.yaml_span, 2)
            } else {
                let text = self.text.strip_prefix('\u{feff}')
                    .map_or_else(|| Arc::clone(&self.text), Arc::from);
                let len = text.len();
                (text, 0..len, 1)
            };
            PositionMap::deferred_projection(text, span, Arc::clone(orders), Some(fallback_line))
        }).clone()
    }

    fn lexical_yaml(&self) -> &LexicalYaml {
        self.lexical.get_or_init(|| {
            let span = if self.markdown {
                biscuit_file::frontmatter::extract_frontmatter_block(&self.text).ok().flatten()
                    .map_or(0..0, |block| block.yaml_span)
            } else {
                0..self.text.len()
            };
            let yaml = &self.text[span.clone()];
            LexicalYaml {
                span,
                index: YamlLocations::new(Arc::from(yaml)),
                parsed: OnceCell::new(),
            }
        })
    }

    fn locate(&self, file: &Path, path: &[YamlPathSegment], value: bool) -> Option<Located> {
        let format = SourceFormat::for_path(file);
        if format != SourceFormat::Yaml {
            let pointer = pointer(path);
            // Fallback findings historically point at the JSON value even
            // when they name a key. Schema key findings use the key token.
            let offset = self.json(file, format)?.value_offset(&pointer)?;
            return self.located(file, offset);
        }

        let lexical = self.lexical_yaml();
        let offset = if value {
            lexical.index.value_offset(path).or_else(|| lexical.first_child_key(&self.text[lexical.span.clone()], self.yaml.as_deref(), path))
        } else {
            lexical.index.key_offset(path)
        };
        if let Some(offset) = offset {
            return self.located(file, lexical.span.start + offset);
        }
        let map = self.schema(file);
        let (path, key) = match (value, path.split_last()) {
            (true, _) => (path, None),
            (false, Some((YamlPathSegment::Key(key), parent))) => (parent, Some(key.as_str())),
            _ => return None,
        };
        let offset = map.exact_offset(&segments(path), key)?;
        let bom = if self.markdown { 0 } else { usize::from(self.text.starts_with('\u{feff}')) * '\u{feff}'.len_utf8() };
        self.located(file, offset + bom)
    }
}

/// A position a pass proved in retained source, with its authored line.
struct Located {
    line: usize,
    column: usize,
    excerpt: Option<DiagnosticExcerpt>,
}

impl LexicalYaml {
    fn yaml<'a>(&'a self, text: &str, observed: Option<&'a serde_yaml_ng::Value>) -> Option<&'a serde_yaml_ng::Value> {
        observed.or_else(|| self.parsed.get_or_init(|| serde_yaml_ng::from_str(text).ok()).as_ref())
    }

    fn first_child_key(
        &self, yaml: &str, observed: Option<&serde_yaml_ng::Value>, path: &[YamlPathSegment],
    ) -> Option<usize> {
        use serde_yaml_ng::Value as Yaml;
        let mut node = self.yaml(yaml, observed)?;
        for segment in path {
            node = match (segment, node) {
                (YamlPathSegment::Key(key), Yaml::Mapping(map)) => map.get(key.as_str())?,
                (YamlPathSegment::Index(index), Yaml::Sequence(items)) => items.get(*index)?,
                _ => return None,
            };
        }
        let Yaml::Mapping(map) = node else { return None };
        let mut key_path = path.to_vec();
        key_path.push(YamlPathSegment::Key(String::new()));
        map.keys().filter_map(Yaml::as_str).filter_map(|key| {
            key_path.last_mut()?.clone_from(&YamlPathSegment::Key(key.to_string()));
            self.index.key_offset(&key_path)
        }).min()
    }
}

impl Check {
    /// A source that cannot be read still carries a file-only finding.
    fn with_locations<T>(&self, file: &Path, lookup: impl FnOnce(&SourceLocations) -> T) -> Option<T> {
        let mut locations = self.locations.0.borrow_mut();
        locations.entry(file.to_path_buf()).or_insert_with(|| {
            if let Some(root) = self.root.as_ref().filter(|root| root.resolved_path == file) {
                let mut source = SourceLocations::new(&root.original_text, !composition::is_yaml_source(file), Some(root.markdown.frontmatter().mapping_orders()));
                source.yaml = self.root_yaml.clone();
                return Some(source);
            }
            if let Some(prompt) = self.loaded.get(file) {
                return Some(SourceLocations::new(&prompt.original_text, true, Some(prompt.markdown.frontmatter().mapping_orders())));
            }
            composition::read_local_text(file).ok().map(|text| SourceLocations::new(&text, !composition::is_yaml_source(file), None))
        }).as_ref().map(lookup)
    }

    pub(super) fn position_map(&self, file: &Path) -> PositionMap {
        self.with_locations(file, |source| source.schema(file)).unwrap_or_default()
    }

    pub(super) fn locate_schema_keys(&self, file: &Path, problems: &mut [ValidationProblem]) {
        if problems.is_empty() {
            return;
        }
        let format = SourceFormat::for_path(file);
        if format == SourceFormat::Yaml {
            self.position_map(file).locate_projected(problems);
            return;
        }
        self.with_locations(file, |source| {
            let Some(index) = source.json(file, format) else { return };
            for problem in problems {
                let Some(key) = &problem.offending_property else { continue };
                let mut path = problem.instance_path.segments().to_vec();
                path.push(key.clone());
                let pointer = simplified_schema::JsonPointer::from_segments(path).as_pointer_string();
                if let Some((line, column)) = index.key_offset(&pointer).and_then(|offset| source.coordinates(offset)) {
                    problem.line = u32::try_from(line).ok();
                    problem.column = u32::try_from(column).ok();
                }
            }
        });
    }

    pub(super) fn locate_path(&self, file: &Path, path: &[YamlPathSegment], value: bool) -> DiagnosticSource {
        let file_path = Some(file.to_path_buf());
        let located = self.with_locations(file, |source| source.locate(file, path, value)).flatten();
        match located.map(|located| self.proved(file, located)) {
            Some((line, column)) => DiagnosticSource::at(file_path, line, column),
            None => DiagnosticSource::file_only(file_path),
        }
    }

    /// The authored position of the key at `path` in `file`, only when this
    /// check already holds the file's text (the root, a loaded prompt, or a
    /// source a pass observed). It never reads the file to answer.
    pub(super) fn locate_held_path(&self, file: &Path, path: &[YamlPathSegment]) -> Option<DiagnosticSource> {
        let held = self.locations.0.borrow().get(file).is_some_and(Option::is_some)
            || self.root.as_ref().is_some_and(|root| root.resolved_path == file)
            || self.loaded.contains_key(file);
        if !held {
            return None;
        }
        Some(self.locate_path(file, path, false)).filter(|source| source.line.is_some())
    }

    /// in mapping keys as separators. An index is numeric only in a sequence.
    pub(super) fn locate_schema_pointer(
        &self, file: &Path, segments: &[String], key: Option<&str>, value: bool,
    ) -> DiagnosticSource {
        use serde_yaml_ng::Value as Yaml;

        let source = self.with_locations(file, |source| {
            if segments.is_empty() && key.is_none() {
                return None;
            }
            let segments = segments.iter().map(String::as_str).chain(key);
            let path = if SourceFormat::for_path(file) == SourceFormat::Yaml {
                let lexical = source.lexical_yaml();
                let mut node = lexical.yaml(&source.text[lexical.span.clone()], source.yaml.as_deref())?;
                let mut path = Vec::new();
                for segment in segments {
                    while let Yaml::Tagged(tagged) = node {
                        node = &tagged.value;
                    }
                    match node {
                        Yaml::Mapping(map) => {
                            path.push(YamlPathSegment::Key(segment.to_owned()));
                            node = map.get(segment)?;
                        }
                        Yaml::Sequence(items) => {
                            let index: usize = segment.parse().ok()?;
                            path.push(YamlPathSegment::Index(index));
                            node = items.get(index)?;
                        }
                        _ => return None,
                    }
                }
                path
            } else {
                segments.map(|segment| YamlPathSegment::Key(segment.to_owned())).collect()
            };
            source.locate(file, &path, value).or_else(|| source.locate(file, &path, !value))
        }).flatten();
        let file_path = Some(file.to_path_buf());
        match source.map(|source| self.proved(file, source)) {
            Some((line, column)) => DiagnosticSource::at(file_path, line, column),
            None => DiagnosticSource::file_only(file_path),
        }
    }

    pub(super) fn locate_read_path(&self, file: &Path, mut path: &[YamlPathSegment]) -> Option<(usize, usize)> {
        let located = self.with_locations(file, |source| {
            while let Some((_, parent)) = path.split_last() {
                if let Some(location) = source.locate(file, path, true).or_else(|| source.locate(file, path, false)) {
                    return Some(location);
                }
                path = parent;
            }
            None
        }).flatten()?;
        Some(self.proved(file, located))
    }

    /// Keeps the authored line of a position this pass proved.
    fn proved(&self, file: &Path, located: Located) -> (usize, usize) {
        if let Some(excerpt) = located.excerpt {
            self.locations.1.borrow_mut().entry((file.to_path_buf(), located.line, located.column)).or_insert(excerpt);
        }
        (located.line, located.column)
    }

}

fn pointer(path: &[YamlPathSegment]) -> String {
    simplified_schema::JsonPointer::from_segments(segments(path)).as_pointer_string()
}

pub(super) fn segments(path: &[YamlPathSegment]) -> Vec<String> {
    path.iter().map(|segment| match segment {
        YamlPathSegment::Key(key) => key.clone(),
        YamlPathSegment::Index(index) => index.to_string(),
    }).collect()
}
