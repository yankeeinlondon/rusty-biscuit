//! Whether a `cfg` predicate holds only in a test build.

use super::tokens::{Kind, Token};

/// Whether `predicate`, the tokens inside `cfg(…)`, can be true only when
/// `test` is set. Anything this does not understand answers false, which
/// keeps the item shipped.
pub(super) fn requires_test(predicate: &[Token<'_>]) -> bool {
    match predicate {
        [word] => word.kind == Kind::Ident && word.text == "test",
        [name, open, inner @ .., _close] if open.is("(") && closes_last(&predicate[1..]) => {
            let mut members = split(inner).peekable();
            match name.text {
                "all" => members.any(requires_test),
                "any" => members.peek().is_some() && members.all(requires_test),
                _ => false,
            }
        }
        _ => false,
    }
}

/// Whether the delimiter that starts `tokens` is closed by its last token.
pub(super) fn closes_last(tokens: &[Token<'_>]) -> bool {
    let mut depth = 0_usize;
    tokens.iter().enumerate().find_map(|(index, token)| {
        match token.kind {
            Kind::Open => depth += 1,
            Kind::Close => depth -= 1,
            _ => {}
        }
        (depth == 0).then_some(index)
    }) == Some(tokens.len() - 1)
}

/// The comma-separated members at the top level of `tokens`.
pub(super) fn split<'t, 's>(tokens: &'t [Token<'s>]) -> impl Iterator<Item = &'t [Token<'s>]> {
    let mut depth = 0_usize;
    tokens
        .split(move |token| {
            match token.kind {
                Kind::Open => depth += 1,
                Kind::Close => depth -= 1,
                _ => {}
            }
            depth == 0 && token.is(",")
        })
        .filter(|member| !member.is_empty())
}

#[cfg(test)]
mod tests {
    use super::super::tokens::tokenize;
    use super::requires_test;

    #[test]
    fn only_predicates_that_imply_test_require_it() {
        for (predicate, expected) in [
            ("test", true),
            ("all(test, unix)", true),
            ("all(unix, all(windows, test),)", true),
            ("any(test, all(test, unix))", true),
            ("any(test, unix)", false),
            ("any(test, feature = \"test\")", false),
            ("not(test)", false),
            ("all(unix, not(test))", false),
            ("not(any(test))", false),
            ("feature = \"test\"", false),
            ("target_os = \"linux\"", false),
            ("any()", false),
            ("all()", false),
            ("test, unix", false),
            ("", false),
        ] {
            let tokens = tokenize(predicate).expect("balanced tokens");
            assert_eq!(requires_test(&tokens), expected, "{predicate}");
        }
    }
}
