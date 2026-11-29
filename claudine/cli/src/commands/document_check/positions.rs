//! Authored positions for one report pass. Whole-document and selected-row
//! key verdicts share a schema projection. Other diagnostics retain their
//! exact lexical YAML paths and JSON value positions.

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

use super::{Check, DiagnosticSource, composition};

#[derive(Default)]
pub(super) struct Locations(RefCell<HashMap<PathBuf, Option<SourceLocations>>>);

impl Locations {
    pub(super) fn observed(&self, file: &Path, source: &CheckedSource<'_>) {
        self.0.borrow_mut().entry(file.to_path_buf()).or_default().get_or_insert_with(|| {
            let mut positions = SourceLocations::new(source.text);
            positions.json_lines = source.json_lines.cloned();
            positions.yaml = source.yaml.cloned();
            positions
        });
    }
}

struct SourceLocations {
    text: Arc<str>,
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
    fn new(text: &str) -> Self {
        Self {
            text: Arc::from(text), coordinates: OnceCell::new(), json: OnceCell::new(),
            json_lines: None, schema: OnceCell::new(), yaml: None, lexical: OnceCell::new(),
        }
    }

    fn coordinates(&self, offset: usize) -> Option<(usize, usize)> {
        self.coordinates.get_or_init(|| SourcePositions::new(Arc::clone(&self.text))).position(offset)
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

    fn schema(&self, file: &Path, markdown: bool, orders: &MappingOrders) -> PositionMap {
        self.schema.get_or_init(|| {
            #[cfg(feature = "test-fixtures")]
            claudine::composition::source_open_log::record_position_preparation(file);
            let _ = file;
            let (text, span, fallback_line) = if markdown {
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
            PositionMap::deferred_projection(text, span, Arc::new(orders.clone()), Some(fallback_line))
        }).clone()
    }

    fn locate(&self, file: &Path, path: &[YamlPathSegment], value: bool) -> Option<(usize, usize)> {
        let format = SourceFormat::for_path(file);
        if format != SourceFormat::Yaml {
            let pointer = pointer(path);
            // Fallback findings historically point at the JSON value even
            // when they name a key. Schema key findings use the key token.
            let offset = self.json(file, format)?.value_offset(&pointer)?;
            return self.coordinates(offset);
        }

        let lexical = self.lexical.get_or_init(|| {
            let (start, yaml) = diagnostic_yaml(file, &self.text);
            LexicalYaml {
                span: start..start + yaml.len(),
                index: YamlLocations::new(Arc::from(yaml)),
                parsed: OnceCell::new(),
            }
        });
        let offset = if value {
            lexical.index.value_offset(path).or_else(|| lexical.first_child_key(&self.text[lexical.span.clone()], self.yaml.as_deref(), path))
        } else {
            lexical.index.key_offset(path)
        }?;
        self.coordinates(lexical.span.start + offset)
    }
}

impl LexicalYaml {
    fn first_child_key(
        &self, yaml: &str, observed: Option<&serde_yaml_ng::Value>, path: &[YamlPathSegment],
    ) -> Option<usize> {
        use serde_yaml_ng::Value as Yaml;
        let mut node = observed.or_else(|| self.parsed.get_or_init(|| serde_yaml_ng::from_str(yaml).ok()).as_ref())?;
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
                let mut source = SourceLocations::new(&root.original_text);
                source.yaml = self.root_yaml.clone();
                return Some(source);
            }
            if let Some(prompt) = self.loaded.get(file) {
                return Some(SourceLocations::new(&prompt.original_text));
            }
            composition::read_local_text(file).ok().map(|text| SourceLocations::new(&text))
        }).as_ref().map(lookup)
    }

    pub(super) fn position_map(&self, file: &Path, markdown: bool, orders: &MappingOrders) -> PositionMap {
        self.with_locations(file, |source| source.schema(file, markdown, orders)).unwrap_or_default()
    }

    pub(super) fn locate_schema_keys(&self, file: &Path, markdown: bool, orders: &MappingOrders, problems: &mut [ValidationProblem]) {
        if problems.is_empty() {
            return;
        }
        let format = SourceFormat::for_path(file);
        if format == SourceFormat::Yaml {
            self.position_map(file, markdown, orders).locate_projected(problems);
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
        match located {
            Some((line, column)) => DiagnosticSource::at(file_path, line, column),
            None => DiagnosticSource::file_only(file_path),
        }
    }

    pub(super) fn locate_read_path(&self, file: &Path, mut path: &[YamlPathSegment]) -> Option<(usize, usize)> {
        self.with_locations(file, |source| {
            while let Some((_, parent)) = path.split_last() {
                if let Some(location) = source.locate(file, path, true).or_else(|| source.locate(file, path, false)) {
                    return Some(location);
                }
                path = parent;
            }
            None
        }).flatten()
    }
}

fn pointer(path: &[YamlPathSegment]) -> String {
    let segments = path.iter().map(|segment| match segment {
        YamlPathSegment::Key(key) => key.clone(),
        YamlPathSegment::Index(index) => index.to_string(),
    }).collect();
    simplified_schema::JsonPointer::from_segments(segments).as_pointer_string()
}

/// The lexical fallback accepts a whole YAML file or the conventional
/// frontmatter slice. Its offsets are into the original source.
fn diagnostic_yaml<'a>(file: &Path, text: &'a str) -> (usize, &'a str) {
    if composition::is_yaml_source(file) {
        return (0, text);
    }
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = body.strip_prefix("---\n").or_else(|| body.strip_prefix("---\r\n")) else {
        return (0, "");
    };
    let end = rest.find("\n---").map_or(rest.len(), |index| index + 1);
    (text.len() - rest.len(), &rest[..end])
}
