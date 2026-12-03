//! Placement facts for spelling advice on objects with mutually exclusive
//! selector keys. This metadata affects diagnostic hints only.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The lowered annotation for a schema object's `$key-advice-scope`.
pub const KEY_ADVICE_SCOPE_ANNOTATION: &str = "x-darkmatter-key-advice-scope";

/// The keys that select an object variant, and which additional keys that
/// variant accepts. Unlisted keys retain their ordinary schema meaning.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct KeyAdviceScope {
    /// The mutually exclusive selectors and each selector's companion keys.
    pub cases: IndexMap<String, Vec<String>>,
    /// Extra companions when the selected field is an inline list.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub inline_lists: IndexMap<String, Vec<String>>,
    /// Each containing list key and its sibling mapping of item defaults.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub list_defaults: IndexMap<String, String>,
}

impl KeyAdviceScope {
    /// The options that apply for an established selector and payload shape.
    pub fn options(&self, selector: &str, inline_list: bool) -> impl Iterator<Item = &str> {
        self.cases.get(selector).into_iter().flatten().map(String::as_str).chain(
            self.inline_lists.get(selector).filter(|_| inline_list).into_iter().flatten().map(String::as_str),
        )
    }

    /// Whether a key's placement depends on a selector or its shape.
    pub fn governs_option(&self, key: &str) -> bool {
        self.cases.values().chain(self.inline_lists.values())
            .any(|options| options.iter().any(|option| option == key))
    }

    pub(crate) fn well_formed(&self) -> bool {
        let nonempty = |key: &str| !key.trim().is_empty();
        !self.cases.is_empty()
            && self.cases.keys().all(|key| nonempty(key))
            && self.inline_lists.keys().all(|key| self.cases.contains_key(key))
            && self.list_defaults.iter().all(|(list, defaults)| list != defaults && nonempty(list) && nonempty(defaults))
            && self.cases.values().chain(self.inline_lists.values()).flatten()
                .all(|key| nonempty(key) && !self.cases.contains_key(key))
    }

    /// Resolve the defaults of the inline list that directly owns this item.
    pub(crate) fn defaults_at<'a>(&self, authored: &'a Value, segments: &[String]) -> Option<&'a Map<String, Value>> {
        let [owner @ .., list, index] = segments else { return None };
        let defaults = self.list_defaults.get(list)?;
        let owner = authored.pointer(&super::JsonPointer::from_segments(owner.to_vec()).as_pointer_string())?;
        owner.get(list)?.as_array()?.get(index.parse::<usize>().ok()?)?;
        owner.get(defaults)?.as_object()
    }

    fn selectors<'a, 'value>(
        &'a self, map: &'value Map<String, Value>, defaults: Option<&'value Map<String, Value>>,
    ) -> impl Iterator<Item = (&'a str, &'value Value)> {
        self.cases.keys().filter_map(move |selector| {
            let value = map.get(selector).or_else(|| defaults?.get(selector))?;
            Some((selector.as_str(), value))
        })
    }

    /// Whether renaming `original` to `key` is compatible with the authored
    /// mapping and the defaults its owning list supplies.
    pub(crate) fn admits_rename(
        &self, map: &Map<String, Value>, defaults: Option<&Map<String, Value>>, original: &str, key: &str,
    ) -> bool {
        if map.contains_key(key) {
            return false;
        }
        let mut selected = self.selectors(map, defaults);
        if self.cases.contains_key(key) {
            let Some(value) = map.get(original) else { return false };
            return selected.all(|(selector, _)| selector == key)
                && map.keys().chain(defaults.into_iter().flat_map(Map::keys))
                    .filter(|option| option.as_str() != original && self.governs_option(option))
                    .all(|option| self.options(key, value.is_array()).any(|allowed| allowed == option));
        }
        if !self.governs_option(key) {
            return true;
        }
        match (selected.next(), selected.next()) {
            (Some((selector, value)), None) => self.options(selector, value.is_array()).any(|option| option == key),
            _ => false,
        }
    }

    /// This option belongs beside an inline list, while the current
    /// selector's value is written as a reference.
    pub(crate) fn referenced_list_option(
        &self, map: &Map<String, Value>, defaults: Option<&Map<String, Value>>, key: &str,
    ) -> Option<&str> {
        let mut selected = self.selectors(map, defaults);
        match (selected.next(), selected.next()) {
            (Some((selector, Value::String(reference))), None)
                if !reference.trim().is_empty()
                    && self.inline_lists.get(selector).is_some_and(|keys| keys.iter().any(|option| option == key)) =>
            {
                Some(selector)
            }
            _ => None,
        }
    }
}
