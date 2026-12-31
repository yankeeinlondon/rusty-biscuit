use super::{Envelope, HeaderScan, ScannedLine};
use crate::side::MAX_DOCUMENT_HEADER_BYTES;

fn parts<'a>(line: Option<ScannedLine<'a>>) -> Option<(&'a str, usize, bool)> {
    line.map(|line| (line.content, line.end, line.terminated))
}

/// The line search used for closing fences splits and decodes every short
/// shape exactly as the character decoder does, from every offset. It
/// examines exactly through the first CR or LF (and the byte after a CR),
/// which is what the character decoder examines unless an invalid byte
/// stops the decoder first.
#[test]
fn frontmatter_line_search_matches_the_character_decoder() {
    let pieces: [&[u8]; 9] = [b"--", b"\n", b"\r", b"\r\n", b" ", b"x", "\u{feff}".as_bytes(), b"\xff", b"\xe2\x82"];
    let mut shapes: Vec<Vec<u8>> = vec![Vec::new()];
    let mut frontier = shapes.clone();
    for _ in 0..4 {
        frontier = frontier
            .iter()
            .flat_map(|shape| pieces.iter().map(move |piece| [shape.as_slice(), piece].concat()))
            .collect();
        shapes.extend(frontier.iter().cloned());
    }
    for bytes in &shapes {
        for start in 0..=bytes.len() {
            let mut fast = HeaderScan::new(bytes);
            let mut decoded = HeaderScan::new(bytes);
            let expected = decoded.line(start, |_| true).expect("every character is allowed");
            assert_eq!(parts(fast.any_line(start)), parts(expected), "{bytes:?} from {start}");
            let rest = &bytes[start..];
            let examined = match rest.iter().position(|byte| matches!(byte, b'\n' | b'\r')) {
                Some(at) if rest[at] == b'\r' && at + 1 < rest.len() => at + 2,
                Some(at) => at + 1,
                None => rest.len(),
            };
            assert_eq!((fast.scanned, fast.searched), (start + examined, examined), "{bytes:?} from {start}");
            if std::str::from_utf8(&rest[..examined]).is_ok() {
                assert_eq!((fast.scanned, fast.searched), (decoded.scanned, decoded.searched), "{bytes:?} from {start}");
            }
        }
    }
}

/// `(kept envelope, furthest byte examined, total bytes searched)`.
fn scan(bytes: &[u8]) -> (Option<(usize, bool)>, usize, usize) {
    let mut scan = HeaderScan::new(bytes);
    let closed = match scan.envelope() {
        Envelope::Closed { end, terminated } => Some((end, terminated)),
        Envelope::Absent | Envelope::Undecided => None,
    };
    (closed, scan.scanned, scan.searched)
}

/// A short closed header ending in a lone CR stops the search one byte past
/// its closing line, whether the body that follows uses lone CRs or a long
/// run of them before its first LF (R14-F1.5, R14-F1.6).
#[test]
fn frontmatter_lone_cr_closing_line_stops_the_search() {
    let header = "---\rblast_radius: [src/lib.rs]\r---\r";
    let line = "Body text that no frontmatter reader needs.";
    let lines = MAX_DOCUMENT_HEADER_BYTES / line.len() + 2;
    let cr_body = format!("{line}\r").repeat(lines);
    let mixed_body = format!("{}{}", format!("{line}\r").repeat(lines / 2), format!("{line}\n").repeat(lines / 2));
    for (name, body) in [("lone cr", &cr_body), ("cr then lf", &mixed_body)] {
        let bytes = format!("{header}{body}").into_bytes();
        let (closed, scanned, searched) = scan(&bytes);
        assert_eq!(closed, Some((header.len(), true)), "{name}");
        assert_eq!(scanned, header.len() + 1, "{name}");
        // One lookahead byte past each of the header's three lone CRs.
        assert_eq!(searched, header.len() + 3, "{name}");
    }
}

/// An unclosed `---` opener over lone-CR lines searches the whole window,
/// each byte once, not once per earlier line (R14-F1.1).
#[test]
fn frontmatter_unclosed_lone_cr_search_is_linear() {
    let line = "Body text that no frontmatter reader needs.\r";
    let opener = "---\rblast_radius: [src/lib.rs]\r";
    let bytes = format!("{opener}{}", line.repeat(MAX_DOCUMENT_HEADER_BYTES / line.len() + 2)).into_bytes();
    let window = &bytes[..MAX_DOCUMENT_HEADER_BYTES];
    let lone_crs = window.iter().filter(|byte| **byte == b'\r').count();
    let (closed, scanned, searched) = scan(&bytes);
    assert_eq!(closed, None);
    assert_eq!(scanned, MAX_DOCUMENT_HEADER_BYTES);
    assert!(searched <= MAX_DOCUMENT_HEADER_BYTES + lone_crs, "searched {searched} of a {MAX_DOCUMENT_HEADER_BYTES}-byte window");
}
