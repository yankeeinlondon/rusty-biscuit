//! The selectors of a filtered cell and the nextest expression they stand
//! for.
//!
//! `selectors` is what the planner decided; `test_filter` is the text derived
//! from it, and a validator rebuilds that text rather than trusting it. The
//! Python port is `schema.selector_filter`.

use std::collections::BTreeSet;

use crate::canonical::{Json, Object};

use super::fields::{SELECTOR_FIELDS, SELECTOR_MATCHES};
use super::support::{array, member, object, shape};

/// The longest `test_filter` a plan may carry, in bytes. A filter is passed
/// to `cargo nextest` as one argument, and Windows limits a whole command
/// line to 32,767 characters.
pub const TEST_FILTER_LIMIT: usize = 16_384;

/// Which tests of one test binary a filtered cell runs. The derived order is
/// the plan's: by `binary_id`, then `match`, then `test`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Selector {
    /// nextest's binary ID.
    pub binary_id: String,
    pub matcher: Match,
}

/// The variants are in the order of their `match` text.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Match {
    /// Every test of the binary.
    Binary,
    /// The one test of this name.
    Exact(String),
    /// The test of this name and the generated cases nested under it.
    Family(String),
}

impl Selector {
    pub fn binary(binary_id: impl Into<String>) -> Self {
        Self { binary_id: binary_id.into(), matcher: Match::Binary }
    }

    /// The one test `test`, or the whole binary when the name cannot be
    /// carried safely in a shell-quoted filter.
    pub fn exact(binary_id: impl Into<String>, test: impl Into<String>) -> Self {
        Self::named(binary_id.into(), test.into(), Match::Exact)
    }

    /// `test` and its generated cases, or the whole binary on the same terms
    /// as [`Self::exact`].
    pub fn family(binary_id: impl Into<String>, test: impl Into<String>) -> Self {
        Self::named(binary_id.into(), test.into(), Match::Family)
    }

    fn named(binary_id: String, test: String, matcher: fn(String) -> Match) -> Self {
        let matcher = if is_quotable(&test) { matcher(test) } else { Match::Binary };
        Self { binary_id, matcher }
    }

    pub fn to_json(&self) -> Json {
        let mut entry = Object::new();
        let (matcher, test) = match &self.matcher {
            Match::Binary => ("binary", None),
            Match::Exact(test) => ("exact", Some(test)),
            Match::Family(test) => ("family", Some(test)),
        };
        entry.insert("binary_id", Json::from(self.binary_id.as_str()));
        entry.insert("match", Json::from(matcher));
        if let Some(test) = test {
            entry.insert("test", Json::from(test.as_str()));
        }
        Json::Object(entry)
    }

    /// The selector [`Self::to_json`] writes, or every reason `value` is none.
    ///
    /// # Errors
    ///
    /// The located problems a plan validator reports for it.
    pub fn from_json(value: &Json) -> Result<Self, Vec<String>> {
        read_selector("selector", value)
    }

    fn term(&self) -> String {
        let binary = format!("binary_id(={})", equality(&self.binary_id));
        match &self.matcher {
            Match::Binary => format!("({binary})"),
            Match::Exact(test) => format!("({binary} & test(={}))", equality(test)),
            Match::Family(test) => {
                format!("({binary} & (test(={}) | test(/^{}::/)))", equality(test), pattern(test))
            }
        }
    }
}

/// The nextest expression `selectors` stand for, in the order given.
pub fn selector_filter(selectors: &[Selector]) -> String {
    selectors.iter().map(Selector::term).collect::<Vec<_>>().join(" | ")
}

/// Whether `expression`, as [`selector_filter`] derives one, selects `test`
/// of `binary_id`. Any other expression selects nothing here.
pub(crate) fn selects(expression: &str, binary_id: &str, test: &str) -> bool {
    let families = test.match_indices("::").map(|(end, _)| &test[..end]).chain([test]);
    let named = |test: &str, matcher: fn(String) -> Match| Selector { binary_id: binary_id.to_owned(), matcher: matcher(test.to_owned()) };
    let mut terms = vec![Selector::binary(binary_id).term(), named(test, Match::Exact).term()];
    terms.extend(families.map(|family| named(family, Match::Family).term()));
    // Every derived term opens with its binary, which no term nests, so a
    // term found between separators is a whole one.
    terms.iter().any(|term| {
        expression
            .match_indices(term.as_str())
            .any(|(start, _)| {
                let (before, after) = (&expression[..start], &expression[start + term.len()..]);
                (before.is_empty() || before.ends_with(" | ")) && (after.is_empty() || after.starts_with(" | "))
            })
    })
}

/// `selectors`, sorted and unique, as a cell may carry them: a whole binary
/// stands for its named tests and a family for the exact test of its name,
/// every named test is widened to its binary when the expression would exceed
/// [`TEST_FILTER_LIMIT`], and `None` when even the binaries do.
pub fn fitted(selectors: impl IntoIterator<Item = Selector>) -> Option<Vec<Selector>> {
    let unique = |selectors: BTreeSet<Selector>| selectors.into_iter().collect::<Vec<_>>();
    let fits = |selectors: &Vec<Selector>| selector_filter(selectors).len() <= TEST_FILTER_LIMIT;
    let given: BTreeSet<Selector> = selectors.into_iter().collect();
    let holds = |binary_id: &str, matcher: Match| given.contains(&Selector { binary_id: binary_id.to_owned(), matcher });
    let named: Vec<Selector> = given
        .iter()
        .filter(|selector| match &selector.matcher {
            Match::Binary => true,
            Match::Family(_) => !holds(&selector.binary_id, Match::Binary),
            Match::Exact(test) => {
                !holds(&selector.binary_id, Match::Binary) && !holds(&selector.binary_id, Match::Family(test.clone()))
            }
        })
        .cloned()
        .collect();
    if fits(&named) {
        return Some(named);
    }
    Some(unique(named.into_iter().map(|selector| Selector::binary(selector.binary_id)).collect())).filter(fits)
}

/// Whether `text` survives single quotes in a shell and one line of a file.
fn is_quotable(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(|c| c == '\'' || c.is_control())
}

/// `text` as nextest's `=` matcher reads it.
fn equality(text: &str) -> String {
    escaped(text, r"\),")
}

/// `text` as a literal inside nextest's `/…/` matcher.
fn pattern(text: &str) -> String {
    escaped(text, r"\.+*?()|[]{}^$#&-~/")
}

fn escaped(text: &str, special: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if special.contains(c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// The selectors a plan's `selectors` member holds, or every reason it holds
/// none, located under `label` (`schema._read_selectors`).
pub(super) fn read_selectors(label: &str, value: Option<&Json>) -> Result<Vec<Selector>, Vec<String>> {
    let Some(items) = array(value).filter(|items| !items.is_empty()) else {
        return Err(vec![format!("malformed-receipt: {label} selectors must be a non-empty list")]);
    };
    let mut problems = Vec::new();
    let mut selectors = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match read_selector(&format!("{label} selectors[{index}]"), item) {
            Ok(selector) => selectors.push(selector),
            Err(found) => problems.extend(found),
        }
    }
    if problems.is_empty() && !selectors.windows(2).all(|pair| pair[0] < pair[1]) {
        problems.push(format!("malformed-receipt: {label} selectors must be sorted and unique"));
    }
    if problems.is_empty() { Ok(selectors) } else { Err(problems) }
}

fn read_selector(where_: &str, item: &Json) -> Result<Selector, Vec<String>> {
    let mut problems = shape(where_, Some(item), SELECTOR_FIELDS);
    if !problems.is_empty() {
        return Err(problems);
    }
    let entry = object(Some(item)).expect("shape checked");
    let mut name = |field: &str| {
        let value = entry.get(field).and_then(Json::as_str).filter(|text| is_quotable(text));
        if value.is_none() {
            problems.push(format!(
                "malformed-receipt: {where_} {field} must be a non-empty string without quotes or control characters"
            ));
        }
        value.unwrap_or_default().to_owned()
    };
    let binary_id = name("binary_id");
    let test = entry.contains("test").then(|| name("test"));
    problems.extend(member(
        &format!("{where_} match"),
        entry.get("match"),
        SELECTOR_MATCHES,
        "malformed-receipt",
    ));
    let matcher = match (entry.get("match").and_then(Json::as_str), test) {
        (Some("binary"), None) => Some(Match::Binary),
        (Some("exact"), Some(test)) => Some(Match::Exact(test)),
        (Some("family"), Some(test)) => Some(Match::Family(test)),
        (Some("binary"), Some(_)) => {
            problems.push(format!("malformed-receipt: {where_} names a test, which a binary selector does not"));
            None
        }
        (Some(matcher @ ("exact" | "family")), None) => {
            problems.push(format!("malformed-receipt: {where_} matches {matcher} and names no test"));
            None
        }
        _ => None,
    };
    match matcher {
        Some(matcher) if problems.is_empty() => Ok(Selector { binary_id, matcher }),
        _ => Err(problems),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_match_renders_one_intersected_term() {
        let selectors = [
            Selector::binary("a::ui"),
            Selector::exact("a::l1", "one::two"),
            Selector::family("a::l1", "cases::adds"),
        ];
        assert_eq!(
            selector_filter(&selectors),
            "(binary_id(=a::ui)) | (binary_id(=a::l1) & test(=one::two)) | \
             (binary_id(=a::l1) & (test(=cases::adds) | test(/^cases::adds::/)))"
        );
    }

    #[test]
    fn names_are_escaped_for_the_matcher_that_reads_them() {
        assert_eq!(
            selector_filter(&[Selector::family("a", r"f(x), y\z/w.v")]),
            r"(binary_id(=a) & (test(=f(x\)\, y\\z/w.v) | test(/^f\(x\), y\\z\/w\.v::/)))"
        );
    }

    #[test]
    fn a_filter_over_the_limit_widens_to_binaries_and_then_to_nothing() {
        let tests = |count: usize| (0..count).map(|n| Selector::exact("a::l1", format!("t{n:0>60}")));
        let fits = fitted(tests(100).chain(tests(3))).expect("within the limit");
        assert_eq!(fits, tests(100).collect::<Vec<_>>(), "sorted and unique");
        assert_eq!(fitted(tests(300)), Some(vec![Selector::binary("a::l1")]));
        let binaries = (0..600).map(|n| Selector::exact(format!("package-{n:0>30}"), "t"));
        assert_eq!(fitted(binaries), None);
    }

    #[test]
    fn a_wider_selector_absorbs_the_tests_it_covers() {
        let given = [
            Selector::binary("a::ui"),
            Selector::exact("a::ui", "one"),
            Selector::family("a::ui", "cases"),
            Selector::exact("a::l1", "cases"),
            Selector::family("a::l1", "cases"),
            Selector::exact("a::l1", "cases::more"),
        ];
        assert_eq!(
            fitted(given),
            Some(vec![Selector::exact("a::l1", "cases::more"), Selector::family("a::l1", "cases"), Selector::binary("a::ui")])
        );
    }

    #[test]
    fn a_derived_filter_names_exactly_the_tests_its_selectors_do() {
        let filter = selector_filter(&[
            Selector::binary("a::ui"),
            Selector::exact("a::l1", "one::two"),
            Selector::family("a::l1", "cases::adds"),
        ]);
        for (binary, test, named) in [
            ("a::ui", "anything", true),
            ("a::l1", "one::two", true),
            ("a::l1", "cases::adds", true),
            ("a::l1", "cases::adds::case_1", true),
            ("a::l1", "one", false),
            ("a::l1", "one::two::three", false),
            ("a::l1", "cases", false),
            ("a::l1", "cases::adds_more", false),
            // The binary is half of the name.
            ("a::l2", "one::two", false),
            ("a::l2", "cases::adds::case_1", false),
            ("a", "anything", false),
        ] {
            assert_eq!(selects(&filter, binary, test), named, "{binary} {test}");
        }
    }

    #[test]
    fn a_filter_no_selectors_derive_names_nothing() {
        for filter in ["", "all()", "test(=t)", "not (binary_id(=a))", "(binary_id(=a)) & (test(=t))", "((binary_id(=a)) | test(=u))"] {
            assert!(!selects(filter, "a", "t"), "{filter}");
        }
        assert!(selects("(binary_id(=a))", "a", "t"), "the control");
    }

    #[test]
    fn a_name_that_cannot_be_quoted_widens_to_its_binary() {
        for name in ["it's", "a\nb", "a\tb", "\u{85}", ""] {
            assert_eq!(Selector::exact("a", name), Selector::binary("a"), "{name:?}");
            assert_eq!(Selector::family("a", name), Selector::binary("a"), "{name:?}");
        }
    }
}
