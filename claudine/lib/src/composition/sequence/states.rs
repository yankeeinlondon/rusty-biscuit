//! Authored admission for Markdown sequence states.

use std::path::Path;

use biscuit_file::yaml::YamlPathSegment;
use serde_json::{Map, Value};

use super::super::error::{CompositionError, SequenceSite};
use super::super::types::{CompositionMode, ResolvedCompositionSource};
use super::grammar::SequenceSourceSpec;
use super::normalize::ItemFailure;
use super::reserved;

/// The document action, determined solely from its authored prompt sources.
/// Prompt types and empty composed text are judged by normal composition.
pub fn markdown_action(source: &ResolvedCompositionSource) -> Option<CompositionMode> {
    use darkmatter::markdown::lists::reference::{MarkdownAction, markdown_action};
    let root = source.markdown.frontmatter().as_map();
    markdown_action(|key| root.get(key), source.markdown.content()).map(|action| match action {
        MarkdownAction::Prompt => CompositionMode::InlineFrontmatterPrompt,
        MarkdownAction::Body => CompositionMode::ChainedDocument,
    })
}

pub(super) fn missing_action(source: &ResolvedCompositionSource) -> CompositionError {
    CompositionError::MarkdownSequenceWithoutAction {
        site: Box::new(root_sequence_site(&source.resolved_path, Some(&source.original_text), false)),
    }
}

pub(super) fn check_action(
    source: &ResolvedCompositionSource,
    spec: &SequenceSourceSpec,
) -> Result<(), CompositionError> {
    if super::data::is_markdown(&source.resolved_path)
        && markdown_action(source).is_none()
        && !matches!(spec, SequenceSourceSpec::Reference(reference) if super::source::is_whole_reference(reference))
    {
        return Err(missing_action(source));
    }
    Ok(())
}

/// An authored Markdown state list is checked before schema preparation or
/// template evaluation. A passive caller can preserve all row findings.
pub(super) struct StateKeys<'a> {
    pub document: &'a Path,
    pub source: &'a Path,
    pub property: &'a str,
    pub order: super::AuthoredOrder,
    pub reference: Option<&'a super::SequenceReference>,
    pub source_text: Option<&'a str>,
    pub owner_text: Option<&'a str>,

}

impl StateKeys<'_> {
    pub fn template(&self, template: Option<&Value>, order: &super::AuthoredOrder) -> Vec<CompositionError> {
        let Some(template) = template.and_then(Value::as_object) else { return Vec::new() };
        self.keys(template, order, None, "template")
    }

    pub fn rows(&self, items: &[Value]) -> Vec<ItemFailure> {
        items.iter().enumerate().flat_map(|(index, item)| {
            let Some(row) = item.as_object() else { return Vec::new() };
            let property = if self.property.is_empty() {
                format!("[{index}]")
            } else {
                format!("{}[{index}]", self.property)
            };
            self.keys(row, &self.order.at(index), Some(index), &property).into_iter()
                .map(|error| ItemFailure { index, error }).collect()
        }).collect()
    }

    fn keys(
        &self,
        values: &Map<String, Value>,
        order: &super::AuthoredOrder,
        index: Option<usize>,
        property: &str,
    ) -> Vec<CompositionError> {
        let authored = order.key_order().unwrap_or_default();
        let keys = darkmatter::markdown::lists::present_keys(values, authored, reserved::EXECUTABLE_KEYS);
        let name = index.and_then(|_| values.get("name")?.as_str()).map(str::to_owned);
        let external = biscuit_file::PathIdentity::new(self.source) != biscuit_file::PathIdentity::new(self.document);
        let owner = root_sequence_site(self.document, self.owner_text, false);
        let mut failures: Vec<_> = keys.into_iter().map(|key| {
            let projected = self.reference.is_some_and(|reference| match &reference.operator {
                Some(super::SourceOperator::Map { to, .. }) => to == key,
                _ => false,
            });
            let token = order.child(key);
            let source = site_for_pointer(self.source, self.source_text, &format!("{property}.{key}"), token.pointer(), true);
            let (site, related) = if projected {
                (root_sequence_site(self.document, self.owner_text, true),
                    Some(site_for_pointer(self.source, self.source_text, property, order.pointer(), false)))
            } else if index.is_some() && self.property == "sequence" && !external && self.reference.is_none()
                && self.order.pointer().is_empty() && authored.is_empty()
            {
                (owner.clone(), None)
            } else {
                (source, external.then(|| owner.clone()))
            };
            CompositionError::MarkdownRowAction {
                document: self.document.to_path_buf(),
                source_path: self.source.to_path_buf(),
                property: key.to_owned(),
                row: index.map(|index| index + 1),
                name: name.clone(),
                site: Box::new(site),
                related: related.map(Box::new),
            }
        }).collect();
        if let Some(key) = values.keys().find(|key| {
            !reserved::is_executable_key(key) && key.as_str() != "name" && reserved::is_task_option_key(key)
        }) {
            if index.is_none() {
                failures.push(CompositionError::SequenceReservedTemplateKey {
                    key: key.clone(),
                    site: Box::new(SequenceSite::at(self.source, &format!("{property}.{key}"))),
                });
            } else {
                let mut non_actions = values.clone();
                non_actions.retain(|key, _| !reserved::is_executable_key(key));
                if let Err(error) = super::grammar::validate_task_grammar(&non_actions, self.source, property) {
                    failures.push(error);
                }
            }
        }
        failures
    }
}

pub(super) fn inline_keys(source: &ResolvedCompositionSource, items: &[Value]) -> (Vec<CompositionError>, Vec<ItemFailure>) {
    let root = super::AuthoredOrder::new(
        std::sync::Arc::new(source.markdown.frontmatter().mapping_orders().clone()), "",
    );
    let keys = StateKeys {
        document: &source.resolved_path,
        source: &source.resolved_path,
        property: "sequence",
        order: root.child("sequence"),
        reference: None,
        source_text: Some(&source.original_text),
        owner_text: Some(&source.original_text),
    };
    let template = source.markdown.frontmatter().as_map().get("template");
    (keys.template(template, &root.child("template")), keys.rows(items))
}


fn yaml_text<'a>(path: &Path, text: &'a str) -> Option<(&'a str, usize)> {
    if super::data::is_markdown(path) {
        let block = biscuit_file::frontmatter::extract_frontmatter_block(text).ok()??;
        return Some((block.yaml, block.yaml_base_line - 1));
    }
    Some((text, 0))
}

pub(super) fn site_for_pointer(path: &Path, text: Option<&str>, property: &str, pointer: &str, key: bool) -> SequenceSite {
    let site = SequenceSite::at(path, property);
    let Some(text) = text else { return site };
    let position = if super::data::is_markdown(path) || crate::composition::is_yaml_source(path) {
        yaml_text(path, text).and_then(|(yaml, first_line)| {
            let segments: Vec<_> = pointer.split('/').skip(1)
                .map(|token| token.replace("~1", "/").replace("~0", "~"))
                .map(|token| token.parse().map_or_else(|_| YamlPathSegment::Key(token), YamlPathSegment::Index))
                .collect();
            let span = if key {
                biscuit_file::yaml::locate_yaml_key(yaml, &segments)?
            } else {
                biscuit_file::yaml::locate_yaml_value(yaml, &segments)?.span
            };
            biscuit_file::source_position(yaml, span.start).map(|(line, column)| (line + first_line, column))
        })
    } else {
        let offset = match super::data::SourceFormat::for_path(path) {
            super::data::SourceFormat::LineDelimited if key => biscuit_file::locate_jsonl_key(text, pointer),
            super::data::SourceFormat::LineDelimited => biscuit_file::locate_jsonl(text, pointer),
            _ if key => biscuit_file::locate_json5_key(text, pointer),
            _ => biscuit_file::locate_json5(text, pointer),
        };
        offset.and_then(|offset| biscuit_file::source_position(text, offset))
    };
    position.map_or_else(|| site.clone(), |(line, column)| site.clone().at_position(line, column))
}

fn root_sequence_site(path: &Path, text: Option<&str>, operator: bool) -> SequenceSite {
    let site = site_for_pointer(path, text, "sequence", "/sequence", true);
    if operator && let Some((yaml, first_line)) = text.and_then(|text| yaml_text(path, text))
        && let Some(value) = biscuit_file::yaml::locate_yaml_value(yaml, &[YamlPathSegment::Key("sequence".into())])
    {
        let raw = &yaml[value.span.start..value.span.end];
        let start = usize::from(raw.starts_with(['"', '\'']));
        if let Some(offset) = super::grammar::find_span_aware(&raw[start..], "::")
            && let Some((line, column)) = biscuit_file::source_position(yaml, value.span.start + start + offset)
        {
            return site.at_position(line + first_line, column);
        }
    }
    site
}
