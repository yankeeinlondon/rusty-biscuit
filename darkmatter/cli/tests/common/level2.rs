#![allow(dead_code)]

use biscuit_test_harness::shared::SharedHarness;
use biscuit_test_harness::tmux::TmuxHarness;
use biscuit_test_harness::wezterm::WezTermHarness;
use biscuit_test_harness::{
    CLEAR_SCREEN, CapturedFrame, TerminalHarness, bin_exe, run_to_sentinel, shell_path, shell_quote,
    strip_ansi,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use tempfile::{TempDir, tempdir};
use test_toolkit::{Backend, Level, LevelDecision, decide_harness};

/// Gating decision for Level-2 WezTerm tests.
pub fn wezterm_decision() -> LevelDecision {
    decide_harness!(Level::L2, WezTermHarness::available(), Backend::WezTerm)
}

/// Process-wide shared WezTerm pane reused across every test in this file.
///
/// Spawning a fresh WezTerm window costs ≈2–3 s plus prompt readiness. Every
/// test in this file is `#[serial(level2_terminal)]`, so a single pane is
/// safe to share. [`SharedHarness`] wraps the `Mutex<Option<T>>` +
/// `libc::atexit` cleanup pattern so the pane is killed at process exit
/// instead of leaking into the `biscuit-bg` workspace (Rust does not run
/// `Drop` on `static` values).
pub static SHARED_HARNESS: SharedHarness<WezTermHarness> = SharedHarness::new();

/// Shared headless pane for tests that need deterministic geometry or need
/// `COLORFGBG` to remain authoritative because tmux does not answer OSC-11.
pub static SHARED_TMUX_HARNESS: SharedHarness<TmuxHarness> = SharedHarness::new();

/// Monotonic counter for sentinel uniqueness across tests in this binary.
static SENTINEL_COUNTER: AtomicU32 = AtomicU32::new(0);
static TMUX_SENTINEL_COUNTER: AtomicU32 = AtomicU32::new(0);

/// Absolute path to the `md` binary built for *this* workspace. Using it
/// instead of a bare `md` keeps Level 2 tests from silently passing against a
/// stale `md` installed on the host `PATH` (e.g. `~/.cargo/bin/md`) while the
/// code under review still fails.
pub fn md_bin() -> &'static Path {
    static BIN: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    BIN.get_or_init(|| bin_exe!("md"))
}

/// Absolute path to a `md` shim (under the system temp dir) that points at
/// [`md_bin`]. Tests invoke this instead of [`md_bin`] directly because the built
/// binary lives under `…/rusty-biscuit/…/target/debug/md`, whose path contains
/// the substring `rust`. Embedding that path in the shell command would put
/// `rust` into the captured command echo, where `find(|l| l.contains("rust"))`
/// anchors (the rust code-fence label) would match the echo instead of the
/// rendered code block. The shim lives under `/var/folders/…`, so the
/// visible command carries no `rust` while still running the freshly built
/// binary rather than whatever `md` happens to be installed on the host.
///
/// Using [`md_shim`] (rather than the bare host `PATH` `md`) is what lets the
/// Level 2 suite prove behavior of the code under review instead of whatever
/// stale `md` is installed on the developer's machine (review-2 finding #1).
///
/// The shim is created via [`link_or_copy`] so the suite stays robust on
/// hosts where symlink creation requires elevated privileges or Developer
/// Mode (notably Windows). See [`link_or_copy`] for the fallback ladder
/// (review-3 finding).
///
/// One shim directory serves every test process that runs the same built
/// binary, `<temp>/dm-md-shim-<xxHash of md_bin's path>`, so worktrees never
/// share one. A directory per process was never removed, and hundreds
/// accumulated in the temp dir.
pub fn md_shim() -> &'static str {
    static SHIM: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SHIM.get_or_init(|| {
        let key = biscuit_hash::xx_hash(&md_bin().to_string_lossy());
        let dir = std::env::temp_dir().join(format!("dm-md-shim-{key:016x}"));
        fs::create_dir_all(&dir).expect("create md shim dir");
        // On Windows the shim path needs the `.exe` suffix so the pane
        // resolves it as an executable. On Unix a bare `md` suffices.
        let name = if cfg!(windows) { "md.exe" } else { "md" };
        let link = dir.join(name);
        if !is_same_binary(&link, md_bin()) {
            // Staged beside the shim and renamed over it, so a test process
            // running in parallel never finds the shim missing or half
            // written. Windows refuses to replace a copy that is running;
            // the check below then decides whether the one in place serves.
            let staged = dir.join(format!("{name}.{}.tmp", std::process::id()));
            let _ = fs::remove_file(&staged);
            link_or_copy(md_bin(), &staged).expect("create md shim");
            if fs::rename(&staged, &link).is_err() {
                let _ = fs::remove_file(&staged);
            }
        }
        // Fail fast if the shim does not actually point at the Cargo-built
        // binary. This catches environment-specific issues (broken link,
        // stale temp dir, permission problems) before the Level 2 pane
        // silently runs the wrong binary.
        assert_shim_resolves_to_built(&link);
        link.to_str().expect("shim path is valid UTF-8").to_string()
    })
}

/// [`md_shim`] spelled as the command word of a pane command.
pub fn md_shim_word() -> String {
    shell_path(Path::new(md_shim()))
}

/// Verifies that the shim at `link` resolves to [`md_bin`]. Called once per
/// process from [`md_shim`]; failures abort the test binary so the
/// suite cannot silently pass against a host-installed `md`.
///
/// Uses [`is_same_binary`] so the check works regardless of whether the
/// shim was created as a symlink, a hard link, or a copy (review-3 finding).
pub fn assert_shim_resolves_to_built(link: &Path) {
    let built = md_bin();
    if !is_same_binary(link, built) {
        panic!(
            "md shim {} did not resolve to the Cargo-built binary {};\
             tests would run against the wrong binary",
            link.display(),
            built.display(),
        );
    }
}

/// Cross-platform shim creation with a graceful fallback ladder.
///
/// Tries each strategy in order so the Level 2 suite stays robust across
/// host configurations where one method is unavailable (review-3 finding):
///
/// 1. **Symlink** — cleanest; preserves identity through `canonicalize`.
///    On Windows, file symlinks require Developer Mode or elevated
///    privileges.
/// 2. **Hard link** — no extra privileges required on Windows for
///    same-volume files; shares the same inode/file-index as the target
///    so identity comparison still works.
/// 3. **Copy** — always-works fallback for cross-volume temp directories
///    (e.g. Windows temp on `D:` and Cargo target on `C:`); produces a
///    separate inode so the integrity check uses content comparison.
pub fn link_or_copy(target: &std::path::Path, link: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    if std::os::unix::fs::symlink(target, link).is_ok() {
        return Ok(());
    }
    #[cfg(windows)]
    if std::os::windows::fs::symlink_file(target, link).is_ok() {
        return Ok(());
    }
    if std::fs::hard_link(target, link).is_ok() {
        return Ok(());
    }
    std::fs::copy(target, link).map(|_| ())
}

/// Returns `true` if `candidate` and `built` point at the same file or
/// at content-equivalent copies.
///
/// Fast path (Unix only): inode identity. Works for symlinks (after
/// `metadata` follows them) and for hard links.
///
/// Fast path (every OS): both paths canonicalize to the same file, which
/// is the symlink case. Windows has no stable file-identity query
/// (`MetadataExt::{volume_serial_number, file_index}` are the unstable
/// `windows_by_handle` feature), so without this a symlinked shim paid the
/// slow path's read of two debug binaries (about 150 MB each) in every test
/// process.
///
/// Slow path: byte-for-byte content comparison. Handles a Windows hard link
/// and the copy fallback from [`link_or_copy`], where shim and target are
/// different paths but identical content.
pub fn is_same_binary(candidate: &std::path::Path, built: &std::path::Path) -> bool {
    #[cfg(unix)]
    if let (Ok(ma), Ok(mb)) = (fs::metadata(candidate), fs::metadata(built)) {
        use std::os::unix::fs::MetadataExt;
        if ma.ino() == mb.ino() && ma.dev() == mb.dev() {
            return true;
        }
    }
    if let (Ok(a), Ok(b)) = (fs::canonicalize(candidate), fs::canonicalize(built))
        && a == b
    {
        return true;
    }
    matches!(
        (fs::read(candidate), fs::read(built)),
        (Ok(a), Ok(b)) if a == b
    )
}

/// Maximum wall time we'll spend waiting for a single command's completion
/// sentinel to appear in the pane. Generous — most `md` invocations finish
/// in well under a second; this is a safety net for first-run cold builds.
/// Kept under nextest's 30 s termination so a stuck wait panics with its
/// last capture instead of being killed silently.
const SENTINEL_TIMEOUT: Duration = Duration::from_secs(20);

/// Unforced rich output on a truecolor terminal, independent of user preferences.
///
/// The color depth is stated because a pane's own `COLORTERM` is whatever its
/// terminal server was started with. Nothing here selects hyperlinks, which
/// stay with the terminal's identity.
pub const TTY_COLOR_ENV: &[(&str, &str)] =
    &[("NO_COLOR", ""), ("FORCE_COLOR", ""), ("CLICOLOR_FORCE", ""), ("COLORTERM", "truecolor")];

fn wait_for_tmux_sentinel(
    harness: &mut TmuxHarness,
    sentinel: &str,
) -> Result<CapturedFrame, CapturedFrame> {
    let deadline = Instant::now() + SENTINEL_TIMEOUT;
    let mut last = CapturedFrame::from_raw(String::new());
    while Instant::now() < deadline {
        if let Ok(frame) = harness.capture() {
            if frame.plain.lines().any(|line| line.trim() == sentinel) {
                return Ok(frame);
            }
            last = frame;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(last)
}

fn run_tmux_command(
    harness: &mut TmuxHarness,
    command: &str,
    env: &[(&str, &str)],
) -> CapturedFrame {
    let id = TMUX_SENTINEL_COUNTER.fetch_add(1, Ordering::Relaxed);
    let start = format!("__DM_CODE_TMUX_START_{id}__");
    let end = format!("__DM_CODE_TMUX_DONE_{id}__");
    let sequence = format!("printf '\\n{start}\\n'; {command}; printf '\\n{end}\\n'");
    // Environment assignments from the harness prefix only one shell command;
    // this child keeps them active for the whole marked sequence.
    let wrapped = format!("sh -c {}", shell_quote(&sequence));
    harness
        .send_command_with_env(&wrapped, env)
        .expect("send_command_with_env failed");
    match wait_for_tmux_sentinel(harness, &end) {
        Ok(frame) => output_region(frame, &start, &end),
        Err(last) => panic!(
            "timed out waiting for sentinel {end} after {SENTINEL_TIMEOUT:?}. \
             last plain capture:\n{}",
            last.plain
        ),
    }
}

/// Narrows a shared-pane capture to the command's output.
///
/// Printed start and completion markers remain unambiguous when the echoed
/// command wraps through either marker text. The last standalone start before
/// completion wins, excluding prompts and earlier commands from substring and
/// color probes.
fn output_region(frame: CapturedFrame, start: &str, end: &str) -> CapturedFrame {
    let lines: Vec<&str> = frame.raw.split('\n').collect();
    let stripped: Vec<String> = lines.iter().map(|line| strip_ansi(line)).collect();

    let Some(end_index) = stripped.iter().rposition(|line| line.trim() == end) else {
        return frame;
    };
    let Some(start_index) = stripped[..end_index]
        .iter()
        .rposition(|line| line.trim() == start)
    else {
        return frame;
    };

    CapturedFrame::from_raw(lines[start_index + 1..end_index].join("\n"))
}

/// Runs the Cargo-built `md` in a headless tmux pane.
pub fn run_md_in_tmux(
    file_body: &str,
    shell_prefix: Option<&str>,
    extra_args: &str,
    env: &[(&str, &str)],
) -> CapturedFrame {
    let dir = tempdir().expect("create markdown fixture directory");
    let file_path = dir.path().join("layout.md");
    fs::write(&file_path, file_body).expect("write markdown fixture");

    let mut guard = SHARED_TMUX_HARNESS
        .get_or_init(|| TmuxHarness::shared_or_spawn().expect("attach/spawn tmux"));
    let harness = guard.as_mut().expect("tmux harness present");

    run_tmux_command(harness, "clear", &[]);
    // A shared pane may retain a fixture directory deleted by an earlier test.
    // Establishing this live directory also gives FileReference a valid CWD.
    let fixture_dir = shell_path(dir.path());
    let md_command = format!(
        "cd {fixture_dir} && {} layout.md {extra_args}",
        md_shim_word()
    );
    let command = shell_prefix
        .map(|prefix| format!("{prefix}; {md_command}"))
        .unwrap_or(md_command);
    run_tmux_command(harness, &command, env)
}

/// Runs `cmd` in the shared pane and returns a settled capture showing a
/// unique completion sentinel printed after it, so completion never depends
/// on the shell's prompt format.
pub fn run_with_sentinel(harness: &mut WezTermHarness, cmd: &str) -> CapturedFrame {
    run_with_sentinel_env(harness, cmd, &[])
}

/// Like [`run_with_sentinel`] but applies inline env assignments to `cmd`.
pub fn run_with_sentinel_env(
    harness: &mut WezTermHarness,
    cmd: &str,
    env: &[(&str, &str)],
) -> CapturedFrame {
    let id = SENTINEL_COUNTER.fetch_add(1, Ordering::Relaxed);
    let sentinel = format!("__DM_LVL2_DONE_{id}__");
    run_to_sentinel(harness, cmd, env, &sentinel, SENTINEL_TIMEOUT).unwrap_or_else(|e| panic!("{e}"))
}

/// Helper: write a markdown fixture, run `md` with the given flags inside the
/// shared harness pane, and return the captured frame.
///
/// Always invokes the Cargo-built `md` via [`md_shim`]; the bare host `PATH`
/// `md` is never used because doing so would let a stale installed binary
/// satisfy the suite while the code under review still fails (review-2
/// finding #1). The shim is also stored under a path that does not contain
/// the substring `rust`, so `find(|l| l.contains("rust"))` anchors (the rust
/// code-fence label) only match the rendered code block, not the command
/// echo.
pub fn run_md(file_body: &str, extra_args: &str) -> Option<(CapturedFrame, std::path::PathBuf)> {
    run_md_env(file_body, extra_args, &[])
}

/// Like [`run_md`] but injects inline environment assignments onto the `md`
/// invocation (e.g. `COLORFGBG` to force light/dark color-mode detection
/// deterministically).
pub fn run_md_env(
    file_body: &str,
    extra_args: &str,
    env: &[(&str, &str)],
) -> Option<(CapturedFrame, std::path::PathBuf)> {
    // `md_shim` is resolved lazily inside `run_md_env_bin` so a host
    // that would skip the Level 2 tier never pays for shim creation
    // (review-3 finding).
    run_md_env_bin(md_shim, file_body, extra_args, env)
}

/// Core of [`run_md_env`] parameterized over the `md` program to invoke.
///
/// `bin` is a closure that returns the binary path. The closure is called
/// only after the Level 2 gate has passed, so closure side effects (such
/// as [`md_shim`]'s filesystem work) are skipped on hosts that would skip
/// the Level 2 tier entirely. This matters on Windows where shim creation
/// may require elevated privileges or Developer Mode; gating first keeps
/// `just test-l2` from failing during setup when the real-terminal tier
/// would skip anyway (review-3 finding).
///
/// Tests should only pass a different `bin` closure when they need to
/// assert behavior that depends on the wrapper name itself (for example,
/// `run_md_after_shell_prefix` builds a `prefix md …` command where `md`
/// must resolve through the pane `PATH`-aware wrapper).
pub fn run_md_env_bin<F>(
    bin: F,
    file_body: &str,
    extra_args: &str,
    env: &[(&str, &str)],
) -> Option<(CapturedFrame, std::path::PathBuf)>
where
    F: FnOnce() -> &'static str,
{
    match wezterm_decision() {
        LevelDecision::Run => {}
        LevelDecision::Skip(msg) => {
            eprintln!("{msg}");
            return None;
        }
        LevelDecision::Panic(msg) => panic!("{msg}"),
    }

    // Resolve the binary only after the gate has passed.
    let bin = bin();

    let dir = tempdir().unwrap();
    let file_path = dir.path().join("layout.md");
    fs::write(&file_path, file_body).unwrap();

    let mut guard = SHARED_HARNESS
        .get_or_init(|| WezTermHarness::shared_or_spawn().expect("attach/spawn WezTerm"));
    let harness = guard.as_mut().unwrap();

    // The screen clear shares the `md` line so the previous output is gone
    // without a round trip of its own (each costs about 0.4 s on Windows). A
    // harness env prefix would bind to the clear, the first command, so the
    // assignments are written onto `md` here instead.
    let assignments: String = env
        .iter()
        .map(|(key, value)| format!("{key}={} ", shell_quote(value)))
        .collect();
    let cmd = format!(
        "{CLEAR_SCREEN}; {assignments}{} {} {extra_args}",
        shell_path(Path::new(bin)),
        shell_path(&file_path)
    );
    let frame = run_with_sentinel_env(harness, &cmd, &[]);
    // Keep tempdir alive past capture by returning its path.
    Some((frame, file_path))
}

/// Strip trailing whitespace from a line for visible-width comparisons.
pub fn rtrim(s: &str) -> &str {
    s.trim_end_matches([' ', '\t'])
}

pub fn run_md_after_shell_prefix(
    file_body: &str,
    prefix: &str,
    extra_args: &str,
) -> Option<(CapturedFrame, std::path::PathBuf)> {
    match wezterm_decision() {
        LevelDecision::Run => {}
        LevelDecision::Skip(msg) => {
            eprintln!("{msg}");
            return None;
        }
        LevelDecision::Panic(msg) => panic!("{msg}"),
    }

    let dir = tempdir().unwrap();
    let file_path = dir.path().join("layout.md");
    fs::write(&file_path, file_body).unwrap();

    let mut guard = SHARED_HARNESS
        .get_or_init(|| WezTermHarness::shared_or_spawn().expect("attach/spawn WezTerm"));
    let harness = guard.as_mut().unwrap();

    // Use the Cargo-built `md` via the shim so prefix-wrapped invocations
    // also verify the code under review (review-2 finding #1). The screen
    // clear shares the line, as in [`run_md_env_bin`].
    let cmd = format!(
        "{CLEAR_SCREEN}; {prefix} {} {} {extra_args}",
        md_shim_word(),
        shell_path(&file_path)
    );
    let frame = run_with_sentinel(harness, &cmd);
    Some((frame, file_path))
}

pub fn luma(r: u32, g: u32, b: u32) -> f32 {
    0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32
}

pub fn max_bg_luma_on_line(raw: &str, needle: &str) -> Option<f32> {
    let re = regex_lite_bg();
    for line in raw.lines().rev() {
        let plain = biscuit_test_harness::strip_ansi(line);
        if plain.contains(needle) {
            let mut best: Option<f32> = None;
            for (r, g, b) in re(line) {
                let l = luma(r, g, b);
                best = Some(best.map_or(l, |m: f32| m.max(l)));
            }
            return best;
        }
    }
    None
}

pub fn max_fg_luma_on_line(raw: &str, needle: &str) -> Option<f32> {
    let re = regex_lite_fg();
    for line in raw.lines().rev() {
        let plain = biscuit_test_harness::strip_ansi(line);
        if plain.contains(needle) {
            let mut best: Option<f32> = None;
            for (r, g, b) in re(line) {
                let l = luma(r, g, b);
                best = Some(best.map_or(l, |m: f32| m.max(l)));
            }
            return best;
        }
    }
    None
}

pub fn regex_lite_bg() -> impl Fn(&str) -> Vec<(u32, u32, u32)> {
    |line: &str| {
        let mut out = Vec::new();
        for chunk in line.split("\x1b[").skip(1) {
            let Some(mend) = chunk.find('m') else {
                continue;
            };
            let nums: Vec<u32> = chunk[..mend]
                .split([';', ':'])
                .filter_map(|s| s.parse::<u32>().ok())
                .collect();
            if nums.len() >= 5 && nums[0] == 48 && nums[1] == 2 {
                out.push((nums[2], nums[3], nums[4]));
            }
        }
        out
    }
}

pub fn regex_lite_fg() -> impl Fn(&str) -> Vec<(u32, u32, u32)> {
    |line: &str| {
        let mut out = Vec::new();
        for chunk in line.split("\x1b[").skip(1) {
            let Some(mend) = chunk.find('m') else {
                continue;
            };
            let nums: Vec<u32> = chunk[..mend]
                .split([';', ':'])
                .filter_map(|s| s.parse::<u32>().ok())
                .collect();
            if nums.len() >= 5 && nums[0] == 38 && nums[1] == 2 {
                out.push((nums[2], nums[3], nums[4]));
            }
        }
        out
    }
}

/// For each raw captured row, whether it shows no text and no background.
///
/// WezTerm re-emits only changed attributes, so a code block's padding row
/// arrives as a bare erase (`\e[K`) under a background set rows earlier. The
/// background is therefore replayed from the first row; an erase under a
/// background paints the row.
pub fn blank_raw_rows(lines: &[&str]) -> Vec<bool> {
    let mut background = false;
    lines
        .iter()
        .map(|line| {
            let mut painted = false;
            let mut rest = *line;
            while let Some(at) = rest.find("\x1b[") {
                let csi = &rest[at + 2..];
                let Some(end) = csi.find(|c: char| c.is_ascii_alphabetic()) else {
                    break;
                };
                match &csi[end..=end] {
                    "m" => {
                        let mut params = csi[..end].split(';');
                        while let Some(param) = params.next() {
                            match param {
                                "" | "0" | "49" => background = false,
                                "48" => {
                                    background = true;
                                    painted = true;
                                }
                                _ if param.starts_with("48:") => {
                                    background = true;
                                    painted = true;
                                }
                                _ => {}
                            }
                            // Skip a semicolon-form color's arguments so a
                            // `0` component is not read as a reset.
                            if param == "38" || param == "48" || param == "58" {
                                let skip = if params.next() == Some("5") { 1 } else { 3 };
                                params.by_ref().take(skip).for_each(drop);
                            }
                        }
                    }
                    "K" if background => painted = true,
                    _ => {}
                }
                rest = &csi[end + 1..];
            }
            !painted && strip_ansi(line).trim().is_empty()
        })
        .collect()
}

/// Bound on one `md` run in a [`ReportPane`]; only a cold or loaded host comes near it.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);
/// More rows than any report prints, so a tall report is never cut off.
pub const SCROLLBACK_ROWS: u32 = 500;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CellStyle {
    pub foreground: Option<Foreground>,
    pub background: bool,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    /// Whether the cell is part of an OSC 8 hyperlink.
    pub link: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Foreground {
    Basic(u16),
    Indexed(u16),
    Rgb(u16, u16, u16),
}

impl Foreground {
    /// Red in whichever form the terminal kept it: a truecolor capture holds
    /// the theme's red-500, a downgraded one a palette entry.
    pub fn is_red(self) -> bool {
        match self {
            Foreground::Basic(code) => code == 31 || code == 91,
            Foreground::Indexed(index) => matches!(index, 1 | 9 | 160 | 196 | 197 | 203 | 204 | 209 | 210),
            Foreground::Rgb(red, green, blue) => red > 150 && green < 100 && red > green * 2 && red > blue * 2,
        }
    }

    pub fn is_blue(self) -> bool {
        match self {
            Foreground::Basic(code) => code == 34 || code == 94,
            Foreground::Indexed(index) => matches!(index, 4 | 12 | 27 | 33 | 39 | 63 | 69),
            Foreground::Rgb(red, green, blue) => blue > 150 && blue > red * 2 && blue > green,
        }
    }

    /// Orange-500 degrades to yellow on a terminal with only basic colors.
    pub fn is_orange(self) -> bool {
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
            // SGR does not end a hyperlink.
            0 => *style = CellStyle { link: style.link, ..CellStyle::default() },
            1 => style.bold = true,
            2 => style.dim = true,
            3 => style.italic = true,
            4 | 21 => style.underline = true,
            22 => (style.bold, style.dim) = (false, false),
            23 => style.italic = false,
            24 => style.underline = false,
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
pub struct ScreenRow {
    pub cells: Vec<(char, CellStyle)>,
}

impl ScreenRow {
    pub fn text(&self) -> String {
        self.cells.iter().map(|(character, _)| character).collect()
    }

    /// The column where `needle` starts.
    pub fn column_of(&self, needle: &str) -> Option<usize> {
        let text = self.text();
        text.find(needle).map(|byte| text[..byte].chars().count())
    }

    /// The style of every character of `needle`, which must be on this row.
    pub fn styles_of(&self, needle: &str) -> Vec<CellStyle> {
        let start = self
            .column_of(needle)
            .unwrap_or_else(|| panic!("{needle:?} is not on row {:?}", self.text()));
        self.cells[start..start + needle.chars().count()].iter().map(|(_, style)| *style).collect()
    }
}

/// Replays a capture into rows. tmux writes only attribute changes and carries
/// them across rows, so a cell's style is known only from the capture's start.
pub fn screen_rows(raw: &str) -> Vec<ScreenRow> {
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
                    let mut body = String::new();
                    while let Some(next) = characters.next() {
                        if next == '\u{7}' {
                            break;
                        }
                        if next == '\u{1b}' {
                            characters.next();
                            break;
                        }
                        body.push(next);
                    }
                    if let Some((_, uri)) = body.strip_prefix("8;").and_then(|link| link.split_once(';')) {
                        style.link = !uri.is_empty();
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

/// A tmux pane of its own at `cols` columns, whose shell runs in `fixture`.
///
/// It is never the shared pane, because a resize would outlast the test there.
pub struct ReportPane {
    harness: TmuxHarness,
    pub fixture: TempDir,
    runs: usize,
}

impl ReportPane {
    pub fn new(cols: u32, fixture: TempDir) -> Self {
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
    pub fn md(&mut self, arguments: &str) -> Vec<ScreenRow> {
        self.run(&format!("NO_COLOR='' COLORTERM=truecolor {} {arguments}", md_shim_word()))
    }

    /// The rows strictly between printed markers. The typed command never
    /// spells a marker, since `printf` assembles it, and tmux's shell scrolls a
    /// long command line sideways, so the echo cannot serve as an anchor.
    pub fn run(&mut self, command: &str) -> Vec<ScreenRow> {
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

pub fn shown(rows: &[ScreenRow]) -> String {
    rows.iter().map(|row| row.text().trim_end().to_string()).collect::<Vec<_>>().join("\n")
}

/// The one row holding `needle`.
pub fn row_with<'rows>(rows: &'rows [ScreenRow], needle: &str) -> &'rows ScreenRow {
    let mut matching = rows.iter().filter(|row| row.text().contains(needle));
    match (matching.next(), matching.next()) {
        (Some(row), None) => row,
        (None, _) => panic!("no row holds {needle:?}:\n{}", shown(rows)),
        (Some(_), Some(_)) => panic!("several rows hold {needle:?}:\n{}", shown(rows)),
    }
}

/// Matches a completion sentinel row, whose raw spelling may lead with an
/// attribute change carried over from the command's output.
pub fn is_sentinel_line(line: &str) -> bool {
    let stripped = strip_ansi(line);
    let t = stripped.trim();
    t.strip_prefix("__DM_LVL2_DONE_")
        .and_then(|r| r.strip_suffix("__"))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

pub fn rendered_region<'a>(lines: &'a [&'a str], head_needle: &str) -> (usize, usize) {
    let head = lines
        .iter()
        .position(|l| l.contains(head_needle))
        .unwrap_or(0);
    let sentinel = lines
        .iter()
        .rposition(|l| is_sentinel_line(l))
        .unwrap_or(lines.len());
    (head, sentinel)
}

pub fn foreground_at_text(raw: &str, needle: &str) -> Option<Option<(u8, u8, u8)>> {
    let target = raw.find(needle)?;
    let mut fg = None;
    let mut i = 0;
    while i < target {
        let rest = &raw[i..];
        if let Some(after_csi) = rest.strip_prefix("\x1b[")
            && let Some(end) = after_csi.find('m')
        {
            apply_sgr_foreground(&after_csi[..end], &mut fg);
            i += 2 + end + 1;
            continue;
        }
        i += rest.chars().next()?.len_utf8();
    }
    Some(fg)
}

fn apply_sgr_foreground(params: &str, fg: &mut Option<(u8, u8, u8)>) {
    if params.is_empty() {
        *fg = None;
        return;
    }

    for param in params.split(';') {
        match param {
            "0" | "39" => *fg = None,
            colon if colon.starts_with("38:2:") => {
                let values: Vec<u8> = colon
                    .split(':')
                    .filter_map(|part| part.parse::<u8>().ok())
                    .collect();
                if values.len() >= 5 {
                    *fg = Some((values[2], values[3], values[4]));
                }
            }
            _ => {}
        }
    }

    let mut semicolon = params.split(';');
    while let Some(param) = semicolon.next() {
        if param == "38" && semicolon.next() == Some("2") {
            let Some(r) = semicolon.next().and_then(|value| value.parse::<u8>().ok()) else {
                continue;
            };
            let Some(g) = semicolon.next().and_then(|value| value.parse::<u8>().ok()) else {
                continue;
            };
            let Some(b) = semicolon.next().and_then(|value| value.parse::<u8>().ok()) else {
                continue;
            };
            *fg = Some((r, g, b));
        }
    }
}

pub const CODE_DOC: &str = "\
# Heading\n\
\n\
Some prose line.\n\
\n\
```rust\n\
pub struct FooBar {\n\
    foo: String,\n\
}\n\
```\n\
";
