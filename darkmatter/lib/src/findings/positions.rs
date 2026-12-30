//! Removes a parser's written coordinates from its own message.
//!
//! A person finds an error by its file and excerpt, so human output never
//! prints a line, column, or offset. Data output keeps the parser's text.

use std::borrow::Cow;

/// `message`, a parser's own words, without the line, column, and byte or
/// character offsets it writes.
///
/// Text the parser quotes is the author's and is kept as written, as is a
/// position that counts data (`segment at position 2`). A TOML parser's drawn
/// snippet is reduced to its explanation. Call this on a parser's message
/// only, never on text an author, a provider, or a command wrote.
///
/// ## Examples
///
/// ```
/// use darkmatter::findings::without_positions;
///
/// assert_eq!(
///     without_positions("did not find `]` at line 2 column 1, while parsing a sequence at line 1 column 4"),
///     "did not find `]`, while parsing a sequence",
/// );
/// ```
#[must_use]
pub fn without_positions(message: &str) -> Cow<'_, str> {
    let source = without_toml_snippet(message);
    let text = source.as_ref();
    let mut kept = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(ch) = text[at..].chars().next() {
        if let Some(end) = quoted_end(text, at) {
            kept.push_str(&text[at..end]);
            at = end;
        } else if let Some(end) = remove_position(text, at, &mut kept) {
            at = end;
        } else {
            kept.push(ch);
            at += ch.len_utf8();
        }
    }
    if kept == message { Cow::Borrowed(message) } else { Cow::Owned(kept) }
}

/// `TOML parse error at line L, column C`, the drawn source, and a caret row
/// come before the explanation, on lines of their own or folded onto one.
fn without_toml_snippet(message: &str) -> Cow<'_, str> {
    let explained = || {
        let start = message.find("TOML parse error at line ")?;
        let after = position(&message[start + "TOML parse error at ".len()..])?;
        let drawn = &message[start + "TOML parse error at ".len() + after..];
        if !drawn.trim_start().starts_with('|') {
            return None;
        }
        // The caret row is the last `|` row, so the author's own text above
        // it cannot be taken for it.
        let caret = drawn.rmatch_indices('|').find_map(|(bar, _)| {
            let row = drawn[bar + 1..].trim_start_matches(' ');
            let rest = row.trim_start_matches('^');
            (rest.len() < row.len() && rest.starts_with(char::is_whitespace)).then_some(rest)
        })?;
        Some(format!("{}{}", &message[..start], caret.trim()))
    };
    explained().map_or(Cow::Borrowed(message), Cow::Owned)
}

/// Where the quotation opened at `at` ends. A quote that never closes, an
/// apostrophe, and a quote followed by a space open none, so the text after
/// a stray quote is still read.
fn quoted_end(text: &str, at: usize) -> Option<usize> {
    let quote = text[at..].chars().next().filter(|ch| matches!(ch, '"' | '`' | '\''))?;
    if text[..at].chars().next_back().is_some_and(char::is_alphanumeric) {
        return None;
    }
    let inside = &text[at + 1..];
    if inside.starts_with(' ') {
        return None;
    }
    let mut escaped = false;
    inside.char_indices().find_map(|(index, ch)| {
        if std::mem::take(&mut escaped) {
            return None;
        }
        escaped = ch == '\\' && quote != '`';
        let next = inside[index + ch.len_utf8()..].chars().next();
        (ch == quote && !next.is_some_and(char::is_alphanumeric)).then_some(at + 1 + index + 1)
    })
}

/// Where the coordinate at `at` ends, its lead-in removed from the text
/// already `kept`; `None` when `at` starts no coordinate.
fn remove_position(text: &str, at: usize, kept: &mut String) -> Option<usize> {
    let rest = &text[at..];
    // `online 2` holds no `line 2`.
    if rest.starts_with(char::is_alphabetic) && kept.chars().next_back().is_some_and(char::is_alphanumeric) {
        return None;
    }
    // `; the key is first written at line 1 column 1` says nothing but the place.
    if let Some(place) = rest.strip_prefix("; the key is first written at ") {
        return Some(text.len() - place.len() + position(place)?);
    }
    // So does `(line 3, column 1)`, and `(first defined at line 3)`.
    if let Some(inside) = rest.strip_prefix('(') {
        let place = ["", "at ", "first defined at ", "declared at ", "opened at ", "byte ", "char "]
            .into_iter()
            .find_map(|lead| {
                let place = inside.strip_prefix(lead)?;
                let end = if matches!(lead, "byte " | "char ") { number(place)? } else { position(place)? };
                place[end..].strip_prefix(')')
            })?;
        trim_space(kept);
        return Some(text.len() - place.len());
    }
    for lead in ["starting on ", "starting at ", "on ", "at ", "from ", ""] {
        let Some(place) = rest.strip_prefix(lead) else { continue };
        let length = match lead {
            "from " => place.strip_prefix("index ").and_then(number).map(|end| "index ".len() + end),
            "at " => position(place).or_else(|| {
                let counted = place.strip_prefix("position ").or_else(|| place.strip_prefix("offset "))?;
                // A property path's segments are counted, not located.
                (!kept.ends_with("segment ")).then_some(place.len() - counted.len() + number(counted)?)
            }),
            // A bare `line 2` is a coordinate only where a clause begins.
            "" if !(kept.is_empty() || kept.ends_with(": ")) => None,
            _ => position(place),
        };
        let Some(length) = length else { continue };
        let end = text.len() - place.len() + length;
        // `line 2: the reason` labels what follows it.
        if (kept.is_empty() || kept.ends_with(": "))
            && let Some(labeled) = text[end..].strip_prefix(": ")
        {
            return Some(text.len() - labeled.len());
        }
        trim_space(kept);
        if kept.ends_with(':') {
            kept.pop();
        }
        return Some(end);
    }
    None
}

fn trim_space(kept: &mut String) {
    kept.truncate(kept.trim_end().len());
}

/// Where `line L`, `line L column C`, or `line L, column C` at the start of
/// `text` ends, with a `(byte N)` or `(char N)` that follows it.
fn position(text: &str) -> Option<usize> {
    let mut end = "line ".len() + number(text.strip_prefix("line ")?)?;
    for word in [" column ", ", column "] {
        if let Some(digits) = text[end..].strip_prefix(word).and_then(number) {
            end += word.len() + digits;
            break;
        }
    }
    for word in [" (byte ", " (char "] {
        if let Some(rest) = text[end..].strip_prefix(word)
            && let Some(digits) = number(rest)
            && rest[digits..].starts_with(')')
        {
            end += word.len() + digits + 1;
            break;
        }
    }
    Some(end)
}

/// Where the number at the start of `text` ends; `None` inside a longer word.
fn number(text: &str) -> Option<usize> {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0 && !text[digits..].starts_with(char::is_alphanumeric)).then_some(digits)
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! shown {
        ($($name:ident: $written:expr => $shown:expr;)*) => {$(
            #[test]
            fn $name() { assert_eq!(without_positions($written), $shown); }
        )*};
    }

    shown! {
        yaml_two_marks: "did not find expected ',' or ']' at line 3 column 1, while parsing a flow sequence at line 2 column 8"
            => "did not find expected ',' or ']', while parsing a flow sequence";
        yaml_one_mark: "unknown anchor at line 1 column 4" => "unknown anchor";
        yaml_reader: "control characters are not allowed at position 3" => "control characters are not allowed";
        yaml_comma: "not valid YAML at line 12, column 3" => "not valid YAML";
        yaml_line_alone: "stopped at line 7" => "stopped";
        yaml_repeated_key: "duplicate entry with key \"a\"; the key is first written at line 1 column 1" => "duplicate entry with key \"a\"";
        yaml_first_defined: "duplicate mapping key `a` (first defined at line 1)" => "duplicate mapping key `a`";
        number_admission: "the number cannot be held; quote it to keep it as text at line 1 column 4"
            => "the number cannot be held; quote it to keep it as text";
        json: "EOF while parsing a list at line 1 column 15" => "EOF while parsing a list";
        json5: "ParsingError: Expecting ']' at end of array: line 1 column 15 (char 14)" => "ParsingError: Expecting ']' at end of array";
        json5_prefixed: "JSON5 parse error: ParsingError: Expecting ']' at end of array: line 1 column 15 (char 14)"
            => "JSON5 parse error: ParsingError: Expecting ']' at end of array";
        json_lines: "line 1: EOF while parsing a list" => "EOF while parsing a list";
        json_lines_nested: "not JSON Lines: line 12: EOF while parsing a list at line 1 column 3" => "not JSON Lines: EOF while parsing a list";
        ignore_file: "/repo/.gitignore: line 3: error parsing glob" => "/repo/.gitignore: error parsing glob";
        csv_width: "row on line 2 (byte 4) has 3 fields; the header has 2" => "row has 3 fields; the header has 2";
        csv_unterminated: "unterminated quoted field starting on line 2 (byte 4)" => "unterminated quoted field";
        csv_stray_quote: "quote inside an unquoted field on line 2 (byte 5)" => "quote inside an unquoted field";
        csv_after_quote: "text after a closing quote on line 2 (byte 7)" => "text after a closing quote";
        toml_drawn: "TOML parse error at line 3, column 1\n  |\n3 | b=2\n  | ^\nmissing comma between array elements, expected `,`\n"
            => "missing comma between array elements, expected `,`";
        toml_folded: "not valid TOML: TOML parse error at line 3, column 1   | 3 | b=2   | ^^ missing comma between array elements, expected `,`"
            => "not valid TOML: missing comma between array elements, expected `,`";
        repeated_key_unquoted: "duplicate entry with key true; the key is first written at line 1 column 1" => "duplicate entry with key true";
        toml_header_alone: "TOML parse error at line 3, column 1" => "TOML parse error";
        utf8_byte: "the file is not valid UTF-8 (byte 3)" => "the file is not valid UTF-8";
        utf8_index: "invalid utf-8 sequence of 1 bytes from index 3" => "invalid utf-8 sequence of 1 bytes";
        quoted_key: "duplicate entry with key \"x at line 1 column 2\" at line 3 column 4" => "duplicate entry with key \"x at line 1 column 2\"";
        quoted_escape: r#"duplicate entry with key "x\" at line 1 column 2" at line 3 column 4"# => r#"duplicate entry with key "x\" at line 1 column 2""#;
        quoted_backticks: "unknown field `x at line 1 column 2` at line 3 column 4" => "unknown field `x at line 1 column 2`";
        quoted_apostrophes: "unknown field 'x (byte 3)' at line 3 column 4" => "unknown field 'x (byte 3)'";
        unbalanced_quote: "found a stray \" at line 1 column 2, while scanning at line 3 column 4" => "found a stray \", while scanning";
        apostrophe: "doesn't start a token at line 1 column 2, and can't at line 3" => "doesn't start a token, and can't";
        counted_segment: "property path `a..b` has an empty segment at position 2" => "property path `a..b` has an empty segment at position 2";
        not_a_position: "looked at line endings on line 2nd, row 3" => "looked at line endings on line 2nd, row 3";
        untouched: "invalid type: string \"a\", expected a mapping" => "invalid type: string \"a\", expected a mapping";
        multibyte: "é→ stopped at line 2 column 3: ü" => "é→ stopped: ü";
    }
}
