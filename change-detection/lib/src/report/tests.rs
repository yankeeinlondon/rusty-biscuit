use super::Position;

fn line_column(text: &str, byte: usize) -> (u32, u32) {
    let position = Position::at(text, byte);
    (position.line, position.column)
}

#[test]
fn position_lf_crlf_and_lone_cr_each_end_one_line() {
    for text in ["ab\ncd\né", "ab\r\ncd\r\né", "ab\rcd\ré", "ab\rcd\r\né", "ab\ncd\ré"] {
        let last = text.rfind('é').expect("last line");
        assert_eq!(line_column(text, 0), (1, 1), "{text:?}");
        assert_eq!(line_column(text, 2), (1, 3), "{text:?}");
        assert_eq!(line_column(text, text.find('d').expect("d")), (2, 2), "{text:?}");
        assert_eq!(line_column(text, last), (3, 1), "{text:?}");
        assert_eq!(line_column(text, text.len()), (3, 2), "{text:?}");
    }
}

#[test]
fn position_between_cr_and_lf_stays_on_the_cr_line() {
    assert_eq!(line_column("ab\r\ncd", 3), (1, 4));
    assert_eq!(line_column("ab\r\ncd", 4), (2, 1));
    // A trailing CR ends its line even with nothing after it.
    assert_eq!(line_column("ab\r", 3), (2, 1));
}

#[test]
fn position_clamps_to_a_char_boundary_and_keeps_the_byte() {
    let text = "a\ré";
    let inside = Position::at(text, 3);
    assert_eq!((inside.line, inside.column, inside.byte), (2, 1, 2));
    let past = Position::at(text, 99);
    assert_eq!((past.line, past.column, past.byte), (2, 2, 4));
}
