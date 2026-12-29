//! The reference report as a real terminal displays it: its groups, its
//! entries' severity colors, excerpts, and narrow layout, on each route that
//! prints it to a terminal.
//!
//! Each tmux test owns its session, because the narrow tests resize their pane
//! and a pane a broker shares would keep that geometry. tmux's capture does not
//! carry hyperlinks, so the one link check runs on WezTerm.

use crate::common;

use biscuit_test_harness::{CLEAR_SCREEN, TerminalHarness, shell_path};
use biscuit_test_harness::tmux::TmuxHarness;
use biscuit_test_harness::wezterm::WezTermHarness;
use common::level2::{SHARED_HARNESS, TTY_COLOR_ENV, md_shim_word, run_with_sentinel, run_with_sentinel_env};
use std::fs;
use std::time::{Duration, Instant};
use tempfile::{TempDir, tempdir};
use test_toolkit::{Backend, Level, require_level};

/// Bound on one `md` run; only a cold or loaded host comes near it.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);
/// More rows than any report here prints, so a tall report is never cut off.
const SCROLLBACK_ROWS: u32 = 500;

/// The root document with a transcluded child, as in the Level 1 report tests.
fn root_and_child_fixture() -> TempDir {
    let dir = tempdir().expect("create fixture directory");
    let docs = dir.path().join("docs");
    fs::create_dir_all(&docs).expect("create docs directory");
    fs::write(docs.join("child.md"), "# Child\n\n[gone](./child-gone.md)\n").expect("write child");
    fs::write(
        docs.join("root.md"),
        "# Root\n\n[gone](./gone.md)\n\n::file child.md\n\n![image](./image.png)\n",
    )
    .expect("write root");
    dir
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct CellStyle {
    foreground: Option<Foreground>,
    background: bool,
    bold: bool,
    dim: bool,
    italic: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Foreground {
    Basic(u16),
    Indexed(u16),
    Rgb(u16, u16, u16),
}

impl Foreground {
    /// Red in whichever form the terminal kept it: a truecolor capture holds
    /// the theme's red-500, a downgraded one a palette entry.
    fn is_red(self) -> bool {
        match self {
            Foreground::Basic(code) => code == 31 || code == 91,
            Foreground::Indexed(index) => matches!(index, 1 | 9 | 160 | 196 | 197 | 203 | 204 | 209 | 210),
            Foreground::Rgb(red, green, blue) => red > 150 && green < 100 && red > green * 2 && red > blue * 2,
        }
    }

    fn is_blue(self) -> bool {
        match self {
            Foreground::Basic(code) => code == 34 || code == 94,
            Foreground::Indexed(index) => matches!(index, 4 | 12 | 27 | 33 | 39 | 63 | 69),
            Foreground::Rgb(red, green, blue) => blue > 150 && blue > red * 2 && blue > green,
        }
    }

    /// Orange-500 degrades to yellow on a terminal with only basic colors.
    fn is_orange(self) -> bool {
        match self {
            Foreground::Basic(code) => code == 33 || code == 93,
            Foreground::Indexed(index) => matches!(index, 3 | 11 | 202 | 208 | 214),
            Foreground::Rgb(red, green, blue) => (red, green, blue) == (255, 105, 0),
        }
    }
}

fn apply_sgr(style: &mut CellStyle, parameters: &str) {
    let mut codes = parameters.split(';').map(|code| code.parse::<u16>().unwrap_or(0));
    while let Some(code) = codes.next() {
        match code {
            0 => *style = CellStyle::default(),
            1 => style.bold = true,
            2 => style.dim = true,
            3 => style.italic = true,
            22 => (style.bold, style.dim) = (false, false),
            23 => style.italic = false,
            30..=37 | 90..=97 => style.foreground = Some(Foreground::Basic(code)),
            39 => style.foreground = None,
            40..=47 | 100..=107 => style.background = true,
            49 => style.background = false,
            38 | 48 | 58 => {
                let color = match codes.next() {
                    Some(5) => codes.next().map(Foreground::Indexed),
                    Some(2) => match (codes.next(), codes.next(), codes.next()) {
                        (Some(red), Some(green), Some(blue)) => Some(Foreground::Rgb(red, green, blue)),
                        _ => None,
                    },
                    _ => None,
                };
                match code {
                    38 => style.foreground = color,
                    48 => style.background = color.is_some(),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

/// One captured row's characters, each with the style it was drawn in.
struct ScreenRow {
    cells: Vec<(char, CellStyle)>,
}

impl ScreenRow {
    fn text(&self) -> String {
        self.cells.iter().map(|(character, _)| character).collect()
    }

    /// The column where `needle` starts.
    fn column_of(&self, needle: &str) -> Option<usize> {
        let text = self.text();
        text.find(needle).map(|byte| text[..byte].chars().count())
    }

    /// The style of every character of `needle`, which must be on this row.
    fn styles_of(&self, needle: &str) -> Vec<CellStyle> {
        let start = self
            .column_of(needle)
            .unwrap_or_else(|| panic!("{needle:?} is not on row {:?}", self.text()));
        self.cells[start..start + needle.chars().count()].iter().map(|(_, style)| *style).collect()
    }
}

/// Replays a capture into rows. tmux writes only attribute changes and carries
/// them across rows, so a cell's style is known only from the capture's start.
fn screen_rows(raw: &str) -> Vec<ScreenRow> {
    let mut style = CellStyle::default();
    let mut rows = vec![ScreenRow { cells: Vec::new() }];
    let mut characters = raw.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\u{1b}' => match characters.next() {
                Some('[') => {
                    let mut body = String::new();
                    for next in characters.by_ref() {
                        if next.is_ascii_alphabetic() || next == '~' {
                            if next == 'm' {
                                apply_sgr(&mut style, &body);
                            }
                            break;
                        }
                        body.push(next);
                    }
                }
                Some(']') => {
                    while let Some(next) = characters.next() {
                        if next == '\u{7}' {
                            break;
                        }
                        if next == '\u{1b}' {
                            characters.next();
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\n' => rows.push(ScreenRow { cells: Vec::new() }),
            '\r' => {}
            other => rows.last_mut().expect("rows starts non-empty").cells.push((other, style)),
        }
    }
    rows
}

/// A tmux pane at `cols` columns, in the fixture directory.
struct ReportPane {
    harness: TmuxHarness,
    fixture: TempDir,
    runs: usize,
}

impl ReportPane {
    fn new(cols: u32) -> Self {
        let fixture = root_and_child_fixture();
        let mut harness = TmuxHarness::new();
        harness.spawn_shell().expect("spawn tmux shell");
        harness.resize(cols, 60).expect("resize tmux pane");
        assert_eq!(harness.pane_cols().expect("read pane width"), cols);
        let mut pane = Self { harness, fixture, runs: 0 };
        let directory = shell_path(pane.fixture.path());
        // Every fixture exercises a pane whose caller has opted out of color.
        pane.run(&format!("cd {directory} && unset FORCE_COLOR CLICOLOR_FORCE && export NO_COLOR=1"));
        pane
    }

    /// Runs `md` with color allowed again, on a terminal stated to be
    /// truecolor: the pane's own `COLORTERM` is whatever its tmux server was
    /// started with.
    fn md(&mut self, arguments: &str) -> Vec<ScreenRow> {
        self.run(&format!("NO_COLOR='' COLORTERM=truecolor {} {arguments}", md_shim_word()))
    }

    /// The rows strictly between printed markers. The typed command never
    /// spells a marker, since `printf` assembles it, and tmux's shell scrolls a
    /// long command line sideways, so the echo cannot serve as an anchor.
    fn run(&mut self, command: &str) -> Vec<ScreenRow> {
        self.runs += 1;
        let id = self.runs;
        let (begin, end) = (format!("DM-BEGIN-{id}"), format!("DM-END-{id}"));
        self.harness
            .send_command_with_env(
                &format!("printf '%s-%s\\n' DM-BEGIN {id}; {command}; printf '%s-%s\\n' DM-END {id}"),
                &[],
            )
            .expect("send command to tmux");

        let deadline = Instant::now() + COMMAND_TIMEOUT;
        loop {
            let frame = self.harness.capture_scrollback(SCROLLBACK_ROWS).expect("capture tmux pane");
            let mut rows = screen_rows(&frame.raw);
            let line_of = |rows: &[ScreenRow], marker: &str| rows.iter().position(|row| row.text().trim() == marker);
            if let (Some(first), Some(last)) = (line_of(&rows, &begin), line_of(&rows, &end)) {
                assert!(first < last, "markers out of order:\n{}", frame.raw);
                rows.truncate(last);
                return rows.split_off(first + 1);
            }
            assert!(Instant::now() < deadline, "{command} did not finish:\n{}", frame.plain);
            std::thread::sleep(Duration::from_millis(40));
        }
    }
}

fn shown(rows: &[ScreenRow]) -> String {
    rows.iter().map(|row| row.text().trim_end().to_string()).collect::<Vec<_>>().join("\n")
}

/// The one row holding `needle`.
fn row_with<'rows>(rows: &'rows [ScreenRow], needle: &str) -> &'rows ScreenRow {
    let mut matching = rows.iter().filter(|row| row.text().contains(needle));
    match (matching.next(), matching.next()) {
        (Some(row), None) => row,
        (None, _) => panic!("no row holds {needle:?}:\n{}", shown(rows)),
        (Some(_), Some(_)) => panic!("several rows hold {needle:?}:\n{}", shown(rows)),
    }
}

/// The rows of the entry whose body holds `needle`: its `■` header, then
/// every `┃` row. A narrow header can wrap across several rows before the body starts.
fn entry_around<'rows>(rows: &'rows [ScreenRow], needle: &str) -> (&'rows ScreenRow, &'rows [ScreenRow]) {
    let at = rows.iter().position(|row| row.text().contains(needle)).unwrap_or_else(|| panic!("no row holds {needle:?}:\n{}", shown(rows)));
    let in_body = |row: &ScreenRow| row.text().trim_start().starts_with('┃');
    let first = (0..=at).rev().take_while(|&index| in_body(&rows[index])).last().unwrap_or_else(|| panic!("{needle:?} is outside an entry:\n{}", shown(rows)));
    let last = (at..rows.len()).take_while(|&index| in_body(&rows[index])).last().unwrap_or(at);
    let header = rows[..first]
        .iter()
        .rev()
        .take_while(|row| !in_body(row))
        .find(|row| row.text().trim_start().starts_with('■'))
        .unwrap_or_else(|| panic!("the entry of {needle:?} has no header:\n{}", shown(rows)));
    (header, &rows[first..=last])
}

/// The header glyph and every body bar of the entry holding `needle` are drawn
/// in one color, which `matches` accepts.
fn assert_entry_color(rows: &[ScreenRow], needle: &str, matches: fn(Foreground) -> bool) {
    let (header, body) = entry_around(rows, needle);
    let marker = header.styles_of("■")[0]
        .foreground
        .unwrap_or_else(|| panic!("an uncolored marker in the entry of {needle}:\n{}", shown(rows)));
    assert!(matches(marker), "the entry of {needle} is {marker:?}:\n{}", shown(rows));
    for row in body {
        assert_eq!(
            row.styles_of("┃")[0].foreground,
            Some(marker),
            "the body bar differs from the marker of {needle}:\n{}",
            shown(rows)
        );
    }
}

/// The entry quoting `line` names `file` alone on one row. Of the authored
/// lines beneath, only the one holding the problem is marked, and `line` is
/// highlighted on it: by weight and background in color, else by a run of
/// carets starting under it.
fn assert_located_excerpt(rows: &[ScreenRow], file: &str, line: &str) {
    let (_, body) = entry_around(rows, line);
    let at = body.iter().position(|row| row.text().trim() == format!("┃ {file}")).unwrap_or_else(|| {
        panic!("{file} is split or shares a row:\n{}", shown(rows))
    });
    let marked: Vec<usize> = (at + 1..body.len()).filter(|&index| body[index].text().contains('▶')).collect();
    let [marked] = marked.as_slice() else { panic!("{line} has {} marked lines:\n{}", marked.len(), shown(rows)) };
    let excerpt = &body[*marked];
    let column = excerpt.column_of(line).unwrap_or_else(|| panic!("{line:?} is not the marked line:\n{}", shown(rows)));
    let highlight = excerpt.styles_of(line);
    if highlight.iter().all(|style| *style == CellStyle::default()) {
        assert_eq!(body[marked + 1].column_of("^"), Some(column), "the carets do not start under {line}:\n{}", shown(rows));
    } else {
        assert!(highlight.iter().all(|style| style.bold && style.background), "{line} is not highlighted: {highlight:?}");
        assert!(!body[at + 1..].iter().any(|row| row.text().contains('^')), "a highlight needs no carets:\n{}", shown(rows));
    }
}

/// The report's groups in order, each broken reference a red entry with its
/// location and excerpt, the headings bold, and the broken count red.
fn assert_styled_report(rows: &[ScreenRow]) {
    let text = shown(rows);
    let order = [
        "Broken references in root.md",
        "docs/root.md",
        "hyperlink destination ./gone.md",
        "[gone](./gone.md)",
        "image source ./image.png",
        "![image](./image.png)",
        "docs/child.md (transcluded at root.md)",
        "hyperlink destination ./child-gone.md",
        "[gone](./child-gone.md)",
        "Checked 4 references across 2 documents: 1 ok, 3 broken",
    ];
    let mut from = 0;
    for needle in order {
        let found = text[from..].find(needle).unwrap_or_else(|| panic!("{needle:?} is missing or out of order:\n{text}"));
        from += found + needle.len();
    }

    for (file, code, line) in [
        ("docs/root.md", "Error: Missing File for Link: ./gone.md (link/missing-file)", "[gone](./gone.md)"),
        ("docs/root.md", "Error: Missing File for Image: ./image.png (image/missing-file)", "![image](./image.png)"),
        ("docs/child.md", "Error: Missing File for Link: ./child-gone.md (link/missing-file)", "[gone](./child-gone.md)"),
    ] {
        let (header, body) = entry_around(rows, line);
        assert!(header.text().contains(code), "the entry of {line} is not {code}:\n{text}");
        assert!(body.iter().any(|row| row.text().contains("No file exists at the")), "{text}");
        assert_entry_color(rows, line, Foreground::is_red);
        assert_located_excerpt(rows, file, line);
    }

    assert!(row_with(rows, "Broken references in root.md").styles_of("Broken references").iter().all(|style| style.bold));
    let heading = rows.iter().find(|row| row.text().trim() == "docs/root.md").unwrap_or_else(|| panic!("no root heading:\n{text}"));
    assert!(heading.styles_of("docs/root.md").iter().all(|style| style.bold));
    let child_heading = row_with(rows, "(transcluded at root.md)");
    assert!(child_heading.styles_of("docs/child.md").iter().all(|style| style.bold && !style.dim));
    assert!(child_heading.styles_of("(transcluded at root.md)").iter().all(|style| style.dim));
    let summary = row_with(rows, "Checked 4 references");
    for style in summary.styles_of("3 broken") {
        assert!(style.bold && style.foreground.is_some_and(Foreground::is_red), "summary count is {style:?}");
    }
}

/// The entries' columns line up: every header glyph and bar at one column.
fn assert_entries_aligned(rows: &[ScreenRow]) {
    let columns: Vec<usize> = rows.iter().filter_map(|row| row.column_of("■").or_else(|| row.column_of("┃"))).collect();
    assert!(!columns.is_empty() && columns.iter().all(|&column| column == 2), "entry columns {columns:?}:\n{}", shown(rows));
}

#[test]
fn level2_validate_refs_shows_styled_groups_of_entries() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let mut pane = ReportPane::new(120);

    let rows = pane.md("validate refs docs/root.md");

    assert_styled_report(&rows);
    assert_entries_aligned(&rows);
}

/// A `COLUMNS`-wide layout: every body row fits the pane, and each location
/// stays whole on its own row above its excerpt.
fn assert_narrow_report(rows: &[ScreenRow], columns: u32) {
    let text = shown(rows);
    for row in rows.iter().filter(|row| row.text().contains('┃')) {
        assert!(row.text().trim_end().chars().count() <= columns as usize, "an entry row overflows {columns} columns:\n{text}");
    }
    let child = rows.iter().position(|row| row.text().trim_start().starts_with("docs/child.md")).unwrap_or_else(|| panic!("no child heading:\n{text}"));
    // The child's quoted line wraps inside its destination, so the start of the
    // link is what its marked row holds.
    for (rows, file, line) in [
        (&rows[..child], "docs/root.md", "[gone](./gone.md)"),
        (&rows[..child], "docs/root.md", "![image](./image.png)"),
        (&rows[child..], "docs/child.md", "[gone](./"),
    ] {
        assert_located_excerpt(rows, file, line);
        let (header, _) = entry_around(rows, line);
        assert!(header.text().contains("■ Error: Missing File"), "{text}");
        assert_entry_color(rows, line, Foreground::is_red);
    }
    for needle in ["docs/root.md", "docs/child.md", "(transcluded at", "root.md)", "./gone.md", "./image.png", "./child-gone.md"] {
        assert!(text.contains(needle), "{needle} is lost:\n{text}");
    }
}

#[test]
fn level2_narrow_pane_fits_every_entry_row_and_keeps_each_location_whole() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    const COLUMNS: u32 = 30;
    let mut pane = ReportPane::new(COLUMNS);

    let rows = pane.md("validate refs docs/root.md");

    assert_narrow_report(&rows, COLUMNS);
}

/// One entry per severity, plus a glob hint at a width where the hint must wrap.
#[test]
fn level2_entry_color_follows_severity_and_a_hint_wraps_between_words() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    for (foreground, expected) in [
        (Foreground::Basic(31), (true, false, false)),
        (Foreground::Basic(33), (false, true, false)),
        (Foreground::Basic(34), (false, false, true)),
        (Foreground::Indexed(203), (true, false, false)),
        (Foreground::Indexed(202), (false, true, false)),
        (Foreground::Indexed(208), (false, true, false)),
        (Foreground::Indexed(69), (false, false, true)),
        (Foreground::Indexed(226), (false, false, false)),
        (Foreground::Rgb(251, 44, 54), (true, false, false)),
        (Foreground::Rgb(255, 105, 0), (false, true, false)),
        (Foreground::Rgb(43, 127, 255), (false, false, true)),
        (Foreground::Rgb(255, 255, 0), (false, false, false)),
    ] {
        assert_eq!((foreground.is_red(), foreground.is_orange(), foreground.is_blue()), expected, "{foreground:?}");
    }

    const COLUMNS: u32 = 72;
    let mut pane = ReportPane::new(COLUMNS);
    fs::write(
        pane.fixture.path().join("severities.md"),
        "---\nlink: \"[l](./nope.md)\"\n---\nsee {{ link }}\n\n[mail](mailto:a@example.com)\n\n[star](./gone*.md)\n",
    )
    .expect("write severities fixture");

    let rows = pane.md("validate refs severities.md");
    let text = shown(&rows);

    assert!(entry_around(&rows, "destination ./nope.md").0.text().contains("■ Warning: Missing File for Link: ./nope.md (link/missing-file)"), "{text}");
    assert!(entry_around(&rows, "destination mailto:").0.text().contains("■ Info: Malformed URL for Link: mailto:a@example.com"), "{text}");
    assert!(text.contains("(link/malformed-url)"), "{text}");
    assert!(entry_around(&rows, "destination ./gone*.md").0.text().contains("■ Error: Missing File for Link: ./gone*.md (link/missing-file)"), "{text}");
    assert_entry_color(&rows, "destination ./nope.md", Foreground::is_orange);
    assert_entry_color(&rows, "destination mailto:", Foreground::is_blue);
    assert_entry_color(&rows, "destination ./gone*.md", Foreground::is_red);
    assert_entries_aligned(&rows);

    let hint = rows.iter().position(|row| row.text().contains("A link target reads *, ?, and [ literally.")).unwrap_or_else(|| panic!("no glob hint:\n{text}"));
    assert!(rows[hint].text().trim_start().starts_with("┃ A link target"), "{text}");
    assert!(rows[hint + 1].text().trim_start().starts_with("┃ use ::file-links, which accepts a glob."), "the hint is not wrapped between words:\n{text}");
    assert!(rows.iter().filter(|row| row.text().contains('┃')).all(|row| row.text().trim_end().chars().count() <= COLUMNS as usize), "{text}");
    assert!(row_with(&rows, "1 warning").styles_of("1 warning").iter().all(|style| style.dim), "{text}");
}

#[test]
fn level2_graph_validate_shows_the_same_styled_report_after_its_tree() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let mut pane = ReportPane::new(120);

    let rows = pane.md("graph docs/root.md --validate");

    let report_start = rows.iter().position(|row| row.text().contains("Broken references in root.md")).unwrap_or_else(|| panic!("no report:\n{}", shown(&rows)));
    assert!(report_start > 0, "the tree precedes the report:\n{}", shown(&rows));
    assert_styled_report(&rows[report_start..]);
    assert_entries_aligned(&rows[report_start..]);
}

/// stderr is judged by its own terminal, so a redirected deliverable leaves the
/// refusal styled and sized to the pane.
#[test]
fn level2_compose_refusal_styles_the_report_on_stderr_with_stdout_redirected() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let mut pane = ReportPane::new(120);

    let rows = pane.md("compose docs/root.md > composed.md");

    assert_styled_report(&rows);
    assert_entries_aligned(&rows);
    let deliverable = fs::read(pane.fixture.path().join("composed.md")).expect("read redirected stdout");
    assert!(deliverable.is_empty(), "a refused document writes no deliverable");
}

/// The narrow layout follows stderr's own columns, whatever stdout is.
#[test]
fn level2_compose_refusal_fits_the_width_of_stderrs_pane() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    const COLUMNS: u32 = 30;
    let mut pane = ReportPane::new(COLUMNS);

    let rows = pane.md("compose docs/root.md > composed.md");

    assert_narrow_report(&rows, COLUMNS);
    let deliverable = fs::read(pane.fixture.path().join("composed.md")).expect("read redirected stdout");
    assert!(deliverable.is_empty(), "a refused document writes no deliverable");
}

#[test]
fn level2_no_color_request_keeps_the_reference_report_plain() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let mut pane = ReportPane::new(120);

    let rows = pane.run(&format!("{} validate refs docs/root.md", md_shim_word()));

    assert!(entry_around(&rows, "[gone](./gone.md)").0.text().contains("■ Error: Missing File for Link: ./gone.md (link/missing-file)"), "{}", shown(&rows));
    assert_located_excerpt(&rows, "docs/root.md", "[gone](./gone.md)");
    row_with(&rows, "Checked 4 references across 2 documents: 1 ok, 3 broken");
    assert!(rows.iter().flat_map(|row| &row.cells).all(|(_, style)| *style == CellStyle::default()), "{}", shown(&rows));
}

/// A location is one clickable link to the file holding the problem, on the
/// entry's location line.
#[test]
fn level2_location_reaches_the_terminal_as_a_hyperlink() {
    require_level!(Level::L2, WezTermHarness::available(), Backend::WezTerm);
    let fixture = root_and_child_fixture();
    let mut guard = SHARED_HARNESS.get_or_init(|| WezTermHarness::shared_or_spawn().expect("attach/spawn WezTerm"));
    let harness = guard.as_mut().expect("WezTerm harness present");

    run_with_sentinel(harness, &format!("cd {}; {CLEAR_SCREEN}", shell_path(fixture.path())));
    run_with_sentinel_env(harness, &format!("{} validate refs docs/root.md", md_shim_word()), TTY_COLOR_ENV);
    let frame = harness.capture_scrollback(SCROLLBACK_ROWS).expect("capture the full classified report");

    let root_row = frame
        .raw
        .lines()
        .find(|line| line.contains("┃") && line.contains("docs/root.md") && line.contains("file://"))
        .unwrap_or_else(|| panic!("no location row of ./gone.md:\n{}", frame.plain));
    let uri = root_row.find("file://").unwrap_or_else(|| panic!("the location is not a link: {root_row:?}"));
    let opener = root_row[..uri].rfind("\x1b]8;").unwrap_or_else(|| panic!("the location is not a link: {root_row:?}"));
    for parameter in ["line=", "column=", "heading="] {
        assert!(!root_row[opener..uri].contains(parameter), "the link carries {parameter}: {root_row:?}");
    }
    let destination = root_row[uri..].split('\x1b').next().unwrap_or_default();
    assert!(destination.ends_with("/docs/root.md"), "the link names a bare file: {destination:?}");
    // The opener ends in ST or BEL, whichever the capture kept.
    let after = &root_row[uri..];
    let label = [after.find('\x07').map(|end| end + 1), after.find("\x1b\\").map(|end| end + 2)]
        .into_iter()
        .flatten()
        .min()
        .map_or("", |start| &after[start..]);
    // WezTerm can omit the closing OSC 8 when the linked cells end the row.
    let label = label.split_once("\x1b]8;;").map_or(label, |(label, _)| label);
    assert_eq!(label.trim_end(), "docs/root.md", "the link must cover exactly the location: {root_row:?}");
}
