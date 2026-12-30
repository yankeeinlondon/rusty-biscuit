//! Process behavior is driven by this test binary standing in for Git, so it
//! is the same on every OS. Isolation is checked with the real Git.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;

use gix::ObjectId;

use super::super::test_support::fixture_git;
use super::*;
use crate::performance::{counters, testing::measure};

const CHILD_PREFIX: &str = "filesystem::git::comparison::command::tests::";

thread_local! {
    static STARTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Thread-local, so it also shows that starts are reported on the caller's
/// thread.
fn record(args: &[&str]) {
    STARTED.with_borrow_mut(|started| started.push(args.join(" ")));
}

fn started() -> Vec<String> {
    STARTED.take()
}

fn runner(factory: impl Fn() -> Result<Command, ResolveError> + Send + Sync + 'static) -> GitRunner {
    GitRunner::injected(factory, Duration::from_secs(30)).with_observer(record)
}

/// A command that runs only the ignored test `child`. What the runner appends
/// after `--` is a filter that matches nothing.
pub(in super::super) fn stand_in(child: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args([&format!("{CHILD_PREFIX}{child}"), "--exact", "--ignored", "--nocapture", "--"]);
    command
}

fn private() -> PrivateRepository {
    let id = ObjectId::null(gix::hash::Kind::Sha1);
    PrivateRepository::create(id, id).unwrap()
}

fn isolated(private: &PrivateRepository) -> Workspace<'_> {
    Workspace { private, source_stores: &[], checkout: Checkout::Private }
}

/// Runs `child` in isolation, then drops the private repository and checks
/// that nothing of it is left.
fn run_and_drop(runner: &GitRunner) -> Result<CapturedOutput, GitRunError> {
    let private = private();
    let root = private.git_dir().parent().unwrap().to_path_buf();
    let result = runner.run(&isolated(&private), &["merge-tree", "--write-tree"]);
    drop(private);
    assert!(!root.exists(), "{} was left behind", root.display());
    result
}

#[test]
#[ignore = "stand-in for Git, started by the tests below"]
fn child_is_verbose() {
    std::io::stdout().write_all(&vec![b'o'; 1 << 20]).unwrap();
    std::io::stderr().write_all(&vec![b'e'; 1 << 20]).unwrap();
}

#[test]
#[ignore = "stand-in for Git, started by the tests below"]
fn child_hangs() {
    std::thread::sleep(Duration::from_secs(30));
}

#[test]
#[ignore = "stand-in for Git, started by the tests below"]
#[allow(clippy::zombie_processes)]
fn child_leaves_a_descendant() {
    let descendant = stand_in("child_hangs").spawn().unwrap();
    println!("descendant:{}", descendant.id());
}

#[test]
#[ignore = "stand-in for Git, started by the tests below"]
fn child_prints_its_environment() {
    for (name, value) in std::env::vars() {
        println!("env:{name}={value}");
    }
    println!("env:cwd={}", std::env::current_dir().unwrap().display());
}

/// Writes its working directory to the file named by `report=<path>`.
#[test]
#[ignore = "stand-in for Git, started by the tests of the comparison"]
fn child_reports_its_directory_and_hangs() {
    let report = std::env::args().find_map(|arg| arg.strip_prefix("report=").map(PathBuf::from)).unwrap();
    fs::write(report, std::env::current_dir().unwrap().to_str().unwrap()).unwrap();
    child_hangs();
}

#[cfg(unix)]
#[test]
#[ignore = "stand-in for Git, started by the tests below"]
fn child_is_signaled() {
    // SAFETY: ends this stand-in process.
    unsafe { libc::raise(libc::SIGKILL) };
}

#[test]
fn both_streams_of_a_verbose_child_are_returned() {
    let (output, work) = measure(|| run_and_drop(&runner(|| Ok(stand_in("child_is_verbose")))));
    let output = output.unwrap();
    assert!(output.status.success());
    let count = |bytes: &[u8], wanted| bytes.iter().filter(|byte| **byte == wanted).count();
    assert!(count(&output.stdout, b'o') >= 1 << 20 && count(&output.stderr, b'e') >= 1 << 20);
    assert_eq!(started(), ["merge-tree --write-tree"]);
    assert_eq!(work.get(counters::PROC_SPAWNS), 1);
}

#[test]
fn a_child_past_its_deadline_is_stopped_and_counted() {
    let short = GitRunner { deadline: Duration::from_millis(200), ..runner(|| Ok(stand_in("child_hangs"))) };
    let (result, work) = measure(|| run_and_drop(&short));
    let error = result.unwrap_err();
    assert!(matches!(error, GitRunError::Timeout(_)) && !error.is_missing(), "{error}");
    assert_eq!(started().len(), 1);
    assert_eq!((work.get(counters::PROC_SPAWNS), work.get(counters::PROC_TIMEOUTS)), (1, 1));
}

/// The descendant holds both pipes and, on Windows, its working directory in
/// the private repository, so finishing and deleting both need it gone.
#[test]
fn a_lingering_descendant_is_stopped_before_the_storage_is_dropped() {
    let output = run_and_drop(&runner(|| Ok(stand_in("child_leaves_a_descendant")))).unwrap();
    assert!(output.status.success());
    let stdout = output.stdout_lossy();
    let pid = stdout.lines().find_map(|line| line.split_once("descendant:")).expect("the descendant's PID").1;
    #[cfg(unix)]
    {
        let pid: libc::pid_t = pid.trim().parse().unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        // SAFETY: signal 0 only asks whether the process exists. It does until
        // init has reaped it.
        while unsafe { libc::kill(pid, 0) } == 0 {
            assert!(std::time::Instant::now() < deadline, "descendant {pid} is still running");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    #[cfg(not(unix))]
    let _ = pid;
}

/// A signal is an exit status without a code, for the caller to classify.
#[cfg(unix)]
#[test]
fn a_signaled_child_has_no_exit_code() {
    let output = run_and_drop(&runner(|| Ok(stand_in("child_is_signaled")))).unwrap();
    assert_eq!(output.status.code(), None);
    assert_eq!(started().len(), 1);
}

#[test]
fn only_a_failed_lookup_means_git_is_missing() {
    let absent = std::env::temp_dir().join("sniff-no-such-git");
    let denied = ResolveError::Denied { path: absent.clone(), reason: "denied".into() };
    let cases = [
        (runner(|| Err(ResolveError::Missing)), true),
        (runner(move || Err(denied.clone())), false),
        // Chosen and then gone: a start that failed, not an absent Git.
        (runner(move || Ok(Command::new(&absent))), false),
    ];
    for (runner, missing) in cases {
        let (result, work) = measure(|| run_and_drop(&runner));
        let error = result.unwrap_err();
        assert_eq!(error.is_missing(), missing, "{error}");
        assert_eq!((started().len(), work.get(counters::PROC_SPAWNS)), (0, 0), "{error}");
    }
}

/// What the child saw, with `inherited` in place of the caller's environment.
fn environment(inherited: &'static [(&'static str, &'static str)], workspace: &Workspace<'_>) -> BTreeMap<String, String> {
    let runner = runner(move || {
        let mut command = stand_in("child_prints_its_environment");
        command.envs(inherited.iter().copied());
        Ok(command)
    });
    let output = runner.run(workspace, &["version"]).unwrap();
    let stdout = output.stdout_lossy().into_owned();
    let entries = stdout.lines().filter_map(|line| line.split_once("env:")?.1.split_once('='));
    entries.map(|(name, value)| (name.to_string(), value.to_string())).collect()
}

const HOSTILE: &[(&str, &str)] = &[
    ("GIT_DIR", "hostile"),
    ("GIT_INDEX_FILE", "hostile"),
    ("GIT_COMMON_DIR", "hostile"),
    ("GIT_OBJECT_DIRECTORY", "hostile"),
    ("GIT_GRAFT_FILE", "hostile"),
    ("GIT_REFERENCE_BACKEND", "hostile"),
    ("GIT_REPLACE_REF_BASE", "hostile"),
    ("GIT_SHALLOW_FILE", "hostile"),
];

/// Everything a caller can only have set for its own purposes.
const PERSONAL: &[(&str, &str)] = &[
    ("GIT_CONFIG_PARAMETERS", "'merge.x.driver=personal'"),
    ("GIT_EXTERNAL_DIFF", "personal"),
    ("GIT_TRACE", "0"),
    ("GIT_ATTR_SOURCE", "personal"),
    ("LD_PRELOAD_X", "personal"),
];

#[test]
fn an_isolated_child_inherits_nothing() {
    const ALLOWED: [&str; 31] = [
        "GCM_INTERACTIVE", "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_ASKPASS", "GIT_ATTR_NOSYSTEM",
        "GIT_CONFIG_COUNT", "GIT_CONFIG_GLOBAL", "GIT_CONFIG_KEY_0", "GIT_CONFIG_KEY_1",
        "GIT_CONFIG_NOSYSTEM", "GIT_CONFIG_SYSTEM", "GIT_CONFIG_VALUE_0", "GIT_CONFIG_VALUE_1",
        "GIT_DIR", "GIT_INDEX_FILE", "GIT_NO_LAZY_FETCH", "GIT_OBJECT_DIRECTORY", "GIT_OPTIONAL_LOCKS",
        "GIT_TERMINAL_PROMPT", "GIT_WORK_TREE", "HOME", "LC_ALL", "TEMP", "TMP", "TMPDIR", "USERPROFILE",
        "XDG_CONFIG_HOME", "DEVELOPER_DIR", "SystemRoot", "SYSTEMROOT", "cwd",
        // Added to every process by macOS.
        "__CF_USER_TEXT_ENCODING",
    ];
    let private = private();
    for inherited in [HOSTILE, PERSONAL] {
        let seen = environment(inherited, &isolated(&private));
        let unexpected: Vec<_> = seen.keys().filter(|name| !ALLOWED.contains(&name.as_str())).collect();
        assert!(unexpected.is_empty(), "{unexpected:?}");
        assert!(!seen.values().any(|value| value.contains("hostile") || value.contains("personal")), "{seen:?}");
        assert_eq!(seen["GIT_DIR"], private.git_dir().to_string_lossy());
        assert_eq!(seen["GIT_OBJECT_DIRECTORY"], private.objects().to_string_lossy());
        assert_eq!((seen["GIT_NO_LAZY_FETCH"].as_str(), seen["GIT_TERMINAL_PROMPT"].as_str()), ("1", "0"));
    }
}

#[test]
fn a_live_child_keeps_the_callers_settings_but_no_repository_redirect() {
    let (private, checkout) = (private(), tempfile::tempdir().unwrap());
    let live = |work_tree| Workspace {
        checkout: Checkout::Live { git_dir: checkout.path(), work_tree, index: None },
        ..isolated(&private)
    };
    let seen = environment(PERSONAL, &live(Some(checkout.path())));
    for (name, value) in PERSONAL {
        assert_eq!(seen[*name], *value);
    }

    let seen = environment(HOSTILE, &live(Some(checkout.path())));
    assert!(!seen.values().any(|value| value == "hostile"), "{seen:?}");
    let source = checkout.path().to_string_lossy();
    assert_eq!((&*seen["GIT_DIR"], &*seen["GIT_WORK_TREE"]), (&*source, &*source));
    assert_eq!(seen["GIT_OBJECT_DIRECTORY"], private.objects().to_string_lossy());
    assert!(!seen.contains_key("GIT_COMMON_DIR") && !seen.contains_key("GIT_INDEX_FILE"));
    assert_eq!(seen["GIT_SHALLOW_FILE"], private.shallow_file().to_string_lossy());
    assert_eq!(seen["GIT_GRAFT_FILE"], private.graft_file().to_string_lossy());
    assert_eq!((seen["GIT_NO_LAZY_FETCH"].as_str(), seen["GIT_TERMINAL_PROMPT"].as_str()), ("1", "0"));

    let index = checkout.path().join("index");
    let git_dir = private.git_dir();
    let stand_in = Checkout::Live { git_dir: &git_dir, work_tree: None, index: Some(&index) };
    let seen = environment(PERSONAL, &Workspace { checkout: stand_in, ..isolated(&private) });
    assert_eq!((&*seen["GIT_INDEX_FILE"], &*seen["GIT_CONFIG_NOSYSTEM"]), (&*index.to_string_lossy(), "1"));
    assert_eq!(seen["GIT_CONFIG_GLOBAL"], private.empty_file().to_string_lossy());
    assert_eq!(seen["GIT_CONFIG_PARAMETERS"], "'merge.x.driver=personal'");

    let bare = environment(HOSTILE, &live(None));
    assert!(!bare.contains_key("GIT_WORK_TREE"), "{bare:?}");
}

/// A repository whose branches `ours` and `theirs` edit the same line of
/// `a file.txt`, in a directory whose name needs quoting in Git's store list.
struct Source {
    _top: tempfile::TempDir,
    root: PathBuf,
    ours: ObjectId,
    theirs: ObjectId,
}

impl Source {
    fn new() -> Self {
        // Each of these separates or quotes list elements on some OS.
        const NAME: &str = if cfg!(windows) { "so;ur ce" } else { "so:u\"r\\ce" };
        let top = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(top.path()).unwrap().join(NAME);
        fs::create_dir(&root).unwrap();
        fixture_git(&root, &["init", "--quiet", "--template=", "."], "");
        let commit = |mark: u8, branch: &str, from: &str, text: &str| {
            format!(
                "commit refs/heads/{branch}\nmark :{mark}\ncommitter T <t@example.com> 1700000000 +0000\n\
                 data 1\nc\n{from}M 100644 inline a file.txt\ndata {}\n{text}\n",
                text.len()
            )
        };
        let history = commit(1, "base", "", "one\n")
            + &commit(2, "ours", "from :1\n", "two\n")
            + &commit(3, "theirs", "from :1\n", "three\n");
        fixture_git(&root, &["fast-import", "--quiet"], &history);
        let ids = fixture_git(&root, &["rev-parse", "refs/heads/ours", "refs/heads/theirs"], "");
        let mut ids = ids.lines().map(|id| ObjectId::from_hex(id.as_bytes()).unwrap());
        Self { ours: ids.next().unwrap(), theirs: ids.next().unwrap(), _top: top, root }
    }

    fn stores(&self) -> Vec<PathBuf> {
        object_stores::resolve(&self.root.join(".git").join("objects")).unwrap()
    }

    /// Every object file with its bytes.
    fn object_files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let files = walkdir::WalkDir::new(&self.stores()[0]).into_iter().map(Result::unwrap);
        files.filter(|entry| entry.file_type().is_file()).map(|entry| (entry.path().into(), fs::read(entry.path()).unwrap())).collect()
    }
}

fn real_git() -> GitRunner {
    GitRunner::outside(Vec::new()).with_observer(record)
}

/// The same conflicting merge in both kinds of checkout: the source's driver
/// runs only in the live one, and neither writes an object into the source.
#[test]
fn a_real_merge_writes_only_to_private_storage_and_runs_drivers_only_when_live() {
    let source = Source::new();
    let marker = source.root.join("driver-ran");
    let shell_path = marker.to_string_lossy().replace('\\', if cfg!(windows) { "/" } else { "\\" });
    let git_dir = source.root.join(".git");
    fixture_git(&source.root, &["config", "merge.marker.driver", &format!("echo merged > %A; echo > '{shell_path}'; exit 1")], "");
    fs::create_dir_all(git_dir.join("info")).unwrap();
    fs::write(git_dir.join("info").join("attributes"), "* merge=marker\n").unwrap();
    let (stores, before) = (source.stores(), source.object_files());

    for live in [false, true] {
        let private = PrivateRepository::create(source.ours, source.theirs).unwrap();
        let checkout = if live {
            Checkout::Live { git_dir: &git_dir, work_tree: Some(&source.root), index: None }
        } else {
            Checkout::Private
        };
        let workspace = Workspace { private: &private, source_stores: &stores, checkout };
        // Only the private repository has the names of the captured commits.
        let (ours, theirs) = (source.ours.to_string(), source.theirs.to_string());
        let tips = if live { [&*ours, &*theirs] } else { ["HEAD", "MERGE_HEAD"] };
        let args = ["merge-tree", "--write-tree", "--name-only", "--no-messages", "-z", tips[0], tips[1]];
        let output = real_git().run(&workspace, &args).unwrap();

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "live={live}: {stderr}");
        let fields: Vec<_> = output.stdout.split(|byte| *byte == 0).collect();
        assert_eq!((fields[0].len(), &fields[1..]), (40, &[&b"a file.txt"[..], b""][..]), "live={live}");
        assert_eq!(marker.exists(), live, "live={live}: {stderr}");
        let written = walkdir::WalkDir::new(private.objects()).into_iter().flatten();
        assert!(written.filter(|entry| entry.file_type().is_file()).count() > 0, "live={live}");
        assert_eq!(started(), [args.join(" ")]);
    }
    assert!(before == source.object_files(), "the source's object files changed");
}

/// Nothing but the runner's own two settings reaches an isolated Git.
#[test]
fn an_isolated_git_reads_no_outside_configuration() {
    let private = private();
    let output = real_git().run(&isolated(&private), &["config", "--list", "--name-only"]).unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let stdout = output.stdout_lossy();
    assert_eq!(stdout.lines().collect::<Vec<_>>(), ["core.hookspath", "core.attributesfile"]);
}

/// A context's Git starts are observed, its clones share the chosen program,
/// and everything the repository controls is off limits for choosing it.
#[test]
fn a_context_runs_git_through_its_own_runner() {
    use super::super::{MergePolicy, test_support::capture_at};

    let source = Source::new();
    let git_dir = source.root.join(".git");
    let context = capture_at(&source.root, MergePolicy::CommittedOnly).unwrap().with_spawn_observer(record);
    assert_eq!(context.snapshot.repository_roots(), [git_dir.clone(), git_dir, source.root.clone()]);
    let copy = context.clone();
    let private = PrivateRepository::create(source.ours, source.theirs).unwrap();
    let workspace = Workspace { source_stores: &context.snapshot.object_stores, ..isolated(&private) };
    let output = context.runner.run(&workspace, &["cat-file", "-t", "HEAD"]).unwrap();
    assert_eq!(output.stdout_lossy().trim(), "commit");
    assert_eq!(started(), ["cat-file -t HEAD"]);
    let Program::Resolve { resolved, .. } = &copy.runner.program else { unreachable!() };
    assert!(resolved.get().is_some_and(Result::is_ok), "the clone looks Git up again");
}

/// A stand-in cannot print a version alone, so it is never an accepted one.
#[test]
fn a_git_of_unknown_version_may_not_run_in_a_partial_clone() {
    let private = private();
    let unknown = runner(|| Ok(stand_in("child_is_verbose")));
    for runner in [&unknown, &unknown.clone()] {
        let error = runner.require_no_lazy_fetch(&private).unwrap_err();
        assert!(matches!(error, GitRunError::LazyFetch(_)) && !error.is_missing(), "{error}");
    }
    assert_eq!(started(), ["version"], "asked once for a runner and its clones");

    // Without Git there is nothing that could fetch.
    runner(|| Err(ResolveError::Missing)).require_no_lazy_fetch(&private).unwrap();
}
