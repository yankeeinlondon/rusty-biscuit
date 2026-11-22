//! L1: what `recording::observe` records for a build and its runner tools,
//! from a scripted host (environment, program output, files).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use evidence_client::canonical::load_strict;
use evidence_client::contracts::ToolVersion;
use evidence_client::recording::observe::{
    self, CAPABILITY, Observation, Probe, observe_build, observe_rust, observe_tools, rust_release,
};

#[derive(Default)]
struct Host {
    vars: Vec<(String, String)>,
    outputs: BTreeMap<String, String>,
    files: BTreeMap<PathBuf, &'static str>,
    dirs: BTreeMap<PathBuf, Vec<PathBuf>>,
}

impl Host {
    fn var(mut self, name: &str, value: &str) -> Self {
        self.vars.push((name.to_owned(), value.to_owned()));
        self
    }
    fn file(mut self, path: PathBuf, text: &'static str) -> Self {
        self.files.insert(path, text);
        self
    }
    fn prints(mut self, program: &str, text: &str) -> Self {
        self.outputs.insert(program.to_owned(), text.to_owned());
        self
    }
    /// `dir` lists `entries`, in this order.
    fn lists(mut self, dir: PathBuf, entries: Vec<PathBuf>) -> Self {
        self.dirs.insert(dir, entries);
        self
    }
}

impl Probe for Host {
    fn vars(&self) -> Vec<(String, String)> {
        self.vars.clone()
    }
    fn output(&self, program: &str, _: &[&str], _: &Path) -> Option<String> {
        self.outputs.get(program).cloned()
    }
    fn read(&self, path: &Path) -> Option<Vec<u8>> {
        self.files.get(path).map(|text| text.as_bytes().to_vec())
    }
    fn list(&self, dir: &Path) -> Vec<PathBuf> {
        self.dirs.get(dir).cloned().unwrap_or_default()
    }
}

const LINUX: &str = "x86_64-unknown-linux-gnu";

fn checkout() -> PathBuf {
    std::env::temp_dir().join("observe-checkout").join("repo")
}

fn home() -> PathBuf {
    std::env::temp_dir().join("observe-home")
}

fn built(host: &Host) -> Result<observe::ObservedBuild, String> {
    observe_build(&checkout(), LINUX, "test", host)
}

#[test]
fn an_unconfigured_host_records_the_contract_spelling() {
    let observed = built(&Host::default()).unwrap();
    assert_eq!(observed.build.linker, "cc");
    assert!(observed.build.flags.is_empty());
    assert!(observed.cargo_config.is_empty());
    assert_eq!(observed.build.config_sha256, biscuit_hash::sha256_hash_bytes(b"[]"));
    let msvc = observe_build(&checkout(), "x86_64-pc-windows-msvc", "test", &Host::default()).unwrap();
    assert_eq!(msvc.build.linker, "link.exe");
}

#[test]
fn compiler_flags_follow_cargo_precedence() {
    let target = "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS";
    let cases = [
        (Host::default().var("CARGO_BUILD_RUSTFLAGS", "-C build"), vec!["-C", "build"]),
        (Host::default().var("CARGO_BUILD_RUSTFLAGS", "-C build").var(target, "-C target"), vec!["-C", "target"]),
        (Host::default().var(target, "-C target").var("RUSTFLAGS", "-D warnings"), vec!["-D", "warnings"]),
        (Host::default().var("RUSTFLAGS", "-D warnings").var("CARGO_ENCODED_RUSTFLAGS", "-Copt-level=1\x1f-g"), vec!["-Copt-level=1", "-g"]),
    ];
    for (host, expected) in cases {
        assert_eq!(built(&host).unwrap().build.flags, expected, "{:?}", host.vars);
    }
}

#[test]
fn the_linker_is_the_target_variable_else_the_last_linker_flag() {
    let flagged = Host::default().var("RUSTFLAGS", "-C linker=clang -Clinker=mold");
    assert_eq!(built(&flagged).unwrap().build.linker, "mold");
    let codegen = Host::default().var("RUSTFLAGS", "--codegen linker=lld");
    assert_eq!(built(&codegen).unwrap().build.linker, "lld");
    let variable = flagged.var("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER", "gcc");
    assert_eq!(built(&variable).unwrap().build.linker, "gcc");
}

#[test]
fn settings_no_proof_can_spell_withhold_the_build() {
    for (name, value) in [
        ("CARGO_PROFILE_TEST_OPT_LEVEL", "3"),
        ("CARGO_UNSTABLE_BUILD_STD", "std"),
        ("CARGO_BUILD_TARGET", "aarch64-unknown-linux-gnu"),
        ("RUSTC_WORKSPACE_WRAPPER", "clippy-driver"),
        ("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER", "qemu"),
        ("CARGO_ENCODED_RUSTFLAGS", "--cfg\x1ffeature=\"a b\""),
    ] {
        let reason = built(&Host::default().var(name, value)).unwrap_err();
        assert!(!reason.is_empty(), "{name}");
    }
    // An empty value is unset, as Cargo reads these.
    assert!(built(&Host::default().var("CARGO_BUILD_TARGET", "")).is_ok());
}

#[test]
fn configuration_inside_the_checkout_is_identified_by_its_paths() {
    let host = Host::default()
        .file(checkout().join(".cargo").join("config.toml"), "[build]\nrustflags = [\"-D\", \"warnings\"]\n")
        .file(checkout().join(".cargo").join("config"), "");
    let observed = built(&host).unwrap();
    assert_eq!(observed.cargo_config, [".cargo/config", ".cargo/config.toml"]);
    assert_ne!(observed.build.config_sha256, built(&Host::default()).unwrap().build.config_sha256);
}

#[test]
fn configuration_outside_the_checkout_withholds_unless_every_setting_is_neutral() {
    let config = home().join(".cargo").join("config.toml");
    let under_home = |text: &'static str| {
        Host::default().var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, home().to_str().unwrap()).file(config.clone(), text)
    };
    let neutral = under_home("[build]\nrustc-wrapper = \"kache\"\njobs = 4\n[net]\nretry = 3\n[alias]\nt = \"test\"\n");
    let observed = built(&neutral).unwrap();
    assert!(observed.cargo_config.is_empty(), "outside files are not part of the identity");
    for text in ["[build]\nrustflags = [\"-C\", \"opt-level=3\"]\n", "[target.x86_64-unknown-linux-gnu]\nlinker = \"clang\"\n", "[profile.test]\nopt-level = 3\n", "not = [toml"] {
        assert!(built(&under_home(text)).is_err(), "{text}");
    }
    let ancestor = Host::default().file(checkout().parent().unwrap().join(".cargo").join("config.toml"), "[env]\nA = \"1\"\n");
    assert!(built(&ancestor).is_err(), "an ancestor of the checkout is outside it");
    let cargo_home = Host::default()
        .var("CARGO_HOME", home().join("cargo").to_str().unwrap())
        .file(home().join("cargo").join("config"), "[unstable]\nbuild-std = [\"std\"]\n");
    assert!(built(&cargo_home).is_err(), "CARGO_HOME replaces the home directory's .cargo");
}

#[test]
fn the_compiler_is_asked_through_rustc_or_its_override() {
    let text = "rustc 1.98.1 (abc 2026-10-01)\nbinary: rustc\nhost: aarch64-apple-darwin\nrelease: 1.98.1\n";
    let host = Host::default().prints("rustc", text);
    assert_eq!(observe_rust(&checkout(), &host).unwrap(), ("1.98.1".to_owned(), "aarch64-apple-darwin".to_owned()));
    let wrapped = Host::default().var("RUSTC", "/opt/rustc").prints("/opt/rustc", text);
    assert!(observe_rust(&checkout(), &wrapped).is_ok());
    assert!(observe_rust(&checkout(), &Host::default()).is_err());
    assert_eq!(rust_release("rustc 1.98.1 (abc 2026-10-01)"), "1.98.1");
    assert_eq!(rust_release("1.98.1"), "1.98.1");
}

#[test]
fn tools_are_recorded_as_provided_given_or_by_their_own_version() {
    let required: Vec<String> = ["ai-provider-stubs", "l2-serial", "neovim", "node-22", "zed-extension"].map(str::to_owned).into();
    let host = Host::default().prints("nvim", "NVIM v0.11.2\nBuild type: Release").prints("node", "v22.11.0");
    let given = [ToolVersion { name: "zed-extension".to_owned(), version: "abc123".to_owned() }];
    let tools = observe_tools(&required, &["l2-serial".to_owned()], &given, &checkout(), &host);
    let recorded: Vec<(&str, &str)> = tools.iter().map(|tool| (tool.name.as_str(), tool.version.as_str())).collect();
    assert_eq!(
        recorded,
        [("l2-serial", CAPABILITY), ("neovim", "NVIM v0.11.2"), ("node-22", "v22.11.0"), ("zed-extension", "abc123")],
        "a capability the producer does not provide is left out"
    );
    for (name, version) in recorded {
        assert_eq!(observe::tool_mismatch(name, version), None, "{name}");
    }
    assert!(observe::tool_mismatch("node-22", "v20.1.0").is_some());
    assert!(observe::tool_mismatch("node-22", CAPABILITY).is_some());
    assert!(observe::tool_mismatch("l2-serial", "1.0").is_some());
    assert!(observe::tool_mismatch("unknown-tool", "1.0").is_some());
}

#[test]
fn the_browser_is_the_one_the_headless_recipe_launches() {
    let chrome = std::env::temp_dir().join("observe-chrome");
    let required = [observe::BROWSER.to_owned()];
    let host = Host::default()
        .var("CHROME", chrome.to_str().unwrap())
        .file(chrome.clone(), "")
        .prints(chrome.to_str().unwrap(), "Chromium 131.0.6778.85");
    let tools = observe_tools(&required, &[], &[], &checkout(), &host);
    assert_eq!(tools, [ToolVersion { name: observe::BROWSER.to_owned(), version: "Chromium 131.0.6778.85".to_owned() }]);
    assert_eq!(observe::tool_mismatch(observe::BROWSER, &tools[0].version), None);
    assert!(observe::tool_mismatch(observe::BROWSER, "Mozilla Firefox 133.0").is_some());
}

/// Playwright's macOS cache under [`home`], as `biscuit_browser_harness::find_chrome` searches it.
fn playwright_cache() -> PathBuf {
    home().join("Library/Caches/ms-playwright")
}

fn cached_chromium(entry: &str) -> PathBuf {
    playwright_cache().join(entry).join("chrome-mac/Chromium.app/Contents/MacOS/Chromium")
}

fn browser_of(host: &Host) -> Vec<ToolVersion> {
    observe_tools(&[observe::BROWSER.to_owned()], &[], &[], &checkout(), host)
}

fn browser(version: &str) -> Vec<ToolVersion> {
    vec![ToolVersion { name: observe::BROWSER.to_owned(), version: version.to_owned() }]
}

/// A host whose only browser is Playwright's cached Chromium: the cache
/// lists an unrelated download, an entry without its executable, and then
/// the installed `chromium-1140`.
fn cache_only_host() -> Host {
    let cached = cached_chromium("chromium-1140");
    Host::default()
        .var("HOME", home().to_str().unwrap())
        .lists(
            playwright_cache(),
            vec![playwright_cache().join("ffmpeg-1010"), playwright_cache().join("chromium-1100"), playwright_cache().join("chromium-1140")],
        )
        .file(cached.clone(), "")
        .prints(cached.to_str().unwrap(), "Chromium 131.0.6778.85")
}

#[test]
fn a_cache_only_chromium_is_the_browser_the_harness_launches() {
    assert_eq!(browser_of(&cache_only_host()), browser("Chromium 131.0.6778.85"));

    // The harness takes the first listed `chromium-*` entry holding its
    // executable, not the highest-numbered one.
    let first = cached_chromium("chromium-1200");
    let host = cache_only_host()
        .lists(playwright_cache(), vec![playwright_cache().join("chromium-1140"), playwright_cache().join("chromium-1200")])
        .file(first.clone(), "")
        .prints(first.to_str().unwrap(), "Chromium 135.0.7049.0");
    assert_eq!(browser_of(&host), browser("Chromium 131.0.6778.85"));
}

#[test]
fn chrome_naming_the_cached_executable_records_it_and_naming_no_file_falls_through() {
    let cached = cached_chromium("chromium-1140");
    let named = Host::default().var("CHROME", cached.to_str().unwrap()).file(cached.clone(), "").prints(cached.to_str().unwrap(), "Chromium 131.0.6778.85");
    assert_eq!(browser_of(&named), browser("Chromium 131.0.6778.85"));

    let missing = std::env::temp_dir().join("observe-no-chrome");
    assert_eq!(browser_of(&cache_only_host().var("CHROME", missing.to_str().unwrap())), browser("Chromium 131.0.6778.85"));
}

#[test]
fn a_conventional_install_outranks_the_playwright_cache() {
    let installed = "/Applications/Chromium.app/Contents/MacOS/Chromium";
    let host = cache_only_host().file(PathBuf::from(installed), "").prints(installed, "Chromium 130.0.6723.58");
    assert_eq!(browser_of(&host), browser("Chromium 130.0.6723.58"));
}

#[test]
fn a_host_with_no_browser_records_none() {
    assert_eq!(browser_of(&Host::default()), []);
    let empty_cache = Host::default().var("HOME", home().to_str().unwrap()).lists(playwright_cache(), Vec::new());
    assert_eq!(browser_of(&empty_cache), []);
    // A cache directory whose executable is absent, and one with no `HOME`.
    let unpopulated = empty_cache.lists(playwright_cache(), vec![playwright_cache().join("chromium-1140")]);
    assert_eq!(browser_of(&unpopulated), []);
    let homeless = Host { vars: Vec::new(), ..cache_only_host() };
    assert_eq!(browser_of(&homeless), []);
}

#[test]
fn an_observation_round_trips_through_its_json() {
    let host = Host::default().var("RUSTFLAGS", "-D warnings").file(checkout().join(".cargo").join("config.toml"), "");
    let observation = Observation {
        native: Some(("1.98.1".to_owned(), built(&host).unwrap())),
        tools: vec![ToolVersion { name: "l2-serial".to_owned(), version: CAPABILITY.to_owned() }],
    };
    let text = evidence_client::canonical::canonical(&observation.to_json());
    assert_eq!(Observation::from_json(&load_strict(text.as_bytes(), text.len()).unwrap()).unwrap(), observation);
    let tools_only = Observation { native: None, tools: Vec::new() };
    assert_eq!(Observation::from_json(&tools_only.to_json()).unwrap(), tools_only);
}
