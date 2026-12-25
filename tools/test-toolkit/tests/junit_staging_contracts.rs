//! Contract tests for the JUnit report staging that `just/devops.just` performs
//! around every nextest invocation.
//!
//! `.config/nextest.toml` points the `ci` profile's JUnit writer at a single
//! `<target>/nextest/ci/test-results.xml`, so a multi-package area recipe used to
//! keep only whichever package ran last, and `just`'s abort-on-first-failure meant
//! a red package silently cancelled every package after it. The staging contract
//! these tests pin fixes both:
//!
//! ```text
//! $STAGE/<tier>/<package>.xml   one verbatim report per nextest invocation
//! $STAGE/manifest.jsonl         one record per invocation, appended
//! ```
//!
//! The CI rollup (plan phase 0.2) consumes both paths verbatim, so the layout,
//! the manifest key set, and the key order are all load-bearing.
//!
//! Every test drives the repo's real `just/devops.just` from a throwaway two-crate
//! cargo workspace. One test runs the whole chain unmocked: the area recipe,
//! `cargo nextest`, and the JUnit writer. A real run compiles the fixture and
//! spawns nested `just` processes, each costly on native Windows, so the other
//! contracts drive a cheaper level. The failure contract keeps the real recipe
//! chain but runs a scripted stand-in for `cargo nextest`
//! (`BISCUIT_NEXTEST_BIN`). The stage-dir, environment, and `cargo metadata`
//! path-derivation contracts call the staging recipes themselves, because only
//! the stager reads those variables.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

/// The manifest keys, in the order the rollup expects to find them.
const MANIFEST_KEYS: [&str; 7] = [
    "tier",
    "package",
    "xml",
    "exit_code",
    "environment",
    "duration_s",
    "report_present",
];

const ALPHA: &str = "stage-fixture-alpha";
const BETA: &str = "stage-fixture-beta-cli";

/// Walk up from this crate until the directory holding the shared `just` recipes
/// is found. Works from a worktree or a relocated checkout.
fn repo_root() -> PathBuf {
    biscuit_test_harness::manifest_dir!()
        .ancestors()
        .find(|dir| dir.join("just").join("devops.just").is_file())
        .map(Path::to_path_buf)
        .expect("could not locate the repo root from CARGO_MANIFEST_DIR")
}

struct Fixture {
    dir: TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = TempDir::new().expect("create fixture workspace");
        let root = dir.path();

        write(
            &root.join("Cargo.toml"),
            &format!(
                "[workspace]\nresolver = \"2\"\nmembers = [\"{ALPHA}\", \"{BETA}\"]\n\
                 [profile.dev]\ndebug = 0\nincremental = false\n"
            ),
        );

        // A host compile cache (`kache` as `build.rustc-wrapper`) is not part
        // of the staging contract and slows the fixture's cold build. The
        // empty `RUSTC_WRAPPER` that `run_recipe` sets does not reach Cargo
        // when the recipes run under Cygwin's bash (as on `build-win`): it
        // drops an empty variable from a native child's environment, so Cargo
        // fell back to the host config and started `kache` for every `rustc`.
        // This workspace config outranks the host's.
        write(
            &root.join(".cargo").join("config.toml"),
            "[build]\nrustc-wrapper = \"\"\nrustc-workspace-wrapper = \"\"\n",
        );

        // The staging helper reads the report from
        // `<target>/nextest/<profile>/test-results.xml`, so the fixture has to
        // configure JUnit the same way the repo's own `ci` profile does.
        write(
            &root.join(".config").join("nextest.toml"),
            "[profile.ci]\nretries = 0\njunit = { path = \"test-results.xml\" }\n",
        );

        // `just` accepts `/`-separated import paths on every platform.
        let devops = repo_root()
            .join("just")
            .join("devops.just")
            .to_string_lossy()
            .replace('\\', "/");
        write(
            &root.join("justfile"),
            &format!(
                "import '{devops}'\n\n\
                 test *args=\"\":\n    @just _test_all \"{ALPHA} {BETA}\" {{{{ args }}}}\n\n\
                 test-per-package-flags *args=\"\":\n    @just _test_all \"{ALPHA} --features extra; {BETA}\" {{{{ args }}}}\n"
            ),
        );

        crate_at(root, ALPHA);
        crate_at(root, BETA);
        write(&root.join(FAKE_NEXTEST), FAKE_NEXTEST_SCRIPT);

        Self { dir }
    }

    /// The fixture root with `/` separators, the form the recipes' bash expects
    /// on every platform.
    fn root_for_bash(&self) -> String {
        self.root().to_string_lossy().replace('\\', "/")
    }

    /// The variables that point staging at the fixture without asking Cargo,
    /// the shape the WSL archive leg uses.
    fn staging_env(&self) -> Vec<(&'static str, String)> {
        let root = self.root_for_bash();
        vec![
            ("BISCUIT_JUNIT_WORKSPACE_ROOT", root.clone()),
            ("BISCUIT_JUNIT_TARGET_DIR", format!("{root}/target")),
        ]
    }

    /// Where the `ci` profile writes its report, which `_stage_junit` copies.
    fn profile_report(&self) -> PathBuf {
        self.root()
            .join("target")
            .join("nextest")
            .join("ci")
            .join("test-results.xml")
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn stage(&self) -> PathBuf {
        self.root()
            .join("target")
            .join("nextest")
            .join("ci-reports")
    }

    /// Run the fixture area's `test` recipe with a scrubbed environment.
    fn run_test(&self, env: &[(&str, &str)], extra_args: &[&str]) -> Output {
        self.run_recipe("test", env, extra_args)
    }

    fn run_recipe(&self, recipe: &str, env: &[(&str, &str)], extra_args: &[&str]) -> Output {
        let mut cmd = Command::new("just");
        cmd.arg(recipe).args(extra_args).current_dir(self.root());

        // Cargo and nextest export state describing *this* test run. Leaking it
        // into the nested build would redirect the fixture's target directory
        // (and therefore its report) somewhere shared.
        //
        // `BISCUIT_RECIPE_BASH_BIN` stays: it names the host's recipe bash,
        // not this run, and without it the fixture's outer `just` spends a
        // shell start finding that bash again on native Windows.
        for (key, _) in std::env::vars() {
            let leaks = (key.starts_with("BISCUIT_") && key != "BISCUIT_RECIPE_BASH_BIN")
                || key.starts_with("NEXTEST")
                || key.starts_with("CARGO_PKG_")
                || key.starts_with("CARGO_BIN_")
                || key.starts_with("CARGO_MANIFEST")
                || key.starts_with("STAGE_FIXTURE_")
                || key == "CARGO_TARGET_DIR"
                || key == "CARGO_CRATE_NAME"
                || key == "CARGO_PRIMARY_PACKAGE"
                || key == "CARGO_MAKEFLAGS"
                || key == "RUST_TEST_THREADS";
            if leaks {
                cmd.env_remove(key);
            }
        }
        cmd.env("NEXTEST_PROFILE", "ci");
        // A host compile cache (`kache` as `build.rustc-wrapper`) more than
        // doubled the fixture's cold build on macOS (0.24 s to 0.6 s) and is
        // not part of the staging contract. Empty, not unset, so an inherited
        // `RUSTC_WRAPPER` cannot switch it back on; the fixture's
        // `.cargo/config.toml` covers the host config (see `Fixture::new`).
        cmd.env("RUSTC_WRAPPER", "");
        cmd.env("RUSTC_WORKSPACE_WRAPPER", "");
        // Fixed, so `_test` skips its per-package host probe (`_test_threads`
        // runs `sniff` and `jq`, about 0.45 s per package on native Windows);
        // the thread count is not part of the staging contract.
        cmd.env("NEXTEST_TEST_THREADS", "2");
        // A fixture run is never this checkout's run to record, and the switch
        // keeps `_stage_junit` from starting `_record_slow_tests` for nothing.
        cmd.env("BISCUIT_SLOW_TESTS", "off");
        for (key, value) in env {
            cmd.env(key, value);
        }

        cmd.output().unwrap_or_else(|err| {
            panic!("failed to run `just test` in the fixture workspace: {err}")
        })
    }

    fn manifest_records(&self) -> Vec<Record> {
        let path = self.stage().join("manifest.jsonl");
        let raw = fs::read_to_string(&path)
            .unwrap_or_else(|err| panic!("no manifest at {}: {err}", path.display()));
        raw.lines()
            .filter(|line| !line.trim().is_empty())
            .map(Record::parse)
            .collect()
    }

    fn staged_xml(&self, tier: &str, package: &str) -> String {
        let path = self.stage().join(tier).join(format!("{package}.xml"));
        fs::read_to_string(&path)
            .unwrap_or_else(|err| panic!("no staged report at {}: {err}", path.display()))
    }
}

/// Fixture-relative path of the scripted stand-in for `cargo nextest`.
const FAKE_NEXTEST: &str = "fake-nextest.sh";

/// Answers `--version`, and for `run` writes the `ci` profile's report for the
/// package named by the `package(...)` filter `_test` passes, failing that
/// package when `STAGE_FIXTURE_FAIL` names it. The report text matches the
/// shape `cargo nextest` writes.
const FAKE_NEXTEST_SCRIPT: &str = r#"set -euo pipefail
if [[ "${1:-}" == "--version" ]]; then echo "fake-nextest 0.0.0"; exit 0; fi
package=""
previous=""
for arg in "$@"; do
    if [[ "${previous}" == "-E" ]]; then
        package="${arg#package(}"
        package="${package%%)*}"
    fi
    previous="${arg}"
done
[[ -n "${package}" ]] || { echo "fake-nextest: no package() filter in: $*" >&2; exit 2; }
failures=0
failure_xml=""
if [[ "${STAGE_FIXTURE_FAIL:-}" == "${package}" ]]; then
    failures=1
    failure_xml='<failure type="test failure">fixture failing on request</failure>'
fi
dir="${BISCUIT_JUNIT_TARGET_DIR}/nextest/${NEXTEST_PROFILE}"
mkdir -p "${dir}"
cat > "${dir}/test-results.xml" <<XML
<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="2" failures="${failures}" errors="0">
<testsuite name="${package}" tests="2" disabled="0" errors="0" failures="${failures}">
<testcase name="tests::case_one" classname="${package}">${failure_xml}</testcase>
<testcase name="tests::case_two" classname="${package}"></testcase>
</testsuite>
</testsuites>
XML
if (( failures > 0 )); then exit 100; fi
"#;

fn write(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create fixture directory");
    }
    fs::write(path, contents).expect("write fixture file");
}

/// A dependency-free crate with one test, plus one behind the `extra`
/// feature, so the unmocked run can prove that per-package extra args reach
/// only their own package — the mechanism `sniff` (`--features remote`) and
/// `messenger` (`--features desktop`) rely on. Every test is a process start
/// on Windows, so there are no others.
fn crate_at(root: &Path, name: &str) {
    write(
        &root.join(name).join("Cargo.toml"),
        &format!(
            "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2021\"\npublish = false\n\n\
             [features]\nextra = []\n"
        ),
    );
    write(
        &root.join(name).join("src").join("lib.rs"),
        "#[cfg(test)]\nmod tests {\n\
         \x20   #[test]\n\
         \x20   fn case_one() {}\n\n\
         \x20   #[cfg(feature = \"extra\")]\n\
         \x20   #[test]\n\
         \x20   fn case_behind_extra_feature() {}\n\
         }\n",
    );
}

/// One `manifest.jsonl` line, kept as raw JSON text so the tests can assert on
/// the literal encoding as well as the values.
struct Record {
    line: String,
    keys: Vec<String>,
    values: BTreeMap<String, String>,
}

impl Record {
    /// The records are emitted by `jq -c` over flat scalar values, so a
    /// depth-1 scan is sufficient and keeps this crate free of a JSON
    /// dependency.
    fn parse(line: &str) -> Self {
        let body = line
            .trim()
            .strip_prefix('{')
            .and_then(|rest| rest.strip_suffix('}'))
            .unwrap_or_else(|| panic!("manifest line is not a JSON object: {line}"));

        let mut keys = Vec::new();
        let mut values = BTreeMap::new();
        for field in split_top_level(body) {
            let (key, value) = field
                .split_once(':')
                .unwrap_or_else(|| panic!("manifest field has no `:`: {field}"));
            let key = key.trim().trim_matches('"').to_string();
            keys.push(key.clone());
            values.insert(key, value.trim().to_string());
        }

        Self {
            line: line.to_string(),
            keys,
            values,
        }
    }

    /// Raw JSON text of a field — `"L1"` for a string, `0` for a number.
    fn raw(&self, key: &str) -> &str {
        self.values
            .get(key)
            .unwrap_or_else(|| panic!("manifest record has no `{key}`: {}", self.line))
    }

    fn string(&self, key: &str) -> String {
        self.raw(key).trim_matches('"').to_string()
    }
}

/// Split a flat JSON object body on commas that are not inside a string.
fn split_top_level(body: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_string = false;
    let mut escaped = false;

    for ch in body.chars() {
        match ch {
            _ if escaped => {
                escaped = false;
                current.push(ch);
            }
            '\\' if in_string => {
                escaped = true;
                current.push(ch);
            }
            '"' => {
                in_string = !in_string;
                current.push(ch);
            }
            ',' if !in_string => {
                fields.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        fields.push(current);
    }
    fields
}

fn assert_schema(record: &Record) {
    assert_eq!(
        record.keys, MANIFEST_KEYS,
        "manifest key set/order is a fixed contract; got {}",
        record.line
    );
}

// --- contracts -------------------------------------------------------------

/// The one unmocked run: the area recipe, `cargo nextest`, and the JUnit writer.
/// Two passing packages leave two distinct reports and two records. Before
/// staging, the second nextest invocation overwrote the first one's XML.
///
/// The same run carries every contract that needs a real build. Its `;` spec
/// gives one package `--features extra`, and the reports show the feature
/// reached that package's build and no other: `sniff` loses whole Wiremock
/// suites without `--features remote`, and `messenger`'s contract needs
/// `--features desktop`. It runs with the WSL leg's staging paths and also
/// carries the identity contracts: an unset CI environment is reported as `""`, never
/// invented, and a hyphenated package name survives into both the staged file
/// name and the JSON encoding.
#[test]
fn two_package_success_stages_one_report_per_package() {
    let fixture = Fixture::new();
    // The WSL leg's shape: staging is pointed at the workspace rather than
    // asking Cargo four times. Deriving both paths with `cargo metadata` is
    // pinned directly against `_stage_junit_reset` and `_stage_junit` below.
    let env = fixture.staging_env();
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let output = fixture.run_recipe("test-per-package-flags", &env, &[]);
    assert!(
        output.status.success(),
        "fixture area `test-per-package-flags` should pass:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let records = fixture.manifest_records();
    assert_eq!(records.len(), 2, "one record per nextest invocation");
    for record in &records {
        assert_schema(record);
        assert_eq!(record.string("tier"), "L1");
        assert_eq!(record.raw("exit_code"), "0");
        assert_eq!(record.raw("report_present"), "true");
    }
    // The manifest keys on the bare package name, not the invocation's flags.
    assert_eq!(records[0].string("package"), ALPHA);
    assert_eq!(records[1].string("package"), BETA);

    // Each staged document must be the report for its OWN package — the
    // overwrite bug left both names pointing at one package's results.
    let alpha = fixture.staged_xml("L1", ALPHA);
    let beta = fixture.staged_xml("L1", BETA);
    assert!(
        alpha.contains(&format!("<testsuite name=\"{ALPHA}\"")),
        "staged alpha report does not describe alpha:\n{alpha}"
    );
    assert!(
        beta.contains(&format!("<testsuite name=\"{BETA}\"")),
        "staged beta report does not describe beta:\n{beta}"
    );
    assert!(
        alpha.starts_with("<?xml"),
        "staged report must stay a valid document"
    );

    assert!(
        alpha.contains("case_behind_extra_feature"),
        "`--features extra` should have reached {ALPHA}:\n{alpha}"
    );
    assert!(
        !beta.contains("case_behind_extra_feature"),
        "{BETA} was given another package's flags:\n{beta}"
    );

    for record in &records {
        assert_eq!(
            record.raw("environment"),
            "\"\"",
            "an absent CI environment is reported as empty, never invented"
        );
    }

    let beta_record = records
        .iter()
        .find(|record| record.string("package") == BETA)
        .unwrap_or_else(|| panic!("no record for {BETA}"));
    assert!(
        beta_record.line.contains(&format!("\"package\":\"{BETA}\"")),
        "package name should be plain JSON text: {}",
        beta_record.line
    );
    assert_eq!(beta_record.string("xml"), format!("L1/{BETA}.xml"));
    assert!(
        fixture
            .stage()
            .join("L1")
            .join(format!("{BETA}.xml"))
            .is_file(),
        "the `xml` field must name a file that exists"
    );
}

/// A red first package must not cancel the packages after it, both reports
/// must survive, and the area recipe must still fail. This is the defect that
/// left `biscuit-file-cli` untested on Windows with no evidence of the gap.
///
/// The whole recipe chain runs; only `cargo nextest` is the scripted stand-in,
/// because what is under test is how the recipes continue and stage after a
/// non-zero nextest exit, not how nextest reports a failure.
#[test]
fn first_package_failure_still_runs_and_stages_the_rest() {
    let fixture = Fixture::new();
    let mut env = fixture.staging_env();
    // Relative: the recipes run in the fixture root, and a path with a space
    // would be split by `_test`'s `read -r -a`.
    env.push(("BISCUIT_NEXTEST_BIN", format!("bash {FAKE_NEXTEST}")));
    env.push(("STAGE_FIXTURE_FAIL", ALPHA.to_string()));
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let output = fixture.run_test(&env, &[]);
    assert!(
        !output.status.success(),
        "a failing package must make the area recipe fail:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let records = fixture.manifest_records();
    assert_eq!(
        records.len(),
        2,
        "the second package must still run:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    for record in &records {
        assert_schema(record);
        assert_eq!(record.raw("report_present"), "true");
    }

    assert_eq!(records[0].string("package"), ALPHA);
    assert_ne!(
        records[0].raw("exit_code"),
        "0",
        "the failing package's non-zero exit belongs in the manifest"
    );
    assert_eq!(records[1].string("package"), BETA);
    assert_eq!(records[1].raw("exit_code"), "0");

    // The failing package's own report is staged, not discarded…
    let alpha = fixture.staged_xml("L1", ALPHA);
    assert!(
        alpha.contains("<failure") && alpha.contains(&format!("<testsuite name=\"{ALPHA}\"")),
        "the failing package's report should record its failure:\n{alpha}"
    );
    // …and the later package really executed its tests.
    let beta = fixture.staged_xml("L1", BETA);
    assert!(
        beta.contains(&format!("<testsuite name=\"{BETA}\"")) && beta.contains("tests=\"2\""),
        "the package after the failure should have run its tests:\n{beta}"
    );
}

/// `BISCUIT_JUNIT_STAGE_DIR` relocates the staging root; the layout under it is
/// unchanged. The CI rollup uses this to collect reports outside `target/`.
///
/// The same records stamp the environment identity from
/// `BISCUIT_CI_ENVIRONMENT`; the package identity comes from the recipe
/// argument itself, so it always travels with the record. Only `_stage_junit`
/// reads either variable, so the test stages two prepared reports through it
/// directly, the way `_test` calls it after each package.
#[test]
fn the_stage_dir_override_and_the_ci_environment_shape_the_staged_reports() {
    let fixture = Fixture::new();
    let elsewhere = fixture.root().join("collected-reports");
    let elsewhere_text = elsewhere.to_string_lossy().into_owned();
    let mut env = fixture.staging_env();
    env.push(("BISCUIT_JUNIT_STAGE_DIR", elsewhere_text));
    env.push(("BISCUIT_CI_ENVIRONMENT", "ubuntu-latest".to_string()));
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();

    for package in [ALPHA, BETA] {
        let report = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites><testsuite name=\"{package}\" tests=\"2\"></testsuite></testsuites>\n"
        );
        write(&fixture.profile_report(), &report);
        let output = fixture.run_recipe("_stage_junit", &env, &["L1", package, "0", "1"]);
        assert!(
            output.status.success(),
            "staging {package} should succeed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let staged = elsewhere.join("L1").join(format!("{package}.xml"));
        assert_eq!(
            fs::read_to_string(&staged)
                .unwrap_or_else(|err| panic!("no staged report at {}: {err}", staged.display())),
            report,
            "the staged report must be the invocation's report, verbatim"
        );
    }

    assert!(elsewhere.join("manifest.jsonl").is_file());
    assert!(
        !fixture.stage().exists(),
        "the default staging root should be unused when overridden"
    );

    let manifest =
        fs::read_to_string(elsewhere.join("manifest.jsonl")).expect("read the relocated manifest");
    let records: Vec<Record> = manifest
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(Record::parse)
        .collect();
    assert_eq!(records.len(), 2);
    for record in &records {
        assert_schema(record);
        assert_eq!(record.string("environment"), "ubuntu-latest");
        assert_eq!(record.raw("report_present"), "true");
    }
    assert_eq!(records[0].string("package"), ALPHA);
    assert_eq!(records[1].string("package"), BETA);
}

/// Without `BISCUIT_JUNIT_WORKSPACE_ROOT` / `BISCUIT_JUNIT_TARGET_DIR`, the
/// hosted and local shape, both staging recipes derive the target directory
/// and workspace root with `cargo metadata`: the reset discards a stale
/// report, and staging copies the next one under the default root.
#[test]
fn staging_derives_its_paths_from_cargo_metadata_when_none_are_given() {
    let fixture = Fixture::new();
    write(&fixture.profile_report(), "stale");
    let output = fixture.run_recipe("_stage_junit_reset", &[], &[]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(
        !fixture.profile_report().exists(),
        "the reset must find the profile report through `cargo metadata`"
    );

    let report = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites><testsuite name=\"{BETA}\" tests=\"2\"></testsuite></testsuites>\n"
    );
    write(&fixture.profile_report(), &report);
    let output = fixture.run_recipe("_stage_junit", &[], &["L1", BETA, "0", "1"]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(fixture.staged_xml("L1", BETA), report);
    let records = fixture.manifest_records();
    assert_eq!(records.len(), 1);
    assert_schema(&records[0]);
    assert_eq!(records[0].string("package"), BETA);
    assert_eq!(records[0].raw("report_present"), "true");
    assert_eq!(records[0].raw("environment"), "\"\"");
}

/// The staging helper reads `<target>/nextest/<profile>/test-results.xml`. That
/// path is only correct while the repo's `ci` profile keeps writing there.
#[test]
fn repo_ci_profile_writes_the_report_path_staging_expects() {
    let config = fs::read_to_string(repo_root().join(".config").join("nextest.toml"))
        .expect("read .config/nextest.toml");
    let ci_profile = config
        .split_once("[profile.ci]")
        .expect("`.config/nextest.toml` must define a `ci` profile")
        .1;
    assert!(
        ci_profile.contains("junit = { path = \"test-results.xml\" }"),
        "`_stage_junit` copies from `<target>/nextest/<profile>/test-results.xml`; \
         update it alongside any change to the `ci` profile's junit path"
    );
}
