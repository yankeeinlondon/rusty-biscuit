use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

use biscuit_terminal::components::prose::{LineBreaks, Prose};
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::discovery::detection::{ColorDepth, ColorMode};
use biscuit_terminal::terminal::Terminal;

use crate::commands::wrap::output_worker::Stream;

static PLAIN: AtomicBool = AtomicBool::new(false);

/// Enable plain mode (strip all ANSI escape codes from output).
pub fn set_plain(plain: bool) {
    PLAIN.store(plain, Ordering::Relaxed);
}

/// Returns true if plain mode is active.
pub fn is_plain() -> bool {
    PLAIN.load(Ordering::Relaxed)
}

fn colors_disabled() -> bool {
    is_plain() || std::env::var_os("NO_COLOR").is_some()
}

fn force_color_enabled() -> bool {
    !colors_disabled()
        && std::env::var_os("FORCE_COLOR")
            .map(|value| value != "0")
            .unwrap_or(false)
}

/// `TERM_WIDTH`, else `COLUMNS`, else `default`.
pub(crate) fn forced_width(default: u32) -> u32 {
    std::env::var("TERM_WIDTH")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .or_else(|| {
            std::env::var("COLUMNS")
                .ok()
                .and_then(|value| value.parse::<u32>().ok())
        })
        .unwrap_or(default)
}

/// Re-derive `supports_unicode` from the locale on a constructed terminal.
///
/// `Terminal::new_optimistic` hardcodes `supports_unicode: true` alongside the
/// styling it forces, but styling and glyph repertoire are different axes:
/// `FORCE_COLOR` (or plain mode) may override color, while only the locale can
/// say whether the terminal decodes UTF-8. Without this, a `C`-locale run with
/// forced color kept emitting Unicode markers (review-6 finding 1).
fn with_locale_unicode(mut term: Terminal) -> Terminal {
    term.supports_unicode =
        biscuit_terminal::discovery::locale::env_says_utf8().unwrap_or(true);
    term
}

fn compute_terminal() -> Terminal {
    if colors_disabled() {
        plain_terminal(forced_width(80))
    } else if force_color_enabled() {
        // FORCE_COLOR forces styling — not geometry, and not the glyph
        // repertoire. Shells that export it globally still run in real
        // terminals, so default to the detected width (which itself falls
        // back to 80 when stdout is not a tty) rather than pinning wide
        // terminals to 80 columns.
        with_locale_unicode(Terminal::new_optimistic(forced_width(
            biscuit_terminal::discovery::detection::terminal_width(),
        )))
    } else {
        Terminal::new()
    }
}

static TERMINAL: LazyLock<Terminal> = LazyLock::new(compute_terminal);

/// Returns a [`Terminal`] appropriate for the current mode.
///
/// In plain mode, returns a terminal with `is_tty: false` and
/// `color_depth: None` so components render with correct alignment
/// but no ANSI escape codes. In normal mode, returns a standard
/// detected terminal.
///
/// The result is memoised per-process via [`LazyLock`] to avoid
/// repeated capability detection on every call.
pub fn terminal() -> Terminal {
    TERMINAL.clone()
}

/// Returns an optimistic [`Terminal`] that respects plain mode.
///
/// In plain mode, returns a terminal with `is_tty: false` and
/// `color_depth: None`. Otherwise returns a full-capability optimistic
/// terminal at the given width (or 80 columns if `None`).
pub fn optimistic_terminal(width: Option<u32>) -> Terminal {
    let w = width.unwrap_or(80);
    if colors_disabled() {
        plain_terminal(w)
    } else {
        with_locale_unicode(Terminal::new_optimistic(w))
    }
}

/// The [`Terminal`] for a report Claudine writes to stderr: stderr's own
/// terminal and columns (`TERM_WIDTH` still wins), or, on a pipe and under
/// `--plain` or `NO_COLOR`, a plain profile with no color and no links,
/// `TERM_WIDTH` columns wide (80 by default).
///
/// [`terminal`] describes stdout; a report on stderr can go to a terminal
/// while stdout is piped, or the reverse.
pub fn stderr_terminal() -> Terminal {
    use std::io::IsTerminal as _;
    if !std::io::stderr().is_terminal() || colors_disabled() {
        // `COLUMNS` describes a terminal, never a pipe.
        let width = std::env::var("TERM_WIDTH").ok().and_then(|value| value.parse::<u32>().ok()).unwrap_or(80);
        let mut term = plain_terminal(width);
        term.osc_link_support = false;
        term.supports_italic = false;
        return term;
    }
    let columns = biscuit_terminal::output::width::stderr_terminal_columns().unwrap_or(80);
    let mut term = if force_color_enabled() { with_locale_unicode(Terminal::new_optimistic(columns)) } else { Terminal::new() };
    term.is_tty = true;
    term.fixed_width = Some(forced_width(columns));
    term
}

fn plain_terminal(width: u32) -> Terminal {
    let mut term = with_locale_unicode(Terminal::new_optimistic(width));
    term.is_tty = false;
    term.color_depth = ColorDepth::None;
    term.color_mode = ColorMode::Dark;
    term
}

/// Write `text` to `stream` through [`crate::terminal_gate::write`]; returns
/// whether it was queued or written.
///
/// Every function below goes through here, so during a wrapped run none of
/// them waits on the terminal, and after a stall none of them takes the
/// stdout/stderr lock an abandoned output-worker write still holds.
fn emit(stream: Stream, text: std::fmt::Arguments<'_>) -> bool {
    crate::terminal_gate::write(stream, text.to_string().as_bytes())
}

/// Write a message to stderr (always visible, no verbose flag required).
pub fn message(msg: &str) {
    emit(Stream::Stderr, format_args!("{msg}\n"));
}

/// Write an info message to stderr (only when INFO tracing level is enabled).
#[allow(dead_code)]
pub fn info(msg: &str) {
    if tracing::enabled!(tracing::Level::INFO) {
        emit(Stream::Stderr, format_args!("{msg}\n"));
    }
}

/// Write data to stdout (for piping/machine consumption).
pub fn data(msg: &str) {
    emit(Stream::Stdout, format_args!("{msg}\n"));
}

/// Write output to stdout without a trailing newline.
pub fn output(msg: &str) {
    emit(Stream::Stdout, format_args!("{msg}"));
}

/// Write a warning to stderr in yellow, rendered through Prose.
///
/// A single newline in `msg` starts a new row (hard break).
pub fn warn(msg: &str) {
    let rendered = warning_text(msg, &terminal());
    emit(Stream::Stderr, format_args!("{rendered}\n"));
}

fn warning_text(msg: &str, term: &Terminal) -> String {
    Prose::new(format!("<orange><bold>warning:</bold></orange> {msg}"))
        .with_line_breaks(LineBreaks::Hard)
        .render(term)
}

/// Write an error to stderr in red, rendered through Prose.
///
/// Error messages may contain Prose tags (e.g. `<blue>--flag</blue>`) for
/// styled rendering of CLI switches and other highlights. A single newline
/// in `msg` starts a new row (hard break), as in a multi-line error report.
pub fn error(msg: &str) {
    let rendered = error_text(msg, &terminal());
    emit(Stream::Stderr, format_args!("\n{rendered}\n"));
}

fn error_text(msg: &str, term: &Terminal) -> String {
    Prose::new(format!("<red><bold>Error:</bold></red> {msg}"))
        .with_line_breaks(LineBreaks::Hard)
        .render(term)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;

    #[test]
    fn warnings_and_errors_keep_each_message_row() {
        let term = plain_terminal(200);
        let warning = biscuit_terminal::utils::escape_codes::strip_escape_codes(warning_text("first\nsecond", &term));
        assert_eq!(warning.lines().collect::<Vec<_>>(), ["warning: first", "second"]);
        let error = biscuit_terminal::utils::escape_codes::strip_escape_codes(error_text(":\n- a\n- b", &term));
        assert_eq!(error.lines().collect::<Vec<_>>(), ["Error: :", "- a", "- b"]);
    }

    #[test]
    #[serial]
    fn no_color_disables_terminal_styling() {
        set_plain(false);
        unsafe {
            std::env::set_var("NO_COLOR", "1");
            std::env::remove_var("FORCE_COLOR");
        }

        let term = compute_terminal();
        assert!(!term.is_tty);
        assert_eq!(term.color_depth, ColorDepth::None);
        assert!(matches!(term.color_mode, ColorMode::Dark));

        unsafe {
            std::env::remove_var("NO_COLOR");
        }
    }

    #[test]
    #[serial]
    fn force_color_enables_optimistic_terminal_for_non_tty_runs() {
        set_plain(false);
        unsafe {
            std::env::remove_var("NO_COLOR");
            std::env::set_var("FORCE_COLOR", "1");
            std::env::set_var("TERM_WIDTH", "120");
        }

        let term = compute_terminal();
        assert!(term.is_tty);
        assert_eq!(term.color_depth, ColorDepth::TrueColor);
        assert_eq!(term.width(), 120);

        unsafe {
            std::env::remove_var("FORCE_COLOR");
            std::env::remove_var("TERM_WIDTH");
        }
    }

    #[test]
    #[serial]
    fn plain_mode_overrides_force_color() {
        set_plain(true);
        unsafe {
            std::env::set_var("FORCE_COLOR", "1");
        }

        let term = optimistic_terminal(Some(100));
        assert!(!term.is_tty);
        assert_eq!(term.color_depth, ColorDepth::None);
        assert!(matches!(term.color_mode, ColorMode::Dark));

        set_plain(false);
        unsafe {
            std::env::remove_var("FORCE_COLOR");
        }
    }

    /// The review-6 finding-1 regression: forcing color must not force the
    /// Unicode repertoire past a non-UTF-8 locale.
    #[test]
    #[serial]
    fn forced_color_keeps_locale_derived_ascii_fallback() {
        set_plain(false);
        let _no_color = test_toolkit::EnvGuard::remove_safe("NO_COLOR");
        let _force = test_toolkit::EnvGuard::set_safe("FORCE_COLOR", "1");
        let _locale = test_toolkit::EnvGuard::set_safe("LC_ALL", "C");

        let term = compute_terminal();
        assert!(term.is_tty, "FORCE_COLOR still selects the optimistic path");
        assert_eq!(term.color_depth, ColorDepth::TrueColor);
        assert!(
            !term.supports_unicode,
            "a C locale must degrade to ASCII glyphs even under FORCE_COLOR"
        );
    }

    #[test]
    #[serial]
    fn forced_color_keeps_unicode_under_a_utf8_locale() {
        set_plain(false);
        let _no_color = test_toolkit::EnvGuard::remove_safe("NO_COLOR");
        let _force = test_toolkit::EnvGuard::set_safe("FORCE_COLOR", "1");
        let _locale = test_toolkit::EnvGuard::set_safe("LC_ALL", "en_US.UTF-8");

        let term = compute_terminal();
        assert!(term.supports_unicode);
    }

    #[test]
    #[serial]
    fn plain_mode_keeps_locale_derived_ascii_fallback() {
        set_plain(false);
        let _no_color = test_toolkit::EnvGuard::set_safe("NO_COLOR", "1");
        let _locale = test_toolkit::EnvGuard::set_safe("LC_ALL", "C");

        let term = compute_terminal();
        assert_eq!(term.color_depth, ColorDepth::None);
        assert!(
            !term.supports_unicode,
            "a C locale must degrade to ASCII glyphs in plain mode too"
        );
    }

    #[test]
    fn terminal_is_memoized() {
        let t1 = terminal();
        let t2 = terminal();
        // Clones from the same LazyLock must have identical properties.
        assert_eq!(t1.is_tty, t2.is_tty);
        assert_eq!(t1.color_depth, t2.color_depth);
        assert_eq!(t1.width(), t2.width());
    }

    /// After a stall the log functions neither write nor wait on the stream
    /// locks an abandoned output-worker write holds; each refusal is counted.
    #[test]
    fn log_writes_after_a_stall_return_without_taking_the_stream_locks() {
        crate::terminal_gate::mark_stalled();

        let returned = crate::terminal_gate::tests::returns_while_std_streams_are_locked(|| {
            message("message");
            info("info");
            data("data");
            output("output");
            warn("warning");
            error("error");
        });

        assert!(returned, "a log write waited on a stalled terminal");
        assert!(crate::terminal_gate::skipped_writes() >= 5);
    }

    /// During a wrapped run every log function queues its text on the output
    /// worker, so none of them waits on a terminal the worker is stuck on,
    /// even before any drain has found the stall.
    #[test]
    fn log_writes_during_a_wrapped_run_are_queued_while_the_worker_is_stuck() {
        let routed = crate::terminal_gate::tests::RoutedToBlockedWorker::new();

        let returned = crate::terminal_gate::tests::returns_while_std_streams_are_locked(|| {
            message("message");
            data("data");
            output("output");
            warn("warning");
            error("error");
        });

        assert!(returned, "a log write waited on the stuck terminal");
        let written = routed.release();
        let text: Vec<String> = written
            .iter()
            .map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned())
            .collect();
        assert_eq!(text[1..3], ["message\n".to_string(), "data\n".to_string()]);
        assert_eq!(text[3], "output");
        assert!(text[4].contains("warning"));
        assert!(text[5].contains("Error"));
    }
}
