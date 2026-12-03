//! Default-model lookup contracts.
//!
//! Plan tests check every platform's candidate order from any host, since
//! planning reads no file. File tests use a private home and rebase the
//! machine-wide `/etc` and `/Library` paths onto their own directory
//! ([`with_machine_root`]), so no host configuration can answer.

use std::path::{Path, PathBuf};

use serde_json::Value;
use tempfile::TempDir;

use crate::invocation_context::DocumentEnvironment;
use crate::provider::{OutputFormat, PROVIDERS_DISPLAY_ORDER, Provider, provider_info};

use super::plan::{MACHINE_ROOT, plan};
use super::*;

const PLATFORMS: [ConfigPlatform; 3] = [ConfigPlatform::Linux, ConfigPlatform::MacOs, ConfigPlatform::Windows];

fn env(pairs: &[(&str, &str)]) -> DocumentEnvironment {
    pairs.iter().map(|(name, value)| (*name, *value)).collect()
}

/// A path with every separator written `/`, so one expectation holds on
/// every host.
fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn source_text(source: &DefaultModelSource) -> String {
    match source {
        DefaultModelSource::File(path) => slashed(path),
        DefaultModelSource::Env(name) => format!("${name}"),
    }
}

/// The planned candidates, in order, and the variables reported unusable.
fn planned(provider: Provider, ctx: &DefaultModelContext<'_>) -> (Vec<String>, Vec<String>) {
    let planned = plan(provider_info(provider).behavior.default_model_spec(), ctx);
    let candidates = planned.candidates.iter().map(|candidate| source_text(&candidate.source)).collect();
    let issues = planned.issues.iter().map(|(source, _, _)| source_text(source)).collect();
    (candidates, issues)
}

fn unix_ctx<'a>(env: &'a DocumentEnvironment, home: &'a Path) -> DefaultModelContext<'a> {
    DefaultModelContext {
        home: Some(home),
        env,
        cwd: Some(Path::new("/r/a")),
        repo_root: Some(Path::new("/r")),
        platform: ConfigPlatform::Linux,
        include_project_config: true,
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

/// `names` in each of `dirs`, nearest directory first.
fn in_dirs(dirs: &[&str], names: &[&str]) -> Vec<String> {
    dirs.iter().flat_map(|dir| names.iter().map(move |name| format!("{dir}/{name}"))).collect()
}

// -- the audited order -------------------------------------------------------

#[test]
fn every_provider_plans_its_audited_linux_order() {
    let none = env(&[]);
    let ctx = unix_ctx(&none, Path::new("/h"));
    let kilo_names = ["kilo.jsonc", "kilo.json", "opencode.jsonc", "opencode.json"];
    let opencode_project: Vec<String> = ["/r/a", "/r"]
        .into_iter()
        .flat_map(|dir| {
            let nested = format!("{dir}/.opencode");
            in_dirs(&[dir, &nested], &["opencode.jsonc", "opencode.json"])
        })
        .collect();
    let kilo_project: Vec<String> = ["/r/a", "/r"]
        .into_iter()
        .flat_map(|dir| {
            let (kilo, kilocode) = (format!("{dir}/.kilo"), format!("{dir}/.kilocode"));
            in_dirs(&[dir, &kilo, &kilocode], &kilo_names)
        })
        .collect();
    let expected: [(Provider, Vec<String>); 10] = [
        (
            Provider::Claude,
            strings(&[
                "/etc/claude-code/managed-settings.json",
                "/r/.claude/settings.local.json",
                "/r/.claude/settings.json",
                "/h/.claude/settings.json",
            ]),
        ),
        (
            Provider::Codex,
            strings(&[
                "/r/a/.codex/config.toml",
                "/r/.codex/config.toml",
                "/h/.codex/config.toml",
                "/etc/codex/config.toml",
            ]),
        ),
        (
            Provider::Gemini,
            strings(&[
                "/etc/gemini-cli/settings.json",
                "/r/.gemini/settings.json",
                "/h/.gemini/settings.json",
                "/etc/gemini-cli/system-defaults.json",
            ]),
        ),
        (Provider::Goose, strings(&["/h/.config/goose/config.yaml", "/etc/goose/config.yaml"])),
        (
            Provider::KimiCode,
            strings(&["/h/.kimi-code/config.toml", "/h/.kimi/config.toml", "/h/.kimi/config.json"]),
        ),
        (
            Provider::OpenCode,
            [
                in_dirs(&["/etc/opencode"], &["opencode.jsonc", "opencode.json"]),
                opencode_project,
                in_dirs(&["/h/.config/opencode"], &["opencode.jsonc", "opencode.json", "config.json"]),
            ]
            .concat(),
        ),
        (
            Provider::QwenCode,
            strings(&[
                "/etc/qwen-code/settings.json",
                "/r/.qwen/settings.json",
                "/h/.qwen/settings.json",
                "/etc/qwen-code/system-defaults.json",
            ]),
        ),
        (
            Provider::Kilo,
            [
                in_dirs(&["/etc/kilo"], &kilo_names),
                kilo_project,
                in_dirs(
                    &["/h/.config/kilo"],
                    &["opencode.jsonc", "opencode.json", "kilo.jsonc", "kilo.json", "config.json"],
                ),
            ]
            .concat(),
        ),
        (Provider::Pi, strings(&["/r/.pi/settings.json", "/h/.pi/agent/settings.json"])),
        (Provider::Antigravity, strings(&["/h/.gemini/antigravity-cli/settings.json"])),
    ];
    assert_eq!(expected.len(), PROVIDERS_DISPLAY_ORDER.len());
    for (provider, paths) in expected {
        assert_eq!(planned(provider, &ctx), (paths, Vec::new()), "{provider:?}");
    }
}

/// A provider, the variables set for it, and the paths it then plans.
type RedirectCase<'a> = (Provider, &'a [(&'a str, &'a str)], &'a [&'a str]);

#[test]
fn location_variables_redirect_their_layer_only() {
    let home = Path::new("/h");
    let cases: [RedirectCase<'_>; 9] = [
        (
            Provider::Claude,
            &[("CLAUDE_CONFIG_DIR", "/x/claude")],
            &[
                "/etc/claude-code/managed-settings.json",
                "/r/.claude/settings.local.json",
                "/r/.claude/settings.json",
                "/x/claude/settings.json",
            ],
        ),
        (
            Provider::Codex,
            &[("CODEX_HOME", "/x/codex")],
            &["/r/a/.codex/config.toml", "/r/.codex/config.toml", "/x/codex/config.toml", "/etc/codex/config.toml"],
        ),
        (
            Provider::Gemini,
            &[
                ("GEMINI_CLI_SYSTEM_SETTINGS_PATH", "/x/system.json"),
                ("GEMINI_CLI_HOME", "/x/gh"),
                ("GEMINI_CLI_SYSTEM_DEFAULTS_PATH", "/x/defaults.json"),
            ],
            &["/x/system.json", "/r/.gemini/settings.json", "/x/gh/.gemini/settings.json", "/x/defaults.json"],
        ),
        (
            Provider::QwenCode,
            &[("QWEN_HOME", "/x/qwen")],
            &[
                "/etc/qwen-code/settings.json",
                "/r/.qwen/settings.json",
                "/x/qwen/settings.json",
                "/etc/qwen-code/system-defaults.json",
            ],
        ),
        (
            Provider::Goose,
            &[("XDG_CONFIG_HOME", "/x/xdg"), ("GOOSE_ADDITIONAL_CONFIG_FILES", "/x/a.yaml:/x/b.yaml")],
            // The later additional file overrides the earlier one.
            &["/x/xdg/goose/config.yaml", "/x/b.yaml", "/x/a.yaml", "/etc/goose/config.yaml"],
        ),
        (
            Provider::KimiCode,
            &[("KIMI_SHARE_DIR", "/x/share")],
            &["/h/.kimi-code/config.toml", "/x/share/config.toml", "/x/share/config.json"],
        ),
        (
            Provider::OpenCode,
            &[
                ("OPENCODE_CONFIG_CONTENT", "{}"),
                ("OPENCODE_CONFIG_DIR", "/x/od"),
                ("OPENCODE_CONFIG", "/x/custom.jsonc"),
                ("XDG_CONFIG_HOME", "/x/xdg"),
            ],
            &[
                "/etc/opencode/opencode.jsonc",
                "/etc/opencode/opencode.json",
                "$OPENCODE_CONFIG_CONTENT",
                "/x/od/opencode.jsonc",
                "/x/od/opencode.json",
                "/r/a/opencode.jsonc",
                "/r/a/opencode.json",
                "/r/a/.opencode/opencode.jsonc",
                "/r/a/.opencode/opencode.json",
                "/r/opencode.jsonc",
                "/r/opencode.json",
                "/r/.opencode/opencode.jsonc",
                "/r/.opencode/opencode.json",
                "/x/custom.jsonc",
                "/x/xdg/opencode/opencode.jsonc",
                "/x/xdg/opencode/opencode.json",
                "/x/xdg/opencode/config.json",
            ],
        ),
        (
            Provider::Pi,
            &[("PI_CODING_AGENT_DIR", "/x/pi")],
            &["/r/.pi/settings.json", "/x/pi/settings.json"],
        ),
        (
            Provider::Kilo,
            &[
                ("KILO_CONFIG_CONTENT", "{}"),
                ("KILO_CONFIG_DIR", "/x/kd"),
                ("KILO_DISABLE_PROJECT_CONFIG", "1"),
                ("KILO_CONFIG", "/x/kilo.json"),
            ],
            &[
                "/etc/kilo/kilo.jsonc",
                "/etc/kilo/kilo.json",
                "/etc/kilo/opencode.jsonc",
                "/etc/kilo/opencode.json",
                "$KILO_CONFIG_CONTENT",
                "/x/kd/opencode.jsonc",
                "/x/kd/opencode.json",
                "/x/kd/kilo.jsonc",
                "/x/kd/kilo.json",
                "/x/kilo.json",
                "/h/.config/kilo/opencode.jsonc",
                "/h/.config/kilo/opencode.json",
                "/h/.config/kilo/kilo.jsonc",
                "/h/.config/kilo/kilo.json",
                "/h/.config/kilo/config.json",
            ],
        ),
    ];
    for (provider, vars, expected) in cases {
        let vars = env(vars);
        let (candidates, issues) = planned(provider, &unix_ctx(&vars, home));
        assert_eq!(candidates, strings(expected), "{provider:?}");
        assert!(issues.is_empty(), "{provider:?}: {issues:?}");
    }
}

#[test]
fn a_spelled_out_false_keeps_kilo_project_config() {
    let vars = env(&[("KILO_DISABLE_PROJECT_CONFIG", "false")]);
    let (candidates, _) = planned(Provider::Kilo, &unix_ctx(&vars, Path::new("/h")));
    assert!(candidates.contains(&"/r/a/kilo.jsonc".to_string()), "{candidates:?}");
}

/// A usable exclusive root ends the search; an unusable value is reported
/// and the provider's ordinary layout is searched instead.
#[test]
fn an_exclusive_root_ends_the_search() {
    let home = Path::new("/h");
    let root = env(&[("GOOSE_PATH_ROOT", "/x/goose"), ("XDG_CONFIG_HOME", "/x/xdg")]);
    assert_eq!(
        planned(Provider::Goose, &unix_ctx(&root, home)),
        (strings(&["/x/goose/config/config.yaml"]), Vec::new())
    );
    let relative = env(&[("GOOSE_PATH_ROOT", "goose")]);
    assert_eq!(
        planned(Provider::Goose, &unix_ctx(&relative, home)),
        (
            strings(&["/h/.config/goose/config.yaml", "/etc/goose/config.yaml"]),
            strings(&["$GOOSE_PATH_ROOT"])
        )
    );

    let kimi = env(&[("KIMI_CODE_HOME", "/x/kimi"), ("KIMI_SHARE_DIR", "/x/share")]);
    assert_eq!(planned(Provider::KimiCode, &unix_ctx(&kimi, home)), (strings(&["/x/kimi/config.toml"]), Vec::new()));
    // Set but unusable: still Kimi Code 2.x, so the 1.x layout is not read.
    let kimi = env(&[("KIMI_CODE_HOME", "kimi"), ("KIMI_SHARE_DIR", "/x/share")]);
    assert_eq!(
        planned(Provider::KimiCode, &unix_ctx(&kimi, home)),
        (strings(&["/h/.kimi-code/config.toml"]), strings(&["$KIMI_CODE_HOME"]))
    );
}

/// Invalid path variables never become candidates.
#[test]
fn a_relative_path_variable_is_reported_and_never_read() {
    let home = Path::new("/h");
    let relative = env(&[("CODEX_HOME", "codex"), ("GOOSE_ADDITIONAL_CONFIG_FILES", "/x/a.yaml:rel.yaml")]);
    assert_eq!(
        planned(Provider::Codex, &unix_ctx(&relative, home)),
        (
            strings(&["/r/a/.codex/config.toml", "/r/.codex/config.toml", "/h/.codex/config.toml", "/etc/codex/config.toml"]),
            strings(&["$CODEX_HOME"])
        )
    );
    assert_eq!(
        planned(Provider::Goose, &unix_ctx(&relative, home)),
        (
            strings(&["/h/.config/goose/config.yaml", "/x/a.yaml", "/etc/goose/config.yaml"]),
            strings(&["$GOOSE_ADDITIONAL_CONFIG_FILES"])
        )
    );
}

#[test]
fn a_blank_path_override_is_located_and_keeps_ordinary_fallbacks() {
    let fixture = Fixture::new();
    let codex = fixture.write("home/.codex/config.toml", "model = 'fallback' # legal trailing comment\n");
    let unset = fixture.lookup(Provider::Codex, &env(&[]));
    assert_eq!(found(&unset), ("fallback", codex.clone()));
    assert!(unset.unreadable.is_empty());

    for invalid in ["  ", "", "relative"] {
        let lookup = fixture.lookup(Provider::Codex, &env(&[("CODEX_HOME", invalid)]));
        assert_eq!(found(&lookup), ("fallback", codex.clone()));
        assert_eq!(lookup.unreadable.len(), 1);
        assert_eq!(lookup.unreadable[0].source, DefaultModelSource::Env("CODEX_HOME"));
        assert_eq!(lookup.unreadable[0].kind, UnreadableConfigKind::InvalidPath);
    }
}

#[test]
fn a_blank_kimi_code_home_does_not_consult_legacy_config() {
    let fixture = Fixture::new();
    let legacy = fixture.write("home/.kimi/config.json", r#"{"default_model": "legacy"}"#);
    assert_eq!(found(&fixture.lookup(Provider::KimiCode, &env(&[]))), ("legacy", legacy));

    let blank = env(&[("KIMI_CODE_HOME", "  ")]);
    assert!(matches!(fixture.lookup(Provider::KimiCode, &blank).outcome,
        DefaultModelOutcome::Unreadable { source: DefaultModelSource::Env("KIMI_CODE_HOME"), kind: UnreadableConfigKind::InvalidPath, .. }));

    let current = fixture.write("home/.kimi-code/config.toml", "default_model = 'current'\n");
    let lookup = fixture.lookup(Provider::KimiCode, &blank);
    assert_eq!(found(&lookup), ("current", current));
    assert_eq!(lookup.unreadable.len(), 1);
    assert_eq!(lookup.unreadable[0].source, DefaultModelSource::Env("KIMI_CODE_HOME"));
}

#[test]
fn goose_skips_empty_and_relative_config_list_entries_and_reads_last_first() {
    let fixture = Fixture::new();
    let first = fixture.write("first.yaml", "GOOSE_MODEL: first\n");
    let last = fixture.write("last.yaml", "GOOSE_MODEL: last\n");
    let sep = ConfigPlatform::current().list_separator();
    let list = format!("{sep}{}{sep}relative.yaml{sep} {sep}{}{sep}", first.display(), last.display());
    let vars = env(&[("GOOSE_ADDITIONAL_CONFIG_FILES", &list)]);
    let lookup = fixture.lookup(Provider::Goose, &vars);
    assert_eq!(found(&lookup), ("last", last));
    assert_eq!(lookup.unreadable.len(), 1);
    assert_eq!(lookup.unreadable[0].source, DefaultModelSource::Env("GOOSE_ADDITIONAL_CONFIG_FILES"));
    assert_eq!(lookup.unreadable[0].kind, UnreadableConfigKind::InvalidPath);
    fixture.write("last.yaml", "GOOSE_MODEL:\n");
    assert_eq!(found(&fixture.lookup(Provider::Goose, &vars)), ("first", first));

    let padded = format!("{list}{}", " ".repeat(MAX_CONFIG_FILE_BYTES as usize));
    let lookup = fixture.lookup(Provider::Goose, &env(&[("GOOSE_ADDITIONAL_CONFIG_FILES", &padded)]));
    assert_eq!(lookup.unreadable.len(), 1);
    assert!(matches!(lookup.outcome,
        DefaultModelOutcome::Unreadable { source: DefaultModelSource::Env("GOOSE_ADDITIONAL_CONFIG_FILES"), kind: UnreadableConfigKind::TooLarge, .. }));
}

#[test]
fn windows_paths_and_variables_follow_windows_rules() {
    // Windows keeps the casing a variable was created with.
    let vars = env(&[
        ("ProgramData", r"C:\ProgramData"),
        ("AppData", r"C:\Users\me\AppData\Roaming"),
        ("GOOSE_ADDITIONAL_CONFIG_FILES", r"C:\extra\a.yaml;D:/extra/b.yaml;relative.yaml"),
        ("CODEX_HOME", "/unix/style"),
    ]);
    let ctx = DefaultModelContext {
        home: Some(Path::new(r"C:\Users\me")),
        env: &vars,
        cwd: None,
        repo_root: None,
        platform: ConfigPlatform::Windows,
        include_project_config: true,
    };
    assert_eq!(
        planned(Provider::Claude, &ctx).0,
        strings(&["C:/ProgramData/ClaudeCode/managed-settings.json", "C:/Users/me/.claude/settings.json"])
    );
    assert_eq!(
        planned(Provider::Goose, &ctx),
        (
            strings(&[
                "C:/Users/me/.config/goose/config.yaml",
                "C:/Users/me/AppData/Roaming/Block/goose/config/config.yaml",
                "D:/extra/b.yaml",
                "C:/extra/a.yaml",
                "C:/ProgramData/goose/config.yaml",
                "C:/ProgramData/Block/goose/config/config.yaml",
            ]),
            strings(&["$GOOSE_ADDITIONAL_CONFIG_FILES"])
        )
    );
    // No machine-wide Codex file on Windows; a Unix-rooted value is not
    // absolute there.
    assert_eq!(
        planned(Provider::Codex, &ctx),
        (strings(&["C:/Users/me/.codex/config.toml"]), strings(&["$CODEX_HOME"]))
    );
    // Without `ProgramData` there is no machine-wide directory, never a
    // guessed `C:\ProgramData`.
    let bare = env(&[]);
    let ctx = DefaultModelContext { env: &bare, ..ctx };
    assert_eq!(planned(Provider::Claude, &ctx).0, strings(&["C:/Users/me/.claude/settings.json"]));
}

#[test]
fn macos_reads_application_support_and_the_goose_legacy_folder() {
    let vars = env(&[]);
    let ctx = DefaultModelContext { platform: ConfigPlatform::MacOs, ..unix_ctx(&vars, Path::new("/Users/me")) };
    assert_eq!(
        planned(Provider::Claude, &ctx).0[0],
        "/Library/Application Support/ClaudeCode/managed-settings.json"
    );
    assert_eq!(
        planned(Provider::Goose, &ctx).0,
        strings(&[
            "/Users/me/.config/goose/config.yaml",
            "/Users/me/Library/Application Support/Block/goose/config/config.yaml",
            "/etc/goose/config.yaml",
        ])
    );
}

#[test]
fn platform_absoluteness_is_judged_on_the_text() {
    use ConfigPlatform::{Linux, MacOs, Windows};
    for (raw, unix, windows) in [
        ("/etc/x", true, false),
        (r"C:\Users", false, true),
        ("C:/Users", false, true),
        (r"\\server\share", false, true),
        ("//server/share", true, true),
        ("C:", false, false),
        (r"C:relative", false, false),
        ("relative/x", false, false),
        (r"\rooted-without-drive", false, false),
    ] {
        assert_eq!(Linux.is_absolute(raw), unix, "{raw}");
        assert_eq!(MacOs.is_absolute(raw), unix, "{raw}");
        assert_eq!(Windows.is_absolute(raw), windows, "{raw}");
    }
}

#[test]
fn windows_variable_names_ignore_ascii_case_exact_spelling_first() {
    let vars = env(&[("appdata", "lower"), ("AppData", "mixed")]);
    assert_eq!(vars.get_ignoring_ascii_case("APPDATA"), Some("mixed"), "lexically first spelling");
    let exact = env(&[("appdata", "lower"), ("APPDATA", "exact")]);
    assert_eq!(exact.get_ignoring_ascii_case("APPDATA"), Some("exact"));
    let ctx = |platform| DefaultModelContext { platform, ..unix_ctx(&vars, Path::new("/h")) };
    assert_eq!(ctx(ConfigPlatform::Windows).var("APPDATA"), Some("mixed"));
    assert_eq!(ctx(ConfigPlatform::Linux).var("APPDATA"), None, "Unix names are exact");
    assert_eq!(ctx(ConfigPlatform::MacOs).var("APPDATA"), None);
}

// -- project directories -----------------------------------------------------

#[test]
fn an_upward_search_stops_at_the_repository_root_or_32_directories() {
    let vars = env(&[]);
    let codex_dirs = |cwd: Option<&Path>, repo: Option<&Path>| {
        let ctx = DefaultModelContext { cwd, repo_root: repo, ..unix_ctx(&vars, Path::new("/h")) };
        let (candidates, _) = planned(Provider::Codex, &ctx);
        candidates.into_iter().filter(|path| path.ends_with("/.codex/config.toml") && !path.starts_with("/h")).count()
    };
    let deep: PathBuf = (0..40).fold(PathBuf::from("/r"), |path, level| path.join(format!("d{level}")));
    assert_eq!(codex_dirs(Some(&deep), Some(Path::new("/r"))), MAX_ANCESTOR_DEPTH);
    let shallow = Path::new("/r/a/b/c");
    assert_eq!(codex_dirs(Some(shallow), Some(Path::new("/r"))), 4, "/r/a/b/c, /r/a/b, /r/a, /r");
    assert_eq!(codex_dirs(Some(shallow), Some(Path::new("/elsewhere"))), 1, "an unrelated root: the cwd only");
    assert_eq!(codex_dirs(Some(shallow), None), 1, "an unknown root: the cwd only");
    assert_eq!(codex_dirs(None, Some(Path::new("/r"))), 1, "no cwd: the root only");
    assert_eq!(codex_dirs(None, None), 0);
    // A sibling whose name only begins like the root is not inside it.
    assert_eq!(codex_dirs(Some(Path::new("/repo-two/a")), Some(Path::new("/repo"))), 1);
}

#[test]
fn a_single_directory_project_prefers_the_repository_root_then_the_cwd() {
    let vars = env(&[]);
    let pi = |cwd: Option<&'static str>, repo: Option<&'static str>| {
        let ctx = DefaultModelContext { cwd: cwd.map(Path::new), repo_root: repo.map(Path::new), ..unix_ctx(&vars, Path::new("/h")) };
        planned(Provider::Pi, &ctx).0
    };
    assert_eq!(pi(Some("/r/a"), Some("/r"))[0], "/r/.pi/settings.json");
    assert_eq!(pi(Some("/r/a"), None)[0], "/r/a/.pi/settings.json");
    assert_eq!(pi(None, None), strings(&["/h/.pi/agent/settings.json"]));
}

#[test]
fn excluding_project_config_drops_every_project_candidate() {
    let vars = env(&[]);
    let ctx = unix_ctx(&vars, Path::new("/h")).with_project_config(false);
    for provider in PROVIDERS_DISPLAY_ORDER {
        let (candidates, _) = planned(provider, &ctx);
        assert!(candidates.iter().all(|path| !path.starts_with("/r")), "{provider:?}: {candidates:?}");
    }
}

#[test]
fn pi_structured_launches_ignore_project_settings() {
    assert!(!project_config_included(Provider::Pi, &["--mode", "json", "--no-approve"]));
    assert!(!project_config_included(Provider::Pi, &["-na"]), "the alias spelling");
    assert!(project_config_included(Provider::Pi, &["--mode", "json"]));
    assert!(!project_config_included_in_format(Provider::Pi, OutputFormat::Stream));
    assert!(project_config_included_in_format(Provider::Pi, OutputFormat::Text));
    for provider in PROVIDERS_DISPLAY_ORDER.into_iter().filter(|provider| *provider != Provider::Pi) {
        assert!(project_config_included(provider, &["--no-approve"]), "{provider:?}");
    }
}

/// The cache key holds the values of a spec's variables, so a plan that read
/// a variable missing from that list would serve one environment's answer to
/// another.
#[test]
fn every_variable_a_plan_reads_is_in_its_cache_key() {
    let absolute = |platform: ConfigPlatform| if platform == ConfigPlatform::Windows { r"C:\x" } else { "/x" };
    let names: Vec<&'static str> = PROVIDERS_DISPLAY_ORDER
        .iter()
        .flat_map(|provider| provider_info(*provider).behavior.default_model_spec().variables.iter().copied())
        .collect();
    for platform in PLATFORMS {
        for set in [true, false] {
            let vars: DocumentEnvironment = if set {
                names.iter().map(|name| (*name, absolute(platform))).collect()
            } else {
                DocumentEnvironment::default()
            };
            let ctx = DefaultModelContext { platform, ..unix_ctx(&vars, Path::new("/h")) };
            for provider in PROVIDERS_DISPLAY_ORDER {
                let spec = provider_info(provider).behavior.default_model_spec();
                let read = plan(spec, &ctx).read;
                for name in read {
                    assert!(spec.variables.contains(&name), "{provider:?} on {platform:?} reads {name}");
                }
            }
        }
    }
}

// -- reading files -----------------------------------------------------------

/// Run `f` with the machine-wide paths rebased onto `root`.
pub(super) fn with_machine_root<T>(root: &Path, f: impl FnOnce() -> T) -> T {
    MACHINE_ROOT.with(|cell| *cell.borrow_mut() = Some(root.to_path_buf()));
    let result = f();
    MACHINE_ROOT.with(|cell| *cell.borrow_mut() = None);
    result
}

/// A private home, machine root, and project tree.
struct Fixture {
    dir: TempDir,
}

impl Fixture {
    fn new() -> Self {
        let fixture = Self { dir: TempDir::new().expect("temp dir") };
        for dir in ["home", "machine", "repo/a/b/c"] {
            std::fs::create_dir_all(fixture.path(dir)).expect("fixture dir");
        }
        fixture
    }

    fn path(&self, relative: &str) -> PathBuf {
        relative.split('/').fold(self.dir.path().to_path_buf(), |path, part| path.join(part))
    }

    fn write(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.path(relative);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("parent dir");
        std::fs::write(&path, text).expect("write fixture");
        path
    }

    fn ctx<'a>(&'a self, home: &'a Path, env: &'a DocumentEnvironment, cwd: &'a Path, repo: &'a Path) -> DefaultModelContext<'a> {
        DefaultModelContext {
            home: Some(home),
            env,
            cwd: Some(cwd),
            repo_root: Some(repo),
            platform: ConfigPlatform::current(),
            include_project_config: true,
        }
    }

    /// Look up from the repository root.
    fn lookup(&self, provider: Provider, env: &DocumentEnvironment) -> DefaultModelLookup {
        self.lookup_from(provider, env, "repo", true)
    }

    fn lookup_from(&self, provider: Provider, env: &DocumentEnvironment, cwd: &str, project: bool) -> DefaultModelLookup {
        let (home, cwd, repo) = (self.path("home"), self.path(cwd), self.path("repo"));
        let ctx = self.ctx(&home, env, &cwd, &repo).with_project_config(project);
        with_machine_root(&self.path("machine"), || get_default_model(provider, &ctx))
    }
}

fn found(lookup: &DefaultModelLookup) -> (&str, PathBuf) {
    match &lookup.outcome {
        DefaultModelOutcome::Found { model, source: DefaultModelSource::File(path) } => (model, path.clone()),
        other => panic!("expected a model from a file, got {other:?}"),
    }
}

/// Every provider's user-level file, and the model it names.
fn user_file(provider: Provider) -> (&'static str, &'static str) {
    match provider {
        Provider::Claude => ("home/.claude/settings.json", r#"{"model": "opus"}"#),
        Provider::Codex => ("home/.codex/config.toml", "model = \"gpt-5\"\n"),
        Provider::Gemini => ("home/.gemini/settings.json", r#"{"model": {"name": "gemini-pro"}}"#),
        Provider::Goose => ("home/.config/goose/config.yaml", "GOOSE_PROVIDER: openai\nGOOSE_MODEL: gpt-4o\n"),
        Provider::KimiCode => ("home/.kimi-code/config.toml", "default_model = \"kimi-code/kimi-for-coding\"\n"),
        Provider::OpenCode => ("home/.config/opencode/opencode.jsonc", "{\n  // chosen\n  \"model\": \"zai/glm-5.2\",\n}\n"),
        Provider::QwenCode => ("home/.qwen/settings.json", r#"{"model": {"name": "qwen3-coder"}}"#),
        Provider::Kilo => ("home/.config/kilo/kilo.json", r#"{"model": "anthropic/claude-sonnet-4.6"}"#),
        Provider::Pi => ("home/.pi/agent/settings.json", r#"{"defaultProvider": "omlx", "defaultModel": "qwen"}"#),
        Provider::Antigravity => ("home/.gemini/antigravity-cli/settings.json", r#"{"model": "  Gemini 3.1 Pro (High) "}"#),
    }
}

const USER_MODELS: [(Provider, &str); 10] = [
    (Provider::Claude, "opus"),
    (Provider::Codex, "gpt-5"),
    (Provider::Gemini, "gemini-pro"),
    (Provider::Goose, "gpt-4o"),
    (Provider::KimiCode, "kimi-code/kimi-for-coding"),
    (Provider::OpenCode, "zai/glm-5.2"),
    (Provider::QwenCode, "qwen3-coder"),
    (Provider::Kilo, "anthropic/claude-sonnet-4.6"),
    // Pi's provider prefixes a bare model.
    (Provider::Pi, "omlx/qwen"),
    // Outer whitespace is trimmed; inner spaces and parentheses are kept.
    (Provider::Antigravity, "Gemini 3.1 Pro (High)"),
];

#[test]
fn every_provider_reads_its_user_default() {
    for (provider, model) in USER_MODELS {
        let fixture = Fixture::new();
        let (relative, text) = user_file(provider);
        let path = fixture.write(relative, text);
        let lookup = fixture.lookup(provider, &env(&[]));
        assert_eq!(found(&lookup), (model, path), "{provider:?}");
        assert!(lookup.unreadable.is_empty(), "{provider:?}: {:?}", lookup.unreadable);
    }
}

/// Each provider's model field is judged by the shared field rule: a value
/// that is not text is the file's error, and the lookup goes on. One invalid
/// shape per provider proves it is wired to that rule.
#[test]
fn every_provider_skips_a_model_that_is_not_text() {
    let broken: [(Provider, &str); 10] = [
        (Provider::Claude, r#"{"model": 7}"#),
        (Provider::Codex, "model = 7\n"),
        (Provider::Gemini, r#"{"model": {"name": 7}}"#),
        (Provider::Goose, "GOOSE_MODEL: [gpt-4o]\n"),
        (Provider::KimiCode, "default_model = true\n"),
        (Provider::OpenCode, "{ \"model\": 7, }"),
        (Provider::QwenCode, r#"{"model": {"name": false}}"#),
        (Provider::Kilo, r#"{"model": ["a"]}"#),
        (Provider::Pi, r#"{"defaultProvider": "omlx", "defaultModel": 7}"#),
        (Provider::Antigravity, r#"{"model": {}}"#),
    ];
    for (provider, text) in broken {
        let fixture = Fixture::new();
        let path = fixture.write(user_file(provider).0, text);
        let lookup = fixture.lookup(provider, &env(&[]));
        assert!(
            matches!(
                &lookup.outcome,
                DefaultModelOutcome::Unreadable { source: DefaultModelSource::File(at), kind: UnreadableConfigKind::InvalidType, .. }
                    if *at == path
            ),
            "{provider:?}: {:?}",
            lookup.outcome
        );
    }
}

#[test]
fn absent_null_and_blank_models_name_nothing() {
    for text in ["{}", r#"{"model": null}"#, r#"{"model": ""}"#, r#"{"model": "   "}"#, "null"] {
        let fixture = Fixture::new();
        fixture.write("home/.gemini/antigravity-cli/settings.json", text);
        let lookup = fixture.lookup(Provider::Antigravity, &env(&[]));
        assert_eq!(lookup.outcome, DefaultModelOutcome::NotConfigured, "{text}");
        assert!(lookup.unreadable.is_empty(), "{text}");
    }
    let fixture = Fixture::new();
    assert_eq!(fixture.lookup(Provider::Antigravity, &env(&[])).outcome, DefaultModelOutcome::NotConfigured);
}

#[test]
fn a_document_or_parent_of_the_wrong_type_is_the_files_error() {
    for (text, reason) in [
        (r#"["opus"]"#, "the document is not an object"),
        (r#"{"model": ["opus"]}"#, "`model` is not text"),
        (r#"{"model": {"name": "opus"}}"#, "`model` is not text"),
    ] {
        let fixture = Fixture::new();
        fixture.write("home/.gemini/antigravity-cli/settings.json", text);
        let lookup = fixture.lookup(Provider::Antigravity, &env(&[]));
        assert_eq!(lookup.unreadable[0].kind, UnreadableConfigKind::InvalidType, "{text}");
        assert_eq!(lookup.unreadable[0].reason, reason, "{text}");
    }
    let fixture = Fixture::new();
    fixture.write("home/.gemini/settings.json", r#"{"model": "gemini-pro"}"#);
    let lookup = fixture.lookup(Provider::Gemini, &env(&[]));
    assert_eq!(lookup.unreadable[0].reason, "`model` is not an object");
}

#[test]
fn a_higher_file_wins_and_a_broken_one_is_passed_over() {
    let fixture = Fixture::new();
    let local = fixture.write("repo/.claude/settings.local.json", r#"{"model": "haiku"}"#);
    fixture.write("repo/.claude/settings.json", r#"{"model": "sonnet"}"#);
    fixture.write("home/.claude/settings.json", r#"{"model": "opus"}"#);
    assert_eq!(found(&fixture.lookup(Provider::Claude, &env(&[]))), ("haiku", local.clone()));

    // The persisted environment override wins over `model` in one file.
    fixture.write("repo/.claude/settings.local.json", r#"{"model": "haiku", "env": {"ANTHROPIC_MODEL": "opus-4"}}"#);
    assert_eq!(found(&fixture.lookup(Provider::Claude, &env(&[]))).0, "opus-4");

    fixture.write("repo/.claude/settings.local.json", r#"{"model": "haiku", "env": {"ANTHROPIC_MODEL": 42}}"#);
    let lookup = fixture.lookup(Provider::Claude, &env(&[]));
    assert_eq!(found(&lookup).0, "sonnet");
    assert_eq!(lookup.unreadable[0].source, DefaultModelSource::File(local.clone()));
    assert_eq!(lookup.unreadable[0].kind, UnreadableConfigKind::InvalidType);

    fixture.write("repo/.claude/settings.local.json", "{ not json");
    let lookup = fixture.lookup(Provider::Claude, &env(&[]));
    assert_eq!(found(&lookup).0, "sonnet");
    assert_eq!(lookup.unreadable.len(), 1);
    assert_eq!(lookup.unreadable[0].source, DefaultModelSource::File(local));
    assert_eq!(lookup.unreadable[0].kind, UnreadableConfigKind::Parse);
}

#[test]
fn the_nearest_project_directory_wins_an_upward_search() {
    let fixture = Fixture::new();
    fixture.write("repo/.codex/config.toml", "model = \"root\"\n");
    let near = fixture.write("repo/a/.codex/config.toml", "model = \"near\"\n");
    fixture.write("home/.codex/config.toml", "model = \"user\"\n");
    let lookup = fixture.lookup_from(Provider::Codex, &env(&[]), "repo/a/b", true);
    assert_eq!(found(&lookup), ("near", near));
    // Above the repository root nothing is read.
    let outside = Fixture::new();
    outside.write(".codex/config.toml", "model = \"above\"\n");
    assert_eq!(outside.lookup(Provider::Codex, &env(&[])).outcome, DefaultModelOutcome::NotConfigured);
}

/// The audit's deepest case: Kilo four levels below the root, its config in
/// the root's `.kilocode` folder, read after every nearer candidate misses.
#[test]
fn kilo_finds_a_root_config_four_levels_up() {
    let fixture = Fixture::new();
    let config = fixture.write("repo/.kilocode/opencode.json", r#"{"model": "deep/model"}"#);
    let lookup = fixture.lookup_from(Provider::Kilo, &env(&[]), "repo/a/b/c", true);
    assert_eq!(found(&lookup), ("deep/model", config));
}

#[test]
fn kimi_prefers_the_current_layout_and_falls_back_to_the_legacy_one() {
    let fixture = Fixture::new();
    let legacy = fixture.write("home/.kimi/config.json", r#"{"default_model": "legacy"}"#);
    assert_eq!(found(&fixture.lookup(Provider::KimiCode, &env(&[]))), ("legacy", legacy));
    let current = fixture.write("home/.kimi-code/config.toml", "default_model = \"current\"\n");
    assert_eq!(found(&fixture.lookup(Provider::KimiCode, &env(&[]))), ("current", current));
}

#[test]
fn pi_merges_its_two_settings_across_files() {
    let fixture = Fixture::new();
    let project = fixture.write("repo/.pi/settings.json", r#"{"defaultModel": "qwen"}"#);
    let user = fixture.write("home/.pi/agent/settings.json", r#"{"defaultProvider": "omlx", "defaultModel": "other"}"#);
    let lookup = fixture.lookup(Provider::Pi, &env(&[]));
    assert_eq!(found(&lookup), ("omlx/qwen", project));
    // A structured launch ignores the project file.
    assert_eq!(found(&fixture.lookup_from(Provider::Pi, &env(&[]), "repo", false)), ("omlx/other", user.clone()));

    fixture.write("repo/.pi/settings.json", r#"{"defaultModel": "omlx/qwen"}"#);
    assert_eq!(found(&fixture.lookup(Provider::Pi, &env(&[]))).0, "omlx/qwen", "already prefixed");

    let invalid = fixture.write("repo/.pi/settings.json", r#"{"defaultModel": "qwen", "defaultProvider": 42}"#);
    let lookup = fixture.lookup(Provider::Pi, &env(&[]));
    assert_eq!(found(&lookup), ("omlx/other", user));
    assert_eq!(lookup.unreadable[0].source, DefaultModelSource::File(invalid));
    assert_eq!(lookup.unreadable[0].kind, UnreadableConfigKind::InvalidType);

    std::fs::remove_file(fixture.path("repo/.pi/settings.json")).unwrap();
    fixture.write("home/.pi/agent/settings.json", r#"{"defaultProvider": "omlx"}"#);
    assert_eq!(
        fixture.lookup(Provider::Pi, &env(&[])).outcome,
        DefaultModelOutcome::NotConfigured,
        "a provider alone selects no model"
    );
}

#[test]
fn inline_configuration_is_read_after_the_managed_files() {
    let fixture = Fixture::new();
    fixture.write("home/.config/opencode/opencode.json", r#"{"model": "user"}"#);
    let vars = env(&[("OPENCODE_CONFIG_CONTENT", r#"{"model": "inline"}"#)]);
    let lookup = fixture.lookup(Provider::OpenCode, &vars);
    assert_eq!(
        lookup.outcome,
        DefaultModelOutcome::Found { model: "inline".into(), source: DefaultModelSource::Env("OPENCODE_CONFIG_CONTENT") }
    );
    // Inline text is strict JSON.
    let vars = env(&[("OPENCODE_CONFIG_CONTENT", "{ // comment\n\"model\": \"inline\" }")]);
    let lookup = fixture.lookup(Provider::OpenCode, &vars);
    assert_eq!(found(&lookup).0, "user");
    assert_eq!(lookup.unreadable[0].source, DefaultModelSource::Env("OPENCODE_CONFIG_CONTENT"));
    assert_eq!(lookup.unreadable[0].kind, UnreadableConfigKind::Parse);
}

// -- formats and their documents --------------------------------------------

/// Each loader once: a repeated key, trailing content, and the format's own
/// syntax, each against its control.
#[test]
fn each_format_refuses_what_it_forbids_and_accepts_what_it_allows() {
    let cases: [(Provider, &str, &str, Option<UnreadableConfigKind>); 14] = [
        (Provider::Antigravity, "home/.gemini/antigravity-cli/settings.json", r#"{"model": "a"}"#, None),
        (Provider::Antigravity, "home/.gemini/antigravity-cli/settings.json", r#"{"model": "a", "model": "b"}"#, Some(UnreadableConfigKind::Parse)),
        (Provider::Antigravity, "home/.gemini/antigravity-cli/settings.json", r#"{"model": "a"} trailing"#, Some(UnreadableConfigKind::Parse)),
        (Provider::Antigravity, "home/.gemini/antigravity-cli/settings.json", "{\"model\": \"a\", // c\n}", Some(UnreadableConfigKind::Parse)),
        (Provider::OpenCode, "home/.config/opencode/opencode.jsonc", "{ /* c */ \"model\": \"a\", }", None),
        (Provider::OpenCode, "home/.config/opencode/opencode.jsonc", r#"{"model": "a", "model": "b"}"#, Some(UnreadableConfigKind::Parse)),
        (Provider::OpenCode, "home/.config/opencode/opencode.jsonc", r#"{"model": "a"} }"#, Some(UnreadableConfigKind::Parse)),
        (Provider::Codex, "home/.codex/config.toml", "model = \"a\"\nmodel = \"b\"\n", Some(UnreadableConfigKind::Parse)),
        (Provider::Codex, "home/.codex/config.toml", "model = \"a\" trailing\n", Some(UnreadableConfigKind::Parse)),
        (Provider::Goose, "home/.config/goose/config.yaml", "GOOSE_MODEL: a\nGOOSE_MODEL: b\n", Some(UnreadableConfigKind::Parse)),
        (Provider::Goose, "home/.config/goose/config.yaml", "GOOSE_MODEL: a\n] trailing\n", Some(UnreadableConfigKind::Parse)),
        (Provider::Goose, "home/.config/goose/config.yaml", "GOOSE_MODEL: a\n---\nGOOSE_MODEL: b\n", Some(UnreadableConfigKind::Parse)),
        (Provider::Goose, "home/.config/goose/config.yaml", "# set later\nGOOSE_MODEL:\n", None),
        (Provider::Goose, "home/.config/goose/config.yaml", "", None),
    ];
    for (provider, relative, text, refused) in cases {
        let fixture = Fixture::new();
        fixture.write(relative, text);
        let lookup = fixture.lookup(provider, &env(&[]));
        assert_eq!(lookup.unreadable.first().map(|problem| problem.kind), refused, "{relative}: {text:?}");
    }
}

/// A reason locates the problem but never quotes the file or variable,
/// which can hold credentials.
#[test]
fn a_reason_never_quotes_configuration_text() {
    const SECRET: &str = "sk-live-SECRET";
    let cases = [
        ("home/.gemini/antigravity-cli/settings.json", Provider::Antigravity, format!(r#"{{"token": "{SECRET}" oops}}"#)),
        ("home/.gemini/antigravity-cli/settings.json", Provider::Antigravity, format!(r#"{{"model": 1, "token": "{SECRET}"}}"#)),
        ("home/.config/opencode/opencode.jsonc", Provider::OpenCode, format!("{{ \"token\": \"{SECRET}\" ]")),
        ("home/.codex/config.toml", Provider::Codex, format!("token = \"{SECRET}\" x\n")),
        ("home/.config/goose/config.yaml", Provider::Goose, format!("token: {SECRET}\n  bad: [\n")),
        ("home/.config/goose/config.yaml", Provider::Goose, format!("GOOSE_MODEL: [{SECRET}]\n")),
    ];
    for (relative, provider, text) in cases {
        let fixture = Fixture::new();
        fixture.write(relative, &text);
        let lookup = fixture.lookup(provider, &env(&[]));
        let problem = lookup.unreadable.first().unwrap_or_else(|| panic!("{relative}: {text} must be refused"));
        assert!(!problem.detail().to_string().contains(SECRET), "{:?}", problem.detail());
        assert!(!problem.message().contains(SECRET), "{}", problem.message());
    }
    let fixture = Fixture::new();
    let vars = env(&[("KILO_CONFIG_CONTENT", "{\"token\": \"sk-live-SECRET\" !}")]);
    let lookup = fixture.lookup(Provider::Kilo, &vars);
    assert_eq!(lookup.unreadable[0].source, DefaultModelSource::Env("KILO_CONFIG_CONTENT"));
    assert!(!lookup.unreadable[0].detail().to_string().contains(SECRET));
}

#[test]
fn a_parse_reason_names_the_line_and_column() {
    let fixture = Fixture::new();
    fixture.write("home/.gemini/antigravity-cli/settings.json", "{\n  \"model\": \"a\",\n  \"model\": \"b\"\n}");
    let lookup = fixture.lookup(Provider::Antigravity, &env(&[]));
    assert_eq!(lookup.unreadable[0].reason, "a key is repeated (line 3, column 12)");
}

// -- bounds -----------------------------------------------------------------

#[test]
fn a_file_of_exactly_1_mib_is_read_and_one_byte_more_is_not() {
    let fixture = Fixture::new();
    let head = r#"{"model": "big"}"#;
    let exact = format!("{head}{}", " ".repeat(MAX_CONFIG_FILE_BYTES as usize - head.len()));
    assert_eq!(exact.len() as u64, MAX_CONFIG_FILE_BYTES);
    fixture.write("home/.gemini/antigravity-cli/settings.json", &exact);
    assert_eq!(found(&fixture.lookup(Provider::Antigravity, &env(&[]))).0, "big");

    fixture.write("home/.gemini/antigravity-cli/settings.json", &format!("{exact} "));
    let lookup = fixture.lookup(Provider::Antigravity, &env(&[]));
    assert_eq!(lookup.unreadable[0].kind, UnreadableConfigKind::TooLarge);
    assert!(matches!(lookup.outcome, DefaultModelOutcome::Unreadable { kind: UnreadableConfigKind::TooLarge, .. }));
}

#[test]
fn inline_configuration_over_1_mib_is_not_parsed() {
    let fixture = Fixture::new();
    let fallback = fixture.write("home/.config/opencode/opencode.json", r#"{"model": "fallback"}"#);
    let head = r#"{"model": "inline"}"#;
    let exact = format!("{head}{}", " ".repeat(MAX_CONFIG_FILE_BYTES as usize - head.len()));
    let lookup = fixture.lookup(Provider::OpenCode, &env(&[("OPENCODE_CONFIG_CONTENT", &exact)]));
    assert_eq!(lookup.model(), Some("inline"));
    assert!(lookup.unreadable.is_empty());

    let huge = format!("{exact} ");
    let lookup = fixture.lookup(Provider::OpenCode, &env(&[("OPENCODE_CONFIG_CONTENT", &huge)]));
    assert_eq!(found(&lookup), ("fallback", fallback));
    assert_eq!(lookup.unreadable.len(), 1);
    assert_eq!(lookup.unreadable[0].source, DefaultModelSource::Env("OPENCODE_CONFIG_CONTENT"));
    assert_eq!(lookup.unreadable[0].kind, UnreadableConfigKind::TooLarge);
}

#[test]
fn a_directory_where_a_file_belongs_is_not_a_file() {
    let fixture = Fixture::new();
    let path = fixture.path("home/.config/opencode/opencode.jsonc");
    std::fs::create_dir_all(&path).unwrap();
    let fallback = fixture.write("home/.config/opencode/opencode.json", r#"{"model": "fallback"}"#);
    let lookup = fixture.lookup(Provider::OpenCode, &env(&[]));
    assert_eq!(found(&lookup), ("fallback", fallback));
    assert_eq!(lookup.unreadable[0].source, DefaultModelSource::File(path));
    assert_eq!(lookup.unreadable[0].kind, UnreadableConfigKind::NotAFile);
}

#[test]
fn a_file_where_a_folder_belongs_means_the_candidate_is_absent() {
    let fixture = Fixture::new();
    fixture.write("home/.gemini", "not a folder");
    let lookup = fixture.lookup(Provider::Antigravity, &env(&[]));
    assert_eq!(lookup.outcome, DefaultModelOutcome::NotConfigured);
    assert!(lookup.unreadable.is_empty());
}

#[test]
fn text_that_is_not_utf8_is_a_parse_problem() {
    let fixture = Fixture::new();
    let fallback = fixture.write("home/.config/opencode/opencode.json", r#"{"model": "fallback"}"#);
    let path = fixture.path("home/.config/opencode/opencode.jsonc");
    std::fs::write(&path, [b'{', 0xff, b'}']).unwrap();
    let lookup = fixture.lookup(Provider::OpenCode, &env(&[]));
    assert_eq!(found(&lookup), ("fallback", fallback));
    assert_eq!(lookup.unreadable[0].source, DefaultModelSource::File(path));
    assert_eq!(lookup.unreadable[0].reason, "not UTF-8 text");
}

/// Opening a FIFO for reading blocks until a writer appears; it must be
/// refused from its metadata, before any open.
#[cfg(unix)]
#[test]
fn a_fifo_is_refused_without_blocking() {
    let fixture = Fixture::new();
    let path = fixture.path("home/.gemini/antigravity-cli/settings.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let c_path = std::ffi::CString::new(path.to_string_lossy().as_bytes()).unwrap();
    // SAFETY: `c_path` is a valid NUL-terminated path for the call's duration.
    assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0, "mkfifo");
    let lookup = fixture.lookup(Provider::Antigravity, &env(&[]));
    assert_eq!(lookup.unreadable[0].kind, UnreadableConfigKind::NotAFile);
}

#[cfg(unix)]
#[test]
fn a_symlink_to_a_regular_file_is_read() {
    let fixture = Fixture::new();
    let target = fixture.write("elsewhere/settings.json", r#"{"model": "linked"}"#);
    let link = fixture.path("home/.gemini/antigravity-cli/settings.json");
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert_eq!(found(&fixture.lookup(Provider::Antigravity, &env(&[]))), ("linked", link));
}

#[test]
fn machine_wide_files_are_read_on_unix_hosts() {
    if ConfigPlatform::current() == ConfigPlatform::Windows {
        return;
    }
    let fixture = Fixture::new();
    let managed_dir = match ConfigPlatform::current() {
        ConfigPlatform::MacOs => "machine/Library/Application Support/ClaudeCode",
        _ => "machine/etc/claude-code",
    };
    let managed = fixture.write(&format!("{managed_dir}/managed-settings.json"), r#"{"model": "managed"}"#);
    fixture.write("home/.claude/settings.json", r#"{"model": "user"}"#);
    assert_eq!(found(&fixture.lookup(Provider::Claude, &env(&[]))), ("managed", managed));
}

// -- reporting ---------------------------------------------------------------

#[test]
fn the_finding_is_an_informational_registered_code() {
    use crate::diagnostics::{Severity, code_spec};
    let spec = code_spec(PROVIDER_DEFAULT_UNREADABLE).expect("registered");
    assert_eq!(spec.severity(), Severity::Info);
    let problem = UnreadableConfig {
        provider: Provider::Kilo,
        source: DefaultModelSource::Env("KILO_CONFIG"),
        kind: UnreadableConfigKind::InvalidPath,
        reason: "the value is not an absolute path, so it names no file".into(),
    };
    let detail = problem.detail();
    let Value::Object(fields) = &detail else { panic!("{detail}") };
    for field in spec.detail {
        assert!(fields.contains_key(*field), "{field} missing from {detail}");
    }
    assert_eq!(detail["path"], "$KILO_CONFIG");
    assert_eq!(detail["kind"], "invalid_path");
}

// -- the invocation cache ----------------------------------------------------

fn cached(cache: &DefaultModelCache, fixture: &Fixture, provider: Provider, vars: &DocumentEnvironment, cwd: &str) -> std::sync::Arc<DefaultModelLookup> {
    let (home, cwd, repo) = (fixture.path("home"), fixture.path(cwd), fixture.path("repo"));
    let ctx = fixture.ctx(&home, vars, &cwd, &repo);
    with_machine_root(&fixture.path("machine"), || cache.lookup(provider, &ctx))
}

#[test]
fn a_repeated_lookup_reads_nothing_again() {
    let fixture = Fixture::new();
    fixture.write("home/.claude/settings.json", r#"{"model": "opus"}"#);
    let cache = DefaultModelCache::default();
    let vars = env(&[]);
    let first = cached(&cache, &fixture, Provider::Claude, &vars, "repo");
    // Edited after the first read: the invocation keeps its answer.
    fixture.write("home/.claude/settings.json", r#"{"model": "sonnet"}"#);
    let second = cached(&cache, &fixture, Provider::Claude, &vars, "repo");
    assert!(std::sync::Arc::ptr_eq(&first, &second));
    assert_eq!((cache.cold_lookups(), cache.reused_lookups()), (1, 1));
}

#[test]
fn a_lookup_input_change_reads_again_and_an_unrelated_one_does_not() {
    let fixture = Fixture::new();
    let cache = DefaultModelCache::default();
    let none = env(&[]);
    cached(&cache, &fixture, Provider::Claude, &none, "repo");
    cached(&cache, &fixture, Provider::Claude, &none, "repo/a");
    assert_eq!(cache.cold_lookups(), 2, "Claude reads project files, so the cwd is input");

    cached(&cache, &fixture, Provider::Goose, &none, "repo");
    cached(&cache, &fixture, Provider::Goose, &none, "repo/a");
    assert_eq!((cache.cold_lookups(), cache.reused_lookups()), (3, 1), "Goose reads none, so it is not");

    cached(&cache, &fixture, Provider::Goose, &env(&[("UNRELATED", "1")]), "repo");
    assert_eq!(cache.cold_lookups(), 3, "a variable the plan never reads is not input");
    cached(&cache, &fixture, Provider::Goose, &env(&[("XDG_CONFIG_HOME", "/x")]), "repo");
    assert_eq!(cache.cold_lookups(), 4, "one it reads is");
}

#[test]
fn oversized_variables_share_one_entry() {
    let fixture = Fixture::new();
    let cache = DefaultModelCache::default();
    let big = |fill: &str| fill.repeat(MAX_CONFIG_FILE_BYTES as usize + 1);
    let (a, b) = (big("a"), big("b"));
    cached(&cache, &fixture, Provider::OpenCode, &env(&[("OPENCODE_CONFIG_CONTENT", &a)]), "repo");
    cached(&cache, &fixture, Provider::OpenCode, &env(&[("OPENCODE_CONFIG_CONTENT", &b)]), "repo");
    assert_eq!((cache.cold_lookups(), cache.reused_lookups()), (1, 1));
}

/// Group legs look up concurrently; same-input lookups make one read.
#[test]
fn concurrent_lookups_of_one_input_read_once() {
    let fixture = Fixture::new();
    fixture.write("home/.codex/config.toml", "model = \"gpt-5\"\n");
    let cache = DefaultModelCache::default();
    let vars = env(&[]);
    let models: Vec<String> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|_| scope.spawn(|| cached(&cache, &fixture, Provider::Codex, &vars, "repo").model().map(str::to_string)))
            .collect();
        workers.into_iter().map(|worker| worker.join().unwrap().unwrap()).collect()
    });
    assert_eq!(models, vec!["gpt-5"; 4]);
    assert_eq!((cache.cold_lookups(), cache.reused_lookups()), (1, 3));
}

#[test]
fn each_unreadable_source_is_reported_once_per_invocation() {
    let fixture = Fixture::new();
    let broken = fixture.write("home/.claude/settings.json", "{");
    let local = fixture.write("repo/.claude/settings.local.json", "{");
    let cache = DefaultModelCache::default();
    let vars = env(&[]);
    // Two lookups with different inputs meet the same broken user file.
    let from_root = cached(&cache, &fixture, Provider::Claude, &vars, "repo");
    let from_sub = cached(&cache, &fixture, Provider::Claude, &vars, "repo/a");
    assert_eq!(cache.cold_lookups(), 2);

    let first = cache.take_unreported(&from_root);
    let sources: Vec<_> = first.iter().map(|problem| problem.source.clone()).collect();
    assert_eq!(sources, vec![DefaultModelSource::File(local), DefaultModelSource::File(broken.clone())]);
    assert!(cache.take_unreported(&from_sub).is_empty(), "both already reported");
    assert!(cache.take_unreported(&from_root).is_empty());

    // The same file under another provider is that provider's own finding.
    let other = DefaultModelLookup {
        outcome: DefaultModelOutcome::NotConfigured,
        unreadable: vec![UnreadableConfig { provider: Provider::Codex, ..first[1].clone() }],
    };
    assert_eq!(cache.take_unreported(&other).len(), 1);
}
