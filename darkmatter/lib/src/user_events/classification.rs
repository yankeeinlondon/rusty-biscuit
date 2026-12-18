//! Author-facing classifications, independently of producer reachability.

use std::{fmt, str::FromStr, sync::OnceLock};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::classification_table::classification_table;

macro_rules! define_classifications {
    ($($ty:ident => $type_name:literal {
        leaves { $($leaf:ident => $leaf_name:literal,)* }
        optional { $($optional:ident($kind_ty:ident) => $optional_name:literal {
            $($kind:ident => $kind_name:literal,)*
        })* }
        groups { $($group:ident($group_ty:ident) => $group_name:literal {
            $($member:ident => $member_name:literal,)*
        })* }
    })*) => {
        /// A raisable classification. Grouping nodes are represented only by prefixes.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Classification { $(#[doc = $type_name] $ty($ty),)* }

        $(
            #[doc = concat!("Classifications under `", $type_name, "`.")]
            #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
            pub enum $ty {
                $(#[doc = $leaf_name] $leaf,)*
                $(#[doc = $optional_name] $optional(Option<$kind_ty>),)*
                $(#[doc = $group_name] $group($group_ty),)*
            }
            $(
                #[doc = concat!("Narrower cases of `", $type_name, "/", $optional_name, "`.")]
                #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
                pub enum $kind_ty { $(#[doc = $kind_name] $kind,)* }
            )*
            $(
                #[doc = concat!("Problems involving `", $type_name, "/", $group_name, "`.")]
                #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
                pub enum $group_ty { $(#[doc = $member_name] $member,)* }
            )*
        )*

        impl Classification {
            /// Canonical, exact spelling of this raisable classification.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(
                        $(Self::$ty($ty::$leaf) => concat!($type_name, "/", $leaf_name),)*
                        $(Self::$ty($ty::$optional(None)) => concat!($type_name, "/", $optional_name),
                          $(Self::$ty($ty::$optional(Some($kind_ty::$kind))) => concat!($type_name, "/", $optional_name, "/", $kind_name),)*
                        )*
                        $($(Self::$ty($ty::$group($group_ty::$member)) => concat!($type_name, "/", $group_name, "/", $member_name),)*)*
                    )*
                }
            }

            /// First segment, naming the construct or activity involved.
            pub const fn type_segment(self) -> &'static str {
                match self { $(Self::$ty(_) => $type_name,)* }
            }

            /// Every raisable classification in bytewise lexical order.
            pub fn all() -> &'static [Self] {
                static VALUES: OnceLock<Vec<Classification>> = OnceLock::new();
                VALUES.get_or_init(|| {
                    let mut values = vec![
                        $(
                            $(Self::$ty($ty::$leaf),)*
                            $(Self::$ty($ty::$optional(None)),
                              $(Self::$ty($ty::$optional(Some($kind_ty::$kind))),)*
                            )*
                            $($(Self::$ty($ty::$group($group_ty::$member)),)*)*
                        )*
                    ];
                    values.sort_unstable_by_key(|value| value.as_str());
                    values
                })
            }

            /// Every registered first segment in bytewise lexical order.
            pub const fn types() -> &'static [&'static str] { &[$($type_name,)*] }
        }

        impl ClassificationPrefix {
            /// Every matchable node in bytewise lexical order, including grouping nodes.
            pub fn all() -> &'static [Self] {
                static VALUES: OnceLock<Vec<ClassificationPrefix>> = OnceLock::new();
                VALUES.get_or_init(|| {
                    let mut values = vec![
                        $(
                            Self($type_name),
                            $(Self(concat!($type_name, "/", $leaf_name)),)*
                            $(Self(concat!($type_name, "/", $optional_name)),
                              $(Self(concat!($type_name, "/", $optional_name, "/", $kind_name)),)*
                            )*
                            $(Self(concat!($type_name, "/", $group_name)),
                              $(Self(concat!($type_name, "/", $group_name, "/", $member_name)),)*
                            )*
                        )*
                    ];
                    values.sort_unstable_by_key(|value| value.as_str());
                    values
                })
            }
        }
    };
}

classification_table!(define_classifications);

impl Classification {
    /// Second segment, naming the problem or the grouping construct.
    pub fn subtype(self) -> &'static str {
        self.as_str().split('/').nth(1).expect("registered subtype")
    }

    /// Optional third segment, narrowing the problem or naming a grouping's problem.
    pub fn kind(self) -> Option<&'static str> {
        self.as_str().split('/').nth(2)
    }

    /// Every distinct value `segment` takes among `codes`, in bytewise lexical order.
    pub(super) fn segments(codes: &[Self], segment: impl Fn(Self) -> Option<&'static str>) -> Vec<&'static str> {
        codes.iter().filter_map(|value| segment(*value)).collect::<std::collections::BTreeSet<_>>().into_iter().collect()
    }

    /// Generate the shipped SimplifiedSchema library. A value is checked and
    /// completed against what a producer can report, so a planned code
    /// appears only as a `prefix` node.
    pub fn as_schema() -> String {
        let active: Vec<Self> = super::catalog::ACTIVE_CLASSIFICATIONS.iter()
            .map(|code| code.parse().expect("active codes are registered")).collect();
        let mut schema = String::from("# GENERATED by Classification::as_schema(); do not edit by hand.\nkind: schema\ntypes:\n");
        for (name, values) in [
            ("code", Self::segments(&active, |value| Some(value.as_str()))),
            ("type", Self::segments(&active, |value| Some(value.type_segment()))),
            ("subtype", Self::segments(&active, |value| Some(value.subtype()))),
            ("kind", Self::segments(&active, Self::kind)),
            ("prefix", ClassificationPrefix::all().iter().map(|value| value.as_str()).collect()),
        ] {
            schema.push_str(&format!("    {name}: |-\n        enum(\n"));
            for (index, value) in values.iter().enumerate() {
                schema.push_str("        ");
                schema.push_str(value);
                if index + 1 < values.len() { schema.push(','); }
                schema.push('\n');
            }
            schema.push_str("        )\n");
        }
        schema
    }
}

/// A registered handler or template prefix. A prefix need not be raisable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClassificationPrefix(&'static str);

impl ClassificationPrefix {
    /// Canonical spelling of this registered node.
    pub const fn as_str(self) -> &'static str { self.0 }

    /// Match complete segments; string equality on a classification remains exact.
    pub fn matches(self, classification: Classification) -> bool {
        let code = classification.as_str();
        code == self.0 || code.strip_prefix(self.0).is_some_and(|suffix| suffix.starts_with('/'))
    }
}

/// An unregistered classification or prefix, including invalid path syntax.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unregistered user-event classification or prefix: {0}")]
pub struct ClassificationParseError(String);

impl FromStr for Classification {
    type Err = ClassificationParseError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::all().binary_search_by_key(&value, |entry| entry.as_str())
            .map(|index| Self::all()[index])
            .map_err(|_| ClassificationParseError(value.to_owned()))
    }
}

impl FromStr for ClassificationPrefix {
    type Err = ClassificationParseError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::all().binary_search_by_key(&value, |entry| entry.as_str())
            .map(|index| Self::all()[index])
            .map_err(|_| ClassificationParseError(value.to_owned()))
    }
}

macro_rules! string_serialization {
    ($ty:ty) => {
        impl fmt::Display for $ty {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(self.as_str())
            }
        }
        impl Serialize for $ty {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }
        impl<'de> Deserialize<'de> for $ty {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                String::deserialize(deserializer)?.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}
string_serialization!(Classification);
string_serialization!(ClassificationPrefix);

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn schema_values(schema: &str, name: &str) -> BTreeSet<String> {
        let value: serde_yaml_ng::Value = serde_yaml_ng::from_str(schema).unwrap();
        value["types"][name].as_str().unwrap().split("enum(").nth(1).unwrap()
            .split(')').next().unwrap().split(',').map(str::trim).map(str::to_owned).collect()
    }

    #[test]
    fn exact_classification_paths_and_string_serde() {
        for classification in Classification::all() {
            let code = classification.as_str();
            assert_eq!(code.parse::<Classification>().unwrap(), *classification);
            assert_eq!(serde_json::to_value(classification).unwrap(), code);
            assert_eq!(serde_json::from_value::<Classification>(serde_json::json!(code)).unwrap(), *classification);
            let segments: Vec<_> = code.split('/').collect();
            assert!((2..=3).contains(&segments.len()));
            assert_eq!(classification.type_segment(), segments[0]);
            assert_eq!(classification.subtype(), segments[1]);
            assert_eq!(classification.kind(), segments.get(2).copied());
            for segment in segments {
                assert!(!segment.is_empty() && !segment.starts_with('-') && !segment.ends_with('-'));
                assert!(segment.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
                assert!(!segment.contains("--"));
            }
        }
        assert_eq!(Classification::Agent(Agent::PlanCapped(None)).as_str(), "agent/plan-capped");
        assert_eq!(Classification::Agent(Agent::PlanCapped(Some(PlanWindow::FiveHour))).as_str(), "agent/plan-capped/5-hour");
        for invalid in ["", "agent", "shell/allowlist", "expression/arguments", "system/file", "Agent/missing", "/agent/missing", "agent/missing/", "agent//missing", "agent/plan_capped", "agent/plan-capped/daily", "agent/plan-capped/weekly/extra", " agent/missing", "agent/missing\n"] {
            assert!(invalid.parse::<Classification>().is_err(), "{invalid:?}");
            assert!(serde_json::from_value::<Classification>(serde_json::json!(invalid)).is_err());
        }
        for invalid in [serde_json::Value::Null, serde_json::json!(123), serde_json::json!([]), serde_json::json!({})] {
            assert!(serde_json::from_value::<Classification>(invalid).is_err());
        }
    }

    #[test]
    fn draft_tree_and_standin_sets_match_registry() {
        let draft: serde_yaml_ng::Value = serde_yaml_ng::from_str(include_str!("../../../features/_completed/2026-11-30-log-entries/mappings/alt-mapping.yaml")).unwrap();
        let standin = include_str!("../../../features/_completed/2026-11-30-log-entries/classification.yaml");
        let mut leaves = BTreeSet::new();
        let mut draft_prefixes = BTreeSet::new();
        for (ty, entries) in draft.as_mapping().unwrap() {
            let ty = ty.as_str().unwrap();
            draft_prefixes.insert(ty.to_owned());
            for entry in entries.as_sequence().unwrap() {
                if let Some(subtype) = entry.as_str() {
                    leaves.insert(format!("{ty}/{subtype}"));
                    draft_prefixes.insert(format!("{ty}/{subtype}"));
                } else {
                    for (subtype, kinds) in entry.as_mapping().unwrap() {
                        let prefix = format!("{ty}/{}", subtype.as_str().unwrap());
                        draft_prefixes.insert(prefix.clone());
                        for kind in kinds.as_sequence().unwrap() {
                            let code = format!("{prefix}/{}", kind.as_str().unwrap());
                            leaves.insert(code.clone());
                            draft_prefixes.insert(code);
                        }
                    }
                }
            }
        }
        assert_eq!(leaves.len(), 161);
        assert_eq!(draft_prefixes.len(), 206);
        let raisable_parents = ["agent/not-authorized", "agent/plan-capped", "integration/not-approved", "schema/not-approved", "session/runaway", "session/timed-out", "shell/not-approved", "transclude/not-approved"];
        leaves.extend(raisable_parents.map(str::to_owned));
        assert_eq!(leaves, schema_values(standin, "code"));
        assert_eq!(draft_prefixes, schema_values(standin, "prefix"));
        let list_codes = ["missing", "unknown", "invalid-type", "empty", "malformed", "not-allowed", "invalid-value", "cycle", "runaway"];
        leaves.extend(list_codes.map(|subtype| format!("list/{subtype}")));
        draft_prefixes.insert("list".to_owned());
        draft_prefixes.extend(list_codes.map(|subtype| format!("list/{subtype}")));
        leaves.insert("link/not-portable".to_owned());
        draft_prefixes.insert("link/not-portable".to_owned());
        leaves.insert("output/required-property".to_owned());
        draft_prefixes.insert("output/required-property".to_owned());
        let execution_codes = ["command/malformed-url", "system/file/not-allowed", "system/file/unrepresentable-reference", "system/network/failed"];
        leaves.extend(execution_codes.map(str::to_owned));
        draft_prefixes.extend(execution_codes.map(str::to_owned));
        let lifecycle_refusals = ["lifecycle/invalid-value/call-shape", "lifecycle/invalid-value/duration", "lifecycle/invalid-value/set-destination",
            "lifecycle/not-allowed/resume", "lifecycle/not-allowed/resume-setting", "lifecycle/not-allowed/shell", "lifecycle/not-allowed/shell-call"];
        leaves.extend(lifecycle_refusals.map(str::to_owned));
        draft_prefixes.extend(lifecycle_refusals.map(str::to_owned));
        let blast_radius_codes = ["ambiguous-symbol", "git-observation-failed", "invalid-base", "invalid-document-root",
            "invalid-symbol-query", "listing-invalid", "malformed-entry", "missing-path", "missing-symbol", "no-checkout", "outdated-entry",
            "symbol-index-unavailable", "uncheckable-entry"];
        leaves.extend(blast_radius_codes.map(|subtype| format!("blast-radius/{subtype}")));
        draft_prefixes.insert("blast-radius".to_owned());
        draft_prefixes.extend(blast_radius_codes.map(|subtype| format!("blast-radius/{subtype}")));
        assert_eq!(leaves, Classification::all().iter().map(|code| code.as_str().to_owned()).collect());
        assert_eq!(draft_prefixes, ClassificationPrefix::all().iter().map(|prefix| prefix.as_str().to_owned()).collect());
        assert_eq!(Classification::types().len(), 31);
        assert!(Classification::all().windows(2).all(|pair| pair[0].as_str() < pair[1].as_str()));
        assert!(Classification::types().windows(2).all(|pair| pair[0] < pair[1]));
        assert!(ClassificationPrefix::all().windows(2).all(|pair| pair[0].as_str() < pair[1].as_str()));
    }

    #[test]
    fn every_prefix_matches_only_whole_segments() {
        for prefix in ClassificationPrefix::all() {
            assert_eq!(prefix.as_str().parse::<ClassificationPrefix>().unwrap(), *prefix);
            assert_eq!(serde_json::from_value::<ClassificationPrefix>(serde_json::to_value(prefix).unwrap()).unwrap(), *prefix);
            for classification in Classification::all() {
                let expected = classification.as_str().split('/').zip(prefix.as_str().split('/'))
                    .all(|(code, selected)| code == selected)
                    && classification.as_str().split('/').count() >= prefix.as_str().split('/').count();
                assert_eq!(prefix.matches(*classification), expected, "{prefix}: {classification}");
            }
        }
        for invalid in ["agen", "agent/plan", "agent/plan-capped/week", "agent/plan-capped/weekly/extra", "agent//missing", "agent_missing", "agent/"] {
            assert!(invalid.parse::<ClassificationPrefix>().is_err(), "{invalid}");
        }
        let parent: ClassificationPrefix = "agent/plan-capped".parse().unwrap();
        assert!(parent.matches("agent/plan-capped".parse().unwrap()));
        assert!(parent.matches("agent/plan-capped/weekly".parse().unwrap()));
        assert_ne!("agent/plan-capped".parse::<Classification>().unwrap(), "agent/plan-capped/weekly".parse::<Classification>().unwrap());
    }

    #[test]
    fn generated_schema_is_shipped_and_valid() {
        let shipped = include_str!("../../../registration/partials/classification.yaml");
        assert_eq!(Classification::as_schema(), shipped);
        let active: Vec<Classification> = crate::user_events::catalog::ACTIVE_CLASSIFICATIONS.iter().map(|code| code.parse().unwrap()).collect();
        let planned: Vec<&Classification> = Classification::all().iter().filter(|code| !active.contains(code)).collect();
        assert!(planned.iter().any(|code| code.as_str() == "condition/always-true"));
        let values = |segment: fn(Classification) -> Option<&'static str>| active.iter().filter_map(|code| segment(*code)).map(str::to_owned).collect::<BTreeSet<_>>();
        assert_eq!(schema_values(shipped, "code"), values(|code| Some(code.as_str())));
        assert_eq!(schema_values(shipped, "type"), values(|code| Some(code.type_segment())));
        assert_eq!(schema_values(shipped, "subtype"), values(|code| Some(code.subtype())));
        assert_eq!(schema_values(shipped, "kind"), values(Classification::kind));
        assert_eq!(schema_values(shipped, "prefix").len(), 243);
        let parsed = simplified_schema::parse_standalone_schema_document(shipped, "classification.yaml").unwrap().unwrap();
        assert!(!parsed.exports_schema);
    }
}
