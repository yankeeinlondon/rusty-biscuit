#!/usr/bin/env bash
# Rehearse the Rust CI planner's deployment against fixtures.
#
# Run export-patches.sh first. This script builds a fixture copy of the
# handoff baseline in a temporary directory (git archive + git init, never a
# worktree), then walks the deployment: bootstrap, the bootstrap's own build
# and tests, trusted asset and pin installation from a mock Release built from
# the bootstrap, the protected sweep certificate, cutover, conflict retry, and
# the coordinated rollback (rollback.patch, with a matching historical scope
# receipt present). Every step prints PASS or FAIL; the first failure
# stops the run. FINDING lines report verified facts a reviewer must decide
# on; they never fail the run.
#
# Nothing here touches the main checkout's index, refs, remotes, or target/,
# any credential, R2, or a release. All Rust is compiled from the bootstrap
# tree, in a build copy and a Cargo target directory that persist outside the
# repository so a rerun is warm. Cargo keys workspace crates by their absolute
# path, so each build copy (the bootstrap's, and the rollback's) lives at one
# fixed path and is re-extracted only when its tree changes (or the copy was
# modified).
#
# Usage: rehearse.sh
#   KEEP=1                       keep the temporary directory
#   REHEARSE_TARGET=<dir>        Cargo target directory (default ~/.cache/rb-rehearse-target)
#   REHEARSE_SRC=<dir>           bootstrap build copy (default ~/.cache/rb-rehearse-src)
#   REHEARSE_ROLLBACK_SRC=<dir>  rollback build copy (default ~/.cache/rb-rehearse-rollback-src)
set -Eeuo pipefail
export GIT_TERMINAL_PROMPT=0 LC_ALL=C PYTHONDONTWRITEBYTECODE=1
unset CDPATH

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
REPO=$(git -C "$HERE" rev-parse --show-toplevel)
for file in trees.env bootstrap.patch cutover.patch rollback.patch rollback-hunks.patch; do
    [ -s "$HERE/$file" ] || { echo "rehearse: $file is missing; run export-patches.sh first" >&2; exit 2; }
done
# shellcheck source=/dev/null
. "$HERE/trees.env"

STARTED=$(date +%s)
T=$(mktemp -d "${TMPDIR:-/tmp}/rb-rehearse.XXXXXX")
T=$(cd "$T" && pwd -P)
COPY="$T/copy"
LOGS="$T/logs"
mkdir -p "$COPY" "$LOGS"
CURRENT=setup

finish() {
    local status=$?
    trap - ERR
    if [ "$status" -ne 0 ]; then
        echo "FAIL $CURRENT: stopped (exit $status); logs in $LOGS" >&2
        KEEP=1
    fi
    if [ "${KEEP:-0}" = 1 ]; then
        echo "kept $T"
    else
        chmod -R u+w "$T" 2>/dev/null || true
        rm -rf "$T"
    fi
    echo "total runtime: $(($(date +%s) - STARTED)) s"
    exit "$status"
}
trap finish EXIT
trap 'echo "FAIL $CURRENT: command failed at line $LINENO: $BASH_COMMAND" >&2' ERR

step() { CURRENT=$1; echo; echo "== $1: $2"; }
pass() { echo "PASS $CURRENT: $*"; }
fail() { echo "FAIL $CURRENT: $*" >&2; exit 1; }
finding() { echo "FINDING $CURRENT: $*"; }
info() { echo "  $*"; }
# Run a command with its output in a log; show the log's tail if it fails.
logged() {
    local name=$1
    shift
    if ! "$@" >"$LOGS/$name.log" 2>&1; then
        tail -n 40 "$LOGS/$name.log" >&2
        fail "$name exited nonzero (log above)"
    fi
}
# Git in the copy, with no user or system configuration and no hooks.
cg() {
    GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 \
        git -C "$COPY" -c core.hooksPath=/dev/null -c core.autocrlf=false -c core.quotePath=false "$@"
}
# The copy's index tree, after requiring the work tree to match the index.
copy_tree() {
    cg diff --quiet || fail "tracked files in the copy differ from its index: $(cg diff --name-only | head -5)"
    cg write-tree
}
nextest_summary() {
    # "N tests run: N passed" or fail.
    local log=$1 expected=$2 line
    line=$(grep -E "Summary \[" "$log" | tail -n 1)
    info "$line"
    case "$line" in
        *" $expected tests run: $expected passed"* | *" $expected test run: $expected passed"*) ;;
        *) fail "expected $expected tests to run and pass" ;;
    esac
}
nextest_all() {
    # "N tests run: N passed" with N > 0, or fail. Prints the summary line.
    local log=$1 line
    line=$(grep -E "Summary \[" "$log" | tail -n 1)
    info "$line"
    echo "$line" | grep -Eq ' ([1-9][0-9]*) tests? run: \1 passed' || fail "$(basename "$log" .log): not every test passed"
}

# ---------------------------------------------------------------------------
step setup "fixture copy of the handoff baseline ${BASELINE:0:9}"
CACHE_TARGET=${REHEARSE_TARGET:-$HOME/.cache/rb-rehearse-target}
SRC=${REHEARSE_SRC:-$HOME/.cache/rb-rehearse-src}
ROLLBACK_SRC=${REHEARSE_ROLLBACK_SRC:-$HOME/.cache/rb-rehearse-rollback-src}
mkdir -p "$CACHE_TARGET" "$(dirname "$SRC")" "$(dirname "$ROLLBACK_SRC")"
CACHE_TARGET=$(cd "$CACHE_TARGET" && pwd -P)
SRC="$(cd "$(dirname "$SRC")" && pwd -P)/$(basename "$SRC")"
ROLLBACK_SRC="$(cd "$(dirname "$ROLLBACK_SRC")" && pwd -P)/$(basename "$ROLLBACK_SRC")"
[ "$SRC" != "$ROLLBACK_SRC" ] || fail "REHEARSE_SRC and REHEARSE_ROLLBACK_SRC are one directory"
for dir in "$CACHE_TARGET" "$SRC" "$ROLLBACK_SRC"; do
    case "$dir/" in "$REPO/"*) fail "$dir is inside the repository; the rehearsal never builds there" ;; esac
done
export CARGO_TARGET_DIR="$CACHE_TARGET"
git -C "$REPO" archive --format=tar "$BASELINE" | tar -xf - -C "$COPY"
cg init -q --template=
cg add -A -f .
[ "$(copy_tree)" = "$BASELINE_TREE" ] || fail "the archived copy is not the baseline tree"
pass "copy tree $BASELINE_TREE equals the baseline; Cargo target $CACHE_TARGET"

# ---------------------------------------------------------------------------
step a "apply bootstrap.patch"
cg apply --check "$HERE/bootstrap.patch"
cg apply --index "$HERE/bootstrap.patch"
got=$(copy_tree)
[ "$got" = "$BOOTSTRAP_TREE" ] || fail "tree $got, expected $BOOTSTRAP_TREE"
pass "tree $got equals the exported bootstrap tree"

# ---------------------------------------------------------------------------
step b "bootstrap assertions"
cd "$COPY"
[ -f scripts/ci/affected_scope.py ] || fail "the Python planner is missing"
for caller in .github/workflows/ci.yml .github/workflows/release-publication.yml just/ci-local.just \
    scripts/ci/release_path.py scripts/ci/seed.py scripts/cross-check.sh scripts/ci-push/review.rs; do
    grep -q "affected_scope.py" "$caller" || fail "$caller no longer runs the Python planner"
done
pass "every planner caller still runs scripts/ci/affected_scope.py"

grep -qF "git fetch origin '+refs/notes/ci-local/scope:refs/notes/ci-local/scope'" .github/workflows/ci.yml \
    || fail "ci.yml no longer fetches the scope note"
grep -q "local_evidence.py scope-verify" .github/workflows/ci.yml || fail "ci.yml no longer verifies scope receipts"
grep -q 'SCOPE_NOTES_REF = ' scripts/ci/local_evidence.py || fail "local_evidence.py lost the scope ref"
grep -q '"scope-record"' scripts/ci-push/review.rs || fail "the hook no longer records scope receipts"
grep -q 'fn publish_scope_note' scripts/ci-push/mod.rs || fail "the hook no longer publishes scope notes"
# The evidence client loses its scope port (scope.rs, `scope-record`,
# `scope-verify`) in the bootstrap. Scope receipts stay with the Python above;
# nothing live may call the client for them.
[ ! -e evidence-client/lib/src/scope.rs ] || fail "the bootstrap still carries evidence-client's scope port"
if grep -rqsE 'evidence-client[^|;]* scope-(record|verify)|evidence_client::scope' .github just scripts tools; then
    fail "a live path calls evidence-client's removed scope commands"
fi
pass "the scope note is still fetched, verified (ci.yml), recorded and published (hook), all through local_evidence.py"

if grep -rqs "setup-ci-planner\|ci-planner\.sh\|BISCUIT_CI_PLANNER" .github/workflows just; then
    fail "a bootstrap workflow or recipe already consumes the Rust planner"
fi
[ ! -e .github/ci/ci-planner-pin.json ] || fail "the bootstrap carries a planner pin"
[ ! -e scripts/ci/ci-planner.sh ] || fail "the bootstrap carries the planner launcher"
pass "no workflow or recipe installs or runs the Rust planner; no pin, no launcher"

grep -q "steps.plan_aware.outcome == 'success'" .github/workflows/evidence-maintenance.yml ||
    fail "the bootstrap's sweep does not require a plan-aware client"
pass "the bootstrap's evidence-maintenance.yml sweeps only with a plan-aware client"
python3 -I - "$COPY" <<'PY' || fail "a release or distribution registration is missing"
import ast, json, re, sys, tomllib
from pathlib import Path
root = Path(sys.argv[1])
def constant(path, name):
    for node in ast.parse((root / path).read_text()).body:
        targets = getattr(node, "targets", None) or ([node.target] if isinstance(node, ast.AnnAssign) else [])
        if any(getattr(t, "id", None) == name for t in targets):
            return node.value
    raise SystemExit(f"{path}: no {name}")
def strings(node):
    return {n.value for n in ast.walk(node) if isinstance(n, ast.Constant) and isinstance(n.value, str)}
checks = {}
plz = tomllib.loads((root / "release-plz.toml").read_text())
checks["release-plz.toml opts ci-planner-cli in"] = any(
    p.get("name") == "ci-planner-cli" and p.get("release") is True for p in plz.get("package", []))
checks["APPROVED_RELEASE_SET names ci-planner-cli"] = "ci-planner-cli" in strings(
    constant("scripts/ci/release_path.py", "APPROVED_RELEASE_SET"))
def entries(value):
    if isinstance(value, dict):
        yield value
        for item in value.values():
            yield from entries(item)
    elif isinstance(value, list):
        for item in value:
            yield from entries(item)
rollout = json.loads((root / ".github/distribution/rollout.json").read_text())
checks["rollout.json has the pending ci-planner-cli live-release"] = any(
    e.get("package") == "ci-planner-cli" and e.get("name") == "live-release" for e in entries(rollout))
block = re.search(r"\n    ci-planner-cli:\n        \{(.*?)\}", (root / "docs/deployment.yaml").read_text(), re.S)
checks["deployment.yaml approves ci-planner-cli with every channel off"] = bool(block) and \
    re.findall(r"(\w+): true", block.group(1)) == ["approved"]
checks["distribution ROSTER/ASSETS_ONLY/PACKAGE_TARGETS"] = all(
    "ci-planner-cli" in strings(constant("scripts/ci/distribution.py", name))
    for name in ("ROSTER", "ASSETS_ONLY", "PACKAGE_TARGETS"))
checks["Rust planner allowlist (policy/toolchain.rs)"] = '"ci-planner-cli", "evidence-client-cli"' in (
    root / "ci-planner/lib/src/policy/toolchain.rs").read_text()
for path in ("scripts/Cargo.toml", "ci-planner/lib/src/tables/suite_registry.json", "scripts/ci/affected_scope.py",
             "scripts/ci/test_affected_scope.py", "ci-planner/lib/tests/l1/policy.rs"):
    checks[f"{path} registers test_setup_ci_planner.py"] = '"test_setup_ci_planner.py"' in (root / path).read_text()
for name, ok in checks.items():
    print(f"  {'ok  ' if ok else 'MISS'} {name}")
sys.exit(0 if all(checks.values()) else 1)
PY
pass "ci-planner-cli is registered for release and distribution, and its setup suite is registered"
cd "$T"

# ---------------------------------------------------------------------------
step b2 "bootstrap build and test (the release tree compiles and passes its own suites)"
# A build copy: one tree at a fixed path, reused only while its tracked and
# unignored files are still exactly that tree. Tests leave ignored output
# there (target/ fixtures, __pycache__), which no build reads. A fresh copy is
# extracted from the fixture copy, whose index must then be that tree.
build_copy() { # <dir> <tree> <label>
    local dir=$1 tree=$2 reuse=0
    bg() {
        GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 \
            git -C "$dir" -c core.hooksPath=/dev/null -c core.autocrlf=false -c core.quotePath=false "$@"
    }
    if [ -d "$dir/.git" ] && [ "$(cat "$dir/.git/rehearse-tree" 2>/dev/null)" = "$tree" ]; then
        bg read-tree "$tree" && bg add -A . && [ "$(bg write-tree)" = "$tree" ] && reuse=1
    fi
    if [ "$reuse" = 1 ]; then
        info "reusing the build copy $dir"
    else
        [ "$(cg write-tree)" = "$tree" ] || fail "the fixture copy's index is not the $3 tree"
        chmod -R u+w "$dir" 2>/dev/null || true
        rm -rf "$dir"
        mkdir -p "$dir"
        cg checkout-index -a -f --prefix="$dir/"
        bg init -q --template=
        bg add -A -f .
        [ "$(bg write-tree)" = "$tree" ] || fail "the build copy is not the $3 tree"
        echo "$tree" >"$dir/.git/rehearse-tree"
        info "extracted the $3 tree into the build copy $dir"
    fi
}
build_copy "$SRC" "$BOOTSTRAP_TREE" bootstrap
B_STARTED=$(date +%s)
in_src() { (cd "$SRC" && "$@"); }
RELEASED=(-p ci-planner -p ci-planner-cli -p evidence-client -p evidence-client-cli)
logged b2-nextest in_src cargo nextest run --locked "${RELEASED[@]}" --no-fail-fast
nextest_all "$LOGS/b2-nextest.log"
pass "ci-planner, ci-planner-cli, evidence-client, evidence-client-cli: every L1 test passes"
# `just reference-replay` (ci-planner/justfile) is exactly this command.
logged b2-replay in_src cargo nextest run --locked -p ci-planner -E 'test(/^reference::/)'
nextest_all "$LOGS/b2-replay.log"
pass "the Rust corpus replay (just reference-replay) passes: the bootstrap's select is the implemented planner"
logged b2-clippy in_src cargo clippy --locked "${RELEASED[@]}" --all-targets -- -D warnings
pass "clippy -D warnings is clean over the four packages, all targets (the holdback leaves no dead test code)"
# repo-deps (scripts/) is baseline code that links the final evidence-client.
logged b2-repo-deps-check in_src cargo check --locked -p repo-deps --all-targets
SLOW='test(/(^|::)level2_/) | test(/(^|::)level3_/) | test(/(^|::)browser_/) | test(/(^|::)real_/) | test(/(^|::)slow_/)'
logged b2-repo-deps in_src cargo nextest run --locked -p repo-deps --no-fail-fast -E "!($SLOW)"
nextest_all "$LOGS/b2-repo-deps.log"
pass "repo-deps (ci-push, ci-build, ci-rollup at the baseline) compiles against the final evidence-client and its L1 tests (slow set excluded, as in .config/nextest.toml) pass"
# The bootstrap carries a hunk of the workflow contracts, which also read
# evidence-client/lib/src/hosted.rs and the sweep guard's workflow.
logged b2-contracts in_src cargo nextest run --locked -p test-toolkit --test ci_workflow_contracts --no-fail-fast
nextest_all "$LOGS/b2-contracts.log"
pass "tools/test-toolkit ci_workflow_contracts pass against the bootstrap's workflows and final evidence-client"
info "Rust build and tests: $(($(date +%s) - B_STARTED)) s"

# The Python suites run in the fixture copy (same tree), so the build copy
# stays pristine for reuse. The corpus replay answers every `ci-build key`
# call from its tapes, but the planner first requires BISCUIT_CI_BUILD_BIN
# (target/debug/ci-build) to be a file; this one is built from the bootstrap.
logged b2-ci-build in_src cargo build --locked -q -p repo-deps --no-default-features --features build-tools --bin ci-build
cd "$COPY"
mkdir -p target/debug
ln -sf "$CACHE_TARGET/debug/ci-build" target/debug/ci-build
P_STARTED=$(date +%s)
suite() { # <log> <suite file>
    logged "$1" python3 scripts/ci/suite_runner.py "$2"
    info "$2: $(grep -E '^Ran [0-9]+ tests' "$LOGS/$1.log")"
}
suite b2-affected-scope test_affected_scope.py
suite b2-setup-ci-planner test_setup_ci_planner.py
suite b2-release-path test_release_path.py
# The distribution suites need the pinned PyYAML and semver, as in CI.
logged b2-distribution bash scripts/distribution/pinned-python.sh bash -c \
    '"$PYTHON" scripts/ci/test_distribution.py && "$PYTHON" scripts/distribution/test_inspect.py'
info "test_distribution.py + test_inspect.py: $(grep -E '^Ran [0-9]+ tests' "$LOGS/b2-distribution.log" | tr '\n' ' ')"
driver=tools/test-toolkit/tests/fixtures/release_path/driver.py
cases=$(python3 "$driver" "$COPY" --list)
# shellcheck disable=SC2086 # one argument per case name
logged b2-release-driver python3 "$driver" "$COPY" $cases
info "release_path driver: $(grep -c '^ok ' "$LOGS/b2-release-driver.log") cases ok"
logged b2-reference-check python3 -I ci-planner/tests/fixtures/reference/capture.py --check
info "Python corpus replay (capture.py --check): $(grep -c '^ok ' "$LOGS/b2-reference-check.log") cases ok"
info "Python suites: $(($(date +%s) - P_STARTED)) s"
pass "the bootstrap's Python planner suite, setup and release suites, release driver, and Python corpus replay pass"
cd "$T"

# ---------------------------------------------------------------------------
step c "trusted asset and pin installation from a mock Release built from the bootstrap"
logged c-build in_src cargo build --locked -p ci-planner-cli -p evidence-client-cli
BIN="$CACHE_TARGET/debug/ci-planner"
[ -x "$BIN" ] || fail "no built planner at $BIN"
VERSION=$("$BIN" --version | awk '{print $2}')
TAG="ci-planner-cli-v$VERSION"
RELEASE="$T/release"
DOWNLOADS="$RELEASE/yankeeinlondon/rusty-biscuit/releases/download/$TAG"
INPUTS="$T/pin-inputs"
mkdir -p "$DOWNLOADS" "$INPUTS"
COMMIT=$(git -C "$REPO" rev-parse HEAD)
python3 -I - "$COPY/.github/actions/setup-ci-planner/install.py" "$BIN" "$VERSION" "$COMMIT" "$DOWNLOADS" "$INPUTS" <<'PY'
"""The Release a published ci-planner-cli would have: four archives (the
host's holds the real binary, the others a stub that is never installed),
the provenance asset, the API's Release document, and the binary's own
compatibility report."""
import hashlib, importlib.util, io, json, platform, subprocess, sys, tarfile
from pathlib import Path
installer, binary, version, commit, downloads, inputs = sys.argv[1:]
spec = importlib.util.spec_from_file_location("install", installer)
install = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = install
spec.loader.exec_module(install)
downloads, inputs = Path(downloads), Path(inputs)
host = install.runner_target(platform.system(), platform.machine())
tag = f"{install.PACKAGE}-v{version}"
def archive(target, program):
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w:xz", format=tarfile.PAX_FORMAT) as tar:
        root = f"{install.PACKAGE}-{target}"
        directory = tarfile.TarInfo(f"{root}/"); directory.type, directory.mode = tarfile.DIRTYPE, 0o755
        tar.addfile(directory)
        for name, data, mode in (("ci-planner", program, 0o755), ("LICENSE", b"AGPL-3.0-only\n", 0o644),
                                 ("README.md", b"# ci-planner\n", 0o644)):
            member = tarfile.TarInfo(f"{root}/{name}"); member.size, member.mode = len(data), mode
            tar.addfile(member, io.BytesIO(data))
    return buffer.getvalue()
sha = lambda data: hashlib.sha256(data).hexdigest()
real = Path(binary).read_bytes()
stub = b"#!/bin/sh\necho 'stub for a target this host does not run' >&2\nexit 2\n"
archives = {t: archive(t, real if t == host else stub) for t in install.TARGETS}
for target, data in archives.items():
    (downloads / install.archive_name(install.PACKAGE, target)).write_bytes(data)
provenance = {
    "schema_version": 1, "package": install.PACKAGE, "command": install.COMMAND, "version": version,
    "tag": tag, "commit": commit, "source": f"https://github.com/{install.REPOSITORY}/tree/{tag}",
    "tools": {"dist": "mock", "rustc": "mock"},
    "targets": [{"target": t, "archive": install.archive_name(install.PACKAGE, t)} for t in install.TARGETS],
    "assets": sorted([{"name": install.archive_name(install.PACKAGE, t), "size": len(d), "sha256": sha(d)}
                      for t, d in archives.items()]
                     + [{"name": install.archive_name(install.PACKAGE, t) + ".sha256", "size": 90, "sha256": None}
                        for t in install.TARGETS]
                     + [{"name": f"{install.PACKAGE}-installer.sh", "size": 4000, "sha256": None},
                        {"name": "sha256.sum", "size": 400, "sha256": None}], key=lambda a: a["name"]),
}
provenance_bytes = (json.dumps(provenance, indent=2, sort_keys=True) + "\n").encode()
(downloads / install.PROVENANCE_NAME).write_bytes(provenance_bytes)
(inputs / "provenance.json").write_bytes(provenance_bytes)
assets = [{"id": 1, "name": install.PROVENANCE_NAME, "size": len(provenance_bytes),
           "digest": f"sha256:{sha(provenance_bytes)}"}]
assets += [{"id": 2 + i, "name": install.archive_name(install.PACKAGE, t), "size": len(d),
            "digest": f"sha256:{sha(d)}", "state": "uploaded"} for i, (t, d) in enumerate(archives.items())]
release = {"id": 987654, "url": f"https://api.github.com/repos/{install.REPOSITORY}/releases/987654",
           "tag_name": tag, "draft": False, "prerelease": False, "assets": assets}
(inputs / "release.json").write_text(json.dumps(release, indent=2) + "\n")
(inputs / "compatibility.json").write_bytes(
    subprocess.run([binary, "compatibility", "--json"], check=True, capture_output=True).stdout)
(inputs / "host-target").write_text(host)
print(f"  mock Release {tag}: {len(archives)} archives, host {host}, binary {len(real)} bytes")
PY
HOST_TARGET=$(cat "$INPUTS/host-target")
generate() {
    python3 -I "$1/scripts/ci/ci_planner_pin.py" generate --provenance "$INPUTS/provenance.json" \
        --compatibility "$INPUTS/compatibility.json" --release "$INPUTS/release.json" \
        --commit "$COMMIT" --archives "$DOWNLOADS" --out "$2"
}

# The release tree's planner carries every subcommand the cutover's ci.yml runs.
for command in select apply context resolve project compatibility; do
    "$BIN" "$command" --help >/dev/null 2>&1 || fail "the bootstrap-built ci-planner has no '$command' subcommand"
done
pass "the bootstrap-built ci-planner $VERSION has select, apply, context, resolve, project, and compatibility"

PIN="$T/ci-planner-pin.json"
logged c-generate generate "$COPY" "$PIN"
logged c-generate-again generate "$COPY" "$T/ci-planner-pin.again.json"
cmp -s "$PIN" "$T/ci-planner-pin.again.json" || fail "two generations of the same inputs differ"
pass "pin generated from the mock provenance by the bootstrap tree's own ci_planner_pin.py; regeneration is byte-identical"
logged c-check python3 -I "$COPY/scripts/ci/ci_planner_pin.py" check "$PIN"
pass "pin check: $(cat "$LOGS/c-check.log")"

install_planner() { # <pin> <release root> <dest> <name>
    : >"$T/$4.path"
    : >"$T/$4.env"
    env -u GH_TOKEN -u GITHUB_TOKEN GITHUB_PATH="$T/$4.path" GITHUB_ENV="$T/$4.env" \
        python3 -I "$COPY/.github/actions/setup-ci-planner/install.py" \
        --pin "$1" --dest "$3" --base-url "file://$2" >"$LOGS/$4.log" 2>&1
}
install_planner "$PIN" "$RELEASE" "$T/toolcache" c-install || { cat "$LOGS/c-install.log" >&2; fail "install"; }
INSTALLED=$(sed -n 's/^BISCUIT_CI_PLANNER=//p' "$T/c-install.env")
[ -x "$INSTALLED" ] || fail "BISCUIT_CI_PLANNER names no executable"
cmp -s "$INSTALLED" "$BIN" || fail "the installed binary is not the released one"
info "$(cat "$LOGS/c-install.log")"
install_planner "$PIN" "$RELEASE" "$T/toolcache" c-reinstall
grep -q " reused at " "$LOGS/c-reinstall.log" || fail "a second install did not reuse the verified one"
pass "install.py verified size, SHA-256, --version and compatibility, exported BISCUIT_CI_PLANNER; a rerun reuses it"

SHIMS="$T/shims"
mkdir -p "$SHIMS" "$T/home"
: >"$T/shim.log"
for tool in cargo rustc rustup git python3 python ci-build; do
    printf '#!/bin/sh\necho "%s $*" >>"%s"\nexit 3\n' "$tool" "$T/shim.log" >"$SHIMS/$tool"
    chmod +x "$SHIMS/$tool"
done
bare() { env -i PATH="$SHIMS" HOME="$T/home" "$INSTALLED" "$@"; }
[ "$(bare --version)" = "ci-planner $VERSION" ] || fail "--version"
bare compatibility --json >"$T/smoke-compatibility.json"
python3 -I - "$PIN" "$T/smoke-compatibility.json" <<'PY' || fail "the installed binary's compatibility is not the pinned one"
import json, sys
pin, seen = (json.load(open(path)) for path in sys.argv[1:])
sys.exit(0 if pin["compatibility"] == seen else 1)
PY
bare project --plan "$COPY/ci-planner/tests/fixtures/reference/cases/pr-docs-hook/plan.json" >"$T/smoke-projection.json"
[ -s "$T/smoke-projection.json" ] || fail "project printed nothing"
[ ! -s "$T/shim.log" ] || fail "the installed planner ran a toolchain shim: $(cat "$T/shim.log")"
pass "toolchain-free smoke (PATH only failing cargo/rustc/rustup/git/python shims): --version, compatibility, project; no shim ran"

rejected() { # <name> <expected kind>
    grep -q "setup-ci-planner: $2" "$LOGS/$1.log" || { cat "$LOGS/$1.log" >&2; fail "$1: expected '$2'"; }
    [ ! -s "$T/$1.env" ] || fail "$1 exported $(cat "$T/$1.env")"
    [ ! -e "$T/$1-cache/ci-planner/$VERSION/$HOST_TARGET" ] || fail "$1 left an installed directory"
    info "$1: $(sed -n 's/^setup-ci-planner: //p' "$LOGS/$1.log" | cut -c1-150)"
}
cp -R "$RELEASE" "$T/release-tampered"
python3 -I - "$T/release-tampered/yankeeinlondon/rusty-biscuit/releases/download/$TAG/ci-planner-cli-$HOST_TARGET.tar.xz" <<'PY'
import sys
path = sys.argv[1]
data = bytearray(open(path, "rb").read())
data[len(data) // 2] ^= 0xFF   # same size, different SHA-256
open(path, "wb").write(bytes(data))
PY
if install_planner "$PIN" "$T/release-tampered" "$T/c-tampered-cache" c-tampered; then fail "a tampered archive installed"; fi
rejected c-tampered "digest mismatch"
python3 -I - "$PIN" "$T/pin-wrong-compatibility.json" <<'PY'
import json, sys
pin = json.load(open(sys.argv[1]))
pin["compatibility"]["implementation_sha256"] = "00" * 32
json.dump(pin, open(sys.argv[2], "w"), indent=2, sort_keys=True)
PY
logged c-check-wrong python3 -I "$COPY/scripts/ci/ci_planner_pin.py" check "$T/pin-wrong-compatibility.json"
if install_planner "$T/pin-wrong-compatibility.json" "$RELEASE" "$T/c-compat-cache" c-compat; then
    fail "a pin naming another build's compatibility installed"
fi
rejected c-compat "compatibility mismatch"
pass "a tampered archive and a wrong compatibility report both fail the install before anything is exported, so no plan can follow"

# ---------------------------------------------------------------------------
step d "protected sweep certificate (evidence-client L1 fake store, bootstrap source)"
# The sweep in production step 2 runs the plan-aware client released from the
# bootstrap. Its own guard in the bootstrap's evidence-maintenance.yml must
# accept that client's compatibility report.
EC="$CACHE_TARGET/debug/evidence-client"
[ -x "$EC" ] || fail "no bootstrap-built evidence-client at $EC"
guard=$(sed -n "s/^ *| jq -e '\(.*\)' >\/dev\/null; then\$/\1/p" "$COPY/.github/workflows/evidence-maintenance.yml")
[ "$(printf '%s\n' "$guard" | grep -c .)" = 1 ] || fail "expected one jq guard in evidence-maintenance.yml, found: $guard"
"$EC" compatibility >"$T/evidence-client-compatibility.json"
jq -e "$guard" "$T/evidence-client-compatibility.json" >/dev/null ||
    fail "the bootstrap's sweep guard refuses the bootstrap-built evidence-client ($guard)"
pass "the bootstrap-built evidence-client passes the bootstrap's sweep guard: $guard"
# The CLI accepts only an https:// R2 endpoint (`config::check_endpoint`), so
# it cannot target a local store; the library's L1 MemoryStore runs the same
# `certify_retention` sweep the protected workflow runs.
D_FILTER='test(=retention_plans::plans_cited_only_by_digest_are_kept)
 | test(=retention_plans::a_plan_supersession_survives_in_the_stored_sweep_and_certificate)
 | test(=retention_plans::a_selection_is_kept_until_its_lookup_is_gone_for_two_sweeps)
 | test(=retention_plans::a_lookup_written_during_the_sweep_keeps_the_selection)
 | test(=retention_plans::a_partial_listing_of_plans_deletes_nothing)
 | test(=retention_plans::an_unreadable_lookup_protects_every_plan_and_nothing_else)
 | test(=retention_plans::conflict_markers_are_never_deleted)
 | test(=retention_plans::a_clean_store_is_certified_with_nothing_withheld_and_every_plan_counted)'
logged d-nextest in_src cargo nextest run --locked -p evidence-client --test l1 --no-fail-fast -E "$D_FILTER"
nextest_summary "$LOGS/d-nextest.log" 8
pass "a sweep over published selections and lookups stores a version-2 certificate covering plans/; a clean store is certified with plans.withheld empty and every plan counted; cited and looked-up selections survive; an incomplete listing deletes nothing"

# ---------------------------------------------------------------------------
step e "apply cutover.patch plus the mock pin"
cg apply --check "$HERE/cutover.patch"
cg apply --index "$HERE/cutover.patch"
got=$(copy_tree)
[ "$got" = "$CUTOVER_TREE" ] || fail "tree $got, expected $CUTOVER_TREE"
pass "tree $got equals the exported cutover tree"
cp "$PIN" "$COPY/.github/ci/ci-planner-pin.json"
cg add -f .github/ci/ci-planner-pin.json
added=$(cg diff --cached --name-status "$CUTOVER_TREE")
[ "$added" = "$(printf 'A\t.github/ci/ci-planner-pin.json')" ] || fail "unexpected difference: $added"
logged e-check python3 -I "$COPY/scripts/ci/ci_planner_pin.py" check
logged e-generate generate "$COPY" "$T/pin-from-cutover.json"
cmp -s "$PIN" "$T/pin-from-cutover.json" || fail "the cutover tree generates a different pin"
pass "cutover tree plus exactly .github/ci/ci-planner-pin.json; the cutover tree's own generator reproduces the pin byte for byte"

cd "$COPY"
for retired in scripts/ci/affected_scope.py scripts/ci/test_affected_scope.py scripts/ci/build_key.py \
    scripts/ci/test_build_key.py scripts/ci/test_inputs.py scripts/ci/fixtures/pre-push/affected_scope_stub.py; do
    [ ! -e "$retired" ] || fail "$retired is still present"
done
grep -q "setup-ci-planner" .github/workflows/ci.yml || fail "ci.yml does not install the pinned planner"
grep -q "setup-ci-planner" .github/workflows/release-publication.yml || fail "release-publication.yml does not install the pinned planner"
# Every remaining mention is classified; any LIVE one fails the step.
classify() {
    awk -v refspec="'^refs/notes/ci-local/scope'" '
    function cls(path, text) {
        if (path ~ /^(ci-planner\/tests\/fixtures\/reference|evidence-client\/tests\/fixtures)\// ||
            path ~ /(^|\/)(fixes|features)\//) return "historical"
        if (path ~ /\.md$/) return "docs"
        if (index(text, refspec) > 0) return "negative-refspec"
        if (text ~ /^[ \t]*(#|\/\/|\/\*|\*)/) return "comment"
        if (path ~ /(^|\/)tests?\// || path ~ /(^|\/)test_[^\/]*\.py$/ || path ~ /\.test\.ts$/ ||
            path ~ /^scripts\/ci-push\/integration\//) return "test"
        return "LIVE"
    }
    {
        split($0, part, ":"); path = part[1]
        text = substr($0, length(part[1]) + length(part[2]) + 3)
        c = cls(path, text); count[c]++
        if (c == "LIVE" || c == "test" || c == "negative-refspec") print "    " c ": " substr($0, 1, 170)
    }
    END { for (c in count) printf "    total %s: %d\n", c, count[c] }'
}
cg grep -n -I -E 'affected_scope\.py|import affected_scope|from affected_scope' >"$T/affected-scope.hits" || true
classify <"$T/affected-scope.hits" >"$T/affected-scope.classes"
grep -v "^    test: " "$T/affected-scope.classes" || true
info "($(grep -c "^    test: " "$T/affected-scope.classes" || true) test lines, all negative assertions or frozen inputs; list in the kept logs)"
cp "$T/affected-scope.classes" "$LOGS/e-affected-scope.classes"
if grep -q "^    LIVE: " "$T/affected-scope.classes"; then fail "a live affected_scope.py reference remains"; fi
cg grep -n -I -F 'refs/notes/ci-local/scope' >"$T/scope-ref.hits" || true
classify <"$T/scope-ref.hits" | tee "$LOGS/e-scope-ref.classes"
if grep -q "^    LIVE: " "$LOGS/e-scope-ref.classes"; then fail "a live refs/notes/ci-local/scope reference remains"; fi
pass "no live affected_scope.py invocation and no scope-note fetch, read, or write outside history, docs, comments, the fetch exclusion, and tests"
cd "$T"

# ---------------------------------------------------------------------------
step f "conflict retry (evidence-client and planner L1 fake store, bootstrap source)"
F_FILTER='test(=plan_publication::publication::a_conflicting_selection_keeps_the_original_lookup_and_records_one_immutable_marker)
 | test(=plan_publication::publication::bytes_are_stored_before_the_lookup_and_a_repeat_is_the_same_publication)
 | test(=plan_publication::publication::a_concurrent_producer_of_the_same_selection_is_an_idempotent_success)
 | test(=plan_publication::inbox_ingestion::a_durable_conflict_is_acknowledged_and_its_marker_survives_the_branch)
 | test(=plan_publication::inbox_ingestion::an_untrusted_or_unbound_submission_is_never_a_candidate_or_a_conflict)'
logged f-nextest in_src cargo nextest run --locked -p evidence-client --test l1 --no-fail-fast -E "$F_FILTER"
nextest_summary "$LOGS/f-nextest.log" 5
logged f-reader in_src cargo nextest run --locked -p ci-planner --test l1 --no-fail-fast -E 'test(/^admission::.*a_conflict_marker_disables_reuse$/)'
nextest_summary "$LOGS/f-reader.log" 1
pass "disagreeing publishers keep the first lookup and write one immutable marker; an identical retry is AlreadyPublished; readers refuse a conflicted context"

# ---------------------------------------------------------------------------
step g "coordinated rollback (git apply rollback.patch): the Python planner returns, the scope-note transport stays retired"
# The rollback the plan selected: fresh Python-calculated scope, R2
# qualification kept, and no scope-note fetch, adoption, recording, or
# publication. It is the bootstrap plus rollback-hunks.patch, never a reverse
# of cutover.patch: that reverse restores the scope-receipt path too.
cg rm -q --cached .github/ci/ci-planner-pin.json
rm "$COPY/.github/ci/ci-planner-pin.json"
cg apply --check "$HERE/rollback.patch"
cg apply --index "$HERE/rollback.patch"
got=$(copy_tree)
[ "$got" = "$ROLLBACK_TREE" ] || fail "tree $got, expected $ROLLBACK_TREE"
pass "tree $got equals the exported rollback tree"
[ "$(cg diff --name-status --no-renames "$CUTOVER_TREE" "$ROLLBACK_TREE")" = "$(cat "$HERE/rollback.files")" ] ||
    fail "rollback.files is not the cutover -> rollback inventory; rerun export-patches.sh"
info "rollback diff: $(tail -n 1 "$HERE/rollback.stat")"
info "by status: $(cut -f1 "$HERE/rollback.files" | sort | uniq -c | tr -s ' ' | tr '\n' ' ')(rollback.stat, rollback.files)"
hunk_files=$(sed -n 's|^+++ b/||p' "$HERE/rollback-hunks.patch" | sort)
[ "$(cg diff --name-only "$BOOTSTRAP_TREE" "$ROLLBACK_TREE")" = "$hunk_files" ] ||
    fail "the rollback differs from the bootstrap beyond rollback-hunks.patch"
pass "the rollback is the bootstrap except the $(printf '%s\n' "$hunk_files" | grep -c .) files of rollback-hunks.patch"

cd "$COPY"
[ -f scripts/ci/affected_scope.py ] || fail "the Python planner is missing"
for caller in .github/workflows/ci.yml .github/workflows/release-publication.yml just/ci-local.just \
    scripts/ci/release_path.py scripts/ci/seed.py scripts/cross-check.sh scripts/ci-push/review.rs; do
    grep -q "affected_scope.py" "$caller" || fail "$caller does not run the Python planner"
done
if grep -rqs "setup-ci-planner\|ci-planner\.sh\|BISCUIT_CI_PLANNER" .github/workflows just; then
    fail "a rolled-back workflow or recipe still consumes the Rust planner"
fi
[ ! -e scripts/ci/ci-planner.sh ] || fail "the rollback carries the planner launcher"
pass "every planner caller the cutover switched runs scripts/ci/affected_scope.py again; nothing installs or runs the Rust planner"

# R1-F4.1 and R1-F4.5: the cutover's notes fetch, byte for byte. Under r2 the
# scope job fetches no notes; under notes it excludes the scope ref.
# awk reads to the end, so git never writes into a closed pipe (pipefail).
fetch_step() { git -C "$COPY" show "$1:.github/workflows/ci.yml" | awk '
    done { next }
    /^      - name: Fetch local test evidence$/ { on = 1; print; next }
    on && /^      - (name|uses):/ { done = 1; next }
    on { print }'; }
fetch=$(fetch_step "$ROLLBACK_TREE")
[ -n "$fetch" ] && [ "$fetch" = "$(fetch_step "$CUTOVER_TREE")" ] || fail "the rollback's notes fetch is not the cutover's"
grep -qF "if: needs.validation.outputs.authority == 'notes'" <<<"$fetch" || fail "the notes fetch is not notes-only"
grep -qF "git fetch origin '+refs/notes/ci-local/*:refs/notes/ci-local/*' '^refs/notes/ci-local/scope'" <<<"$fetch" ||
    fail "the notes fetch does not exclude the scope ref"
fetch_code=$(grep -v '^ *#' <<<"$fetch")
if grep -qF "'+refs/notes/ci-local/scope" <<<"$fetch_code"; then fail "the rollback fetches the scope ref"; fi
pass "the scope job's notes fetch is the cutover's: notes authority only, '^refs/notes/ci-local/scope' excluded, nothing fetched under r2"

# R1-F4.2 and R1-F4.3: no live scope-note fetch, read, write, adoption, or
# publication anywhere. local_evidence.py keeps its retired receipt functions
# (the tests' oracle for a receipt the bootstrap would adopt); nothing calls them.
cg grep -n -I -F 'refs/notes/ci-local/scope' >"$T/rollback-scope-ref.hits" || true
classify <"$T/rollback-scope-ref.hits" | tee "$LOGS/g-scope-ref.classes"
if grep -q "^    LIVE: " "$LOGS/g-scope-ref.classes"; then fail "a live refs/notes/ci-local/scope reference remains"; fi
cg grep -n -I -E 'scope-(verify|record)|publish_scope|SCOPE_NOTES_REF|record_scope|verify_scope' \
    -- . ':(exclude)scripts/ci/local_evidence.py' >"$T/rollback-scope-tools.hits" || true
classify <"$T/rollback-scope-tools.hits" | tee "$LOGS/g-scope-tools.classes"
if grep -q "^    LIVE: " "$LOGS/g-scope-tools.classes"; then fail "a live scope-receipt consumer or publisher remains"; fi
if grep -rqsE 'publish_scope|scope-record|SCOPE_NOTES_REF' scripts/ci-push/*.rs scripts/ci-push.rs; then
    fail "the hook still records or publishes scope receipts"
fi
pass "no workflow, recipe, hook, or tool fetches, verifies, records, or publishes a scope receipt (only history, docs, comments, tests, and the fetch exclusion name the ref)"

# R1-F4.4: evidence qualification stays on R2; notes verification is notes-only.
calculate=$(awk '/name: Calculate package and area scope/,/name: Write the step summary|^  [a-z-]+:$/' .github/workflows/ci.yml)
r2_branch=$(grep -A12 -F 'elif [[ "$AUTHORITY" == "r2" ]]; then' <<<"$calculate")
grep -qF 'evidence-client verify' <<<"$r2_branch" || fail "r2 no longer qualifies evidence through the evidence client"
notes_branch=$(grep -B8 -F 'python3 scripts/ci/local_evidence.py verify --cells' <<<"$calculate")
grep -qF 'elif [[ "$AUTHORITY" == "notes" ]]; then' <<<"$notes_branch" || fail "the notes verifier is not notes-only"
pass "under r2 evidence is qualified by the pinned evidence client; local_evidence.py verify runs only under notes"
cd "$T"

# A matching historical receipt, live: the rollback's own scope-step tests
# attach one to the head that binds the request's base, head, tree, event,
# and generation (as the hook recorded it, and with a pre-retirement
# projection), prove the retired verifier accepts it, run the scope job's real
# steps, and require fresh selection with no note written. The same tests
# against the bootstrap's ci.yml must fail: there the receipt is adopted.
HISTORICAL='test_ci_local.WorkflowScopeStepTests.test_a_matching_historical_scope_receipt_is_ignored_and_scope_is_calculated
test_ci_local.WorkflowScopeStepTests.test_a_historical_receipt_with_accepted_evidence_still_selects_afresh'
in_ci() { (cd "$COPY/scripts/ci" && "$@"); }
# shellcheck disable=SC2086 # one test name per word
logged g-historical in_ci python3 -m unittest -v $HISTORICAL
[ "$(grep -c ' \.\.\. ok$' "$LOGS/g-historical.log")" = 2 ] || fail "the historical-receipt tests did not both pass"
pass "a historical receipt the retired verifier accepts is present, ignored, and left unchanged: scope is calculated afresh and no note is written"
cp "$COPY/.github/workflows/ci.yml" "$T/rollback-ci.yml"
git -C "$COPY" show "$BOOTSTRAP_TREE:.github/workflows/ci.yml" >"$COPY/.github/workflows/ci.yml"
# shellcheck disable=SC2086
if in_ci python3 -m unittest -v $HISTORICAL >"$LOGS/g-historical-control.log" 2>&1; then
    fail "the historical-receipt tests pass against the bootstrap's ci.yml, so they prove nothing"
fi
cp "$T/rollback-ci.yml" "$COPY/.github/workflows/ci.yml"
[ "$(copy_tree)" = "$ROLLBACK_TREE" ] || fail "the control left the copy changed"
grep -q "local (refs/notes/ci-local/scope @ " "$LOGS/g-historical-control.log" ||
    fail "the control failed for another reason (log: $LOGS/g-historical-control.log)"
pass "control: the bootstrap's ci.yml adopts that same receipt (scope source 'local (refs/notes/ci-local/scope @ …)')"
logged g-scope-step in_ci python3 -m unittest test_ci_local.WorkflowScopeStepTests
info "WorkflowScopeStepTests: $(grep -E '^Ran [0-9]+ tests' "$LOGS/g-scope-step.log")"
pass "the rollback's scope job passes every scope-step test against the real Python planner"

# The rolled-back hook and workflow contracts, built from the rollback tree.
build_copy "$ROLLBACK_SRC" "$ROLLBACK_TREE" rollback
in_rollback() { (cd "$ROLLBACK_SRC" && "$@"); }
G_STARTED=$(date +%s)
logged g-clippy in_rollback cargo clippy --locked -p repo-deps -p test-toolkit --all-targets -- -D warnings
pass "clippy -D warnings is clean over repo-deps and test-toolkit, all targets"
logged g-repo-deps in_rollback cargo nextest run --locked -p repo-deps -E "!($SLOW)"
nextest_all "$LOGS/g-repo-deps.log"
for test in no_push_records_or_publishes_a_scope_receipt scope_only_reviews_a_push_to_main_and_publishes_no_scope \
    a_strict_push_to_main_reviews_publishes_no_scope_and_hands_the_gates_the_reviewed_plan; do
    grep -qE "PASS .*$test" "$LOGS/g-repo-deps.log" || fail "$test did not run and pass"
done
pass "repo-deps L1 (slow set excluded) passes; the hook records and publishes no scope receipt in any mode, and the real-Git pushes leave no scope ref locally or on the remote"
logged g-contracts in_rollback cargo nextest run --locked -p test-toolkit --test ci_workflow_contracts
nextest_all "$LOGS/g-contracts.log"
grep -qE "PASS .*no_workflow_reads_or_publishes_the_retired_scope_receipt" "$LOGS/g-contracts.log" ||
    fail "the retired-receipt workflow contract did not run"
pass "tools/test-toolkit ci_workflow_contracts pass against the rollback, including no_workflow_reads_or_publishes_the_retired_scope_receipt"
info "rollback build and tests: $(($(date +%s) - G_STARTED)) s"

# ---------------------------------------------------------------------------
step h "clean up"
pass "temporary directory $( [ "${KEEP:-0}" = 1 ] && echo kept || echo removed ) on exit"
CURRENT=complete
