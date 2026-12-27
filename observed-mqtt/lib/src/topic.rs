//! MQTT topic names and filters.
//!
//! One matcher serves subscriptions, queries, and watches. Names and filters
//! keep their exact UTF-8, case, empty levels, spaces, and leading slashes, and
//! are never treated as SQL patterns.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::Violation;

/// The longest name or filter MQTT can carry, in UTF-8 bytes.
pub const MAX_TOPIC_BYTES: usize = 65_535;

/// Implements the shared surface of a validated string newtype: checked
/// construction, `as_str`, `Display`, and serde through the same check.
macro_rules! validated_string {
    ($(#[$doc:meta])* $name:ident, $check:path) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, $crate::error::Violation> {
                let value = value.into();
                $check(&value)?;
                Ok(Self(value))
            }

            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = $crate::error::Violation;
            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl std::str::FromStr for $name {
            type Err = $crate::error::Violation;
            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::new(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}
pub(crate) use validated_string;

validated_string! {
    /// A concrete topic: no wildcards.
    TopicName, check_name
}

validated_string! {
    /// A literal, wildcard-free start of a topic. It need not end at a level
    /// boundary.
    TopicPrefix, check_name
}

fn check_name(value: &str) -> Result<(), Violation> {
    if value.is_empty() {
        Err(Violation::TopicEmpty)
    } else if value.len() > MAX_TOPIC_BYTES {
        Err(Violation::TopicTooLong)
    } else if value.contains('\0') {
        Err(Violation::TopicNul)
    } else if value.contains(['+', '#']) {
        Err(Violation::TopicWildcard)
    } else {
        Ok(())
    }
}

/// An MQTT topic filter: `+` stands for one whole level and `#`, only as the
/// last level, for the parent and everything below it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TopicFilter(String);

impl TopicFilter {
    pub fn new(value: impl Into<String>) -> Result<Self, Violation> {
        let value = value.into();
        if value.is_empty() {
            return Err(Violation::FilterEmpty);
        }
        if value.len() > MAX_TOPIC_BYTES {
            return Err(Violation::FilterTooLong);
        }
        if value.contains('\0') {
            return Err(Violation::FilterNul);
        }
        let mut levels = value.split('/').peekable();
        if matches!(levels.peek(), Some(&"$share" | &"$exclusive" | &"$queue")) {
            return Err(Violation::FilterExtension);
        }
        while let Some(level) = levels.next() {
            if level.contains('#') && (level != "#" || levels.peek().is_some()) {
                return Err(Violation::FilterMultiLevel);
            }
            if level.contains('+') && level != "+" {
                return Err(Violation::FilterSingleLevel);
            }
        }
        Ok(Self(value))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether `topic` belongs to this filter.
    #[must_use]
    pub fn matches(&self, topic: &TopicName) -> bool {
        self.includes(topic.as_str().split('/'), topic.as_str())
    }

    /// Whether this filter matches every topic that `requested` can match.
    ///
    /// ```
    /// use observed_mqtt::topic::TopicFilter;
    ///
    /// let subscribed: TopicFilter = "zigbee2mqtt/#".parse()?;
    /// let requested: TopicFilter = "zigbee2mqtt/+".parse()?;
    /// assert!(subscribed.covers(&requested));
    /// assert!(!requested.covers(&subscribed));
    /// # Ok::<(), observed_mqtt::Violation>(())
    /// ```
    #[must_use]
    pub fn covers(&self, requested: &TopicFilter) -> bool {
        // Every topic has at least one level, so a bare `#` and `+/#` match the
        // same topics; the longer spelling lets the level walk see that.
        if requested.0 == "#" {
            self.includes(["+", "#"].into_iter(), "#")
        } else {
            self.includes(requested.0.split('/'), &requested.0)
        }
    }

    /// The level walk behind [`matches`](Self::matches) and
    /// [`covers`](Self::covers). A concrete topic is the filter that matches
    /// only itself.
    fn includes<'a>(&self, mut requested: impl Iterator<Item = &'a str>, text: &str) -> bool {
        // MQTT hides `$SYS` and its like from a leading wildcard.
        if self.0.starts_with(['+', '#']) && text.starts_with('$') {
            return false;
        }
        let mut own = self.0.split('/');
        loop {
            match (own.next(), requested.next()) {
                (Some("#"), _) => return true,
                (None, None) => return true,
                (Some("+"), Some(level)) if level != "#" => {}
                (Some(own), Some(level)) if own == level => {}
                _ => return false,
            }
        }
    }

    /// Whether some topic matches both filters.
    #[must_use]
    pub fn overlaps(&self, other: &TopicFilter) -> bool {
        let hides = |wildcard: &str, text: &str| {
            wildcard.starts_with(['+', '#']) && text.starts_with('$')
        };
        if hides(&self.0, &other.0) || hides(&other.0, &self.0) {
            return false;
        }
        let (mut own, mut other) = (self.0.split('/'), other.0.split('/'));
        loop {
            match (own.next(), other.next()) {
                (Some("#"), _) | (_, Some("#")) | (None, None) => return true,
                (Some(own), Some(other)) if own == "+" || other == "+" || own == other => {}
                _ => return false,
            }
        }
    }

    /// The wildcard-free text every matching topic starts with, for narrowing
    /// an index scan. `home/#` gives `home`, since that filter also matches
    /// `home` itself.
    #[must_use]
    pub fn literal_prefix(&self) -> &str {
        let Some(wildcard) = self.0.find(['+', '#']) else {
            return &self.0;
        };
        let prefix = &self.0[..wildcard];
        if self.0[wildcard..].starts_with('#') {
            prefix.strip_suffix('/').unwrap_or(prefix)
        } else {
            prefix
        }
    }
}

impl TryFrom<String> for TopicFilter {
    type Error = Violation;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl FromStr for TopicFilter {
    type Err = Violation;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl From<TopicFilter> for String {
    fn from(value: TopicFilter) -> Self {
        value.0
    }
}

impl From<TopicName> for TopicFilter {
    fn from(value: TopicName) -> Self {
        Self(value.0)
    }
}

impl fmt::Display for TopicFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
