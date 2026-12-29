use unicode_width::UnicodeWidthChar;

use crate::{terminal::Terminal, utils::word_wrap::truncate, utils::wrap_policy::WordWrap};

/// Splits the string content passed in into a vector of string based
/// on any explicit new lines found in the content.
pub fn split_lines<T: Into<String>>(content: T) -> Vec<String> {
    content.into().split('\n').map(|s| s.to_string()).collect()
}

/// Opens a run that word wrap treats as one unbreakable word.
///
/// The render-tree fold wraps a URL it prints as visible text (a link or
/// image that cannot be clickable) between [`UNBREAKABLE_START`] and
/// [`UNBREAKABLE_END`]. [`wrap_lines`] never breaks inside the run: when the
/// run does not fit it moves to its own line, and when it is longer than the
/// width it overflows that line. A fixed-width cell or column splits a run that
/// is longer than the cell. Both markers are zero-width,
/// default-ignorable code points, so width measurement skips them; the fold
/// removes them ([`strip_unbreakable_markers`]) once the last wrap has run.
pub const UNBREAKABLE_START: char = '\u{2063}';

/// Closes a run opened by [`UNBREAKABLE_START`].
pub const UNBREAKABLE_END: char = '\u{2064}';

/// Wraps `text` in the unbreakable-run markers.
pub fn unbreakable(text: &str) -> String {
    format!("{UNBREAKABLE_START}{text}{UNBREAKABLE_END}")
}

/// Removes every unbreakable-run marker from `content`.
pub fn strip_unbreakable_markers(content: &str) -> String {
    if !content.contains([UNBREAKABLE_START, UNBREAKABLE_END]) {
        return content.to_string();
    }
    content
        .chars()
        .filter(|&ch| ch != UNBREAKABLE_START && ch != UNBREAKABLE_END)
        .collect()
}

/// Normalizes terminal output to plain text: removes every escape sequence
/// and every other control character except newline and tab, then trims
/// trailing whitespace from each line.
///
/// ## Examples
///
/// ```
/// use biscuit_terminal::utils::block_constraint::normalize_plain;
///
/// assert_eq!(normalize_plain("\x1b[1mbold\x1b[0m  \n> "), "bold\n>");
/// ```
pub fn normalize_plain(content: &str) -> String {
    let mut stripped = String::with_capacity(content.len());
    let bytes = content.as_bytes();
    let mut idx = 0usize;
    while idx < content.len() {
        if bytes[idx] == 0x1b {
            idx = escape_sequence_end(content, idx);
            continue;
        }
        let Some(ch) = content[idx..].chars().next() else {
            break;
        };
        idx += ch.len_utf8();
        if ch.is_control() && ch != '\n' && ch != '\t' {
            continue;
        }
        if ch == UNBREAKABLE_START || ch == UNBREAKABLE_END {
            continue;
        }
        stripped.push(ch);
    }
    stripped
        .split('\n')
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Where the token that crosses `width` ends: the first whitespace outside an
/// unbreakable run, or just after the first of `break_chars`, or the end of
/// `content`.
///
/// When the crossing lands inside an unbreakable run, only whitespace ends the
/// token, so punctuation attached to a printed URL stays with it.
fn overlong_token_end(content: &str, width: u32, break_chars: &[char]) -> usize {
    let bytes = content.as_bytes();
    let mut idx = 0usize;
    let mut visible = 0u32;
    let mut in_run = false;
    let mut in_word = false;
    let mut crossed = false;
    let mut crossed_in_run = false;
    while idx < content.len() {
        if bytes[idx] == 0x1b {
            idx = escape_sequence_end(content, idx);
            continue;
        }
        let Some(ch) = content[idx..].chars().next() else {
            break;
        };
        if ch == UNBREAKABLE_START || ch == UNBREAKABLE_END {
            in_run = ch == UNBREAKABLE_START;
            idx += ch.len_utf8();
            continue;
        }
        if !crossed {
            visible = visible.saturating_add(UnicodeWidthChar::width(ch).unwrap_or(1) as u32);
            crossed = visible > width;
            crossed_in_run = crossed && in_run;
        }
        if crossed && !in_run {
            if ch.is_whitespace() {
                return idx;
            }
            if in_word && !crossed_in_run && break_chars.contains(&ch) {
                return idx + ch.len_utf8();
            }
        }
        in_word = ch.is_alphanumeric();
        idx += ch.len_utf8();
    }
    content.len()
}

/// The **BlockContent** struct takes a string and converts into
/// a vector of lines by splitting
pub struct BlockContent {
    lines: Vec<String>,
}

impl From<String> for BlockContent {
    fn from(value: String) -> Self {
        BlockContent {
            lines: split_lines(value),
        }
    }
}

impl From<&String> for BlockContent {
    fn from(value: &String) -> Self {
        BlockContent {
            lines: split_lines(value.clone()),
        }
    }
}

impl From<&str> for BlockContent {
    fn from(value: &str) -> Self {
        BlockContent {
            lines: split_lines(value.to_string()),
        }
    }
}

impl BlockContent {
    pub fn new<T: Into<String>>(content: T) -> Self {
        BlockContent::from(content.into())
    }

    /// produces a vector where each element in in the vector
    /// represents a line in the content, and the value represents
    /// the length of the line after all escape codes have been
    /// removed.
    pub fn content_length(self) -> Vec<u32> {
        self.lines
            .into_iter()
            .map(|line| {
                // Strip ANSI escape codes (e.g., \x1b[31m, \x1b[0m)
                // This pattern matches CSI sequences: ESC followed by [ and any characters until a letter
                let stripped = regex::Regex::new(r"\x1b\[[0-9;]*[a-zA-Z]")
                    .unwrap()
                    .replace_all(&line, "");
                // Also strip OSC sequences (e.g., \x1b]0;title\x07)
                let stripped = regex::Regex::new(r"\x1b\].*?\x07")
                    .unwrap()
                    .replace_all(&stripped, "");
                stripped.len() as u32
            })
            .collect()
    }
}

/// Converts a vector of strings into a single string
pub fn join_lines<T: Into<String>>(blocks: Vec<T>) -> String {
    blocks
        .into_iter()
        .map(|block| block.into())
        .collect::<Vec<String>>()
        .join("\n")
}

/// Determines the length -- in characters -- of the text being evaluated.
///
/// This must not only strip out all escape codes from the content as a
/// simple first measure, but also consider the length based on grapheme
/// clusters.
pub fn plain_text_length(eval: &str, term: Option<&Terminal>) -> u32 {
    let _ = term;
    visible_width(eval)
}

/// splits content
pub fn split_line<T: Into<String>>(content: T, width: &u32) -> (String, String) {
    let content = content.into();
    split_at_visible_width(&content, *width)
}

fn escape_sequence_end(content: &str, start: usize) -> usize {
    let bytes = content.as_bytes();
    if start >= bytes.len() {
        return bytes.len();
    }
    if bytes[start] != 0x1b {
        return (start + 1).min(bytes.len());
    }
    if start + 1 >= bytes.len() {
        return bytes.len();
    }

    match bytes[start + 1] {
        b'[' => {
            let mut idx = start + 2;
            while idx < bytes.len() {
                let byte = bytes[idx];
                idx += 1;
                if (0x40..=0x7e).contains(&byte) {
                    break;
                }
            }
            idx
        }
        b']' => {
            let mut idx = start + 2;
            while idx < bytes.len() {
                let byte = bytes[idx];
                if byte == 0x07 {
                    idx += 1;
                    break;
                }
                if byte == 0x1b && idx + 1 < bytes.len() && bytes[idx + 1] == b'\\' {
                    idx += 2;
                    break;
                }
                idx += 1;
            }
            idx
        }
        // DCS (ESC P ... ST), including a tmux passthrough envelope: inside
        // it every ESC of the wrapped sequence is doubled, so only an ESC \
        // that is not part of a doubled pair ends it.
        b'P' => {
            let mut idx = start + 2;
            while idx < bytes.len() {
                if bytes[idx] == 0x1b && idx + 1 < bytes.len() {
                    match bytes[idx + 1] {
                        b'\\' => {
                            idx += 2;
                            break;
                        }
                        0x1b => {
                            idx += 2;
                            continue;
                        }
                        _ => {}
                    }
                }
                idx += 1;
            }
            idx
        }
        // APC sequences (ESC _ ... ST) - used by Kitty graphics protocol
        b'_' => {
            let mut idx = start + 2;
            while idx < bytes.len() {
                if bytes[idx] == 0x1b && idx + 1 < bytes.len() && bytes[idx + 1] == b'\\' {
                    idx += 2;
                    break;
                }
                idx += 1;
            }
            idx
        }
        _ => {
            if let Some(ch) = content[start + 1..].chars().next() {
                start + 1 + ch.len_utf8()
            } else {
                bytes.len()
            }
        }
    }
}

pub fn visible_width(content: &str) -> u32 {
    let mut width = 0u32;
    let mut idx = 0usize;
    let bytes = content.as_bytes();

    while idx < content.len() {
        if bytes[idx] == 0x1b {
            idx = escape_sequence_end(content, idx);
            continue;
        }

        let ch = match content[idx..].chars().next() {
            Some(ch) => ch,
            None => break,
        };
        // Characters with ambiguous/unknown width (e.g., emoji like ✅, ⛔) typically
        // render as 2 columns in modern terminals. Regular symbols like ✗ return
        // Some(1) from unicode_width and are handled correctly.
        width = width.saturating_add(UnicodeWidthChar::width(ch).unwrap_or(1) as u32);
        idx += ch.len_utf8();
    }

    width
}

/// [`visible_width`] that stops scanning once the width exceeds `cap`, so a
/// caller asking "does this fit?" pays for at most `cap` columns rather than
/// the whole string. Returns the exact width when it is `<= cap`, and some
/// value `> cap` otherwise.
fn visible_width_capped(content: &str, cap: u32) -> u32 {
    let mut width = 0u32;
    let mut idx = 0usize;
    let bytes = content.as_bytes();

    while idx < content.len() && width <= cap {
        if bytes[idx] == 0x1b {
            idx = escape_sequence_end(content, idx);
            continue;
        }

        let ch = match content[idx..].chars().next() {
            Some(ch) => ch,
            None => break,
        };
        width = width.saturating_add(UnicodeWidthChar::width(ch).unwrap_or(1) as u32);
        idx += ch.len_utf8();
    }

    width
}

/// Splits `content` into its visible body and the run of trailing escape
/// sequences that follow the last visible character.
///
/// The trailing run is exactly the closing envelope a styled inline node
/// appends after its visible label — an SGR reset plus ancestor-style restore,
/// and any OSC8 link close. Truncators ([`truncate`]) keep only the visible
/// prefix and discard the cut tail, which would strip this run and leak the
/// node's color into following content. Callers split it off, truncate the
/// body, then re-append it. Returns `(body, trailing)` with
/// `format!("{body}{trailing}") == content`.
pub fn split_trailing_escapes(content: &str) -> (&str, &str) {
    let bytes = content.as_bytes();
    let mut idx = 0usize;
    let mut last_visible_end = 0usize;

    while idx < content.len() {
        if bytes[idx] == 0x1b {
            idx = escape_sequence_end(content, idx);
            continue;
        }

        let ch = match content[idx..].chars().next() {
            Some(ch) => ch,
            None => break,
        };
        idx += ch.len_utf8();
        last_visible_end = idx;
    }

    content.split_at(last_visible_end)
}

pub fn split_at_visible_width(content: &str, width: u32) -> (String, String) {
    if width == 0 {
        return (String::new(), content.to_string());
    }

    let mut head = String::new();
    let mut pending = String::new();
    let mut visible = 0u32;
    let mut idx = 0usize;
    let bytes = content.as_bytes();

    while idx < content.len() {
        if bytes[idx] == 0x1b {
            let end = escape_sequence_end(content, idx);
            pending.push_str(&content[idx..end]);
            idx = end;
            continue;
        }

        let ch = match content[idx..].chars().next() {
            Some(ch) => ch,
            None => break,
        };
        let ch_width = UnicodeWidthChar::width(ch).unwrap_or(1) as u32;
        let ch_len = ch.len_utf8();

        if visible.saturating_add(ch_width) > width {
            if visible == 0 {
                head.push_str(&pending);
                pending.clear();
                head.push(ch);
                idx += ch_len;
                return (head, content[idx..].to_string());
            }

            let mut tail = String::new();
            tail.push_str(&pending);
            tail.push_str(&content[idx..]);
            return (head, tail);
        }

        head.push_str(&pending);
        pending.clear();
        head.push(ch);
        visible = visible.saturating_add(ch_width);
        idx += ch_len;
    }

    head.push_str(&pending);
    (head, String::new())
}

fn trim_leading_whitespace_preserve_escapes(content: &str) -> String {
    let mut idx = 0usize;
    let mut prefix = String::new();
    let bytes = content.as_bytes();

    while idx < content.len() {
        if bytes[idx] == 0x1b {
            let end = escape_sequence_end(content, idx);
            prefix.push_str(&content[idx..end]);
            idx = end;
            continue;
        }

        let ch = match content[idx..].chars().next() {
            Some(ch) => ch,
            None => break,
        };
        if ch.is_whitespace() {
            idx += ch.len_utf8();
            continue;
        }
        break;
    }

    format!("{}{}", prefix, &content[idx..])
}

/// The last place a row of `content` may end within `width`, as
/// `(byte index, byte length, is whitespace)` of the break character.
///
/// Whitespace just past a row that fills the width exactly is a break too. Leading
/// whitespace is not: breaking there would print a blank row and drop the
/// indentation of the token after it. A break character ends a row only right
/// after a letter or digit: a sign or a flag (`-07:00`, `` `--deny` ``) stays with
/// what it introduces.
fn find_break_position(
    content: &str,
    width: u32,
    break_chars: &[char],
) -> Option<(usize, usize, bool)> {
    let mut visible = 0u32;
    let mut idx = 0usize;
    let bytes = content.as_bytes();
    let mut last_break: Option<(usize, usize, bool)> = None;
    let mut leading_break: Option<(usize, usize, bool)> = None;
    let mut seen_text = false;
    let mut in_word = false;
    let mut in_run = false;

    while idx < content.len() {
        if bytes[idx] == 0x1b {
            idx = escape_sequence_end(content, idx);
            continue;
        }

        let ch = match content[idx..].chars().next() {
            Some(ch) => ch,
            None => break,
        };
        let ch_width = UnicodeWidthChar::width(ch).unwrap_or(1) as u32;
        let ch_len = ch.len_utf8();

        if ch == UNBREAKABLE_START || ch == UNBREAKABLE_END {
            in_run = ch == UNBREAKABLE_START;
            idx += ch_len;
            continue;
        }

        if ch_width == 0 {
            idx += ch_len;
            continue;
        }

        let whitespace = ch.is_whitespace() && !in_run;
        if visible.saturating_add(ch_width) > width {
            if whitespace && seen_text {
                last_break = Some((idx, ch_len, true));
            }
            break;
        }

        visible = visible.saturating_add(ch_width);
        if whitespace && !seen_text {
            leading_break = Some((idx, ch_len, true));
        } else if !in_run && (whitespace || (in_word && break_chars.contains(&ch))) {
            last_break = Some((idx, ch_len, whitespace));
        }
        seen_text |= !ch.is_whitespace();
        in_word = ch.is_alphanumeric();

        idx += ch_len;
    }

    // A row of nothing but whitespace ends at the width.
    last_break.or_else(|| {
        leading_break.filter(|(at, _, _)| {
            visible_width_capped(&trim_leading_whitespace_preserve_escapes(&content[*at..]), 0) == 0
        })
    })
}

/// What a wrap does with a token wider than its row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OverlongToken {
    /// Print it whole on its own row, past the width.
    Overflow,
    /// Split it at the width, adding no hyphen.
    HardSplit,
}

/// Wraps `lines` for flowing text at `width`.
///
/// A token wider than the row is printed whole on its own row, which therefore
/// exceeds `width`. [`WordWrap::None`] and [`WordWrap::Truncate`] stay within it.
pub fn wrap_lines(lines: Vec<String>, strategy: &WordWrap, width: u32) -> Vec<String> {
    if width == 0 {
        return lines.into_iter().map(|_| String::new()).collect();
    }
    wrap_rows(lines, strategy, width, width, OverlongToken::Overflow)
}

/// Wraps `lines` for a fixed-width cell or column: every row fits `width`,
/// because a token wider than it (a marked URL included) is split there.
pub(crate) fn wrap_lines_bounded(lines: Vec<String>, strategy: &WordWrap, width: u32) -> Vec<String> {
    if width == 0 {
        return lines.into_iter().map(|_| String::new()).collect();
    }
    wrap_rows(lines, strategy, width, width, OverlongToken::HardSplit)
}

/// [`wrap_lines`] with its own width for the first row, for text that follows a
/// marker on that row only. Every later row, including one after an authored
/// newline, uses `continuation_width`.
///
/// The rows carry no indentation: balance their escapes with
/// [`sanitize_wrapped_lines`] before prefixing any. A zero width counts as one
/// column, so a marker wider than the space for it loses no text.
pub(crate) fn wrap_lines_with_widths(
    lines: Vec<String>,
    strategy: &WordWrap,
    first_width: u32,
    continuation_width: u32,
) -> Vec<String> {
    wrap_rows(
        lines,
        strategy,
        first_width.max(1),
        continuation_width.max(1),
        OverlongToken::Overflow,
    )
}

fn wrap_rows(
    lines: Vec<String>,
    strategy: &WordWrap,
    first_width: u32,
    continuation_width: u32,
    overlong: OverlongToken,
) -> Vec<String> {
    let (break_chars, hanging_indent): (&[char], u32) = match strategy {
        WordWrap::WrapProse(_, hang) => (&['-'], hang.unwrap_or(0)),
        WordWrap::BespokeProse(_, chars, hang) => (chars, hang.unwrap_or(0)),
        WordWrap::None | WordWrap::Truncate(_) => (&[], 0),
    };
    let hanging_pad = " ".repeat(hanging_indent as usize);
    let hanging_width = continuation_width.saturating_sub(hanging_indent).max(1);

    let mut wrapped: Vec<String> = Vec::new();
    // Each check below is bounded by the row width: wrapping a long line row
    // by row must not rescan the whole remainder per row.
    for line in lines {
        let mut remaining = line;

        loop {
            // If only escape sequences remain (0 visible width but non-empty),
            // append them to the previous line so they don't become a blank row.
            // This happens when a word-wrap split lands just before closing
            // sequences like \x1b[0m or \x1b]8;;\x1b\\.
            if !remaining.is_empty() && visible_width_capped(&remaining, 0) == 0 {
                if let Some(last) = wrapped.last_mut() {
                    last.push_str(&remaining);
                }
                break;
            }

            let (pad, width) = if wrapped.is_empty() {
                ("", first_width)
            } else {
                (hanging_pad.as_str(), hanging_width)
            };
            if visible_width_capped(&remaining, width) <= width {
                wrapped.push(format!("{pad}{remaining}"));
                break;
            }

            let (head, tail) = match strategy {
                WordWrap::Truncate(indicator) => {
                    let default_indicator = String::from("…");
                    let indicator_ref = indicator.as_ref().unwrap_or(&default_indicator);
                    wrapped.push(truncate(remaining, indicator_ref, &width));
                    break;
                }
                WordWrap::None => split_at_visible_width(&remaining, width),
                WordWrap::WrapProse(..) | WordWrap::BespokeProse(..) => {
                    split_prose_row(&remaining, width, break_chars, overlong)
                }
            };
            wrapped.push(format!("{pad}{head}"));
            if tail.is_empty() {
                break;
            }
            remaining = tail;
        }
    }

    wrapped
}

/// Splits one row off `content`, which is wider than `width`.
fn split_prose_row(
    content: &str,
    width: u32,
    break_chars: &[char],
    overlong: OverlongToken,
) -> (String, String) {
    let end = match find_break_position(content, width, break_chars) {
        Some((at, _, true)) => at,
        Some((at, len, false)) => at + len,
        None if overlong == OverlongToken::HardSplit => return split_at_visible_width(content, width),
        None => overlong_token_end(content, width, break_chars),
    };
    // Trimming applies to a break character as well: breaking after the comma
    // in "a, b" must not carry its space into the next row.
    (
        content[..end].to_string(),
        trim_leading_whitespace_preserve_escapes(&content[end..]),
    )
}

/// Ensures each line in a multi-line split is ANSI-self-contained.
///
/// When text containing ANSI escape sequences is word-wrapped, a color or
/// hyperlink opened on one line may carry across the split boundary. This
/// causes "color bleed" when lines are rendered side-by-side (e.g. in table
/// cells sharing a row with other columns).
///
/// This function:
/// 1. Appends `\x1b[0m` (and OSC8 close) at the end of each non-last line
///    that has active styles
/// 2. Re-opens those styles at the start of the next line
pub fn sanitize_wrapped_lines(lines: Vec<String>) -> Vec<String> {
    if lines.len() <= 1 {
        return lines;
    }

    let last_idx = lines.len() - 1;
    let mut result = Vec::with_capacity(lines.len());
    let mut carry_fg: Option<String> = None;
    let mut carry_osc8: Option<String> = None;

    for (i, line) in lines.into_iter().enumerate() {
        let mut current = String::new();

        // Re-apply carried state from previous line
        if let Some(ref osc8) = carry_osc8 {
            current.push_str(osc8);
        }
        if let Some(ref fg) = carry_fg {
            current.push_str(fg);
        }
        current.push_str(&line);

        // Scan the full line (with carried prefixes) for active state
        let (new_fg, new_osc8) = active_ansi_state(&current);

        // Close active state at end of non-last lines
        if i < last_idx && (new_fg.is_some() || new_osc8.is_some()) {
            if new_osc8.is_some() {
                current.push_str("\x1b]8;;\x1b\\");
            }
            current.push_str("\x1b[0m");
        }

        carry_fg = new_fg;
        carry_osc8 = new_osc8;
        result.push(current);
    }

    result
}

/// The set of SGR attributes still open at a point in a string.
///
/// Tracking the **full** set — emphasis plus foreground and background — is what
/// keeps a bold or background run (not just a foreground color) from bleeding
/// past a wrapped/multiline split into padding, borders, or the next line.
#[derive(Default)]
struct SgrState {
    bold: bool,
    dim: bool,
    italic: bool,
    /// The active underline param token (`"4"`, `"21"`, or an ITU `"4:2"`), or
    /// `None` when no underline is open. Stored verbatim so the subtype survives
    /// a re-open.
    underline: Option<String>,
    blink: bool,
    inverse: bool,
    strikethrough: bool,
    /// Active foreground color params, e.g. `["31"]` or `["38","2","255","0","0"]`.
    fg: Vec<String>,
    /// Active background color params.
    bg: Vec<String>,
}

impl SgrState {
    /// The single `\x1b[…m` run that re-applies every active attribute, or
    /// `None` when nothing is open.
    fn reopen_run(&self) -> Option<String> {
        let mut codes: Vec<String> = Vec::new();
        if self.bold {
            codes.push("1".into());
        }
        if self.dim {
            codes.push("2".into());
        }
        if self.italic {
            codes.push("3".into());
        }
        if let Some(u) = &self.underline {
            codes.push(u.clone());
        }
        if self.blink {
            codes.push("5".into());
        }
        if self.inverse {
            codes.push("7".into());
        }
        if self.strikethrough {
            codes.push("9".into());
        }
        codes.extend(self.fg.iter().cloned());
        codes.extend(self.bg.iter().cloned());
        (!codes.is_empty()).then(|| format!("\x1b[{}m", codes.join(";")))
    }
}

/// Number of `;`-separated tokens an extended-color introducer consumes,
/// starting at its `38`/`48` token: `…;5;n` → 3, `…;2;r;g;b` → 5. Falls back to
/// 1 for a malformed form so the parser always advances.
fn extended_color_span(tokens: &[&str]) -> usize {
    match tokens.get(1).copied() {
        Some("5") => 3.min(tokens.len()),
        Some("2") => 5.min(tokens.len()),
        _ => 1,
    }
}

/// Folds one CSI SGR parameter list into `state`.
fn apply_sgr_params(params: &str, state: &mut SgrState) {
    // `\x1b[m` (empty params) is shorthand for a full reset.
    if params.is_empty() {
        *state = SgrState::default();
        return;
    }
    let tokens: Vec<&str> = params.split(';').collect();
    let mut i = 0;
    while i < tokens.len() {
        let tok = tokens[i];
        // ITU sub-parameter underline form (`4:0` off, `4:2` double, …).
        if tok.starts_with("4:") {
            state.underline = (tok != "4:0").then(|| tok.to_string());
            i += 1;
            continue;
        }
        let Ok(n) = tok.parse::<u32>() else {
            i += 1;
            continue;
        };
        match n {
            0 => *state = SgrState::default(),
            1 => state.bold = true,
            2 => state.dim = true,
            3 => state.italic = true,
            4 => state.underline = Some("4".into()),
            5 => state.blink = true,
            7 => state.inverse = true,
            9 => state.strikethrough = true,
            21 => state.underline = Some("21".into()),
            22 => {
                state.bold = false;
                state.dim = false;
            }
            23 => state.italic = false,
            24 => state.underline = None,
            25 => state.blink = false,
            27 => state.inverse = false,
            29 => state.strikethrough = false,
            30..=37 | 90..=97 => state.fg = vec![tok.to_string()],
            39 => state.fg.clear(),
            40..=47 | 100..=107 => state.bg = vec![tok.to_string()],
            49 => state.bg.clear(),
            38 => {
                let span = extended_color_span(&tokens[i..]);
                state.fg = tokens[i..i + span].iter().map(ToString::to_string).collect();
                i += span;
                continue;
            }
            48 => {
                let span = extended_color_span(&tokens[i..]);
                state.bg = tokens[i..i + span].iter().map(ToString::to_string).collect();
                i += span;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
}

/// Scans content for active (unclosed) ANSI SGR and OSC8 link state.
///
/// Returns `(active_sgr_reopen_run, active_osc8_open_sequence)`, where the first
/// is a single `\x1b[…m` re-applying every still-open SGR attribute (emphasis,
/// foreground, background) or `None` when no SGR attribute is open.
fn active_ansi_state(content: &str) -> (Option<String>, Option<String>) {
    let mut state = SgrState::default();
    let mut osc8: Option<String> = None;
    let bytes = content.as_bytes();
    let mut idx = 0;

    while idx < content.len() {
        if bytes[idx] != 0x1b {
            idx += 1;
            continue;
        }

        let end = escape_sequence_end(content, idx);
        let seq = &content[idx..end];

        if seq.starts_with("\x1b[") && seq.ends_with('m') {
            apply_sgr_params(&seq[2..seq.len() - 1], &mut state);
        }
        // OSC8 link: `\x1b]8;;url\x1b\\` — a non-empty URL opens, empty closes.
        else if let Some(inner) = seq.strip_prefix("\x1b]8;;") {
            let url_empty = inner == "\x1b\\" || inner == "\x07" || inner.is_empty();
            osc8 = (!url_empty).then(|| seq.to_string());
        }

        idx = end;
    }

    (state.reopen_run(), osc8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_width_strips_escape_codes() {
        let content = "\x1b[31mred\x1b[0m\x1b]8;;https://example.com\x07link\x1b]8;;\x07";
        assert_eq!(visible_width(content), 7);
    }

    #[test]
    fn visible_width_strips_kitty_graphics() {
        let content = "\x1b_Gf=100,a=T,t=d,c=10,m=0;AAAA\x1b\\text";
        assert_eq!(visible_width(content), 4);
    }

    #[test]
    fn visible_width_strips_tmux_passthrough_envelopes() {
        let wrapped = "\x1bPtmux;\x1b\x1b_Gq=2,i=7,m=0;AAAA\x1b\x1b\\\x1b\\text";
        assert_eq!(visible_width(wrapped), 4);
        // A doubled ESC before the backslash is the wrapped sequence's own ST.
        let osc = "\x1bPtmux;\x1b\x1b]1337;File=:AA\x07\x1b\\ab";
        assert_eq!(visible_width(osc), 2);
        // An unterminated DCS hides the rest of the line.
        assert_eq!(visible_width("ab\x1bPtmux;\x1b\x1b_Gm=0;"), 2);
    }

    #[test]
    fn plain_text_length_respects_unicode_width() {
        let content = "\u{4F60}\u{597D}".to_string();
        assert_eq!(plain_text_length(&content, None), 4);
    }

    #[test]
    fn visible_width_handles_emoji_with_ambiguous_width() {
        // Emoji like ✅ (U+2705) may return None from unicode_width.
        // We default to 1 for unknown characters.
        // Note: actual terminal rendering varies - some show emoji as 1 wide, others as 2.
        let checkmark = "\u{2705}"; // ✅
        let width = visible_width(checkmark);
        assert!(width >= 1, "Emoji should have width >= 1, got {}", width);

        // Ballot X (U+2717) - this is a dingbat symbol.
        // unicode_width returns Some(1) for this.
        let ballot_x = "\u{2717}"; // ✗
        let width = visible_width(ballot_x);
        assert_eq!(width, 1, "Ballot X should have width 1, got {}", width);
    }

    #[test]
    fn split_trailing_escapes_separates_closing_envelope() {
        let content = "\x1b[31mred text\x1b[0m";
        let (body, trailing) = split_trailing_escapes(content);
        assert_eq!(body, "\x1b[31mred text");
        assert_eq!(trailing, "\x1b[0m");
        assert_eq!(format!("{body}{trailing}"), content);
    }

    #[test]
    fn split_trailing_escapes_handles_osc8_and_sgr_close() {
        let content = "\x1b]8;;url\x1b\\\x1b[31mlink\x1b[0m\x1b]8;;\x1b\\";
        let (body, trailing) = split_trailing_escapes(content);
        assert_eq!(body, "\x1b]8;;url\x1b\\\x1b[31mlink");
        assert_eq!(trailing, "\x1b[0m\x1b]8;;\x1b\\");
    }

    #[test]
    fn split_trailing_escapes_no_trailing_run() {
        let content = "\x1b[31mred";
        let (body, trailing) = split_trailing_escapes(content);
        assert_eq!(body, content);
        assert_eq!(trailing, "");
    }

    #[test]
    fn split_line_preserves_content_and_width() {
        let content = "\x1b[31mred\x1b[0m blue";
        let (head, tail) = split_line(content, &3);
        assert_eq!(visible_width(&head), 3);
        assert_eq!(format!("{}{}", head, tail), content);
    }

    #[test]
    fn truncate_respects_indicator_and_width() {
        let indicator = "...".to_string();
        let result = truncate("hello world", &indicator, &8);
        assert_eq!(result, "hello...");
        assert_eq!(visible_width(&result), 8);
    }

    #[test]
    fn truncate_handles_small_width() {
        let indicator = "...".to_string();
        let result = truncate("abcdef", &indicator, &2);
        assert_eq!(result, "..");
        assert_eq!(visible_width(&result), 2);
    }

    #[test]
    fn wrap_lines_none_breaks_hard() {
        let lines = wrap_lines(vec!["abcdef".to_string()], &WordWrap::None, 3);
        assert_eq!(lines, vec!["abc".to_string(), "def".to_string()]);
    }

    #[test]
    fn wrap_lines_wrapprose_breaks_on_space() {
        let lines = wrap_lines(
            vec!["hello world friend".to_string()],
            &WordWrap::WrapProse(None, None),
            10,
        );
        assert_eq!(
            lines,
            vec![
                "hello".to_string(),
                "world".to_string(),
                "friend".to_string()
            ]
        );
    }

    #[test]
    fn an_overlong_token_stays_whole_in_prose_and_splits_in_a_bounded_cell() {
        let line = || vec!["see abcdefghij now".to_string()];
        for strategy in [WordWrap::WrapProse(None, None), WordWrap::BespokeProse(None, vec![','], None)] {
            assert_eq!(wrap_lines(line(), &strategy, 5), ["see", "abcdefghij", "now"]);
            assert_eq!(wrap_lines_bounded(line(), &strategy, 5), ["see", "abcde", "fghij", "now"]);
        }
    }

    #[test]
    fn an_overlong_token_still_ends_at_a_break_character() {
        let line = vec!["abcdefg,hi jk".to_string()];
        let strategy = WordWrap::BespokeProse(None, vec![','], None);
        assert_eq!(wrap_lines(line, &strategy, 5), ["abcdefg,", "hi jk"]);
    }

    #[test]
    fn a_row_that_fills_the_width_exactly_is_not_broken_early() {
        for wrap in [wrap_lines, wrap_lines_bounded] {
            let line = vec!["ab cd efg".to_string()];
            assert_eq!(wrap(line, &WordWrap::WrapProse(None, None), 5), ["ab cd", "efg"]);
        }
    }

    #[test]
    fn a_hyphen_breaks_a_word_but_never_a_sign_or_a_flag() {
        let strategy = WordWrap::WrapProse(None, None);
        let wrap = |line: &str, width| wrap_lines(vec![line.to_string()], &strategy, width);
        assert_eq!(wrap("a well-formed key", 8), ["a well-", "formed", "key"]);
        assert_eq!(wrap("at 02:34 -07:00", 12), ["at 02:34", "-07:00"]);
        assert_eq!(wrap("pass --deny all", 9), ["pass", "--deny", "all"]);
        assert_eq!(wrap("pass `--deny` all", 7), ["pass", "`--deny`", "all"]);
        assert_eq!(wrap("a (-x)", 4), ["a", "(-x)"]);
        assert_eq!(wrap("----------", 4), ["----------"]);
    }

    #[test]
    fn an_unbreakable_run_keeps_its_spaces() {
        let line = format!("Missing File {} next", unbreakable("08:52:41 -08:00"));
        let rows = wrap_lines(vec![line], &WordWrap::WrapProse(None, None), 24);
        let shown: Vec<String> = rows.iter().map(|row| strip_unbreakable_markers(row)).collect();
        assert_eq!(shown, ["Missing File", "08:52:41 -08:00 next"]);
    }

    #[test]
    fn leading_whitespace_is_kept_with_the_token_after_it() {
        let line = || vec!["  abcdefgh".to_string()];
        let strategy = WordWrap::WrapProse(None, None);
        assert_eq!(wrap_lines(line(), &strategy, 6), ["  abcdefgh"]);
        assert_eq!(wrap_lines_bounded(line(), &strategy, 6), ["  abcd", "efgh"]);
        // A row of nothing but whitespace is cut, never spilled onto another.
        assert_eq!(wrap_lines(vec![" ".repeat(9)], &strategy, 6).len(), 1);
    }

    #[test]
    fn a_bounded_wrap_splits_a_marked_url_and_wide_characters_within_the_width() {
        let line = format!("see {} 日本語日本語", unbreakable("<https://example.com/a-very-long-path>"));
        let rows = wrap_lines_bounded(vec![line.clone()], &WordWrap::WrapProse(None, None), 7);
        assert!(rows.iter().all(|row| visible_width(row) <= 7), "{rows:?}");
        let shown: String = rows.iter().map(|row| strip_unbreakable_markers(row)).collect();
        assert_eq!(shown, "see<https://example.com/a-very-long-path>日本語日本語");
    }

    #[test]
    fn first_and_continuation_widths_differ_and_a_zero_width_keeps_the_text() {
        let strategy = WordWrap::WrapProse(None, None);
        let line = || vec!["aa bb cc dd ee".to_string()];
        assert_eq!(wrap_lines_with_widths(line(), &strategy, 5, 8), ["aa bb", "cc dd ee"]);
        assert_eq!(wrap_lines_with_widths(line(), &strategy, 0, 0), ["aa", "bb", "cc", "dd", "ee"]);
    }

    #[test]
    fn a_hanging_indent_as_wide_as_the_row_still_ends() {
        let rows = wrap_lines(vec!["aa bb".to_string()], &WordWrap::WrapProse(None, Some(4)), 4);
        assert_eq!(rows, ["aa", "    bb"]);
    }

    #[test]
    fn wrap_lines_wrapprose_with_hanging_indent() {
        let lines = wrap_lines(
            vec!["hello world friend".to_string()],
            &WordWrap::WrapProse(None, Some(2)),
            10,
        );
        assert_eq!(
            lines,
            vec![
                "hello".to_string(),
                "  world".to_string(),
                "  friend".to_string()
            ]
        );
    }

    #[test]
    fn wrap_lines_hanging_indent_does_not_overflow_on_fits_check() {
        // Regression: remaining text that fits within `width` but NOT within
        // `width - indent` was accepted by the early-exit check and then
        // prepended with indent spaces, producing a line wider than `width`.
        let lines = wrap_lines(
            vec!["aaa bbb ccc ddd eee".to_string()],
            &WordWrap::BespokeProse(Some(50), vec![' '], Some(4)),
            12,
        );
        // width=12, indent=4 → effective=8 for continuation lines.
        // "aaa bbb ccc" (11 visible) fits the first line (no indent).
        // "ddd eee" (7 visible) fits within effective=8 → "    ddd eee" (11 visible ≤ 12).
        // Without the fix, "ddd eee" (7) passed the `<= 12` check and became
        // "    ddd eee" (11) — correct here, but with tighter values it overflowed.
        for line in &lines {
            assert!(
                visible_width(line) <= 12,
                "line overflows width: {:?} (visible={})",
                line,
                visible_width(line),
            );
        }
    }

    #[test]
    fn wrap_lines_hanging_indent_remaining_exceeds_effective_width() {
        // The remaining text fits in `width` but NOT in `width - indent`,
        // so it must be wrapped further rather than emitted as-is.
        let lines = wrap_lines(
            vec!["aaaa bbbb cccccccc".to_string()],
            &WordWrap::BespokeProse(Some(50), vec![' '], Some(6)),
            14,
        );
        // width=14, indent=6 → effective=8 for continuation.
        // First line: "aaaa bbbb" (9) fits width=14.
        // Remaining: "cccccccc" (8) fits width=14 but NOT effective=8 → must still wrap.
        // With indent: "      cccccccc" = 14 visible = exactly fits.
        // But if remaining were 9 chars it would overflow without the fix.
        for line in &lines {
            assert!(
                visible_width(line) <= 14,
                "line overflows width: {:?} (visible={})",
                line,
                visible_width(line),
            );
        }
    }

    #[test]
    fn unbreakable_markers_have_no_width() {
        assert_eq!(visible_width(&unbreakable("a-b")), 3);
    }

    #[test]
    fn wrap_lines_moves_an_unbreakable_run_to_its_own_line() {
        let line = format!("see {} now", unbreakable("<https://e.io/a-b-c>"));
        let wrapped = wrap_lines(vec![line], &WordWrap::WrapProse(None, None), 23);
        let stripped: Vec<String> = wrapped.iter().map(|l| strip_unbreakable_markers(l)).collect();
        assert_eq!(stripped, ["see", "<https://e.io/a-b-c>", "now"]);
    }

    #[test]
    fn wrap_lines_lets_an_overlong_unbreakable_run_overflow_whole() {
        let url = "<https://example.com/a-very-long-path>";
        let line = format!("see {} now", unbreakable(url));
        for strategy in [WordWrap::WrapProse(None, None), WordWrap::WrapProse(None, Some(2))] {
            let wrapped = wrap_lines(vec![line.clone()], &strategy, 12);
            let stripped: Vec<String> = wrapped.iter().map(|l| strip_unbreakable_markers(l)).collect();
            assert!(stripped.iter().any(|l| l.trim() == url), "{strategy:?}: {stripped:?}");
            assert!(stripped.iter().all(|l| !l.ends_with('-')), "{strategy:?}: {stripped:?}");
        }
    }

    #[test]
    fn normalize_plain_removes_escapes_controls_markers_and_trailing_space() {
        let input = format!("\x1b]8;;u\x1b\\{}\x1b]8;;\x1b\\ \x07\n\x1b[2m> \x1b[0m", unbreakable("x"));
        assert_eq!(normalize_plain(&input), "x\n>");
    }

    #[test]
    fn wrap_lines_prefers_word_break_over_hyphenation() {
        // When the last word is longer than search_offset, the algorithm should
        // fall back to an earlier break point rather than hyphenating mid-word.
        // "hello immediate-mode rendering" at width=25 with search_offset=8:
        // search zone starts at col 17. The space before "immediate-mode" is at
        // col 6 (before the zone), but should still be used as a fallback.
        let lines = wrap_lines(
            vec!["hello immediate-mode rendering".to_string()],
            &WordWrap::WrapProse(Some(8), None),
            25,
        );
        assert_eq!(
            lines,
            vec!["hello immediate-mode".to_string(), "rendering".to_string(),]
        );
    }

    #[test]
    fn wrap_bespoke_prefers_word_break_over_hyphenation() {
        // Same test for BespokeProse: should use early break rather than hyphenating.
        let lines = wrap_lines(
            vec!["hello immediate-mode rendering".to_string()],
            &WordWrap::BespokeProse(Some(8), vec![' '], None),
            25,
        );
        assert_eq!(
            lines,
            vec!["hello immediate-mode".to_string(), "rendering".to_string(),]
        );
    }

    #[test]
    fn wrap_bespoke_breaks_on_hyphen_and_underscore() {
        // With '-' and '_' as break chars, long hyphenated/underscored words
        // break at those characters instead of being force-hyphenated.
        let lines = wrap_lines(
            vec!["cross-platform terminal applications".to_string()],
            &WordWrap::BespokeProse(Some(8), vec![' ', '-', '_'], None),
            20,
        );
        assert_eq!(
            lines,
            vec![
                "cross-platform".to_string(),
                "terminal".to_string(),
                "applications".to_string(),
            ]
        );
    }

    #[test]
    fn wrap_lines_truncate_strategy() {
        let lines = wrap_lines(
            vec!["abcdef".to_string()],
            &WordWrap::Truncate(Some("..".to_string())),
            4,
        );
        assert_eq!(lines, vec!["ab..".to_string()]);
    }

    #[test]
    fn sanitize_single_line_unchanged() {
        let lines = vec!["\x1b[31mred text\x1b[0m".to_string()];
        let result = sanitize_wrapped_lines(lines.clone());
        assert_eq!(result, lines);
    }

    #[test]
    fn sanitize_no_escapes_unchanged() {
        let lines = vec!["hello".to_string(), "world".to_string()];
        let result = sanitize_wrapped_lines(lines.clone());
        assert_eq!(result, lines);
    }

    #[test]
    fn sanitize_resets_fg_at_line_break() {
        // Simulate a colored string split mid-color
        let lines = vec![
            "\x1b[38;2;59;130;246mhello-wor".to_string(),
            "ld\x1b[39m\x1b[0m".to_string(),
        ];
        let result = sanitize_wrapped_lines(lines);
        // Line 1 should end with reset
        assert!(
            result[0].ends_with("\x1b[0m"),
            "Line 1 should end with reset"
        );
        // Line 2 should re-open the color
        assert!(
            result[1].starts_with("\x1b[38;2;59;130;246m"),
            "Line 2 should re-open foreground color"
        );
    }

    #[test]
    fn sanitize_resets_osc8_at_line_break() {
        let lines = vec![
            "\x1b]8;;https://example.com\x1b\\hello-wor".to_string(),
            "ld\x1b]8;;\x1b\\".to_string(),
        ];
        let result = sanitize_wrapped_lines(lines);
        // Line 1 should close OSC8 and reset
        assert!(
            result[0].contains("\x1b]8;;\x1b\\"),
            "Line 1 should close OSC8"
        );
        assert!(
            result[0].ends_with("\x1b[0m"),
            "Line 1 should end with SGR reset"
        );
        // Line 2 should re-open OSC8
        assert!(
            result[1].starts_with("\x1b]8;;https://example.com\x1b\\"),
            "Line 2 should re-open OSC8 link"
        );
    }

    #[test]
    fn sanitize_handles_osc8_plus_color() {
        let lines = vec![
            "\x1b]8;;https://hf.co/org/model\x1b\\\x1b[38;2;37;99;235morg/\x1b[39m\x1b[38;2;59;130;246mmodel-name-th".to_string(),
            "at-is-long\x1b[39m\x1b[0m\x1b]8;;\x1b\\\x1b[0m".to_string(),
        ];
        let result = sanitize_wrapped_lines(lines);
        // Line 1: should close both OSC8 and color
        assert!(result[0].ends_with("\x1b[0m"));
        assert!(result[0].contains("\x1b]8;;\x1b\\"));
        // Line 2: should re-open OSC8 and the active blue-500 color
        assert!(
            result[1].starts_with("\x1b]8;;https://hf.co/org/model\x1b\\\x1b[38;2;59;130;246m")
        );
    }

    #[test]
    fn sanitize_no_action_when_styles_closed() {
        // All styles properly closed within each line
        let lines = vec![
            "\x1b[31mred\x1b[39m\x1b[0m".to_string(),
            "plain text".to_string(),
        ];
        let result = sanitize_wrapped_lines(lines.clone());
        assert_eq!(result, lines);
    }

    #[test]
    fn wrap_lines_no_trailing_blank_from_escape_sequences() {
        // Simulates an OSC8 link with colored text that wraps.
        // After the last visible char, only closing escapes remain.
        // These must NOT become a separate (blank) line.
        let osc_open = "\x1b]8;;https://example.com\x1b\\";
        let osc_close = "\x1b]8;;\x1b\\";
        let fg_open = "\x1b[38;2;59;130;246m";
        let fg_reset = "\x1b[0m";

        // "hello world" = 11 visible chars, wrapped at width 6
        let content = format!("{osc_open}{fg_open}hello world{fg_reset}{osc_close}");
        let lines = vec![content];
        let result = wrap_lines(lines, &WordWrap::WrapProse(None, None), 6);

        // Should be exactly 2 lines, not 3
        assert_eq!(result.len(), 2, "got lines: {:?}", result);
        // Both lines should have visible content
        assert!(
            visible_width(&result[0]) > 0,
            "line 0 should have visible content"
        );
        assert!(
            visible_width(&result[1]) > 0,
            "line 1 should have visible content"
        );
    }

    #[test]
    fn wrap_lines_closing_escapes_appended_to_last_content_line() {
        // When the break falls right before closing escapes, they should
        // be appended to the previous line, not create a new one.
        let fg = "\x1b[31m";
        let reset = "\x1b[0m";

        // "abcdef" = 6 visible chars, split at width 3 → 2 lines
        let content = format!("{fg}abcdef{reset}");
        let lines = vec![content];
        let result = wrap_lines_bounded(lines, &WordWrap::WrapProse(None, None), 3);

        assert_eq!(result.len(), 2, "got lines: {:?}", result);
        // The reset should be on the last content line, not a separate line
        let last = result.last().unwrap();
        assert!(last.contains(reset), "last line should contain the reset");
        assert!(
            visible_width(last) > 0,
            "last line should have visible content"
        );
    }
}
