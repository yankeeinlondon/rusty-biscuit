//! Byte offset → 1-based line and character column.
//!
//! Every locator in [`data_locations`](crate::data_locations), and every
//! parser error once normalized to a byte offset, is turned into a position
//! here, so all formats count lines and columns the same way:
//!
//! - LF and CRLF end a line; a CRLF's CR never occupies a column, so a CRLF
//!   text and its LF twin give the same position for the same token.
//! - A lone CR (not followed by LF) does not end a line; it is an ordinary
//!   character in the column count.
//! - Columns count `char`s (Unicode scalar values), not bytes.
//!
//! Offsets index the text given. A caller that strips a byte-order mark
//! before parsing passes the stripped text, so line 1 columns match what an
//! editor shows.

/// The 1-based `(line, column)` of `byte_offset` in `text`, column counted in
/// `char`s.
///
/// `byte_offset == text.len()` is the end position, just past the last
/// character.
///
/// ## Examples
///
/// ```rust
/// use biscuit_file::source_position;
///
/// assert_eq!(source_position("a: 1\nnamé: x", 12), Some((2, 7)));
/// assert_eq!(source_position("a\r\nb", 3), Some((2, 1)));
/// assert_eq!(source_position("a\rb", 2), Some((1, 3)));
/// assert_eq!(source_position("é", 1), None);
/// ```
///
/// ## Returns
///
/// `None` when `byte_offset` is past the end of `text` or not on a `char`
/// boundary.
#[must_use]
pub fn source_position(text: &str, byte_offset: usize) -> Option<(usize, usize)> {
    let before = text.get(..byte_offset)?;
    let line_start = before.rfind('\n').map_or(0, |index| index + 1);
    let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
    Some((line, character_column(text, before, line_start)))
}

/// A line and character index for converting many offsets from one text.
#[derive(Debug)]
pub struct SourcePositions<T> {
    text: T,
    line_starts: Vec<usize>,
    continuation_bytes: Vec<usize>,
}

impl<T: AsRef<str>> SourcePositions<T> {
    /// Indexes the lines and UTF-8 continuation bytes in one pass.
    #[must_use]
    pub fn new(text: T) -> Self {
        let mut line_starts = vec![0];
        let mut continuation_bytes = Vec::new();
        for (offset, byte) in text.as_ref().bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push(offset + 1);
            } else if byte & 0b1100_0000 == 0b1000_0000 {
                continuation_bytes.push(offset);
            }
        }
        Self { text, line_starts, continuation_bytes }
    }

    /// The text these offsets describe.
    #[must_use]
    pub fn text(&self) -> &str {
        self.text.as_ref()
    }

    /// Like [`source_position`], reusing the indexed line starts.
    #[must_use]
    pub fn position(&self, byte_offset: usize) -> Option<(usize, usize)> {
        let text = self.text();
        if !text.is_char_boundary(byte_offset) {
            return None;
        }
        let line = self.line_starts.partition_point(|start| *start <= byte_offset);
        let line_start = self.line_starts[line - 1];
        let preceding_continuations = self.continuation_bytes.partition_point(|offset| *offset < byte_offset)
            - self.continuation_bytes.partition_point(|offset| *offset < line_start);
        let mut column = byte_offset - line_start - preceding_continuations + 1;
        if byte_offset > line_start
            && text.as_bytes()[byte_offset - 1] == b'\r'
            && text.as_bytes().get(byte_offset) == Some(&b'\n')
        {
            column -= 1;
        }
        Some((line, column))
    }

    /// The text of the 1-based `line`, without its line ending: the CR of a
    /// CRLF terminator is dropped, while a lone CR stays, since it does not
    /// end a line.
    ///
    /// ## Examples
    ///
    /// ```rust
    /// use biscuit_file::SourcePositions;
    ///
    /// let positions = SourcePositions::new("a: 1\r\nb: 2\n");
    /// assert_eq!(positions.line(1), Some("a: 1"));
    /// assert_eq!(positions.line(2), Some("b: 2"));
    /// assert_eq!(positions.line(3), Some(""));
    /// assert_eq!(positions.line(4), None);
    /// ```
    ///
    /// ## Returns
    ///
    /// `None` for line `0` or a line past the end of the text.
    #[must_use]
    pub fn line(&self, one_based_line: usize) -> Option<&str> {
        let text = self.text();
        let start = *self.line_starts.get(one_based_line.checked_sub(1)?)?;
        Some(match self.line_starts.get(one_based_line) {
            Some(next) => {
                let line = &text[start..next - 1];
                line.strip_suffix('\r').unwrap_or(line)
            }
            None => &text[start..],
        })
    }
}

fn character_column(text: &str, before: &str, line_start: usize) -> usize {
    let current_line = &before[line_start..];
    let mut column = current_line.chars().count() + 1;
    // At the LF of a CRLF, the CR belongs to the line break, not the line.
    if current_line.ends_with('\r') && text[before.len()..].starts_with('\n') {
        column -= 1;
    }
    column
}
