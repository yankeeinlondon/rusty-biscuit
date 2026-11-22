"""In-process cases for `scripts/ci/release_path.py` and
`scripts/ci/integration_release.py`, launched by the `release_path_*` tests in
`ci_workflow_contracts.rs`, a group of cases or one case per test.

Usage: driver.py <repository root> (--list | <case>...)

`--list` prints every case name; the Rust suite checks that its groups
together name exactly this list.

Every case drives a module's public function (or its command entry point)
against a hermetic Git repository or a real-shaped event, with Git, the forge,
and release-plz at the boundary: Git is real and isolated from host
configuration (remotes are local bare repositories), the forge is an in-memory
fake or the real `GitHubForge` against a local HTTP server on 127.0.0.1, and
release-plz and the evidence client are recording fakes. Nothing reaches the network. Prints one line
per named case and exits 1 on any failure or unknown name.
"""

from __future__ import annotations

import atexit
import copy
import fnmatch
import io
import json
import os
import shutil
import subprocess
import sys
import socket
import socketserver
import tempfile
import threading
import tomllib
import traceback
import urllib.parse
from contextlib import contextmanager, redirect_stderr, redirect_stdout
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(sys.argv[1]).resolve()
sys.path.insert(0, str(ROOT / "scripts" / "ci"))

import integration_release as ir  # noqa: E402
import release_path as rp  # noqa: E402

SCRATCH = Path(tempfile.mkdtemp(prefix="release-path-driver-"))
atexit.register(shutil.rmtree, SCRATCH, True)
(SCRATCH / "empty-gitconfig").write_text("", encoding="utf-8")
os.environ.update(
    GIT_CONFIG_GLOBAL=str(SCRATCH / "empty-gitconfig"),
    GIT_CONFIG_NOSYSTEM="1",
    GIT_TERMINAL_PROMPT="0",
    GIT_AUTHOR_NAME="fixture",
    GIT_AUTHOR_EMAIL="fixture@invalid",
    GIT_COMMITTER_NAME="fixture",
    GIT_COMMITTER_EMAIL="fixture@invalid",
)
# A CI host's step summary and API URL must not receive or shape what an
# in-process command writes or requests.
for leaked in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_CONFIG_COUNT", "GITHUB_STEP_SUMMARY",
               "GITHUB_API_URL"):
    os.environ.pop(leaked, None)

CANONICAL = rp.CANONICAL_REPOSITORY
BOT = "rusty-biscuit-release[bot]"
BOT_ID = 4242
SHIPPED_CONFIG = (ROOT / "release-plz.toml").read_text(encoding="utf-8")
CASES: list = []


def case(function):
    CASES.append(function)
    return function


def expect_error(path_fragment: str, function, *args, **kwargs) -> None:
    try:
        function(*args, **kwargs)
    except rp.ReleasePathError as error:
        assert path_fragment in error.path, f"error located at {error.path!r}, expected {path_fragment!r}: {error}"
        return
    raise AssertionError(f"expected an error at {path_fragment!r}")


# --- events -----------------------------------------------------------------

def pull_request_event() -> dict:
    return {
        "action": "closed",
        "number": 7,
        "pull_request": {
            "number": 7,
            "merged": True,
            "merge_commit_sha": "b" * 40,
            "labels": [{"name": "release"}, {"name": "automated"}],
            "user": {"login": BOT, "type": "Bot"},
            "base": {"ref": "main", "repo": {"full_name": CANONICAL}},
            "head": {"ref": "release-plz-2026-11-08", "sha": "c" * 40, "repo": {"full_name": CANONICAL}},
        },
    }


def edited(event: dict, path: str, value) -> dict:
    copy_ = copy.deepcopy(event)
    node = copy_
    *parents, last = path.split(".")
    for part in parents:
        node = node[part]
    if value is rp._ABSENT:
        del node[last]
    else:
        node[last] = value
    return copy_


@case
def publication_selects_the_release_apps_merged_proposal():
    selection = rp.select_publication("pull_request", CANONICAL, pull_request_event(), BOT)
    assert selection.selected, selection
    assert selection.outputs == {"merge_sha": "b" * 40, "head_sha": "c" * 40, "number": "7"}, selection


@case
def unrelated_pull_requests_are_no_ops():
    base = pull_request_event()
    for path, value in [
        ("pull_request.merged", False),
        ("action", "opened"),
        ("pull_request.labels", [{"name": "automated"}]),
        ("pull_request.labels", []),
        ("pull_request.base.ref", "develop"),
        ("pull_request.head.ref", "feature/release-notes"),
    ]:
        selection = rp.select_publication("pull_request", CANONICAL, edited(base, path, value), BOT)
        assert not selection.selected, (path, value, selection)
    assert not rp.select_publication("push", CANONICAL, base, BOT).selected


@case
def a_plausible_proposal_failing_identity_is_refused():
    base = pull_request_event()
    for path, value, located in [
        ("pull_request.user.login", "someone", "pull_request.user.login"),
        ("pull_request.user.type", "User", "pull_request.user.type"),
        ("pull_request.head.repo", None, "pull_request.head.repo"),
        ("pull_request.head.repo", {"full_name": "someone/fork"}, "pull_request.head.repo.full_name"),
        ("pull_request.base.repo", {"full_name": "someone/fork"}, "pull_request.base.repo.full_name"),
        ("pull_request.merge_commit_sha", None, "pull_request.merge_commit_sha"),
        ("pull_request.labels", None, "pull_request.labels"),
        ("pull_request.labels", rp._ABSENT, "pull_request.labels"),
        ("pull_request.labels", "release", "pull_request.labels"),
        ("pull_request.labels", [{"name": "release"}, 123], "pull_request.labels[1]"),
        ("pull_request.labels", [123], "pull_request.labels[0]"),
        ("pull_request.merged", "true", "pull_request.merged"),
    ]:
        expect_error(located, rp.select_publication, "pull_request", CANONICAL, edited(base, path, value), BOT)
    expect_error("RELEASE_APP_BOT_LOGIN", rp.select_publication, "pull_request", CANONICAL, base, None)


@case
def the_strict_json_loader_refuses_ambiguous_documents():
    assert rp.load_json('{"a": [1, {"b": null}]}', source="x") == {"a": [1, {"b": None}]}
    for text in ['{"a": 1, "a": 2}', '{"a": NaN}', '{"a": Infinity}', '{"a": 1} trailing', '{"a": 1', ""]:
        expect_error("event.json", rp.load_json, text, source="event.json")
    path = SCRATCH / "list-event.json"
    path.write_text("[]", encoding="utf-8")
    expect_error(str(path), rp.load_event, path)


@case
def the_shipped_configuration_is_the_three_package_allowlist():
    config = rp.load_release_config(SHIPPED_CONFIG)
    assert config.enabled == rp.APPROVED_RELEASE_SET == {"git-wt-cli", "sniff-detection-cli", "evidence-client-cli"}
    widened = SHIPPED_CONFIG.replace('name = "darkmatter"\n', 'name = "darkmatter"\nrelease = true\n')
    expect_error("package", rp.load_release_config, widened)
    expect_error("workspace.git_only", rp.load_release_config, SHIPPED_CONFIG.replace("git_only = true", "git_only = false"))
    expect_error("workspace.git_tag_name", rp.load_release_config,
                 SHIPPED_CONFIG.replace('git_tag_name = "{{ package }}-v{{ version }}"', 'git_tag_name = "v{{ version }}"'))
    expect_error("release-plz.toml", rp.load_release_config, SHIPPED_CONFIG + "\n[workspace]\n")
    expect_error("release-plz.toml", rp.load_release_config, SHIPPED_CONFIG + "\nnot toml at all\n")
    expect_error("package[", rp.load_release_config,
                 SHIPPED_CONFIG.replace('name = "tabby"\nrelease = false', 'name = "tabby"\nrelease = "no"'))


@case
def per_package_configuration_keeps_settings_and_disables_tags_only_on_recovery():
    config = rp.load_release_config(SHIPPED_CONFIG)
    for recovery in (False, True):
        generated = tomllib.loads(rp.package_release_config(config, "git-wt-cli", recovery=recovery))
        workspace = generated["workspace"]
        assert workspace["release"] is False and workspace["git_only"] is True and workspace["publish"] is False
        assert workspace["git_tag_name"] == "{{ package }}-v{{ version }}" and workspace["release_always"] is False
        assert workspace["git_release_enable"] is True and workspace["git_release_draft"] is False
        assert workspace["git_tag_enable"] is (not recovery), workspace
        assert generated["package"] == [
            {"name": "git-wt-cli", "release": True, "changelog_path": "worktree/cli/CHANGELOG.md"}
        ], generated["package"]
    expect_error("package darkmatter", rp.package_release_config, config, "darkmatter", recovery=False)


# --- a real release history -------------------------------------------------

def git(repo: Path, *args: str) -> str:
    completed = subprocess.run(["git", *args], cwd=repo, capture_output=True, text=True, encoding="utf-8",
                               check=False)
    assert completed.returncode == 0, f"git {args}: {completed.stderr}"
    return completed.stdout.strip()


def write(repo: Path, path: str, text: str) -> None:
    (repo / path).parent.mkdir(parents=True, exist_ok=True)
    (repo / path).write_text(text, encoding="utf-8")


def manifest(name: str, version: str) -> str:
    return f'[package]\nname = "{name}"\nversion = {version}\n'


# Where each release-enabled package's manifest lives in the fixture.
PACKAGE_DIRS = {"sniff-detection-cli": "sniff/cli", "git-wt-cli": "worktree/cli",
                "evidence-client-cli": "evidence-client/cli"}
_TEMPLATES: dict[str, dict] = {}


def release_repository(name: str) -> dict:
    """main: A (every package at 0.1.0) → H (bumps `sniff-detection-cli` to
    0.2.0 and `git-wt-cli` to 0.1.1) → C (main moves on: `sniff-detection-cli`
    9.9.9); `side`: A → S, never merged. Checked out detached at H. Returns
    the commits. The graph is built once per process and copied for every
    later caller."""
    if "graph" not in _TEMPLATES:
        _TEMPLATES["graph"] = _build_release_repository("template")
    template = _TEMPLATES["graph"]
    repo = SCRATCH / name
    shutil.copytree(template["repo"], repo, symlinks=True)
    return {**template, "repo": repo}


def _build_release_repository(name: str) -> dict:
    # One `git fast-import` writes all four commits and both branches into a
    # single pack, instead of a `git add`/`commit`/`rev-parse` per step: each
    # Git process costs 20-30 ms on native Windows, and loose objects plus the
    # init template's sample hooks made every later copy of the template slow.
    repo = SCRATCH / name
    repo.mkdir()
    git(repo, "init", "--quiet", "--template=", "--initial-branch=main")
    a_files = {
        "Cargo.toml": '[workspace]\nmembers = ["sniff/cli", "worktree/cli", "evidence-client/cli", "other"]\n'
                      '[workspace.package]\nversion = "0.1.0"\n',
        "sniff/cli/Cargo.toml": manifest("sniff-detection-cli", '"0.1.0"'),
        "worktree/cli/Cargo.toml": manifest("git-wt-cli", "{ workspace = true }"),
        "evidence-client/cli/Cargo.toml": manifest("evidence-client-cli", '"0.1.0"'),
        "other/Cargo.toml": manifest("other", '"0.1.0"'),
        # A fixture outside the workspace that is not valid TOML is never read.
        "fixtures/broken/Cargo.toml": "this is [not toml\n",
        "release-plz.toml": SHIPPED_CONFIG,
        "README.md": "fixture\n",
    }
    commits = [  # (mark, branch, parent mark, message, changed files)
        (1, "main", None, "A", a_files),
        (2, "side", 1, "S", {"README.md": "side\n"}),
        (3, "main", 1, "H: release versions", {
            "sniff/cli/Cargo.toml": manifest("sniff-detection-cli", '"0.2.0"'),
            "worktree/cli/Cargo.toml": manifest("git-wt-cli", '"0.1.1"'),
            "sniff/cli/CHANGELOG.md": "## [0.2.0]\n",
        }),
        (4, "main", 3, "C", {"sniff/cli/Cargo.toml": manifest("sniff-detection-cli", '"9.9.9"')}),
    ]

    def data(text: str) -> bytes:
        raw = text.encode("utf-8")
        return b"data %d\n%s\n" % (len(raw), raw)

    stream = bytearray()
    for mark, branch, parent, message, files in commits:
        stream += f"commit refs/heads/{branch}\nmark :{mark}\n".encode()
        stream += f"committer fixture <fixture@invalid> {1700000000 + mark} +0000\n".encode()
        stream += data(message + "\n")
        if parent is not None:
            stream += f"from :{parent}\n".encode()
        for path, text in files.items():
            stream += f"M 100644 inline {path}\n".encode() + data(text)
    marks = SCRATCH / f"{name}.marks"
    # `unpackLimit=0`: below its default of 100 objects, fast-import explodes
    # the pack into loose objects, one file each to copy for every caller.
    completed = subprocess.run(["git", "-c", "fastimport.unpackLimit=0", "fast-import", "--quiet",
                                f"--export-marks={marks}"], cwd=repo,
                               input=bytes(stream), capture_output=True, check=False)
    assert completed.returncode == 0, f"git fast-import: {completed.stderr.decode('utf-8', 'replace')}"
    shas = dict(line.split() for line in marks.read_text(encoding="utf-8").splitlines())
    a, side, h, c = (shas[f":{mark}"] for mark in range(1, 5))
    git(repo, "checkout", "--quiet", "--force", "--detach", h)
    return {"repo": repo, "A": a, "S": side, "H": h, "C": c}


# --- remote state, the evidence client, publication, recovery ---------------

class FakeForge(rp.Forge):
    def __init__(self):
        self.tags: dict[str, str] = {}
        self.releases: dict[str, rp.ReleaseRecord] = {}
        self.failing: set[str] = set()

    def remote_tag_target(self, tag):
        if tag in self.failing:
            raise rp.ReleasePathError(f"ls-remote {tag}", "HTTP 503")
        return self.tags.get(tag)

    def remote_tags(self, prefix):
        return {tag: target for tag, target in self.tags.items() if tag.startswith(prefix)}

    def release(self, tag):
        return self.releases.get(tag, rp.ReleaseRecord(exists=False))

    def user_id(self, login):
        return 4242


def released_before(forge: FakeForge, graph: dict) -> None:
    """Every package's 0.1.0 tag names A, with its Release."""
    for package in PACKAGE_DIRS:
        forge.tags[f"{package}-v0.1.0"] = graph["A"]
        forge.releases[f"{package}-v0.1.0"] = rp.ReleaseRecord(exists=True, url="u")


MANIFEST_REF = {"sha256": "ab" * 32, "bytes": 900}


def _forge_state(forge: FakeForge, tag: str, head: str) -> str:
    target, record = forge.tags.get(tag), forge.releases.get(tag, rp.ReleaseRecord(exists=False))
    if target is None:
        return "new"
    return "complete" if record.exists else "recover"


def client_authorization(forge: FakeForge, request: dict, **overrides) -> dict:
    """What the real client prints for `request` against `forge`: authorized,
    with each candidate's forge state, every previous tag's target, and
    `recovery` once any tag exists."""
    head = request["head"]
    candidates = []
    for entry in request["candidates"]:
        item = dict(entry, state=_forge_state(forge, entry["tag"], head))
        if "previous_tag" in entry:
            item["previous_target"] = forge.tags[entry["previous_tag"]]
        candidates.append(item)
    recovery = any(item["state"] != "new" for item in candidates)
    document = {"kind": "release_authorization", "schema_version": 1, "repository_id": rp.CANONICAL_REPOSITORY_ID,
                "outcome": "authorized", "basis": "recovery" if recovery else "fresh", "head": head,
                "manifest": dict(MANIFEST_REF), "candidates": candidates, "reasons": []}
    if not recovery:
        document["main_tip"] = head
    document.update(overrides)
    return {key: value for key, value in document.items() if value is not rp._ABSENT}


def client_record(forge: FakeForge, tag: str, head: str) -> dict:
    """What the real client's `record-result` prints for `tag`."""
    state = {"new": "not-published", "recover": "tagged", "complete": "published"}[_forge_state(forge, tag, head)]
    document = {"kind": "publication_record", "schema_version": 1, "tag": tag, "state": state, "appended": True,
                "reasons": []}
    if state != "not-published":
        entry = {"state": state, "tag_target": head, "time": 1800000000}
        if state == "published":
            entry["release_id"] = 900
        document["result"] = {"kind": "publication_result", "schema_version": 1,
                              "repository_id": rp.CANONICAL_REPOSITORY_ID, "tag": tag, "head": head,
                              "manifest": dict(MANIFEST_REF), "entries": [entry]}
    return document


def checkout_state(clone: Path) -> dict:
    """The HEAD, local tags, and origin URL release-plz would see in a
    publication clone. Read from the clone's files-backend `.git` instead of
    three Git processes per release-plz call (25-47 ms each on native
    Windows); any other layout is asked of Git."""
    dot = clone / ".git"
    head = (dot / "HEAD").read_text(encoding="utf-8").strip() if (dot / "HEAD").is_file() else ""
    if (dot / "reftable").exists() or not (dot / "config").is_file() or len(head) != 40:
        return {"head": git(clone, "rev-parse", "HEAD"), "local_tags": git(clone, "tag", "--list").split(),
                "origin": git(clone, "remote", "get-url", "origin")}
    tags = {path.relative_to(dot / "refs" / "tags").as_posix() for path in (dot / "refs" / "tags").rglob("*")
            if path.is_file()}
    packed = dot / "packed-refs"
    if packed.is_file():
        tags.update(line.split(" ", 1)[1][len("refs/tags/"):] for line in packed.read_text(encoding="utf-8").splitlines()
                    if " refs/tags/" in line and not line.startswith(("#", "^")))
    section, origin = None, None
    for line in (dot / "config").read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if line.startswith("["):
            section = line
        elif section == '[remote "origin"]' and line.startswith("url = "):
            origin = line[len("url = "):]
    return {"head": head, "local_tags": sorted(tags), "origin": origin}


class FakeReleasePlz(rp.Runner):
    """Real Git; a recording release-plz that creates what its configuration
    asks for on the fake forge, and a fake `evidence-client` that answers
    from the same forge. `events` orders every release-plz and client call."""

    def __init__(self, forge: FakeForge, head: str, exit_for: dict[str, int] | None = None,
                 authorization: dict | None = None, client_exit: int | None = None):
        self.forge, self.head, self.exit_for, self.calls = forge, head, exit_for or {}, []
        self.authorization, self.client_exit = authorization, client_exit
        self.events: list[tuple[str, str]] = []
        self.client_calls: list[dict] = []

    def run(self, argv, *, cwd, env=None):
        if argv[0] == "evidence-client":
            return self.client(argv, env)
        if argv[0] != "release-plz":
            return super().run(argv, cwd=cwd, env=env)
        config = tomllib.loads(Path(argv[argv.index("--config") + 1]).read_text(encoding="utf-8"))
        package = config["package"][0]["name"]
        version = tomllib.loads((cwd / PACKAGE_DIRS[package] / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
        tag = f"{package}-v{version}"
        self.events.append(("release-plz", tag))
        self.calls.append({"argv": list(argv), "package": package, "config": config, **checkout_state(cwd),
                           "env": dict(env or {})})
        code = self.exit_for.get(package, 0)
        if code == 0:
            if config["workspace"].get("git_tag_enable", True):
                self.forge.tags[tag] = self.head
            self.forge.releases[tag] = rp.ReleaseRecord(exists=True, url=f"https://example.invalid/{tag}")
        return subprocess.CompletedProcess(argv, code, "", "")

    def client(self, argv, env):
        self.client_calls.append({"argv": list(argv), "env": dict(env or {})})
        if self.client_exit is not None:
            envelope = {"error": {"exit_code": self.client_exit, "message": "store unavailable"}}
            return subprocess.CompletedProcess(argv, self.client_exit, json.dumps(envelope), "")
        if argv[2] == "authorize":
            self.events.append(("authorize", ""))
            request = json.loads(Path(argv[argv.index("--request") + 1]).read_text(encoding="utf-8"))
            document = self.authorization or client_authorization(self.forge, request)
            code = 0 if document["outcome"] in ("authorized", "nothing-to-release") else 1
            return subprocess.CompletedProcess(argv, code, json.dumps(document), "")
        tag = argv[argv.index("--tag") + 1]
        self.events.append(("record", tag))
        document = client_record(self.forge, tag, self.head)
        return subprocess.CompletedProcess(argv, 0 if document["state"] in ("tagged", "published") else 1,
                                           json.dumps(document), "")


def authorized(forge: FakeForge, graph: dict, candidates, **overrides) -> rp.Authorization:
    request = rp.release_request(graph["H"], candidates)
    return rp.parse_authorization(json.dumps(client_authorization(forge, request, **overrides)))


def run_publication(name: str, prepare=None, exit_for=None, local_tag: str | None = None, overrides=None,
                    graph: dict | None = None, forge: FakeForge | None = None, candidates=None):
    graph = graph or release_repository(name)
    if local_tag:
        git(graph["repo"], "tag", local_tag, graph["H"])
    if forge is None:
        forge = FakeForge()
        released_before(forge, graph)
        if prepare:
            prepare(forge, graph["H"])
    runner = FakeReleasePlz(forge, graph["H"], exit_for)
    config = rp.load_release_config(SHIPPED_CONFIG)
    if candidates is None:
        candidates = rp.publication_candidates(runner, graph["repo"], graph["H"], config, forge)
    authorization = authorized(forge, graph, candidates, **(overrides or {}))
    client = rp.EvidenceClientRunner(runner, "evidence-client", repo=graph["repo"], env={})
    env = rp.automation_env({"PATH": os.environ["PATH"], "GITHUB_TOKEN": "default"}, token="app-token", bot_login=BOT, bot_id=4242)
    with redirect_stdout(io.StringIO()):
        result = rp.publish(runner=runner, forge=forge, repo=graph["repo"], workdir=SCRATCH / f"{name}-work",
                            config=config, candidates=candidates, head_sha=graph["H"], authorization=authorization,
                            record=client.record_result, env=env)
    return result, runner, forge, graph


@case
def candidates_are_the_untagged_enabled_subset_at_the_head():
    graph = release_repository("candidates")
    config = rp.load_release_config(SHIPPED_CONFIG)
    forge = FakeForge()
    released_before(forge, graph)
    forge.tags["git-wt-cli-v0.0.9"] = graph["A"]
    forge.tags["git-wt-cli-v0.1.1-rc.1"] = graph["A"]
    forge.tags["git-wt-cli-v0.2.0"] = graph["S"]  # a later version is never "previous"
    forge.tags["git-wt-cli-vnext"] = graph["A"]  # not a SemVer tag of this package
    candidates = rp.publication_candidates(rp.Runner(), graph["repo"], graph["H"], config, forge)
    # evidence-client-cli 0.1.0 was released at A: not a candidate. Only an
    # untagged enabled version is, never "exactly the approved set".
    assert [(c.package, c.tag, c.manifest, c.previous_tag, c.previous_target) for c in candidates] == [
        ("git-wt-cli", "git-wt-cli-v0.1.1", "worktree/cli/Cargo.toml", "git-wt-cli-v0.1.1-rc.1", graph["A"]),
        ("sniff-detection-cli", "sniff-detection-cli-v0.2.0", "sniff/cli/Cargo.toml", "sniff-detection-cli-v0.1.0", graph["A"]),
    ], candidates
    # A tag at the head stays in the batch (an unfinished publication); a
    # first release has no previous tag.
    forge.tags["git-wt-cli-v0.1.1"] = graph["H"]
    del forge.tags["evidence-client-cli-v0.1.0"]
    candidates = rp.publication_candidates(rp.Runner(), graph["repo"], graph["H"], config, forge)
    assert [(c.package, c.previous_tag) for c in candidates] == [
        ("evidence-client-cli", None), ("git-wt-cli", "git-wt-cli-v0.1.1-rc.1"),
        ("sniff-detection-cli", "sniff-detection-cli-v0.1.0")], candidates
    # Main moved on: the head's candidates do not change.
    later = rp.publication_candidates(rp.Runner(), graph["repo"], graph["C"], config, forge)
    assert ("sniff-detection-cli", "sniff-detection-cli-v9.9.9") in [(c.package, c.tag) for c in later], later
    # Nothing untagged: an empty request, which plans and publishes nothing.
    for tag in ("evidence-client-cli-v0.1.0", "git-wt-cli-v0.1.1", "sniff-detection-cli-v0.2.0"):
        forge.tags[tag] = graph["A"]
    assert rp.publication_candidates(rp.Runner(), graph["repo"], graph["H"], config, forge) == []
    assert rp.release_packages([]) == {"kind": "release_packages", "schema_version": 1, "packages": []}
    assert rp.release_request(graph["H"], []) == {"kind": "release_request", "schema_version": 1,
                                                  "repository_id": rp.CANONICAL_REPOSITORY_ID, "head": graph["H"],
                                                  "candidates": []}
    # A release-enabled package no workspace member declares is refused.
    missing = rp.ReleaseConfig(config.workspace, {**config.packages, "gone-cli": {"name": "gone-cli", "release": True}})
    expect_error(f"{graph['H']}:gone-cli", rp.publication_candidates, rp.Runner(), graph["repo"], graph["H"], missing,
                 forge)


@case
def previous_release_tags_follow_semver_precedence():
    tags = {f"x-v{version}": "a" * 40 for version in
            ("1.0.0-alpha", "1.0.0-alpha.1", "1.0.0-alpha.beta", "1.0.0-beta.2", "1.0.0-beta.11", "1.0.0-rc.1",
             "1.0.0", "0.9.10", "0.10.0", "2.0.0")}
    tags["x-vbroken"] = "a" * 40
    tags["x-extra-v9.0.0"] = "a" * 40
    for version, previous in [("1.0.1", "x-v1.0.0"), ("1.0.0", "x-v1.0.0-rc.1"), ("1.0.0-rc.1", "x-v1.0.0-beta.11"),
                              ("1.0.0-beta.11", "x-v1.0.0-beta.2"), ("1.0.0-alpha.beta", "x-v1.0.0-alpha.1"),
                              ("0.10.0", "x-v0.9.10"), ("0.9.10", None), ("1.0.0+build.7", "x-v1.0.0-rc.1")]:
        assert rp.previous_release_tag("x", version, tags) == previous, (version, previous)


@case
def malformed_authorizations_are_refused_at_a_located_path():
    head, previous = "1" * 40, "2" * 40
    control = {"kind": "release_authorization", "schema_version": 1, "repository_id": rp.CANONICAL_REPOSITORY_ID,
               "outcome": "authorized", "basis": "fresh", "head": head, "main_tip": head,
               "manifest": dict(MANIFEST_REF),
               "candidates": [{"package": "git-wt-cli", "version": "0.1.1", "tag": "git-wt-cli-v0.1.1",
                               "previous_tag": "git-wt-cli-v0.1.0", "previous_target": previous, "state": "new"}],
               "reasons": []}
    parsed = rp.parse_authorization(json.dumps(control))
    assert parsed.head == head and parsed.manifest == rp.ContentRef("ab" * 32, 900), parsed
    assert parsed.candidates[0].previous_target == previous and parsed.candidates[0].state == "new"
    refused = rp.parse_authorization(json.dumps({**{k: v for k, v in control.items() if k not in ("basis", "manifest", "main_tip")},
                                                 "outcome": "not-ready", "reasons": ["not-ready: x"]}))
    assert refused.outcome == "not-ready" and refused.basis is None

    def candidate(**changes):
        entry = {**control["candidates"][0], **changes}
        return [{k: v for k, v in entry.items() if v is not rp._ABSENT}]

    src = "release_authorization"
    for changes, path, message in [
        ({"kind": "release_manifest"}, f"{src}.kind", "must be 'release_authorization'"),
        ({"kind": rp._ABSENT, "repository_id": "x"}, f"{src}.kind", "found absent"),
        ({"schema_version": 2, "outcome": 7}, f"{src}.schema_version", "must be 1"),
        ({"schema_version": True}, f"{src}.schema_version", "must be 1"),
        ({"extra": 1}, f"{src}.extra", "is not a field"),
        ({"main_tip": None}, f"{src}.main_tip", "is null"),
        ({"head": rp._ABSENT}, f"{src}.head", "is absent"),
        ({"head": "A" * 40}, f"{src}.head", "40-digit"),
        ({"repository_id": 0}, f"{src}.repository_id", "must be positive"),
        ({"repository_id": "1"}, f"{src}.repository_id", "must be an integer"),
        ({"outcome": "published"}, f"{src}.outcome", "must be one of"),
        ({"basis": "later"}, f"{src}.basis", "must be one of"),
        ({"basis": rp._ABSENT}, f"{src}.basis", "exactly when the outcome is authorized"),
        ({"manifest": rp._ABSENT}, f"{src}.manifest", "cites its manifest"),
        ({"manifest": {"sha256": "AB" * 32, "bytes": 900}}, f"{src}.manifest.sha256", "64 lowercase hex"),
        ({"manifest": {"sha256": "ab" * 32, "bytes": 0}}, f"{src}.manifest.bytes", "must be positive"),
        ({"manifest": {**MANIFEST_REF, "key": "x"}}, f"{src}.manifest.key", "is not a field"),
        ({"reasons": ["not-ready: x"]}, f"{src}.reasons", "must be empty exactly when"),
        ({"reasons": [""]}, f"{src}.reasons[0]", "non-empty string"),
        ({"candidates": {}}, f"{src}.candidates", "must be a list"),
        ({"candidates": candidate(tag="git-wt-cli-v9")}, f"{src}.candidates[0].tag", "must be git-wt-cli-v0.1.1"),
        ({"candidates": candidate(version="0.1")}, f"{src}.candidates[0].version", "SemVer"),
        ({"candidates": candidate(state="published")}, f"{src}.candidates[0].state", "must be one of"),
        ({"candidates": candidate(state=rp._ABSENT)}, f"{src}.candidates[0].state", "is absent"),
        ({"candidates": candidate(previous_target=rp._ABSENT)}, f"{src}.candidates[0].previous_target", "exactly when"),
        ({"candidates": candidate(previous_tag="sniff-v1.0.0")}, f"{src}.candidates[0].previous_tag", "earlier git-wt-cli-v*"),
        ({"candidates": candidate(previous_tag="git-wt-cli-v0.1.1")}, f"{src}.candidates[0].previous_tag", "earlier"),
        ({"candidates": candidate(previous_target="z" * 40)}, f"{src}.candidates[0].previous_target", "40-digit"),
        ({"candidates": candidate(extra=1)}, f"{src}.candidates[0].extra", "is not a field"),
        ({"candidates": candidate() + candidate()}, f"{src}.candidates", "sorted by package"),
    ]:
        document = {k: v for k, v in {**control, **changes}.items() if v is not rp._ABSENT}
        at(path, message, rp.parse_authorization, json.dumps(document))
    duplicate = json.dumps(control)[:-1] + ', "outcome": "authorized"}'
    at(src, "duplicate", rp.parse_authorization, duplicate)
    at(src, "must be an object", rp.parse_authorization, "[]")


@case
def publication_records_are_validated_and_bound_to_the_authorization():
    forge, head = FakeForge(), "1" * 40
    forge.tags["x-v1.0.0"] = head
    forge.releases["x-v1.0.0"] = rp.ReleaseRecord(exists=True, url="u")
    control = client_record(forge, "x-v1.0.0", head)
    record = rp.parse_publication_record(json.dumps(control))
    assert (record.state, record.head, record.manifest, record.last_state) == (
        "published", head, rp.ContentRef("ab" * 32, 900), "published"), record
    unpublished = {key: value for key, value in control.items() if key != "result"}
    assert rp.parse_publication_record(json.dumps({**unpublished, "state": "not-published"})).head is None

    def result(**changes):
        return {**control["result"], **changes}

    def entry(**changes):
        item = {**control["result"]["entries"][0], **changes}
        return [{k: v for k, v in item.items() if v is not rp._ABSENT}]

    src, res = "publication_record", "publication_record.result"
    for changes, path, message in [
        ({"kind": "publication_result"}, f"{src}.kind", "must be 'publication_record'"),
        ({"schema_version": 3}, f"{src}.schema_version", "must be 1"),
        ({"state": "done"}, f"{src}.state", "must be one of"),
        ({"appended": "yes"}, f"{src}.appended", "must be a boolean"),
        ({"result": rp._ABSENT}, f"{src}.result", "is absent, but the state is 'published'"),
        ({"result": result(kind="publication_record")}, f"{res}.kind", "must be 'publication_result'"),
        ({"result": result(repository_id=7)}, f"{res}.repository_id", f"must be {rp.CANONICAL_REPOSITORY_ID}"),
        ({"result": result(tag="y-v1.0.0")}, f"{res}.tag", "must be 'x-v1.0.0'"),
        ({"result": result(entries=[])}, f"{res}.entries", "non-empty"),
        ({"result": result(entries=entry(tag_target="2" * 40))}, f"{res}.entries[0].tag_target", "result's head"),
        ({"result": result(entries=entry(release_id=rp._ABSENT))}, f"{res}.entries[0].release_id", "exactly when"),
        ({"result": result(entries=entry(time=-1))}, f"{res}.entries[0].time", "negative"),
        ({"result": result(extra=1)}, f"{res}.extra", "is not a field"),
    ]:
        document = {k: v for k, v in {**control, **changes}.items() if v is not rp._ABSENT}
        at(path, message, rp.parse_publication_record, json.dumps(document))
    graph_head = head
    authorization = rp.Authorization(rp.CANONICAL_REPOSITORY_ID, "authorized", "fresh", graph_head, graph_head,
                                     rp.ContentRef("ab" * 32, 900), (), ())
    rp.check_publication_record(record, authorization, "x-v1.0.0")
    at("publication result x-v1.0.0.head", "authorized at", rp.check_publication_record, record,
       rp.Authorization(**{**authorization.__dict__, "head": "3" * 40}), "x-v1.0.0")
    at("publication result x-v1.0.0.manifest", "prepared manifest", rp.check_publication_record, record,
       rp.Authorization(**{**authorization.__dict__, "manifest": rp.ContentRef("cd" * 32, 900)}), "x-v1.0.0")
    conflict = rp.PublicationRecord("x-v1.0.0", "conflict", False, ("tag-conflict: elsewhere",), None, None, None)
    at("publication result x-v1.0.0", "tag-conflict", rp.check_publication_record, conflict, authorization, "x-v1.0.0")


@case
def new_candidates_are_published_from_the_head_one_package_each():
    result, runner, forge, graph = run_publication("publish-new")
    assert result.exit_status == 0 and not result.failures, result
    assert [call["package"] for call in runner.calls] == ["git-wt-cli", "sniff-detection-cli"]
    for call in runner.calls:
        assert call["head"] == graph["H"], call
        assert call["origin"] == f"https://github.com/{CANONICAL}.git"
        assert [p["name"] for p in call["config"]["package"]] == [call["package"]]
        assert call["config"]["workspace"].get("git_tag_enable", True) is True
        assert "--manifest-path" in call["argv"] and "--forge" in call["argv"]
        assert "GITHUB_TOKEN" not in call["env"] and call["env"]["GIT_TOKEN"] == "app-token"
        assert call["env"]["GIT_COMMITTER_EMAIL"] == f"4242+{BOT}@users.noreply.github.com"
    assert {tag: target for tag, target in forge.tags.items() if target == graph["H"]} == {
        "git-wt-cli-v0.1.1": graph["H"], "sniff-detection-cli-v0.2.0": graph["H"]}
    assert all(c.state == rp.COMPLETE for c in result.candidates)


@case
def results_are_recorded_after_each_github_write():
    result, runner, _, _ = run_publication("publish-order")
    assert result.exit_status == 0, result
    assert runner.events == [("release-plz", "git-wt-cli-v0.1.1"), ("record", "git-wt-cli-v0.1.1"),
                             ("release-plz", "sniff-detection-cli-v0.2.0"), ("record", "sniff-detection-cli-v0.2.0")], \
        runner.events
    for call in runner.client_calls:
        assert call["argv"][:3] == ["evidence-client", "release", "record-result"], call
        assert call["argv"][-2:] == ["--output", "json"], call

    # A record that does not bind the authorization stops the batch after the
    # first write; nothing further is released.
    graph = release_repository("publish-record-mismatch")
    forge = FakeForge()
    released_before(forge, graph)
    runner = FakeReleasePlz(forge, graph["H"])
    config = rp.load_release_config(SHIPPED_CONFIG)
    candidates = rp.publication_candidates(runner, graph["repo"], graph["H"], config, forge)
    authorization = authorized(forge, graph, candidates, manifest={"sha256": "cd" * 32, "bytes": 900})

    def record(tag):
        runner.events.append(("record", tag))
        return rp.parse_publication_record(json.dumps(client_record(forge, tag, graph["H"])))

    with redirect_stdout(io.StringIO()):
        result = rp.publish(runner=runner, forge=forge, repo=graph["repo"], workdir=SCRATCH / "mismatch-work",
                            config=config, candidates=candidates, head_sha=graph["H"], authorization=authorization, record=record,
                            env={"PATH": os.environ["PATH"]})
    assert result.exit_status == 1 and [call["package"] for call in runner.calls] == ["git-wt-cli"], result
    assert any("prepared manifest" in failure for failure in result.failures), result.failures


@case
def a_complete_rerun_writes_nothing():
    def complete(forge, head):
        for tag in ("git-wt-cli-v0.1.1", "sniff-detection-cli-v0.2.0"):
            forge.tags[tag] = head
            forge.releases[tag] = rp.ReleaseRecord(exists=True, url="u")
    result, runner, _, _ = run_publication("publish-rerun", complete)
    assert result.exit_status == 0 and runner.calls == [], (result, runner.calls)
    # Each complete tag's result is still reconciled; the client writes
    # nothing when the state is unchanged.
    assert runner.events == [("record", "git-wt-cli-v0.1.1"), ("record", "sniff-detection-cli-v0.2.0")], runner.events


@case
def a_tag_without_its_release_is_recovered_without_moving_the_tag():
    def tag_only(forge, head):
        forge.tags["git-wt-cli-v0.1.1"] = head
    result, runner, forge, graph = run_publication("publish-recover", tag_only, local_tag="git-wt-cli-v0.1.1")
    assert result.exit_status == 0, result
    recovery = runner.calls[0]
    assert recovery["package"] == "git-wt-cli" and recovery["config"]["workspace"]["git_tag_enable"] is False
    assert "git-wt-cli-v0.1.1" not in recovery["local_tags"], recovery["local_tags"]
    assert git(graph["repo"], "rev-parse", "git-wt-cli-v0.1.1") == graph["H"], "the session's tag is untouched"
    assert forge.tags["git-wt-cli-v0.1.1"] == graph["H"]
    assert runner.calls[1]["config"]["workspace"].get("git_tag_enable", True) is True


@case
def a_partial_batch_resumes_idempotently():
    graph = release_repository("publish-resume")
    forge = FakeForge()
    released_before(forge, graph)
    first, runner, forge, _ = run_publication("publish-resume", exit_for={"sniff-detection-cli": 3}, graph=graph,
                                              forge=forge)
    assert first.exit_status == 3 and [call["package"] for call in runner.calls] == ["git-wt-cli", "sniff-detection-cli"]
    # Main moved on; the rerun recovers at the authorized head, not main's tip.
    second, runner, forge, _ = run_publication("publish-resume-2", graph=graph, forge=forge)
    assert second.exit_status == 0 and [call["package"] for call in runner.calls] == ["sniff-detection-cli"], second
    assert runner.events == [("record", "git-wt-cli-v0.1.1"), ("release-plz", "sniff-detection-cli-v0.2.0"),
                             ("record", "sniff-detection-cli-v0.2.0")], runner.events
    assert forge.tags["git-wt-cli-v0.1.1"] == forge.tags["sniff-detection-cli-v0.2.0"] == graph["H"]
    third, runner, _, _ = run_publication("publish-resume-3", graph=graph, forge=forge)
    assert third.exit_status == 0 and runner.calls == [], third


@case
def publication_refuses_without_a_verified_authorization():
    head_failures = [
        ({"outcome": "not-ready", "basis": rp._ABSENT, "reasons": ["not-ready: alpha/macos-latest/L1 missing"]},
         "not-ready"),
        ({"outcome": "main-advanced", "basis": rp._ABSENT, "reasons": ["main-advanced: tip moved"]}, "main-advanced"),
        ({"outcome": "stale-prepared-release", "basis": rp._ABSENT, "reasons": ["stale-prepared-release: x"]},
         "stale-prepared-release"),
        ({"repository_id": 7}, "repository_id"),
        ({"head": "f" * 40, "main_tip": "f" * 40}, "but the request is for"),
        ({"main_tip": "e" * 40}, "holds only at main's tip"),
        ({"main_tip": rp._ABSENT}, "holds only at main's tip"),
        ({"basis": "recovery", "main_tip": rp._ABSENT}, "no candidate's tag exists"),
    ]
    # Every row refuses before any write, so the rows share one repository,
    # forge, and candidate selection rather than repeating its Git reads.
    graph = release_repository("refuse-auth")
    forge = FakeForge()
    released_before(forge, graph)
    candidates = rp.publication_candidates(rp.Runner(), graph["repo"], graph["H"],
                                           rp.load_release_config(SHIPPED_CONFIG), forge)
    for index, (overrides, reason) in enumerate(head_failures):
        result, runner, _, _ = run_publication(f"refuse-auth-{index}", overrides=overrides, graph=graph, forge=forge,
                                               candidates=candidates)
        assert result.exit_status == 1 and runner.calls == [], (overrides, result, runner.calls)
        assert any(reason in failure for failure in result.failures), (overrides, result.failures)


@case
def publication_refuses_an_authorization_that_disagrees_with_git_or_the_forge():
    # The client's candidates, states, and previous targets must match Git and the forge.
    graph = release_repository("refuse-candidates")
    forge = FakeForge()
    released_before(forge, graph)
    config = rp.load_release_config(SHIPPED_CONFIG)
    candidates = rp.publication_candidates(rp.Runner(), graph["repo"], graph["H"], config, forge)
    request = rp.release_request(graph["H"], candidates)
    base = client_authorization(forge, request)
    for edit, reason in [
        (lambda doc: doc["candidates"].pop(), "but the candidates at"),
        (lambda doc: doc["candidates"][0].update(state="prepared"), "only ['complete', 'new', 'recover']"),
        (lambda doc: doc["candidates"][0].update(state="complete"), "the forge now shows"),
        (lambda doc: doc["candidates"][0].update(previous_target="d" * 40), "previous_target"),
    ]:
        document = copy.deepcopy(base)
        edit(document)
        runner = FakeReleasePlz(forge, graph["H"])
        with redirect_stdout(io.StringIO()):
            result = rp.publish(runner=runner, forge=forge, repo=graph["repo"], workdir=SCRATCH / "refuse-work",
                                config=config, candidates=candidates, head_sha=graph["H"],
                                authorization=rp.parse_authorization(json.dumps(document)),
                                record=lambda tag: (_ for _ in ()).throw(AssertionError("nothing is recorded")),
                                env={"PATH": os.environ["PATH"]})
        assert result.exit_status == 1 and runner.calls == [] and runner.events == [], (reason, result)
        assert any(reason in failure for failure in result.failures), (reason, result.failures)


@case
def previous_tag_ancestry_is_rechecked_before_each_tag():
    # A previous tag outside the head's history is refused before any write.
    def diverged(forge, head):
        forge.tags["sniff-detection-cli-v0.1.5"] = _TEMPLATES["graph"]["S"]
    result, runner, _, _ = run_publication("ancestry-side", diverged)
    assert result.exit_status == 1 and runner.calls == [], result
    assert any("is not an ancestor" in failure for failure in result.failures), result.failures

    # A previous tag that moves after authorization stops the batch before
    # that package's tag; the earlier package is published and recorded.
    graph = release_repository("ancestry-moved")
    forge = FakeForge()
    released_before(forge, graph)

    class MovingReleasePlz(FakeReleasePlz):
        def run(self, argv, *, cwd, env=None):
            completed = super().run(argv, cwd=cwd, env=env)
            if argv[0] == "release-plz":
                self.forge.tags["sniff-detection-cli-v0.1.0"] = graph["S"]
            return completed

    runner = MovingReleasePlz(forge, graph["H"])
    config = rp.load_release_config(SHIPPED_CONFIG)
    candidates = rp.publication_candidates(runner, graph["repo"], graph["H"], config, forge)
    client = rp.EvidenceClientRunner(runner, "evidence-client", repo=graph["repo"], env={})
    with redirect_stdout(io.StringIO()):
        result = rp.publish(runner=runner, forge=forge, repo=graph["repo"], workdir=SCRATCH / "moved-work",
                            config=config, candidates=candidates, head_sha=graph["H"], authorization=authorized(forge, graph, candidates),
                            record=client.record_result, env={"PATH": os.environ["PATH"]})
    assert result.exit_status == 1 and [call["package"] for call in runner.calls] == ["git-wt-cli"], result
    assert runner.events == [("release-plz", "git-wt-cli-v0.1.1"), ("record", "git-wt-cli-v0.1.1")], runner.events
    assert any("tag sniff-detection-cli-v0.1.0" in failure and "authorized after" in failure
               for failure in result.failures), result.failures


@case
def refused_remote_states_stop_before_any_release_command():
    def wrong_target(forge, head):
        forge.tags["sniff-detection-cli-v0.2.0"] = "f" * 40

    def release_only(forge, head):
        forge.releases["git-wt-cli-v0.1.1"] = rp.ReleaseRecord(exists=True, url="u")

    def draft(forge, head):
        forge.tags["git-wt-cli-v0.1.1"] = head
        forge.releases["git-wt-cli-v0.1.1"] = rp.ReleaseRecord(exists=True, draft=True, url="u")

    for name, prepare, reason in [
        ("refuse-release-only", release_only, "its tag does not"),
        ("refuse-draft", draft, "draft"),
    ]:
        result, runner, _, _ = run_publication(name, prepare)
        assert result.exit_status == 1 and runner.calls == [], (name, result, runner.calls)
        assert any(reason in failure for failure in result.failures), (name, result.failures)

    # A tag that appears at another commit after selection, or an API
    # failure, is refused through the same pre-mutation check.
    graph = release_repository("refuse-late")
    for label, change, reason in [("moved", wrong_target, "never moved"),
                                  ("api", lambda forge, head: forge.failing.add("sniff-detection-cli-v0.2.0"), "HTTP 503")]:
        forge = FakeForge()
        released_before(forge, graph)
        config = rp.load_release_config(SHIPPED_CONFIG)
        candidates = rp.publication_candidates(rp.Runner(), graph["repo"], graph["H"], config, forge)
        authorization = authorized(forge, graph, candidates)
        change(forge, graph["H"])
        runner = FakeReleasePlz(forge, graph["H"])
        with redirect_stdout(io.StringIO()):
            try:
                result = rp.publish(runner=runner, forge=forge, repo=graph["repo"], workdir=SCRATCH / f"late-{label}",
                                    config=config, candidates=candidates, head_sha=graph["H"], authorization=authorization,
                                    record=lambda tag: None, env={"PATH": os.environ["PATH"]})
            except rp.ReleasePathError as error:
                raise AssertionError(f"{label}: publish must report, not raise: {error}") from None
        assert result.exit_status == 1 and runner.calls == [], (label, result)
        assert any(reason in failure for failure in result.failures), (label, result.failures)


@case
def a_failure_after_the_first_package_keeps_its_status_and_inventory():
    result, runner, forge, graph = run_publication("publish-partial", exit_for={"sniff-detection-cli": 3})
    assert result.exit_status == 3, result
    states = {c.package: c.state for c in result.candidates}
    assert states == {"git-wt-cli": rp.COMPLETE, "sniff-detection-cli": rp.NEW}, states
    assert any("exited 3" in failure for failure in result.failures), result.failures
    # The failed write is still reconciled with the client.
    assert runner.events[-1] == ("record", "sniff-detection-cli-v0.2.0"), runner.events


@case
def remote_tags_are_peeled_to_their_commit():
    commit, tag_object = "1" * 40, "2" * 40
    assert rp.peeled_tag_target(f"{commit}\trefs/tags/x-v1.0.0\n", "x-v1.0.0") == commit
    annotated = f"{tag_object}\trefs/tags/x-v1.0.0\n{commit}\trefs/tags/x-v1.0.0^{{}}\n"
    assert rp.peeled_tag_target(annotated, "x-v1.0.0") == commit
    assert rp.peeled_tag_target("", "x-v1.0.0") is None
    expect_error("ls-remote", rp.peeled_tag_target, f"{commit}\trefs/tags/x-v1.0.0-rc\n", "x-v1.0.0")


@case
def automation_env_scopes_the_token_and_identity_to_one_process():
    env = rp.automation_env({"GITHUB_TOKEN": "default", "GH_TOKEN": "x", "GIT_CONFIG_COUNT": "1",
                             "GIT_CONFIG_KEY_0": "core.autocrlf", "GIT_CONFIG_VALUE_0": "false"},
                            token="app", bot_login=BOT, bot_id=9)
    assert "GITHUB_TOKEN" not in env and "GH_TOKEN" not in env and env["GIT_TOKEN"] == "app"
    assert env["GIT_CONFIG_COUNT"] == "3" and env["GIT_CONFIG_KEY_0"] == "core.autocrlf"
    assert (env["GIT_CONFIG_KEY_1"], env["GIT_CONFIG_VALUE_1"]) == ("credential.helper", "")
    assert "${GIT_TOKEN}" in env["GIT_CONFIG_VALUE_2"] and "app" not in env["GIT_CONFIG_VALUE_2"]
    assert env["GIT_AUTHOR_EMAIL"] == f"9+{BOT}@users.noreply.github.com"


# --- integration routing ----------------------------------------------------

def release_event(tag) -> dict:
    return {"action": "published", "release": {"tag_name": tag, "draft": False}}


@case
def only_an_exact_integration_tag_selects_one_build():
    for package, directory in ir.INTEGRATIONS.items():
        for version in ("1.2.3", "0.1.0-rc.1", "2.0.0+build.5", "1.0.0-alpha-1.beta+exp.sha.5114f85"):
            selection = ir.select_integration("release", CANONICAL, release_event(f"{package}-v{version}"))
            assert selection.matrix() == {"include": [
                {"package": package, "package_dir": directory, "tag": f"{package}-v{version}"}]}, selection
    for tag in [
        "sniff-detection-cli-v0.2.0",
        "arcam-amp-integration-extra-v1.0.0",
        "xarcam-amp-integration-v1.0.0",
        "arcam-amp-integration-v1.0.0;rm -rf /",
        "arcam-amp-integration-v1.0.0\n",
        "arcam-amp-integration-v01.0.0",
        "arcam-amp-integration-v1.0",
        "arcam-amp-integration-1.0.0",
        "eversolo-integration-v$(id)",
    ]:
        selection = ir.select_integration("release", CANONICAL, release_event(tag))
        assert selection.matrix() == {"include": []}, (tag, selection)
    assert ir.select_integration("release", CANONICAL, {**release_event("eversolo-integration-v1.0.0"),
                                                         "action": "created"}).package is None
    assert ir.select_integration("release", "someone/fork", release_event("eversolo-integration-v1.0.0")).package is None
    for bad in (None, 7, ""):
        expect_error("release.tag_name", ir.select_integration, "release", CANONICAL, release_event(bad))
    expect_error("release", ir.select_integration, "release", CANONICAL, {"action": "published"})


# --- command wiring ---------------------------------------------------------

def run_cli(script: str, args: list[str], event, event_name: str, cwd: Path) -> tuple[int, str, dict]:
    event_path = SCRATCH / f"event-{len(os.listdir(SCRATCH))}.json"
    event_path.write_text(event if isinstance(event, str) else json.dumps(event), encoding="utf-8")
    output = event_path.with_suffix(".out")
    output.write_text("", encoding="utf-8")
    env = {**os.environ, "GITHUB_EVENT_PATH": str(event_path), "GITHUB_EVENT_NAME": event_name,
           "GITHUB_REPOSITORY": CANONICAL, "GITHUB_OUTPUT": str(output), "PYTHONUTF8": "1"}
    env.pop("GITHUB_STEP_SUMMARY", None)
    completed = subprocess.run([sys.executable, str(ROOT / "scripts" / "ci" / script), *args], cwd=cwd, env=env,
                               capture_output=True, text=True, encoding="utf-8", check=False)
    outputs = dict(line.split("=", 1) for line in output.read_text(encoding="utf-8").splitlines())
    return completed.returncode, completed.stdout + completed.stderr, outputs


@case
def the_select_command_writes_outputs_and_locates_errors():
    graph = release_repository("cli")
    repo = graph["repo"]
    git(repo, "checkout", "--quiet", "main")
    # `release_path.py` has no event selector any more: nothing it runs is
    # decided by an event payload.
    code, text, _ = run_cli("release_path.py", ["select", "prepare"], {}, "workflow_run", repo)
    assert code == 2 and "invalid choice" in text, (code, text)
    code, text, outputs = run_cli("integration_release.py", ["select", "--no-resolve"],
                                  release_event("sony-receiver-integration-v1.0.0"), "release", repo)
    assert code == 0 and outputs["selected"] == "true" and json.loads(outputs["matrix"])["include"][0]["package"] == \
        "sony-receiver-integration", (code, text, outputs)
    code, text, outputs = run_cli("integration_release.py", ["select", "--no-resolve"],
                                  release_event("git-wt-cli-v0.1.1"), "release", repo)
    assert code == 0 and outputs == {"selected": "false", "matrix": '{"include":[]}'}, (code, text, outputs)
    code, text, outputs = run_cli("integration_release.py", ["select", "--no-resolve"], {"action": "published"},
                                  "release", repo)
    assert code == 1 and "release" in text and outputs == {}, (code, text, outputs)


# --- shared validators, field by field -------------------------------------

def raised(function, *args, **kwargs) -> rp.ReleasePathError:
    try:
        function(*args, **kwargs)
    except rp.ReleasePathError as error:
        return error
    raise AssertionError(f"{function.__name__}{args!r} must be refused")


def at(path: str, message: str, function, *args, **kwargs) -> rp.ReleasePathError:
    """`function(...)` raises a `ReleasePathError` located exactly at `path`
    whose message contains `message`."""
    error = raised(function, *args, **kwargs)
    assert error.path == path and message in error.message, f"expected {path!r} …{message}…, found {error}"
    return error


@case
def shared_validators_locate_every_field_shape():
    sha = "0123456789abcdef" * 2 + "01234567"
    valid = {
        rp.req_str: "x",
        rp.req_bool: False,
        rp.req_int: 0,
        rp.req_repository: "owner-1/name.rs_x",
        rp.req_sha: sha,
        rp.req_object: {},
    }
    wrong_type = {
        rp.req_str: [7, True, ["x"], {}],
        rp.req_bool: [1, 0, "true", "false", []],
        rp.req_int: [True, False, "7", 7.0, []],
        rp.req_repository: [7, {"full_name": CANONICAL}],
        rp.req_sha: [int("1" * 40), ["a" * 40]],
        rp.req_object: [[], "", 0, False],
    }
    # Empty strings and format violations; an object's `{}` is valid above.
    malformed = {
        rp.req_str: [""],
        rp.req_repository: ["", "owner", "owner/name/extra", "/name", "owner/", "own er/name", "owner/na me"],
        rp.req_sha: ["", "a" * 39, "a" * 41, "A" * 40, "g" * 40, " " + "a" * 39],
    }
    for validator, value in valid.items():
        name = validator.__name__
        assert validator({"f": {"v": value}}, "f.v") == value, name
        absent = at("f.v", "is absent", validator, {"f": {}}, "f.v")
        null = at("f.v", "is null", validator, {"f": {"v": None}}, "f.v")
        assert absent.message != null.message, name
        at("f.v", "is absent", validator, {}, "f.v")
        at("f", "is null", validator, {"f": None}, "f.v")
        at("f", "must be an object", validator, {"f": 7}, "f.v")
        for wrong in wrong_type[validator]:
            at("f.v", "must be a", validator, {"f": {"v": wrong}}, "f.v")
        for bad in malformed.get(validator, []):
            at("f.v", "must", validator, {"f": {"v": bad}}, "f.v")


@case
def label_lists_are_read_whole_or_refused():
    def names(labels):
        return rp.req_label_names({"pr": {"labels": labels}}, "pr.labels")

    assert names([]) == []
    assert names([{"name": "release", "color": "fff"}, {"name": "automated"}]) == ["release", "automated"]
    at("pr.labels", "is absent", rp.req_label_names, {"pr": {}}, "pr.labels")
    at("pr.labels", "is null", rp.req_label_names, {"pr": {"labels": None}}, "pr.labels")
    for whole in ("release", {"name": "release"}, 7, True):
        at("pr.labels", "must be a list", names, whole)
    for labels, path, message in [
        ([{"name": "release"}, 7], "pr.labels[1]", "must be a label object"),
        ([{"name": "release"}, None], "pr.labels[1]", "must be a label object"),
        (["release", "automated"], "pr.labels[0]", "must be a label object"),
        ([7, 8, 9], "pr.labels[0]", "must be a label object"),
        ([{"name": "release"}, {"name": None}], "pr.labels[1].name", "is null"),
        ([{"name": "release"}, {}], "pr.labels[1].name", "is absent"),
        ([{"name": ""}], "pr.labels[0].name", "must not be empty"),
        ([{"name": 7}], "pr.labels[0].name", "must be a string"),
    ]:
        at(path, message, names, labels)


@case
def publication_reads_every_selector_strictly():
    extra = pull_request_event()
    extra["sender"] = {"login": BOT}
    extra["pull_request"].update(draft=False, auto_merge=None, body=None)
    extra["pull_request"]["head"]["label"] = "yankeeinlondon:release-plz-2026-11-08"
    assert rp.select_publication("pull_request", CANONICAL, extra, BOT).selected, "unknown fields are ignored"
    # Closed without merging: GitHub sends no merge commit, and that is a no-op.
    unmerged = edited(edited(pull_request_event(), "pull_request.merged", False), "pull_request.merge_commit_sha", None)
    assert not rp.select_publication("pull_request", CANONICAL, unmerged, BOT).selected
    # An unrelated pull request from a deleted fork stays a no-op, not a crash.
    deleted_fork = edited(edited(pull_request_event(), "pull_request.labels", []), "pull_request.head.repo", None)
    assert not rp.select_publication("pull_request", CANONICAL, deleted_fork, BOT).selected
    for path, value, message in [
        ("action", 7, "must be a string"),
        ("pull_request", None, "is null"),
        ("pull_request.merged", None, "is null"),
        ("pull_request.labels", {"name": "release"}, "must be a list"),
        ("pull_request.base.ref", rp._ABSENT, "is absent"),
        ("pull_request.head.ref", 7, "must be a string"),
        ("pull_request.base.repo", None, "is null"),
        ("pull_request.base.repo.full_name", "owner", "owner/name"),
        ("pull_request.head.repo", None, "is null"),
        ("pull_request.head.repo.full_name", None, "is null"),
        ("pull_request.user", None, "is null"),
        ("pull_request.user.type", rp._ABSENT, "is absent"),
        ("pull_request.user.login", "", "must not be empty"),
        ("pull_request.merge_commit_sha", "b" * 39, "40-digit"),
        ("pull_request.head.sha", 7, "must be a string"),
        ("pull_request.number", "7", "must be an integer"),
        ("pull_request.number", True, "must be an integer"),
    ]:
        at(path, message, rp.select_publication, "pull_request", CANONICAL, edited(pull_request_event(), path, value), BOT)


# --- the release configuration loader ---------------------------------------

_WORKSPACE_CELLS = {
    "release": "false",
    "git_only": "true",
    "publish": "false",
    "release_always": "false",
    "pr_branch_prefix": '"release-plz-"',
    "git_tag_name": '"{{ package }}-v{{ version }}"',
}
_PACKAGES = ('[[package]]\nname = "git-wt-cli"\nrelease = true\n\n'
             '[[package]]\nname = "sniff-detection-cli"\nrelease = true\nchangelog_path = "sniff/cli/CHANGELOG.md"\n\n'
             '[[package]]\nname = "evidence-client-cli"\nrelease = true\n')


def config_text(packages: str = _PACKAGES, **cells) -> str:
    """A minimal valid configuration; a cell set to None is omitted. A
    `packages` that is a bare key (`package = ...`) goes before `[workspace]`,
    where TOML reads it as a root key rather than a workspace setting."""
    workspace = {**_WORKSPACE_CELLS, **cells}
    table = "[workspace]\n" + "".join(f"{key} = {value}\n" for key, value in workspace.items() if value is not None)
    return packages + table if packages.startswith("package =") else table + "\n" + packages


@case
def the_toml_loader_accepts_equivalent_syntax_and_refuses_ambiguity():
    canonical = rp.load_release_config(config_text())
    literal_and_comments = (
        "# leading comment\n[workspace] # trailing comment\nrelease = false\ngit_only = true # tags only\n"
        "publish = false\nrelease_always = false\npr_branch_prefix = 'release-plz-'\n"
        "git_tag_name = '{{ package }}-v{{ version }}'\n\n"
        "[[package]]\nname = 'git-wt-cli'\nrelease = true\n"
        '[[package]]\n"name" = "sniff-detection-cli"\nrelease = true\nchangelog_path = """sniff/cli/CHANGELOG.md"""\n'
        "[[package]]\nname = 'evidence-client-cli' # the client\nrelease = true\n"
    )
    dotted_and_inline = (
        "workspace.release = false\nworkspace.git_only = true\nworkspace.publish = false\n"
        "workspace.release_always = false\nworkspace.pr_branch_prefix = \"release-plz-\"\n"
        "workspace.git_tag_name = \"{{ package }}-v{{ version }}\"\n"
        'package = [\n  { name = "git-wt-cli", release = true },\n'
        '  { name = "sniff-detection-cli", release = true, changelog_path = "sniff/cli/CHANGELOG.md" },\n'
        '  { name = "evidence-client-cli", release = true },\n]\n'
    )
    for text in (literal_and_comments, dotted_and_inline):
        config = rp.load_release_config(text)
        assert (config.workspace, config.packages) == (canonical.workspace, canonical.packages), config
    for text in [
        config_text().replace("release = false\n", "release = false\nrelease = false\n", 1),
        "workspace.release = false\n" + config_text(),
        config_text() + "\n[workspace]\n",
        config_text().replace("git_only = true", "git_only = true false"),
        config_text().replace('"release-plz-"', '"release-plz-'),
        config_text() + "]]\n",
        config_text(release="null"),
    ]:
        at("release-plz.toml", "invalid TOML", rp.load_release_config, text)
    at("workspace", "is absent", rp.load_release_config, "")
    at("workspace", "must be an object", rp.load_release_config, "workspace = 7\n" + _PACKAGES)
    for packages, path, message in [
        ("package = []\n", "release-plz.toml:package", "must be exactly"),
        ("", "package", "is absent"),
        ('package = "git-wt-cli"\n', "release-plz.toml:package", "must be a list of tables"),
        ('package = ["git-wt-cli"]\n', "release-plz.toml:package[0]", "must be a table"),
        ("[[package]]\nrelease = true\n", "release-plz.toml:package[0].name", "is absent"),
        ("[[package]]\nname = 7\n", "release-plz.toml:package[0].name", "must be a string"),
        (_PACKAGES + '[[package]]\nname = "git-wt-cli"\n', "release-plz.toml:package[3].name", "duplicate"),
        (_PACKAGES.replace('"sniff/cli/CHANGELOG.md"', "7"), "release-plz.toml:package[1].changelog_path",
         "must be a string"),
        (_PACKAGES.replace('"sniff/cli/CHANGELOG.md"', '""'), "release-plz.toml:package[1].changelog_path",
         "must not be empty"),
        (_PACKAGES.replace("release = true", 'release = "true"', 1), "release-plz.toml:package[0].release",
         "must be a boolean"),
    ]:
        at(path, message, rp.load_release_config, config_text(packages=packages))


@case
def every_required_release_setting_is_typed_and_located():
    for key, wrong_type, wrong_value in [
        ("release", '"false"', "true"),
        ("git_only", "1", "false"),
        ("publish", '"no"', "true"),
        ("release_always", "0", "true"),
        ("pr_branch_prefix", "7", '"release-"'),
        ("git_tag_name", "true", '"v{{ version }}"'),
    ]:
        where = f"release-plz.toml:workspace.{key}"
        at(where, "must be a", rp.load_release_config, config_text(**{key: wrong_type}))
        at(where, "is absent", rp.load_release_config, config_text(**{key: None}))
        at(where, "must be", rp.load_release_config, config_text(**{key: wrong_value}))
    at("release-plz.toml:workspace.pr_branch_prefix", "must not be empty", rp.load_release_config,
       config_text(pr_branch_prefix='""'))
    # Optional carried settings: absent keeps release-plz's default; present must be typed.
    carried = rp.load_release_config(config_text(git_release_enable="true", git_release_name='"{{ package }}"'))
    assert carried.workspace["git_release_name"] == "{{ package }}"
    assert "git_release_draft" not in rp.load_release_config(config_text()).workspace
    rp.load_release_config(config_text(git_release_draft="false"))
    at("release-plz.toml:workspace.git_release_enable", "string or boolean", rp.load_release_config,
       config_text(git_release_enable="1"))
    at("release-plz.toml:workspace.git_release_draft", "must be false", rp.load_release_config,
       config_text(git_release_draft="true"))


# --- the GitHub forge over HTTP ---------------------------------------------

class LoopbackHTTPServer(ThreadingHTTPServer):
    """`ThreadingHTTPServer` without the startup name lookup: `HTTPServer.server_bind`
    calls `socket.getfqdn`, which blocks for tens of seconds on a host with slow DNS
    even for a numeric address."""

    def server_bind(self):
        socketserver.TCPServer.server_bind(self)
        self.server_name, self.server_port = self.server_address[:2]


@contextmanager
def no_name_resolution():
    """Make any host name lookup raise, so fixture startup that resolves names
    fails at once instead of waiting on the host's resolver."""

    def refuse(*args, **kwargs):
        raise AssertionError(f"fixture startup resolved a host name: {args!r}")

    names = ("getfqdn", "gethostbyaddr", "gethostbyname", "gethostbyname_ex", "getaddrinfo", "getnameinfo")
    saved = {name: getattr(socket, name) for name in names}
    for name in names:
        setattr(socket, name, refuse)
    try:
        yield
    finally:
        for name, original in saved.items():
            setattr(socket, name, original)


class FakeApi:
    """A local stand-in for the GitHub REST API. `routes` maps a request path,
    query included, to `(status, body)`; a str body is sent verbatim. Every
    request's path and headers are recorded."""

    def __init__(self):
        self.routes: dict[str, tuple[int, object]] = {}
        self.requests: list[dict] = []
        api = self

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):  # noqa: N802 - the http.server hook name
                api.requests.append({"path": self.path, "headers": self.headers})
                status, body = api.routes.get(self.path, (404, {"message": "Not Found"}))
                data = (body if isinstance(body, str) else json.dumps(body)).encode()
                self.send_response(status)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            def log_message(self, *args):
                pass

        with no_name_resolution():
            self.server = LoopbackHTTPServer(("127.0.0.1", 0), Handler)

    @property
    def url(self) -> str:
        return f"http://127.0.0.1:{self.server.server_address[1]}"

    def reset(self, routes: dict) -> None:
        self.routes, self.requests = routes, []


@contextmanager
def api_at(url: str):
    """`GITHUB_API_URL` set to `url` with any host proxy bypassed, restored after."""
    saved = {key: os.environ.get(key) for key in ("GITHUB_API_URL", "NO_PROXY", "no_proxy")}
    os.environ.update(GITHUB_API_URL=url, NO_PROXY="127.0.0.1", no_proxy="127.0.0.1")
    try:
        yield
    finally:
        for key, value in saved.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value


@contextmanager
def serving():
    api = FakeApi()
    thread = threading.Thread(target=api.server.serve_forever, kwargs={"poll_interval": 0.01}, daemon=True)
    thread.start()
    try:
        with api_at(api.url):
            yield api
    finally:
        api.server.shutdown()
        api.server.server_close()


def http_forge(token: str | None = "app-token", repo: Path = SCRATCH) -> rp.GitHubForge:
    return rp.GitHubForge(repository=CANONICAL, token=token, repo=repo, runner=rp.Runner(), git_env=rp._git_env())


TAG = "git-wt-cli-v0.1.1"
BY_TAG = f"/repos/{CANONICAL}/releases/tags/{TAG}"


def page(number: int) -> str:
    return f"/repos/{CANONICAL}/releases?per_page=100&page={number}"


def release_body(tag: str = TAG, **overrides) -> dict:
    return {"id": 1, "tag_name": tag, "draft": False, "html_url": f"https://example.invalid/{tag}", "assets": [],
            **overrides}


@case
def github_forge_reads_release_state_over_http():
    others = [release_body(f"other-v0.0.{n}") for n in range(100)]
    with serving() as api:
        forge = http_forge()
        api.reset({BY_TAG: (200, release_body())})
        assert forge.release(TAG) == rp.ReleaseRecord(exists=True, draft=False, url=f"https://example.invalid/{TAG}")
        assert [r["path"] for r in api.requests] == [BY_TAG], "a published Release needs no list scan"
        for request in api.requests:
            assert request["headers"]["Authorization"] == "Bearer app-token", request["headers"]
            assert request["headers"]["Accept"] == "application/vnd.github+json"
            assert request["headers"]["X-GitHub-Api-Version"] == "2022-11-28"

        # The by-tag endpoint hides drafts; the list shows them.
        api.reset({page(1): (200, [release_body("other-v1.0.0"), release_body(draft=True)])})
        assert forge.release(TAG) == rp.ReleaseRecord(exists=True, draft=True, url=f"https://example.invalid/{TAG}")
        assert [r["path"] for r in api.requests] == [BY_TAG, page(1)]

        api.reset({page(1): (200, others), page(2): (200, [release_body(draft=True)])})
        assert forge.release(TAG).draft is True, "a full page continues to the next"

        for listing in ([release_body("other-v1.0.0")], []):
            api.reset({page(1): (200, listing)})
            assert forge.release(TAG) == rp.ReleaseRecord(exists=False), listing
            assert [r["path"] for r in api.requests] == [BY_TAG, page(1)], "a short page ends the scan"

        api.reset({f"/users/{BOT.replace('[', '%5B').replace(']', '%5D')}": (200, {"id": 4242, "login": BOT})})
        assert forge.user_id(BOT) == 4242

        # A tag cannot escape its path segment.
        odd = "a/b v1?x#y"
        api.reset({})
        assert raised(forge.release, odd)
        assert api.requests[0]["path"] == f"/repos/{CANONICAL}/releases/tags/a%2Fb%20v1%3Fx%23y", api.requests

        api.reset({BY_TAG: (200, release_body())})
        http_forge(token=None).release(TAG)
        assert "Authorization" not in api.requests[0]["headers"], "no token sends no credential"


@case
def github_forge_never_reads_a_failure_or_malformed_response_as_absence():
    tag_source = f"GET releases/tags/{TAG}"
    raw_source = f"GET {BY_TAG}"
    user = f"/users/{BOT.replace('[', '%5B').replace(']', '%5D')}"
    with serving() as api:
        forge = http_forge()
        for routes, path, message in [
            ({BY_TAG: (500, {"message": "boom"})}, tag_source, "unexpected HTTP 500"),
            ({BY_TAG: (403, {"message": "rate limited"})}, tag_source, "unexpected HTTP 403"),
            ({BY_TAG: (401, {"message": "Bad credentials"})}, tag_source, "unexpected HTTP 401"),
            ({page(1): (500, [])}, "GET releases", "unexpected HTTP 500"),
            ({page(1): (200, {"releases": []})}, "GET releases", "non-list body"),
            ({page(1): (200, [7])}, "GET releases[0]", "must be an object"),
            ({page(1): (200, [{"id": 1}])}, "GET releases[0].tag_name", "is absent"),
            ({page(1): (200, [release_body(draft=None)])}, "GET releases[0].draft", "is null"),
            ({BY_TAG: (200, '{"tag_name": ')}, raw_source, "invalid JSON"),
            ({BY_TAG: (200, json.dumps(release_body())[:-1] + ', "draft": false}')}, raw_source, "duplicate"),
            ({BY_TAG: (200, "")}, raw_source, "invalid JSON"),
            ({BY_TAG: (200, json.dumps(release_body()) + " []")}, raw_source, "invalid JSON"),
            ({BY_TAG: (200, [release_body()])}, tag_source, "must be a Release object"),
            ({BY_TAG: (200, {k: v for k, v in release_body().items() if k != "draft"})}, f"{tag_source}.draft",
             "is absent"),
            ({BY_TAG: (200, release_body(draft="false"))}, f"{tag_source}.draft", "must be a boolean"),
            ({BY_TAG: (200, release_body(html_url=None))}, f"{tag_source}.html_url", "is null"),
            ({BY_TAG: (200, release_body("git-wt-cli-v0.1.2"))}, f"{tag_source}.tag_name", "expected"),
        ]:
            api.reset(routes)
            at(path, message, forge.release, TAG)
        for routes, path, message in [
            ({}, f"GET users/{BOT}", "unexpected HTTP 404"),
            ({user: (200, {"id": True})}, f"GET users/{BOT}.id", "must be an integer"),
            ({user: (200, {"id": "4242"})}, f"GET users/{BOT}.id", "must be an integer"),
            ({user: (200, {"login": BOT})}, f"GET users/{BOT}.id", "is absent"),
            ({user: (200, [{"id": 4242}])}, f"GET users/{BOT}", "must be an object"),
        ]:
            api.reset(routes)
            at(path, message, forge.user_id, BOT)
    # Nothing listens on a port that was just released.
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        closed = probe.getsockname()[1]
    with api_at(f"http://127.0.0.1:{closed}"):
        at(raw_source, "request failed", http_forge().release, TAG)


# --- tags on a real origin --------------------------------------------------

LIGHT, NEAR, ANNOTATED, MISSING = (
    "arcam-amp-integration-v1.0.0",
    "arcam-amp-integration-v1.0.0-rc.1",
    "eversolo-integration-v2.0.0-rc.1",
    "sony-receiver-integration-v9.9.9",
)


def tagged_origin() -> dict:
    """A bare `origin` holding a lightweight, a similarly named, and an
    annotated tag, and an empty consumer repository whose `origin` it is, so
    only the remote can answer. Its cases only read it, so it is built once
    per process."""
    if "origin" not in _TEMPLATES:
        _TEMPLATES["origin"] = _build_tagged_origin("tags")
    return _TEMPLATES["origin"]


def _build_tagged_origin(name: str) -> dict:
    source = SCRATCH / f"{name}-source"
    source.mkdir()
    git(source, "init", "--quiet", "--initial-branch=main")
    git(source, "commit", "--quiet", "--allow-empty", "-m", "one")
    first = git(source, "rev-parse", "HEAD")
    git(source, "commit", "--quiet", "--allow-empty", "-m", "two")
    second = git(source, "rev-parse", "HEAD")
    git(source, "tag", LIGHT, first)
    git(source, "tag", NEAR, second)
    git(source, "tag", "-a", "-m", "annotated", ANNOTATED, second)
    origin = SCRATCH / f"{name}-origin.git"
    git(SCRATCH, "clone", "--quiet", "--bare", str(source), str(origin))
    consumer = SCRATCH / f"{name}-consumer"
    consumer.mkdir()
    git(consumer, "init", "--quiet")
    git(consumer, "remote", "add", "origin", str(origin))
    orphan = SCRATCH / f"{name}-orphan"
    orphan.mkdir()
    git(orphan, "init", "--quiet")
    return {"consumer": consumer, "orphan": orphan, "first": first, "second": second,
            "tag_object": git(source, "rev-parse", ANNOTATED)}


@case
def remote_tag_targets_are_peeled_from_a_real_origin():
    remote = tagged_origin()
    forge = http_forge(repo=remote["consumer"])
    assert forge.remote_tag_target(LIGHT) == remote["first"]
    assert forge.remote_tag_target(NEAR) == remote["second"]
    assert remote["tag_object"] != remote["second"]
    assert forge.remote_tag_target(ANNOTATED) == remote["second"], "an annotated tag answers its commit"
    assert forge.remote_tag_target(MISSING) is None
    error = raised(http_forge(repo=remote["orphan"]).remote_tag_target, LIGHT)
    assert error.path.startswith("git ls-remote"), "an unreachable origin is an error, never absence"


def run_main(main, argv: list[str], event, event_name: str, env: dict | None = None, **kwargs) -> tuple[int, str, dict]:
    """A command entry point run in-process with a written event; returns its
    exit status, its output, and the step outputs it wrote."""
    event_path = SCRATCH / f"event-{len(os.listdir(SCRATCH))}.json"
    event_path.write_text(event if isinstance(event, str) else json.dumps(event), encoding="utf-8")
    output = event_path.with_suffix(".out")
    output.write_text("", encoding="utf-8")
    full_env = {**os.environ, "GITHUB_EVENT_PATH": str(event_path), "GITHUB_EVENT_NAME": event_name,
                "GITHUB_REPOSITORY": CANONICAL, "GITHUB_OUTPUT": str(output), **(env or {})}
    captured = io.StringIO()
    with redirect_stdout(captured), redirect_stderr(captured):
        code = main(argv, env=full_env, **kwargs)
    outputs = dict(line.split("=", 1) for line in output.read_text(encoding="utf-8").splitlines())
    return code, captured.getvalue(), outputs


@case
def integration_select_resolves_the_tag_commit_from_origin():
    remote = tagged_origin()
    consumer = ["select", "--repo", str(remote["consumer"])]
    for tag, package, commit in [(LIGHT, "arcam-amp-integration", remote["first"]),
                                 (ANNOTATED, "eversolo-integration", remote["second"])]:
        code, text, outputs = run_main(ir.main, consumer, release_event(tag), "release")
        assert code == 0, text
        assert outputs == {
            "selected": "true", "package": package, "tag": tag, "commit": commit,
            "matrix": json.dumps({"include": [{"package": package, "package_dir": ir.INTEGRATIONS[package],
                                               "tag": tag}]}, separators=(",", ":")),
        }, outputs
    code, text, outputs = run_main(ir.main, consumer, release_event(MISSING), "release")
    assert code == 1 and "does not exist on origin" in text and outputs == {}, (code, text, outputs)
    code, text, outputs = run_main(ir.main, ["select", "--repo", str(remote["orphan"])], release_event(LIGHT), "release")
    assert code == 1 and "ls-remote" in text and outputs == {}, (code, text, outputs)
    # Resolution runs only for a selected integration; an unrelated Release needs no origin.
    code, text, outputs = run_main(ir.main, ["select", "--repo", str(remote["orphan"])],
                                   release_event("git-wt-cli-v0.1.1"), "release")
    assert code == 0 and outputs == {"selected": "false", "matrix": '{"include":[]}'}, (code, text, outputs)


# --- command wiring per loader ----------------------------------------------

class RecordingRunner(rp.Runner):
    """Real Git; every command recorded; `release-plz` answered by `release_plz`."""

    def __init__(self, release_plz=None):
        self.calls: list[dict] = []
        self.release_plz = release_plz

    def run(self, argv, *, cwd, env=None):
        self.calls.append({"argv": list(argv), "cwd": cwd, "env": dict(env or {})})
        if argv[0] == "release-plz":
            assert self.release_plz is not None, f"release-plz must not run: {argv}"
            return self.release_plz(argv, cwd, env)
        return super().run(argv, cwd=cwd, env=env)


@case
def calculation_report_lists_the_approved_bumps_and_every_change():
    graph = release_repository("calculation-report")
    repo = graph["repo"]
    git(repo, "checkout", "--quiet", "main")
    # What `release-plz update` leaves: the three CLIs bumped from main's
    # 9.9.9, 0.1.1, and 0.1.0, a tracked edit sorted first, and a new changelog.
    write(repo, "README.md", "edited\n")
    write(repo, "sniff/cli/Cargo.toml", manifest("sniff-detection-cli", '"9.9.10"'))
    write(repo, "worktree/cli/Cargo.toml", manifest("git-wt-cli", '"0.1.2"'))
    write(repo, "evidence-client/cli/Cargo.toml", manifest("evidence-client-cli", '"0.1.1"'))
    write(repo, "worktree/cli/CHANGELOG.md", "## [0.1.2]\n")
    output = SCRATCH / "calculation-report" / "report.json"
    argv = ["calculation-report", "--repo", str(repo), "--output", str(output)]
    code, text, _ = run_main(rp.main, argv, {}, "workflow_dispatch")
    assert code == 0, text
    report = json.loads(output.read_text(encoding="utf-8"))
    assert report["version_changes"] == {
        "evidence-client-cli": {"from": "0.1.0", "to": "0.1.1", "manifest": "evidence-client/cli/Cargo.toml"},
        "git-wt-cli": {"from": "0.1.1", "to": "0.1.2", "manifest": "worktree/cli/Cargo.toml"},
        "sniff-detection-cli": {"from": "9.9.9", "to": "9.9.10", "manifest": "sniff/cli/Cargo.toml"},
    }, report
    assert report["tracked_changes"] == [" M README.md", " M evidence-client/cli/Cargo.toml", " M sniff/cli/Cargo.toml",
                                         " M worktree/cli/Cargo.toml"]
    assert report["untracked_not_ignored"] == ["worktree/cli/CHANGELOG.md"]
    assert report["proves_initial_release"] is True and report["unexpected_packages"] == []
    assert "`git-wt-cli`: 0.1.1 → 0.1.2" in text and "new: `worktree/cli/CHANGELOG.md`" in text, text

    # A bump outside the approved set fails the dry run and is named.
    write(repo, "other/Cargo.toml", manifest("other", '"0.2.0"'))
    code, text, _ = run_main(rp.main, argv, {}, "workflow_dispatch")
    report = json.loads(output.read_text(encoding="utf-8"))
    assert code == 1 and report["unexpected_packages"] == ["other"] and "['other']" in text, (code, text)

    # Nothing changed: reported, not an error, and not proof of the proposal.
    git(repo, "checkout", "--quiet", "--", ".")
    (repo / "worktree/cli/CHANGELOG.md").unlink()
    code, text, _ = run_main(rp.main, argv, {}, "workflow_dispatch")
    report = json.loads(output.read_text(encoding="utf-8"))
    assert code == 0 and report["proves_initial_release"] is False and report["tracked_changes"] == [], report
    assert "does not prove the initial release of the approved packages" in text, text


class CliForgeRunner(FakeReleasePlz):
    """`FakeReleasePlz` behind the command entry points: `git ls-remote`
    against origin is answered from the fake forge."""

    def run(self, argv, *, cwd, env=None):
        if list(argv[:3]) == ["git", "ls-remote", "--tags"]:
            pattern = argv[-1]
            lines = [f"{target}\trefs/tags/{tag}" for tag, target in sorted(self.forge.tags.items())
                     if fnmatch.fnmatchcase(f"refs/tags/{tag}", pattern) or argv[4:] == [f"refs/tags/{tag}", f"refs/tags/{tag}^{{}}"]]
            return subprocess.CompletedProcess(argv, 0, "\n".join(lines) + ("\n" if lines else ""), "")
        return super().run(argv, cwd=cwd, env=env)


class ForgeRoutes(dict):
    """`FakeApi` routes answered from a `FakeForge`'s current Releases."""

    def __init__(self, forge: FakeForge, user: str):
        super().__init__()
        self.forge, self.user = forge, user

    def get(self, path, default=None):
        by_tag = f"/repos/{CANONICAL}/releases/tags/"
        if path.startswith(by_tag):
            tag = urllib.parse.unquote(path[len(by_tag):])
            record = self.forge.releases.get(tag)
            return (200, release_body(tag)) if record and record.exists else (404, {"message": "Not Found"})
        if path.startswith(f"/repos/{CANONICAL}/releases?"):
            return (200, [])
        if path == self.user:
            return (200, {"id": 4242, "login": BOT})
        return default


def _cli_publish_paths(name: str, api) -> dict:
    """A release history whose 0.1.0 tags exist, served by `api`, with the
    command cases' file paths and `publish` arguments."""
    graph = release_repository(name)
    repo = graph["repo"]
    forge = FakeForge()
    released_before(forge, graph)
    request, packages = SCRATCH / f"{name}-request.json", SCRATCH / f"{name}-packages.json"
    plan = SCRATCH / f"{name}-plan.json"
    plan.write_text("{}", encoding="utf-8")
    user = f"/users/{BOT.replace('[', '%5B').replace(']', '%5D')}"
    api.reset(ForgeRoutes(forge, user))
    publish = ["publish", "--repo", str(repo), "--request", str(request), "--plan", str(plan),
               "--workdir", str(SCRATCH / f"{name}-work")]
    return {"graph": graph, "repo": repo, "forge": forge, "request": request, "packages": packages, "plan": plan,
            "publish": publish, "app": {"GIT_TOKEN": "app-token", "RELEASE_APP_BOT_LOGIN": BOT, "GITHUB_TOKEN": "default"}}


def _cli_publish_request(name: str, api) -> dict:
    """The `request` command at H over `_cli_publish_paths`: the shared start
    of the refusal and action command cases."""
    setup = _cli_publish_paths(name, api)
    graph, request, packages = setup["graph"], setup["request"], setup["packages"]
    runner = CliForgeRunner(setup["forge"], graph["H"])
    code, text, _ = run_main(rp.main, ["request", "--repo", str(setup["repo"]), "--head-sha", graph["H"],
                                       "--request-out", str(request), "--packages-out", str(packages)], {},
                             "workflow_dispatch", runner=runner)
    assert code == 0 and "git-wt-cli-v0.1.1" in text, (code, text)
    written = json.loads(request.read_text(encoding="utf-8"))
    assert [c["tag"] for c in written["candidates"]] == ["git-wt-cli-v0.1.1", "sniff-detection-cli-v0.2.0"], written
    assert json.loads(packages.read_text(encoding="utf-8"))["packages"] == ["git-wt-cli", "sniff-detection-cli"]
    return {**setup, "written": written}


@case
def the_request_and_publish_commands_refuse_without_the_clients_authorization():
    with serving() as api:
        setup = _cli_publish_request("cli-refuse", api)
        graph, repo, forge, plan = setup["graph"], setup["repo"], setup["forge"], setup["plan"]
        written, publish, app = setup["written"], setup["publish"], setup["app"]

        # A request that no longer names the candidates at its head is refused before the client runs.
        stale = SCRATCH / "cli-publish-stale.json"
        stale.write_text(json.dumps({**written, "candidates": written["candidates"][:1]}), encoding="utf-8")
        runner = CliForgeRunner(forge, graph["H"])
        code, text, _ = run_main(rp.main, ["publish", "--repo", str(repo), "--request", str(stale), "--plan", str(plan),
                                           "--workdir", str(SCRATCH / "w")], {}, "workflow_dispatch", app, runner=runner)
        assert code == 1 and "does not name the release candidates" in text and runner.client_calls == [], (code, text)

        # The client's outage or a refusal publishes nothing.
        for client_exit, authorization, named in [
            (7, None, "exited 7: store unavailable"),
            (None, {**client_authorization(forge, written), "outcome": "not-ready", "basis": rp._ABSENT,
                    "reasons": ["not-ready: wsl2-ubuntu has no required cells"]}, "not-ready"),
        ]:
            if authorization is not None:
                authorization = {k: v for k, v in authorization.items() if v is not rp._ABSENT}
            runner = CliForgeRunner(forge, graph["H"], authorization=authorization, client_exit=client_exit)
            code, text, _ = run_main(rp.main, publish, {}, "workflow_dispatch", app, runner=runner)
            assert code == 1 and named in text and runner.calls == [], (code, text)


@case
def the_request_and_publish_commands_act_only_on_the_clients_authorization():
    with serving() as api:
        setup = _cli_publish_request("cli-publish", api)
        graph, repo, forge, plan = setup["graph"], setup["repo"], setup["forge"], setup["plan"]
        request, publish, app = setup["request"], setup["publish"], setup["app"]

        runner = CliForgeRunner(forge, graph["H"])
        code, text, _ = run_main(rp.main, publish, {}, "workflow_dispatch", app, runner=runner)
        assert code == 0, text
        [authorize, *records] = runner.client_calls
        assert authorize["argv"] == ["evidence-client", "release", "authorize", "--request", str(request), "--plan",
                                     str(plan), "--repo", str(repo.resolve()), "--output", "json"], authorize
        assert authorize["env"]["GITHUB_TOKEN"] == "app-token", "the client reads drafts with the App token"
        assert [record["argv"][4] for record in records] == ["git-wt-cli-v0.1.1", "sniff-detection-cli-v0.2.0"]
        assert [call["package"] for call in runner.calls] == ["git-wt-cli", "sniff-detection-cli"]

        # A rerun at the same head reconciles the complete batch and writes no tag or Release.
        runner = CliForgeRunner(forge, graph["H"])
        code, text, _ = run_main(rp.main, publish, {}, "workflow_dispatch", app, runner=runner)
        assert code == 0 and runner.calls == [] and len(runner.client_calls) == 3, (code, text, runner.client_calls)


@case
def the_request_and_publish_commands_release_nothing_untagged_at_a_later_head():
    # Forge state after the authorization case's batch, plus main's later
    # version tagged: the request at C is empty and publication is a no-op that never runs the client.
    with serving() as api:
        setup = _cli_publish_paths("cli-later", api)
        graph, repo, forge = setup["graph"], setup["repo"], setup["forge"]
        request, packages, publish, app = setup["request"], setup["packages"], setup["publish"], setup["app"]
        for tag in ("git-wt-cli-v0.1.1", "sniff-detection-cli-v0.2.0"):
            forge.tags[tag] = graph["H"]
            forge.releases[tag] = rp.ReleaseRecord(exists=True, url=f"https://example.invalid/{tag}")
        forge.tags["sniff-detection-cli-v9.9.9"] = graph["A"]
        runner = CliForgeRunner(forge, graph["C"])
        code, text, _ = run_main(rp.main, ["request", "--repo", str(repo), "--head-sha", graph["C"], "--request-out",
                                           str(request), "--packages-out", str(packages)], {}, "workflow_dispatch",
                                 runner=runner)
        assert code == 0 and "nothing to release" in text, text
        assert json.loads(request.read_text(encoding="utf-8"))["candidates"] == []
        code, text, _ = run_main(rp.main, publish, {}, "workflow_dispatch", app, runner=runner)
        assert code == 0 and runner.client_calls == [] and runner.calls == [], (code, text)


def calculation_attributes(env: dict, *, outside: Path) -> Path:
    """The `core.attributesFile` a release-plz process received, checked while
    that process runs: the repository's PowerShell rule, outside the checkout."""
    count = int(env["GIT_CONFIG_COUNT"])
    [path] = [Path(env[f"GIT_CONFIG_VALUE_{index}"]) for index in range(count)
              if env[f"GIT_CONFIG_KEY_{index}"] == "core.attributesFile"]
    assert path.read_text(encoding="utf-8") == rp.CALCULATION_ATTRIBUTES, path
    assert not path.resolve().is_relative_to(outside.resolve()), (path, outside)
    return path


@case
def update_calculates_in_the_shared_environment_without_credentials():
    graph = release_repository("update")
    repo = graph["repo"]
    git(repo, "checkout", "--quiet", "main")
    seen: list[Path] = []

    def release_plz(argv, cwd, env):
        seen.append(calculation_attributes(env, outside=repo))
        return subprocess.CompletedProcess(argv, 0, "updated\n", "debug log\n")

    inherited = {"GIT_CONFIG_COUNT": "1", "GIT_CONFIG_KEY_0": "core.autocrlf", "GIT_CONFIG_VALUE_0": "false",
                 "GITHUB_TOKEN": "default"}
    runner = RecordingRunner(release_plz)
    code, text, _ = run_main(rp.main, ["update", "--repo", str(repo)], {}, "workflow_dispatch", inherited,
                             runner=runner)
    assert code == 0 and "updated" in text and "debug log" in text, (code, text)
    [call] = runner.calls
    assert call["argv"] == ["release-plz", "update", "--config", "release-plz.toml"], call["argv"]
    assert call["cwd"] == repo.resolve(), call
    env = call["env"]
    # Appended after inherited entries; no credential is added and none is removed.
    assert env["GIT_CONFIG_COUNT"] == "2" and env["GIT_CONFIG_KEY_0"] == "core.autocrlf", env
    assert env["GIT_CONFIG_KEY_1"] == "core.attributesFile", env
    assert "GIT_TOKEN" not in env and env["GITHUB_TOKEN"] == "default"
    assert len(seen) == 1 and not seen[0].exists(), "the attributes file is removed after the run"
    assert git(repo, "status", "--porcelain", "--untracked-files=all") == ""

    runner = RecordingRunner(lambda argv, cwd, env: subprocess.CompletedProcess(argv, 1, "", "cannot find package"))
    code, text, _ = run_main(rp.main, ["update", "--repo", str(repo)], {}, "workflow_dispatch", {}, runner=runner)
    assert code == 1 and "release-plz update exited 1" in text and "cannot find package" in text, (code, text)



# --- the one-time evidence client bootstrap ---------------------------------

def run_bootstrap(name: str, prepare=None, exit_for=None):
    """`bootstrap_publish` at H against a forge holding no client tag, after
    `prepare(forge, graph)`."""
    graph = release_repository(name)
    forge = FakeForge()
    if prepare:
        prepare(forge, graph)
    runner = FakeReleasePlz(forge, graph["H"], exit_for)
    env = rp.automation_env({"PATH": os.environ["PATH"], "GITHUB_TOKEN": "default"}, token="app-token", bot_login=BOT, bot_id=4242)
    with redirect_stdout(io.StringIO()):
        result = rp.bootstrap_publish(runner=runner, forge=forge, repo=graph["repo"], workdir=SCRATCH / f"{name}-work",
                                      config=rp.load_release_config(SHIPPED_CONFIG), head_sha=graph["H"], env=env)
    return result, runner, forge, graph


@case
def the_bootstrap_publishes_the_client_alone_without_the_evidence_client():
    result, runner, forge, graph = run_bootstrap("bootstrap-new")
    assert result.exit_status == 0 and not result.failures, result
    assert [call["package"] for call in runner.calls] == ["evidence-client-cli"], runner.calls
    call = runner.calls[0]
    assert call["head"] == graph["H"] and [p["name"] for p in call["config"]["package"]] == ["evidence-client-cli"]
    assert call["config"]["workspace"].get("git_tag_enable", True) is True
    assert "GITHUB_TOKEN" not in call["env"] and call["env"]["GIT_TOKEN"] == "app-token"
    assert runner.client_calls == [], "the bootstrap never runs the evidence client"
    assert forge.tags == {rp.BOOTSTRAP_TAG: graph["H"]}, forge.tags
    assert [c.state for c in result.candidates] == [rp.COMPLETE]

    # A release-plz failure keeps its status and reports what GitHub shows.
    result, runner, _, _ = run_bootstrap("bootstrap-fails", exit_for={"evidence-client-cli": 4})
    assert result.exit_status == 4 and len(runner.calls) == 1, result
    assert any("exited 4" in failure for failure in result.failures), result.failures


@case
def the_bootstrap_refuses_any_existing_client_tag_before_any_release_command():
    def first_tagged(forge, graph):
        forge.tags[rp.BOOTSTRAP_TAG] = graph["H"]
    def earlier_tag(forge, graph):
        forge.tags["evidence-client-cli-v0.0.1"] = graph["A"]
    def release_only(forge, graph):
        forge.releases[rp.BOOTSTRAP_TAG] = rp.ReleaseRecord(exists=True, url="u")
    for name, prepare, fragment in (
        ("bootstrap-tagged", first_tagged, "already has release tags"),
        ("bootstrap-earlier", earlier_tag, "already has release tags"),
        ("bootstrap-release-only", release_only, f"release {rp.BOOTSTRAP_TAG}"),
    ):
        result, runner, _, _ = run_bootstrap(name, prepare)
        assert result.exit_status == 1 and runner.calls == [], (name, result)
        assert len(result.failures) == 1 and result.failures[0].startswith("refused before any mutation: "), result.failures
        assert fragment in result.failures[0], (name, result.failures)

    # Only the shipped client version is bootstrapped.
    graph = release_repository("bootstrap-version")
    write(graph["repo"], "evidence-client/cli/Cargo.toml", manifest("evidence-client-cli", '"0.2.0"'))
    git(graph["repo"], "commit", "--quiet", "-am", "client 0.2.0")
    head = git(graph["repo"], "rev-parse", "HEAD")
    runner = FakeReleasePlz(FakeForge(), head)
    expect_error("evidence-client/cli/Cargo.toml", rp.bootstrap_candidate, runner, graph["repo"], head,
                 rp.load_release_config(SHIPPED_CONFIG), runner.forge)


@case
def the_bootstrap_commands_check_then_publish_the_client_once():
    graph = release_repository("bootstrap-cli")
    repo = graph["repo"]
    forge = FakeForge()
    packages = SCRATCH / "bootstrap-cli-packages.json"
    check = ["bootstrap-check", "--repo", str(repo), "--head-sha", graph["H"], "--packages-out", str(packages)]
    publish = ["bootstrap-publish", "--repo", str(repo), "--head-sha", graph["H"],
               "--workdir", str(SCRATCH / "bootstrap-cli-work"), "--output", str(SCRATCH / "bootstrap-cli.json")]
    app = {"GIT_TOKEN": "app-token", "RELEASE_APP_BOT_LOGIN": BOT, "GITHUB_TOKEN": "default"}
    user = f"/users/{BOT.replace('[', '%5B').replace(']', '%5D')}"
    with serving() as api:
        api.reset(ForgeRoutes(forge, user))
        runner = CliForgeRunner(forge, graph["H"])
        code, text, _ = run_main(rp.main, check, {}, "workflow_dispatch", runner=runner)
        assert code == 0, text
        assert json.loads(packages.read_text(encoding="utf-8")) == {
            "kind": "release_packages", "schema_version": 1, "packages": ["evidence-client-cli"]}

        # Without the App token nothing runs.
        code, text, _ = run_main(rp.main, publish, {}, "workflow_dispatch", {**app, "GIT_TOKEN": ""}, runner=runner)
        assert code == 1 and "GIT_TOKEN" in text and runner.calls == [], (code, text)

        code, text, _ = run_main(rp.main, publish, {}, "workflow_dispatch", app, runner=runner)
        assert code == 0, text
        assert [call["package"] for call in runner.calls] == ["evidence-client-cli"] and runner.client_calls == []
        assert forge.tags == {rp.BOOTSTRAP_TAG: graph["H"]}, forge.tags

        # Once tagged, both commands refuse; a rerun writes nothing.
        runner = CliForgeRunner(forge, graph["H"])
        code, text, _ = run_main(rp.main, check, {}, "workflow_dispatch", runner=runner)
        assert code == 1 and "already has release tags" in text, (code, text)
        code, text, _ = run_main(rp.main, publish, {}, "workflow_dispatch", app, runner=runner)
        assert code == 1 and "refused before any mutation" in text and runner.calls == [], (code, text)

@case
def protected_draft_is_idempotent_and_checks_main_after_readiness():
    from collections import deque
    from types import SimpleNamespace
    from unittest.mock import patch

    repo = SCRATCH / "reviewed-drafts"
    work = repo / "state"
    work.mkdir(parents=True)
    (work / "body.md").write_text("Deterministic notes", encoding="utf-8")
    head, draft, tree = "a" * 40, "b" * 40, "c" * 40
    candidate = rp.Candidate("git-wt-cli", "0.1.1", "git-wt-cli-v0.1.1", "worktree/cli/Cargo.toml")
    rp._write_report(work / "request.json", rp.release_request(head, [candidate]))
    calls = []
    pulls = {}
    records = {}
    tips = deque()
    branch = f"{rp.PR_BRANCH_PREFIX}{head}-5-1"

    def pull(number, ref, sha):
        return {"number": number, "state": "open", "draft": True, "user": {"login": BOT, "id": BOT_ID, "type": "Bot"},
                "base": {"ref": "main", "sha": head, "repo": {"id": rp.CANONICAL_REPOSITORY_ID}},
                "head": {"ref": ref, "sha": sha, "repo": {"id": rp.CANONICAL_REPOSITORY_ID}}}

    class Forge:
        git_env = {}

        def main_tip(self):
            return tips.popleft() if tips else head

        def user_id(self, login):
            assert login == BOT
            return BOT_ID

        def pulls(self, route, query):
            return list(pulls.values())

        def pull(self, number):
            return pulls[number]

        def close_draft(self, number):
            calls.append(("close", number))
            pulls.pop(number)

        def open_draft(self, ref, title, body):
            assert body == "Deterministic notes"
            calls.append(("open", ref))
            pulls[9] = pull(9, ref, draft)
            return pulls[9]

    class Client:
        def require_live_r2(self, at):
            assert at == head

        def ready(self, request, plan):
            calls.append(("ready", request))
            return True

        def proposal(self, number):
            return records.get(number)

        def put_proposal(self, doc):
            calls.append(("put", doc["pr"]))
            records[doc["pr"]] = rp.parse_proposal(doc, doc["pr"])

    def git_call(runner, checkout, *args, **kwargs):
        if args[0] == "rev-parse":
            return draft
        if args[0] == "push":
            calls.append(("push", args[-1]))
            return ""
        if args[0] == "ls-remote":
            return ""
        raise AssertionError(args)

    args = SimpleNamespace(repo=repo, workdir=work, head=head, plan=work / "plan.json",
                           evidence_client="fake-client", release_guard="fake-guard")
    env = {"GIT_TOKEN": "app-token", "GITHUB_REPOSITORY": rp.CANONICAL_REPOSITORY,
           "RELEASE_APP_BOT_LOGIN": BOT, "GITHUB_RUN_ID": "5", "GITHUB_RUN_ATTEMPT": "1"}
    with patch.object(rp, "_forge", return_value=Forge()), patch.object(rp, "EvidenceClientRunner", return_value=Client()), \
            patch.object(rp, "_git", side_effect=git_call), patch.object(rp, "_parents", return_value=[head]), \
            patch.object(rp, "_guard", return_value={"outcome": "conforming", "base_tree": tree,
                                                   "packages": [{"name": candidate.package, "to": candidate.version}]}):
        stale = "d" * 40
        stale_branch = f"{rp.PR_BRANCH_PREFIX}{stale}-4-1"
        pulls[8] = pull(8, stale_branch, draft)
        records[8] = {"base": stale, "branch": stale_branch, "bot_id": BOT_ID}
        assert rp._command_propose(args, env, rp.Runner()) == 0
        assert [action for action, _ in calls] == ["close", "ready", "push", "open", "put"], calls
        assert records[9]["base"] == head and records[9]["branch"] == branch
        pulls[9]["head"]["sha"] = "e" * 40  # Author's edit.
        calls.clear()
        assert rp._command_propose(args, {**env, "GITHUB_RUN_ATTEMPT": "2"}, rp.Runner()) == 0
        assert pulls[9]["head"]["sha"] == "e" * 40 and not any(action != "ready" for action, _ in calls)
        pulls.clear()
        calls.clear()
        tips.extend((head, stale))
        try:
            rp._command_propose(args, env, rp.Runner())
        except rp.ReleasePathError as error:
            assert "main moved after readiness" in str(error)
        else:
            raise AssertionError("late main movement must prevent opening the draft")
        assert [action for action, _ in calls] == ["ready"]


@case
def declined_release_notes_preserve_the_deterministic_section():
    from unittest.mock import patch
    checkout = SCRATCH / "declined-notes"
    checkout.mkdir()
    notes = checkout / "CHANGELOG.md"
    notes.write_bytes(b"## [0.1.1]\n\nDeterministic notes.\n")
    entry = {"name": "git-wt-cli", "commits": [{"oid": "a" * 40}], "changelog": "CHANGELOG.md", "to": "0.1.1"}
    with patch.object(rp, "_read_revision", return_value="Write notes"), patch.object(rp, "_notes_input", return_value="{}"):
        def declined(*args):
            raise PermissionError("declined")
        sources, changed = rp._apply_draft_notes(rp.Runner(), checkout, checkout, "a" * 40, "b" * 40,
                                                   "guard", [entry], "private", declined)
    assert sources == {"git-wt-cli": ("deterministic", None)} and not changed
    assert notes.read_bytes() == b"## [0.1.1]\n\nDeterministic notes.\n"
    entry.update({"from": "0.1.0", "commits": [{"oid": "a" * 40, "paths": ["config.json"]}]})
    with (patch.object(rp, "_read_revision", return_value="Write notes"),
          patch.object(rp, "_git_is_ancestor", return_value=True),
          patch.object(rp.Runner, "run_bytes") as git_bytes,
          patch.object(rp, "_release_notes", return_value=(notes.read_bytes(), 11, len(notes.read_bytes())))):
        requests = []

        def capture(*args):
            requests.append(args)
            return "Draft notes.", "major"

        committed_patch = b'+{"api_key": "synthetic-test-value"}\n'
        git_bytes.return_value = subprocess.CompletedProcess([], 0, committed_patch, b"")
        sources, changed = rp._apply_draft_notes(rp.Runner(), checkout, checkout, "a" * 40, "b" * 40,
                                                  "guard", [entry], "private", capture)
        assert requests == []
        assert sources == {"git-wt-cli": ("deterministic", None)} and not changed
        assert notes.read_bytes() == b"## [0.1.1]\n\nDeterministic notes.\n"

        committed_patch = b'+{"api_mode": "read-only"}\n'
        git_bytes.return_value = subprocess.CompletedProcess([], 0, committed_patch, b"")
        sources, changed = rp._apply_draft_notes(rp.Runner(), checkout, checkout, "a" * 40, "b" * 40,
                                                  "guard", [entry], "private", capture)
        assert len(requests) == 1 and "read-only" in requests[0][2]
        assert sources == {"git-wt-cli": ("AI", "major")} and changed
        assert notes.read_bytes() == b"## [0.1.1]\n\nDraft notes.\n\n"


@case
def release_comparison_requires_the_live_app_and_record():
    from types import SimpleNamespace
    from unittest.mock import patch
    head, base, tree = "b" * 40, "a" * 40, "c" * 40
    branch = f"{rp.PR_BRANCH_PREFIX}{base}-5-1"
    pull = {"number": 9, "state": "open", "user": {"login": BOT, "id": BOT_ID, "type": "Bot"},
            "base": {"ref": "main", "sha": base, "repo": {"id": rp.CANONICAL_REPOSITORY_ID}},
            "head": {"ref": branch, "sha": head, "repo": {"id": rp.CANONICAL_REPOSITORY_ID}}}
    record = {"base": base, "base_tree": tree, "branch": branch, "bot_id": BOT_ID, "packages": ["git-wt-cli"]}
    attempts = []
    forge = SimpleNamespace(user_id=lambda login: BOT_ID, pull=lambda number: pull, main_tip=lambda: base,
                            fetch_pull_head=lambda number, sha: None)
    client = SimpleNamespace(proposal=lambda number: record)
    with patch.object(rp, "_tree", return_value=tree), patch.object(rp, "_git", return_value=base):
        verify = lambda: rp.compare_release(rp.Runner(), SCRATCH, forge, client, "pull_request", head, 9, BOT, attempts.append)
        result = verify()
        assert result["outcome"] == "verified" and result["base"] == base and result["packages"] == ["git-wt-cli"]
        pull["user"]["id"] = BOT_ID + 1
        assert verify()["reason"] == "ordinary-change"
        pull["user"]["id"] = BOT_ID
        record["branch"] = "release-plz-a-different-draft"
        assert verify()["reason"] == "association-mismatch"
        record["branch"] = branch
        forge.main_tip = lambda: "d" * 40
        assert verify()["reason"] == "stale-base"
        client.proposal = lambda number: None
        assert verify()["reason"] == "record-missing" and attempts == [2, 4, 8]


if sys.argv[2:] == ["--list"]:
    print("\n".join(function.__name__ for function in CASES))
    sys.exit(0)
by_name = {function.__name__: function for function in CASES}
selected = sys.argv[2:]
unknown = [name for name in selected if name not in by_name]
if not selected or unknown:
    print(f"name one or more cases; unknown: {unknown}")
    sys.exit(2)
failures = 0
for name in selected:
    try:
        by_name[name]()
    except Exception:  # noqa: BLE001 - every case failure is reported, then the run fails
        failures += 1
        print(f"FAIL {name}")
        traceback.print_exc(file=sys.stdout)
    else:
        print(f"ok   {name}")
sys.exit(1 if failures else 0)
