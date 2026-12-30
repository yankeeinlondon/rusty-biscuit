//! What `md` lays out around wrapped text and code panels, cell by cell, on a
//! real terminal exactly as wide as the render: page margins, list indents, the
//! blank rows beside a panel, and a log entry's header and excerpt.
//!
//! The container geometry itself is covered by `biscuit-terminal-cli`'s
//! `level2_prose_wrap_containers`; these cases add what only `md` puts there.

use crate::common::level2::{CellStyle, ReportPane, ScreenRow, md_shim_word, shown};

use biscuit_test_harness::tmux::TmuxHarness;
use std::fs;
use std::ops::Range;
use tempfile::tempdir;
use test_toolkit::{Backend, Level, require_level};

/// Runs `md` on `document` in a pane of `columns`, identified to it as a
/// truecolor terminal with hyperlinks.
fn md_rows(columns: u32, document: &str, arguments: &str) -> Vec<ScreenRow> {
    let fixture = tempdir().expect("create fixture directory");
    fs::write(fixture.path().join("page.md"), document).expect("write fixture");
    ReportPane::new(columns, fixture)
        .run(&format!("NO_COLOR='' COLORTERM=truecolor TERM_PROGRAM=WezTerm {} {arguments} page.md", md_shim_word()))
}

/// The runs of columns whose cells satisfy `on`.
fn runs(row: &ScreenRow, on: fn(&CellStyle) -> bool) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    for (column, _) in row.cells.iter().enumerate().filter(|(_, (_, style))| on(style)) {
        match runs.last_mut() {
            Some(run) if run.end == column => run.end += 1,
            _ => runs.push(column..column + 1),
        }
    }
    runs
}

/// A row's text, and the columns that have a background and that are linked.
type Row = (&'static str, &'static [Range<usize>], &'static [Range<usize>]);

const BLANK: Row = ("", &[], &[]);

#[test]
fn level2_page_margins_and_the_rows_beside_panels_stay_unpainted() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let fence = |code: &str| format!("  ```rust\n  {code}\n  ```\n");
    let document = format!(
        "run `md compose doc.md --deny all` and read [the complete option reference](https://example.com/reference) first\n\n\
         - before\n\n{a}\n{b}\n  following words that wrap past the indent\n\
         - {c}\n  <!-- note -->\n\n  after\n\
         - last\n\n{d}\nend\n\n```rust\ne();\n```\n\n\n\n```rust\nf();\n```\n",
        a = fence("a();"),
        b = fence("b();"),
        c = fence("c();").trim_start(),
        d = fence("d();"),
    );
    let rows = md_rows(30, &document, "render");

    // The page's margins are two columns wide, and the list's indent two more.
    const PANEL: &[Range<usize>] = &[4..28];
    const TOP_PANEL: &[Range<usize>] = &[2..28];
    const TAB: Row = ("                       rust", &[22..28], &[]);
    const PADDING: Row = ("", PANEL, &[]);
    const TOP_PADDING: Row = ("", TOP_PANEL, &[]);
    let expected: Vec<Row> = [
        BLANK,
        ("  run md compose doc.md", &[6..23], &[]),
        ("  --deny all and read the", &[2..12], &[22..25]),
        ("  complete option reference", &[], &[2..27]),
        ("  first", &[], &[]),
        BLANK,
        ("  - before", &[], &[]),
        BLANK,
        TAB, PADDING, ("     a();", PANEL, &[]), PADDING,
        BLANK,
        TAB, PADDING, ("     b();", PANEL, &[]), PADDING,
        BLANK,
        ("    following words that", &[], &[]),
        ("    wrap past the indent", &[], &[]),
        ("  -", &[], &[]),
        TAB, PADDING, ("     c();", PANEL, &[]), PADDING,
        BLANK,
        ("    after", &[], &[]),
        ("  - last", &[], &[]),
        BLANK,
        TAB, PADDING, ("     d();", PANEL, &[]), PADDING,
        BLANK,
        ("  end", &[], &[]),
        BLANK,
        TAB, TOP_PADDING, ("   e();", TOP_PANEL, &[]), TOP_PADDING,
        BLANK,
        TAB, TOP_PADDING, ("   f();", TOP_PANEL, &[]), TOP_PADDING,
        BLANK,
    ]
    .into();
    let texts: Vec<String> = rows.iter().map(|row| row.text().trim_end().to_string()).collect();
    assert_eq!(texts, expected.iter().map(|(text, ..)| *text).collect::<Vec<_>>());
    for (index, (row, (text, painted, linked))) in rows.iter().zip(&expected).enumerate() {
        assert_eq!(runs(row, |style| style.background), *painted, "background of row {index} {text:?}");
        assert_eq!(runs(row, |style| style.link), *linked, "link of row {index} {text:?}");
        assert!(runs(row, |style| style.underline).iter().all(|run| linked.contains(run)), "underline of row {index} {text:?}");
    }
}

#[test]
fn level2_entry_headers_and_excerpts_wrap_beside_their_chrome() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let rows = md_rows(
        48,
        "# Two\n\nRead [the first missing page](./first-missing-page.md) before anything else in this long sentence.\n\n[gone](./gone.md)\n",
        "--timestamps validate refs",
    );
    let text = shown(&rows);
    let lines: Vec<&str> = text.lines().collect();
    let plain = CellStyle::default();
    let bold = CellStyle { bold: true, ..plain };
    let italic = CellStyle { italic: true, ..plain };
    let all = |row: &ScreenRow, needle: &str, style: CellStyle| {
        assert!(row.styles_of(needle).iter().all(|cell| *cell == style), "{needle:?} is not {style:?}:\n{text}");
    };
    let assert_time = |row: &ScreenRow, time: &str| {
        let (clock, offset) = time.split_once(' ').unwrap_or_else(|| panic!("the time is split from its offset:\n{text}"));
        assert!(clock.len() == 8 && offset.len() == 6 && offset.starts_with(['+', '-']), "{time:?}:\n{text}");
        all(row, time, plain);
    };

    let headers: Vec<usize> = (0..lines.len()).filter(|&index| lines[index].contains('■')).collect();
    let [first, second] = headers[..] else { panic!("expected two entries:\n{text}") };

    // The title, the code, and the time each keep their own style on the row
    // the wrap put them on.
    assert_eq!(lines[first], "  ■ Error: Missing File for Link:");
    all(&rows[first], "Error: Missing File for Link:", bold);
    assert_eq!(lines[first + 1], "    ./first-missing-page.md (link/missing-file)");
    all(&rows[first + 1], "./first-missing-page.md", bold);
    all(&rows[first + 1], "(link/missing-file)", italic);
    assert_time(&rows[first + 2], lines[first + 2].trim_start());
    assert_eq!(lines[second], "  ■ Error: Missing File for Link: ./gone.md");
    let (code, time) = lines[second + 1].split_at("    (link/missing-file)".len());
    assert_eq!(code, "    (link/missing-file)");
    all(&rows[second + 1], code.trim_start(), italic);
    assert_time(&rows[second + 1], time.trim_start());

    // A bare bar under each header, one blank row before each entry.
    assert_eq!(lines[first + 3..first + 5], ["  ┃", "  ┃ No file exists at the hyperlink destination"]);
    assert_eq!(lines[second + 2..second + 4], ["  ┃", "  ┃ No file exists at the hyperlink destination"]);
    assert_eq!(lines[first - 2..first], ["page.md", ""], "{text}");
    assert!(lines[second - 2].starts_with("  ┃") && lines[second - 1].is_empty(), "{text}");
    assert!(runs(&rows[second - 1], |style| style.background).is_empty(), "{text}");

    // Wrapped excerpt rows line up under the code, right of the marker.
    let excerpt = lines.iter().position(|line| line.contains('▶')).expect("a marked line");
    assert_eq!(
        lines[excerpt - 2..excerpt + 6],
        [
            "  ┃    # Two",
            "  ┃",
            "  ┃  ▶ Read [the first missing",
            "  ┃    page](./first-missing-page.md) before",
            "  ┃    anything else in this long sentence.",
            "  ┃",
            "  ┃    [gone](./gone.md)",
            "  ┃",
        ],
        "{text}"
    );
    for row in &rows[excerpt - 2..excerpt + 5] {
        let painted = runs(row, |style| style.background);
        assert!(painted.is_empty() || painted[0].start == 4, "the panel reaches the bar: {painted:?}\n{text}");
    }
    // The highlight covers the link's text on both rows, not the gutter.
    assert_eq!(runs(&rows[excerpt], |style| style.underline), [12..30], "{text}");
    assert_eq!(runs(&rows[excerpt + 1], |style| style.underline), [7..37], "{text}");
    assert!(runs(&rows[excerpt + 2], |style| style.underline).is_empty(), "{text}");
}
