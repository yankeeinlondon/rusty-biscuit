"""Compare controlled downstream Rust test execution with repository_facts."""
from collections import Counter
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
DEPS = HERE.parents[3] / "target/debug/deps"
os.environ["RUSTUP_TOOLCHAIN"] = subprocess.check_output(
    ["rustup", "show", "active-toolchain"], text=True
).split()[0]
PROVIDER = """
pub fn direct() -> i32 { eprintln!("hit:direct"); 7 }

mod inner {
    pub fn original() -> i32 { eprintln!("hit:original"); 7 }
}
pub use inner::original as exposed;

fn private_value() -> i32 { eprintln!("hit:private_value"); 7 }
pub fn wrapper() -> i32 { private_value() }

pub fn deep() -> i32 { eprintln!("hit:deep"); 7 }

pub struct Score(pub i32);
pub trait Value { fn value(&self) -> i32; }
impl Value for Score {
    fn value(&self) -> i32 { eprintln!("hit:value"); self.0 }
}

impl PartialEq for Score {
    fn eq(&self, other: &Self) -> bool { eprintln!("hit:eq"); self.0 == other.0 }
}
impl PartialOrd for Score {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        eprintln!("hit:partial_cmp"); self.0.partial_cmp(&other.0)
    }
}
"""
CONSUMER = """
use provider::{Score, Value};
use provider::exposed as alias;
fn generic<T: Value>(x: T) -> i32 { x.value() }
fn dynamic(x: &dyn Value) -> i32 { x.value() }
fn first() -> i32 { provider::deep() }
fn second() -> i32 { first() }
fn third() -> i32 { second() }

#[test] fn direct_call() { assert_eq!(provider::direct(), 7); }
#[test] fn reexport_call() { assert_eq!(provider::exposed(), 7); }
#[test] fn alias_call() { assert_eq!(alias(), 7); }
#[test] fn wrapper_call() { assert_eq!(provider::wrapper(), 7); }
#[test] fn shallow_call() { assert_eq!(provider::deep(), 7); }
#[test] fn deep_call() { assert_eq!(third(), 7); }
#[test] fn generic_call() { assert_eq!(generic(Score(7)), 7); }
#[test] fn dynamic_call() { assert_eq!(dynamic(&Score(7)), 7); }
#[test] fn trait_call() { assert_eq!(Score(7).value(), 7); }
#[test] fn ufcs_call() { assert_eq!(<Score as Value>::value(&Score(7)), 7); }
#[test] fn equality() { assert!(Score(7) == Score(7)); }
#[test] fn method_eq() { assert!(Score(7).eq(&Score(7))); }
#[test] fn comparison() { assert!(Score(7) > Score(6)); }
#[test] fn method_cmp() { assert!(Score(7).partial_cmp(&Score(6)).unwrap().is_gt()); }
#[test] fn qualified_eq() { assert!(provider::Score::eq(&Score(7), &Score(7))); }
#[test] fn qualified_trait() { assert_eq!(provider::Score::value(&Score(7)), 7); }
#[test] fn unrelated() { assert_eq!(Score(7).0, 7); }
"""
if "--without-qualified" in sys.argv:
    CONSUMER = "\n".join(line for line in CONSUMER.splitlines() if "fn qualified_" not in line) + "\n"
SYMBOLS = ["direct", "original", "private_value", "deep", "value", "eq", "partial_cmp"]


def run(*command, **env):
    return subprocess.check_output(command, cwd=repo, text=True, env={**os.environ, **env})


def prepare():
    repo.mkdir()
    (repo / "Cargo.toml").write_text('[workspace]\nmembers=["provider","consumer"]\nresolver="3"\n')
    for package, content in [("provider", PROVIDER), ("consumer", CONSUMER)]:
        src = repo / package / "src"
        src.mkdir(parents=True)
        (src / "lib.rs").write_text(content)
        manifest = f'[package]\nname="{package}"\nversion="0.1.0"\nedition="2024"\n'
        if package == "consumer":
            manifest += '[dependencies]\nprovider={path="../provider"}\n'
        (src.parent / "Cargo.toml").write_text(manifest)
    run("git", "init", "-q")
    run("git", "add", ".")
    tree = run("git", "write-tree").strip()
    baseline = run("git", "-c", "user.email=fixture@example.invalid", "-c", "user.name=fixture",
                   "commit-tree", tree, "-m", "fixture").strip()
    (repo / ".git/HEAD").write_text(baseline + "\n")


def execute():
    rlib = scratch / "libprovider.rlib"
    run("rustc", "--edition=2024", "--crate-type=rlib", "--crate-name=provider",
        "provider/src/lib.rs", "-o", rlib)
    suite = scratch / "suite"
    run("rustc", "--test", "--edition=2024", "--extern", f"provider={rlib}",
        "consumer/src/lib.rs", "-o", suite)
    tests = {}
    for row in run(suite, "--list").splitlines():
        if row.endswith(": test"):
            test = row.split(":")[0]
            result = subprocess.run([suite, "--exact", test, "--nocapture"],
                                    check=True, capture_output=True, text=True, cwd=repo)
            assert "1 passed" in result.stdout
            tests[test] = set(result.stderr.splitlines())
    assert len(tests) == CONSUMER.count("#[test]")
    return tests


with TemporaryDirectory() as tmp:
    scratch = Path(tmp)
    repo = scratch / "fixture"
    prepare()
    tests = execute()
    probe = scratch / "probe"
    tree = Path(os.environ.get("TREE_HUGGER_RLIB", DEPS / "libtree_hugger-1608a32dcda29c28.rlib")).resolve()
    sniff = Path(os.environ.get("SNIFF_RLIB", DEPS / "libsniff-25278ad0a0aaedcd.rlib")).resolve()
    run("rustc", "--edition=2024", "-L", f"dependency={tree.parent}", "--extern",
        f"tree_hugger={tree}", "--extern", f"sniff={sniff}", HERE / "cross_probe.rs", "-o", probe)
    totals = {d: Counter() for d in ("3", "8")}
    print("depth\tsymbol\tdepth_limit\tname_only\townerless\tplacement\tcoverage\tselected\tmissed\textra")
    for symbol in SYMBOLS:
        observed = {test for test, hits in tests.items() if f"hit:{symbol}" in hits}
        assert observed
        marker = f'eprintln!("hit:{symbol}");'
        (repo / "provider/src/lib.rs").write_text(PROVIDER.replace(marker, marker + " let _probe = 1;"))
        records = run(probe).splitlines()
        assert len(records) == 2
        for record in records:
            depth, name, *gaps, limits, names = record.split("\t")
            assert symbol in name
            selected = {entry.split(":")[0] for entry in names.split(",") if entry}
            assert selected <= tests.keys()
            flagged = any(map(int, gaps)) or limits != "[]" or "NameOnly" in names
            retained = tests.keys() if flagged or not selected else selected
            guarded = tests.keys() if name.startswith("Score::") else retained
            missed = len(observed - selected)
            totals[depth].update(pairs=len(tests), observed=len(observed), predictions=len(selected),
                                 hits=len(observed & selected), retained=len(retained),
                                 fallback_misses=len(observed - retained),
                                 flagged_misses=missed if flagged else 0,
                                 silent_misses=0 if flagged else missed,
                                 guarded=len(guarded), guarded_misses=len(observed - guarded))
            print(record, ",".join(sorted(observed-selected)), ",".join(sorted(selected-observed)), sep="\t")
    for depth, summary in totals.items():
        print(depth, dict(summary), file=sys.stderr)
