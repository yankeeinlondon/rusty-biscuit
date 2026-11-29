//! The `tsconfig.json` / `jsconfig.json` loader: the module-resolution
//! fields the ecma resolver honors, validated strictly at the boundary.
//!
//! The document is JSONC: comments and trailing commas are accepted, every
//! other parser extension is refused, duplicate keys anywhere are refused,
//! and nothing may follow the root value. Load-bearing fields are
//! `compilerOptions`, its `baseUrl` and `paths`, `extends` and
//! `references`; every other field is ignored. Any failure is one located
//! [`ConfigLimit`] and no facts: the caller withholds every proof the
//! configuration could change. Valid `extends` and `references` are limits
//! too, because the resolver does not read other configuration files.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use jsonc_parser::ast::{ObjectProp, Value as JsonValue};
use jsonc_parser::common::Ranged;

use super::specifier::normalize;
use crate::package::manifest::SourceLocation;
use crate::package::references::config::ConfigLimit;

/// The resolution facts of one valid configuration file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TsConfig {
    /// The `baseUrl` directory; `None` gives no bare-specifier match.
    pub base_url: Option<PathBuf>,
    /// The directory `paths` targets are relative to: `baseUrl` when set,
    /// else the configuration's own directory.
    pub paths_base: PathBuf,
    /// `paths` in written order.
    pub paths: Vec<(String, Vec<String>)>,
}

/// Loads the configuration at `path` (in `root`, the package scope).
pub(crate) fn load(path: &Path, bytes: &[u8], root: &Path) -> Result<TsConfig, ConfigLimit> {
    let cx = Cx { path, text: std::str::from_utf8(bytes).map_err(|error| ConfigLimit {
        path: path.to_path_buf(),
        pointer: String::new(),
        location: None,
        reason: format!("is not UTF-8: {error}"),
    })? };
    let options = jsonc_parser::ParseOptions {
        allow_comments: true,
        allow_loose_object_property_names: false,
        allow_trailing_commas: true,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
    };
    let parsed = jsonc_parser::parse_to_ast(cx.text, &Default::default(), &options)
        .map_err(|error| cx.limit("", error.range().start, &format!("is not valid JSONC: {}", error.kind())))?;
    let Some(root_value) = parsed.value else {
        return Err(cx.limit("", 0, "is empty"));
    };
    cx.reject_duplicate_keys(&root_value, "")?;
    let JsonValue::Object(object) = &root_value else {
        return Err(cx.limit("", root_value.start(), "must be an object"));
    };
    let dir = path.parent().unwrap_or(root).to_path_buf();
    let mut config = TsConfig { base_url: None, paths_base: dir.clone(), paths: Vec::new() };
    if let Some(options) = property(&object.properties, "compilerOptions") {
        let JsonValue::Object(options) = options else {
            return Err(cx.limit("/compilerOptions", options.start(), "must be an object"));
        };
        if let Some(value) = property(&options.properties, "baseUrl") {
            let base = cx.base_url(value, &dir, root)?;
            config.paths_base = base.clone();
            config.base_url = Some(base);
        }
        if let Some(value) = property(&options.properties, "paths") {
            config.paths = cx.paths(value)?;
        }
    }
    let extends = match property(&object.properties, "extends") {
        None => None,
        Some(value) => cx.extends(value)?,
    };
    let references = match property(&object.properties, "references") {
        None => None,
        Some(value) => cx.references(value)?,
    };
    if let Some(offset) = extends {
        return Err(cx.limit("/extends", offset, "extends another configuration, which is not supported"));
    }
    if let Some(offset) = references {
        return Err(cx.limit("/references", offset, "project references are not supported"));
    }
    Ok(config)
}

fn property<'v, 'a>(properties: &'v [ObjectProp<'a>], key: &str) -> Option<&'v JsonValue<'a>> {
    properties.iter().find(|prop| prop.name.as_str() == key).map(|prop| &prop.value)
}

/// `parent` extended by one RFC 6901 segment.
fn child(parent: &str, key: &str) -> String {
    format!("{parent}/{}", key.replace('~', "~0").replace('/', "~1"))
}

#[derive(Clone, Copy)]
struct Cx<'a> {
    path: &'a Path,
    text: &'a str,
}

impl Cx<'_> {
    fn limit(&self, pointer: &str, offset: usize, reason: &str) -> ConfigLimit {
        let location = biscuit_file::source_position(self.text, offset).map(|(line, column)| SourceLocation { line, column });
        ConfigLimit { path: self.path.to_path_buf(), pointer: pointer.to_string(), location, reason: reason.to_string() }
    }

    fn reject_duplicate_keys(&self, value: &JsonValue<'_>, at: &str) -> Result<(), ConfigLimit> {
        match value {
            JsonValue::Object(object) => {
                let mut seen = HashSet::new();
                for prop in &object.properties {
                    let key = prop.name.as_str();
                    if !seen.insert(key) {
                        return Err(self.limit(at, prop.range.start, &format!("repeats the key `{key}`")));
                    }
                    self.reject_duplicate_keys(&prop.value, &child(at, key))?;
                }
            }
            JsonValue::Array(array) => {
                for (index, element) in array.elements.iter().enumerate() {
                    self.reject_duplicate_keys(element, &format!("{at}/{index}"))?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn nonempty_string(&self, value: &JsonValue<'_>, at: &str) -> Result<String, ConfigLimit> {
        match value {
            JsonValue::StringLit(text) if !text.value.is_empty() => Ok(text.value.to_string()),
            other => Err(self.limit(at, other.start(), "must be a nonempty string")),
        }
    }

    fn base_url(&self, value: &JsonValue<'_>, dir: &Path, root: &Path) -> Result<PathBuf, ConfigLimit> {
        let at = "/compilerOptions/baseUrl";
        let written = self.nonempty_string(value, at)?;
        if Path::new(&written).has_root() || written.contains(':') {
            return Err(self.limit(at, value.start(), "must be a relative path"));
        }
        let base = normalize(&dir.join(&written));
        if !base.starts_with(root) {
            return Err(self.limit(at, value.start(), "must stay inside the package"));
        }
        Ok(base)
    }

    fn paths(&self, value: &JsonValue<'_>) -> Result<Vec<(String, Vec<String>)>, ConfigLimit> {
        let at = "/compilerOptions/paths";
        let JsonValue::Object(object) = value else {
            return Err(self.limit(at, value.start(), "must be an object"));
        };
        let mut paths = Vec::new();
        for prop in &object.properties {
            let key = prop.name.as_str();
            let pointer = child(at, key);
            if key.is_empty() || key.matches('*').count() > 1 {
                return Err(self.limit(&pointer, prop.range.start, "must be a nonempty pattern with at most one `*`"));
            }
            let JsonValue::Array(array) = &prop.value else {
                return Err(self.limit(&pointer, prop.value.start(), "must be an array of target paths"));
            };
            if array.elements.is_empty() {
                return Err(self.limit(&pointer, prop.value.start(), "must list at least one target path"));
            }
            let mut targets = Vec::new();
            for (index, element) in array.elements.iter().enumerate() {
                let element_at = format!("{pointer}/{index}");
                let target = self.nonempty_string(element, &element_at)?;
                if target.matches('*').count() > 1 {
                    return Err(self.limit(&element_at, element.start(), "must contain at most one `*`"));
                }
                targets.push(target);
            }
            paths.push((key.to_string(), targets));
        }
        Ok(paths)
    }

    /// The offset of a valid, nonempty `extends`; `None` for an empty list.
    fn extends(&self, value: &JsonValue<'_>) -> Result<Option<usize>, ConfigLimit> {
        let at = "/extends";
        match value {
            JsonValue::StringLit(_) => {
                self.nonempty_string(value, at)?;
                Ok(Some(value.start()))
            }
            JsonValue::Array(array) => {
                for (index, element) in array.elements.iter().enumerate() {
                    self.nonempty_string(element, &format!("{at}/{index}"))?;
                }
                Ok((!array.elements.is_empty()).then_some(value.start()))
            }
            other => Err(self.limit(at, other.start(), "must be a string or an array of strings")),
        }
    }

    /// The offset of a valid, nonempty `references`; `None` for `[]`.
    fn references(&self, value: &JsonValue<'_>) -> Result<Option<usize>, ConfigLimit> {
        let at = "/references";
        let JsonValue::Array(array) = value else {
            return Err(self.limit(at, value.start(), "must be an array of project references"));
        };
        for (index, element) in array.elements.iter().enumerate() {
            let element_at = format!("{at}/{index}");
            let JsonValue::Object(reference) = element else {
                return Err(self.limit(&element_at, element.start(), "must be an object with a path"));
            };
            match property(&reference.properties, "path") {
                Some(path) => {
                    self.nonempty_string(path, &format!("{element_at}/path"))?;
                }
                None => return Err(self.limit(&element_at, element.start(), "needs a path")),
            }
        }
        Ok((!array.elements.is_empty()).then_some(value.start()))
    }
}
