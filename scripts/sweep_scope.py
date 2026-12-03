"""Checkout and Cargo target scope shared by the Unix sweep preview and cleanup.

A default sweep selects every live worktree Git has registered for the
repository that contains the launch directory, primary checkout first. Explicit
roots select only themselves for artifact cleanup, while the other registered
worktrees of each repository they belong to stay protected. Cargo resolves each
selected checkout's effective output, and every physical output directory is
recorded once with all the selected checkouts that use it.

Discovery failures raise `ScopeError` before anything is cleaned. Problems
found while assessing individual targets are returned as `Issue` records and
mark the result incomplete without stopping the other targets.

Design: fixes/2026-11-01-fix-broken-sweep/spec.md (see "Required behavior").
Python 3.9 and the standard library only: the macOS build host runs 3.9.
"""
# sweep-schedule-contract: 1

from dataclasses import dataclass, field
import json
import os
from pathlib import Path
import stat
import subprocess
from typing import Dict, List, Optional, Tuple

CONTRACT_MARKER = "# sweep-schedule-contract: 1"

# The scheduled runner loads these from the primary checkout's `scripts/`, so
# each must carry the contract marker before a schedule may point there.
UNIX_CONTRACT_FILES = ("sweep.sh", "sweep-report.py", "sweep_scope.py", "cargo-path.sh")

# Inherited overrides would point Git at the caller's repository instead of
# the directory each command names.
_GIT_OVERRIDES = (
    "GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_NAMESPACE", "GIT_PREFIX",
)

Identity = Tuple[int, int]


class ScopeError(Exception):
    """Discovery cannot establish which checkouts are in scope; nothing may run."""

    def __init__(self, location, code, detail):
        super().__init__(f"{location}: {detail}")
        self.location = os.fspath(location)
        self.code = code
        self.detail = detail


@dataclass(frozen=True)
class Issue:
    """A located problem that leaves part of the scope unassessed."""

    location: str
    code: str
    detail: str

    def __str__(self):
        return f"{self.location}: {self.detail}"


@dataclass(frozen=True)
class Checkout:
    """One selected or protected directory.

    `path` is spelled as Git or the caller supplied it. `checkout` is the
    resolved top level of the Git checkout that owns `scope`, or None for an
    explicit directory outside Git. Cargo runs from `cwd`, and manifest
    discovery stays inside `scope`.
    """

    path: str
    resolved: str
    identity: Identity
    origin: str
    cwd: str
    scope: str
    checkout: Optional[str]
    checkout_identity: Optional[Identity]
    repository: Optional[Identity]
    locked: bool = False
    detached: bool = False


@dataclass(frozen=True)
class WorktreeSkip:
    """A registered worktree left out of the selection, with Git's or our reason."""

    path: str
    reason: str
    detail: str = ""


@dataclass
class Worktrees:
    common_dir: str
    repository: Identity
    primary: str
    primary_state: str
    checkouts: List[Checkout] = field(default_factory=list)
    skipped: List[WorktreeSkip] = field(default_factory=list)


@dataclass
class Selection:
    """`roots` get artifact passes in order; `protected` must never be removed."""

    roots: List[Checkout]
    protected: List[Checkout]
    skipped: List[WorktreeSkip]
    explicit: bool


@dataclass
class Target:
    """One physical Cargo output directory.

    `path` is the resolved location; for an absent target it is the resolved
    existing prefix joined with the missing components. `owner` and `manifest`
    are the first selected checkout and manifest that resolved to it, and the
    ones Cargo is invoked with. `identity` is None exactly when absent.
    """

    path: str
    configured: str
    identity: Optional[Identity]
    manifest: str
    owner: Checkout
    users: List[Checkout]

    @property
    def present(self):
        return self.identity is not None


@dataclass(frozen=True)
class TargetSkip:
    """A resolved target that is outside the selected scope and stays in place."""

    path: str
    reason: str
    detail: str
    users: Tuple[str, ...]


@dataclass
class TargetScope:
    targets: List[Target]
    skipped: List[TargetSkip]
    issues: List[Issue]

    @property
    def complete(self):
        return not self.issues


def _identity(path):
    metadata = os.stat(path)
    return (metadata.st_dev, metadata.st_ino)


def _git_env():
    env = {key: value for key, value in os.environ.items() if key not in _GIT_OVERRIDES}
    env.update(GIT_TERMINAL_PROMPT="0", LC_ALL="C", LANGUAGE="C")
    return env


def _git(directory, *args):
    """Run Git in `directory` and return (exit code, stdout bytes, stderr text)."""
    try:
        result = subprocess.run(["git", "-C", os.fspath(directory), *args], env=_git_env(),
                                stdin=subprocess.DEVNULL, capture_output=True)
    except OSError as error:
        raise ScopeError(directory, "git-unavailable", f"cannot run git: {error}") from error
    return result.returncode, result.stdout, result.stderr.decode("utf-8", "replace").strip()


def _not_a_repository(code, stderr):
    return code == 128 and "not a git repository" in stderr


def _git_path(directory, flag):
    """One absolute path from `git rev-parse`; None when `directory` is outside Git."""
    code, stdout, stderr = _git(directory, "rev-parse", "--path-format=absolute", flag)
    if _not_a_repository(code, stderr):
        return None
    if code != 0 or not stdout.endswith(b"\n") or len(stdout) < 2:
        raise ScopeError(directory, "git-rev-parse-failed",
                         f"git rev-parse {flag} failed: {stderr or f'exit {code}'}")
    return os.fsdecode(stdout[:-1])


def parse_worktree_list(data, location):
    """Split `git worktree list --porcelain -z` output into attribute maps.

    Each record is NUL-terminated attributes closed by an empty attribute, and
    must open with exactly one nonempty `worktree` attribute. Values keep their
    bytes verbatim, so spaces and newlines in paths and lock reasons survive.
    Unknown attributes are kept for forward compatibility.
    """
    if not data.endswith(b"\0\0"):
        raise ScopeError(location, "worktree-list-invalid", "the worktree list is empty or unterminated")
    records = []
    for chunk in data[:-2].split(b"\0\0"):
        attributes = {}
        for index, raw in enumerate(chunk.split(b"\0")):
            name, _, value = raw.partition(b" ")
            key = os.fsdecode(name)
            if index == 0 and key != "worktree":
                raise ScopeError(location, "worktree-list-invalid",
                                 f"record {len(records) + 1} does not start with a worktree path")
            if key == "worktree" and (key in attributes or not value):
                problem = "repeats its worktree path" if key in attributes else "has an empty worktree path"
                raise ScopeError(location, "worktree-list-invalid", f"record {len(records) + 1} {problem}")
            attributes.setdefault(key, os.fsdecode(value) if b" " in raw else None)
        records.append(attributes)
    return records


def discover_worktrees(anchor):
    """List the live worktrees of the repository containing `anchor`, primary first.

    Bare, prunable, and missing registrations are skipped with their reason, as
    is a path that now belongs to another repository or repeats an earlier
    worktree through an alias. Any failure to establish membership raises.
    """
    anchor = os.fspath(anchor)
    common_dir = _git_path(anchor, "--git-common-dir")
    if common_dir is None:
        raise ScopeError(anchor, "outside-git",
                         "not inside a Git repository; pass the directories to sweep explicitly")
    try:
        repository = _identity(common_dir)
    except OSError as error:
        raise ScopeError(common_dir, "git-common-dir-unreadable", str(error)) from error

    code, stdout, stderr = _git(anchor, "worktree", "list", "--porcelain", "-z")
    if code != 0:
        raise ScopeError(anchor, "worktree-list-failed",
                         f"git worktree list failed: {stderr or f'exit {code}'}")
    records = parse_worktree_list(stdout, anchor)

    primary = records[0]["worktree"]
    found = Worktrees(common_dir=common_dir, repository=repository, primary=primary, primary_state="present")
    seen = set()
    for index, record in enumerate(records):
        path = record["worktree"]
        origin = "primary" if index == 0 else "linked"

        def skip(reason, detail="", state=None):
            found.skipped.append(WorktreeSkip(path, reason, detail))
            if index == 0:
                found.primary_state = state or reason

        if "bare" in record:
            skip("bare")
            continue
        if "prunable" in record:
            # Git also calls a worktree prunable when a permission error hides
            # its `.git`, so only a confirmed absence is a stale registration.
            try:
                os.lstat(os.path.join(path, ".git"))
            except (FileNotFoundError, NotADirectoryError):
                skip("prunable", record["prunable"] or "")
                continue
            except OSError as error:
                raise ScopeError(path, "worktree-unreadable",
                                 f"cannot inspect registered worktree: {error}") from error
        try:
            identity = _identity(path)
            resolved = os.fspath(Path(path).resolve(strict=True))
        except FileNotFoundError:
            skip("missing")
            continue
        except OSError as error:
            raise ScopeError(path, "worktree-unreadable", f"cannot inspect registered worktree: {error}") from error

        member_common = _git_path(path, "--git-common-dir")
        top = _git_path(path, "--show-toplevel")
        try:
            same_repository = member_common is not None and _identity(member_common) == repository
            same_checkout = top is not None and _identity(top) == identity
        except OSError as error:
            raise ScopeError(path, "worktree-unreadable", f"cannot confirm worktree identity: {error}") from error
        if not (same_repository and same_checkout):
            owner = top or path
            skip("foreign", f"belongs to the Git checkout at {owner}" if top else "is no longer a Git checkout",
                 state="foreign")
            continue
        if identity in seen:
            skip("alias", "repeats an earlier worktree through another path")
            continue
        seen.add(identity)
        found.checkouts.append(Checkout(
            path=path, resolved=resolved, identity=identity, origin=origin, cwd=resolved, scope=resolved,
            checkout=resolved, checkout_identity=identity, repository=repository,
            locked="locked" in record, detached="detached" in record,
        ))
    return found


def select_default(launch_dir):
    """Every live worktree of the repository that contains `launch_dir`."""
    worktrees = discover_worktrees(launch_dir)
    return Selection(roots=list(worktrees.checkouts), protected=list(worktrees.checkouts),
                     skipped=list(worktrees.skipped), explicit=False)


def select_explicit(paths, launch_dir):
    """Exactly the given directories, in argument order with aliases removed.

    A directory inside a Git checkout runs Cargo from that checkout's top
    level; one outside Git runs Cargo from itself. Every registered worktree
    of each repository represented is protected.
    """
    roots, protected, skipped = [], [], []
    repositories: Dict[Identity, Worktrees] = {}
    seen = set()
    for given in paths:
        path = os.path.join(os.fspath(launch_dir), os.fspath(given))
        try:
            if not os.path.isdir(path):
                os.stat(path)
                raise ScopeError(given, "root-not-directory", "the requested sweep root is not a directory")
            resolved = os.fspath(Path(path).resolve(strict=True))
            identity = _identity(resolved)
        except FileNotFoundError as error:
            raise ScopeError(given, "root-missing", "the requested sweep root does not exist") from error
        except OSError as error:
            raise ScopeError(given, "root-unreadable", f"cannot inspect the requested sweep root: {error}") from error
        if identity in seen:
            continue
        seen.add(identity)

        top = _git_path(resolved, "--show-toplevel")
        if top is None:
            roots.append(Checkout(path=os.fspath(given), resolved=resolved, identity=identity, origin="explicit",
                                  cwd=resolved, scope=resolved, checkout=None, checkout_identity=None,
                                  repository=None))
            continue
        worktrees = discover_worktrees(resolved)
        if worktrees.repository not in repositories:
            repositories[worktrees.repository] = worktrees
            protected.extend(worktrees.checkouts)
            skipped.extend(worktrees.skipped)
        try:
            top_identity = _identity(top)
        except OSError as error:
            raise ScopeError(top, "worktree-unreadable", str(error)) from error
        owner = next((checkout for checkout in worktrees.checkouts if checkout.identity == top_identity), None)
        if owner is None:
            raise ScopeError(given, "root-unregistered",
                             f"the Git checkout at {top} is not a live registered worktree of its repository")
        roots.append(Checkout(path=os.fspath(given), resolved=resolved, identity=identity, origin="explicit",
                              cwd=owner.resolved, scope=resolved, checkout=owner.resolved,
                              checkout_identity=owner.identity, repository=worktrees.repository,
                              locked=owner.locked, detached=owner.detached))
    return Selection(roots=roots, protected=protected, skipped=skipped, explicit=True)


def select_roots(paths=(), launch_dir=None):
    """The sweep's selection: explicit `paths` when given, else the default."""
    launch_dir = os.fspath(launch_dir or os.getcwd())
    return select_explicit(paths, launch_dir) if paths else select_default(launch_dir)


class _DuplicateKey(ValueError):
    pass


def _unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise _DuplicateKey(f"duplicate key {key!r}")
        result[key] = value
    return result


def _absolute_string(value):
    return isinstance(value, str) and value != "" and os.path.isabs(value)


def parse_cargo_metadata(text, manifest):
    """Validate the fields of `cargo metadata` that sweep relies on.

    Returns (target_directory, member manifest paths). Raises `_MetadataError`
    whose `issue` names the manifest and the failing field.
    """
    try:
        document = json.loads(text, object_pairs_hook=_unique_object)
    except ValueError as error:
        raise _MetadataError(manifest, "", f"malformed metadata: {error}") from error
    if not isinstance(document, dict):
        raise _MetadataError(manifest, "", "metadata is not a JSON object")
    if "target_directory" not in document:
        raise _MetadataError(manifest, "target_directory", "is missing")
    target = document["target_directory"]
    if not _absolute_string(target):
        raise _MetadataError(manifest, "target_directory",
                             f"must be a nonempty absolute path, got {json.dumps(target)}")
    if "packages" not in document:
        raise _MetadataError(manifest, "packages", "is missing")
    packages = document["packages"]
    if not isinstance(packages, list):
        raise _MetadataError(manifest, "packages", f"must be an array, got {json.dumps(packages)[:60]}")
    members = []
    for index, package in enumerate(packages):
        value = package.get("manifest_path") if isinstance(package, dict) else None
        if not _absolute_string(value):
            raise _MetadataError(manifest, f"packages[{index}].manifest_path",
                                 f"must be a nonempty absolute path, got {json.dumps(value)}")
        members.append(value)
    return target, members


class _MetadataError(ValueError):
    def __init__(self, manifest, field_name, detail):
        location = f"{manifest} (cargo metadata{': ' + field_name if field_name else ''})"
        super().__init__(detail)
        self.issue = Issue(location, "cargo-metadata-invalid", f"{field_name + ' ' if field_name else ''}{detail}")


def _cargo_env():
    env = {key: value for key, value in os.environ.items() if key not in _GIT_OVERRIDES}
    # Discovery must never download a toolchain or reach the network.
    env.update(RUSTUP_AUTO_INSTALL="0", CARGO_NET_OFFLINE="true")
    return env


def _resolve_existing(path):
    """Resolve `path` strictly, or its deepest existing ancestor plus the rest.

    Returns (resolved path, present). Access errors propagate.
    """
    missing = []
    current = Path(path)
    while True:
        try:
            resolved = current.resolve(strict=True)
            break
        except FileNotFoundError:
            if current.parent == current:
                raise
            missing.append(current.name)
            current = current.parent
    for name in reversed(missing):
        resolved = resolved / name
    return os.fspath(resolved), not missing


def _key(path):
    return os.path.normcase(os.path.normpath(path))


# Directory names the Unix incremental pass removes wherever they lie under a
# target, including inside a checkout nested there.
INCREMENTAL_CACHE_DIRS = ("incremental", "incremental.kache-auto")

# cargo-sweep treats any directory holding `.fingerprint` as a profile, so a
# checkout holding one of these has output the passes reach.
_REACHABLE_OUTPUT = frozenset((".fingerprint", *INCREMENTAL_CACHE_DIRS))


def _holds_build_output(checkout):
    """Whether a directory named in `_REACHABLE_OUTPUT` lies anywhere below `checkout`.

    Links and `.git` directories are not entered; an unreadable directory
    raises `OSError`, because reachable output cannot then be ruled out.
    """
    pending = [checkout]
    while pending:
        with os.scandir(pending.pop()) as listing:
            for entry in listing:
                if entry.name == ".git" or not entry.is_dir(follow_symlinks=False):
                    continue
                if entry.name in _REACHABLE_OUTPUT:
                    return True
                pending.append(entry.path)
    return False


# Profile subdirectories whose entries cargo-sweep removes whole. It removes
# only hash-named entries there; every entry counts as removable so the rule
# does not depend on its name parser beyond the profile itself.
_PROFILE_ARTIFACT_DIRS = frozenset(("build", "deps", "native", ".fingerprint"))

# Why `nested_checkout` reports a checkout.
REMOVABLE = "removable"
HOLDS_OUTPUT = "holds-output"


def _sweep_removable_name(name):
    """Whether cargo-sweep removes a profile entry called `name` whole.

    Mirrors cargo-sweep 0.8's `hash_from_path_name`: the text before the first
    `.` must end in `-` and sixteen hex digits, as Cargo's `{name}-{hash}`
    units do.
    """
    stem = name.split(".", 1)[0]
    _, dash, digest = stem.rpartition("-")
    return bool(dash) and len(digest) == 16 and all(c in "0123456789abcdefABCDEF" for c in digest)


def nested_checkout(target):
    """The first Git checkout below `target`, in sorted path order, that cleanup could harm.

    Returns `(checkout, why)`, or None when there is none. `why` is
    `REMOVABLE` when the checkout lies inside something a pass deletes whole:
    a directory named in `INCREMENTAL_CACHE_DIRS` anywhere, any entry of a
    profile's `build`, `deps`, `native` or `.fingerprint`, or a hash-named
    entry of the profile itself, where a profile is any directory holding
    `.fingerprint`, as cargo-sweep finds them. A build script's `OUT_DIR`
    (`build/<unit>-<hash>/out`) is such a place whatever the checkout holds.
    Otherwise `why` is `HOLDS_OUTPUT` when the checkout holds build output of
    its own (`_holds_build_output`). A source-only checkout outside those
    subtrees, such as one directly under the target, is passed over with its
    subtree.

    Symlinks are not followed, and the search stops at each checkout. An
    unreadable directory raises `OSError`, leaving the target unassessed.
    """
    # Each entry: a directory, whether a pass removes it whole, and whether
    # it is a profile's artifact directory, every entry of which is removable.
    pending = [(os.fspath(target), False, False)]
    while pending:
        directory, removable, artifacts = pending.pop()
        with os.scandir(directory) as listing:
            entries = sorted(listing, key=lambda entry: entry.name)
        names = {entry.name for entry in entries}
        if ".git" in names:
            if removable:
                return directory, REMOVABLE
            if _holds_build_output(directory):
                return directory, HOLDS_OUTPUT
            continue
        profile = ".fingerprint" in names
        children = [(entry.path,
                     removable or artifacts or entry.name in INCREMENTAL_CACHE_DIRS
                     or (profile and _sweep_removable_name(entry.name)),
                     profile and entry.name in _PROFILE_ARTIFACT_DIRS)
                    for entry in entries if entry.is_dir(follow_symlinks=False)]
        pending.extend(reversed(children))
    return None


class _Collector:
    def __init__(self, selection, cargo, search_contents):
        self.selection = selection
        self.cargo = cargo
        self.search_contents = search_contents
        # Each searched target's `nested_checkout` result, and the targets whose search failed.
        self.nested: Dict[Identity, Optional[Tuple[str, str]]] = {}
        self.unassessed = set()
        self.targets: Dict[object, Target] = {}
        self.skipped: Dict[str, TargetSkip] = {}
        self.issues: List[Issue] = []
        self.metadata: Dict[str, Tuple[str, str]] = {}
        self.target_ids = set()
        self.ancestors: Dict[str, List[Identity]] = {}
        # A target may not be, or contain, any registered checkout or any
        # selected root, including an explicit root outside Git.
        known = {checkout.identity: checkout for checkout in (*selection.protected, *selection.roots)}
        self.known = list(known.values())
        self.selected = {checkout.checkout_identity for checkout in selection.roots if checkout.checkout_identity}

    def issue(self, location, code, detail):
        self.issues.append(Issue(os.fspath(location), code, detail))

    def probe(self, manifest, root):
        """Return the target Cargo reports for `manifest`, reusing workspace results."""
        cached = self.metadata.get(_key(manifest))
        if cached is not None:
            return cached
        command = [self.cargo, "metadata", "--offline", "--locked", "--no-deps", "--format-version", "1",
                   "--manifest-path", manifest]
        try:
            result = subprocess.run(command, cwd=root.cwd, env=_cargo_env(), stdin=subprocess.DEVNULL,
                                    capture_output=True)
        except OSError as error:
            self.issue(manifest, "cargo-unavailable", f"cannot run cargo metadata: {error}")
            return None
        if result.returncode != 0:
            lines = result.stderr.decode("utf-8", "replace").strip().splitlines()
            self.issue(manifest, "cargo-metadata-failed",
                       f"cargo metadata exited {result.returncode}: {lines[-1] if lines else 'no diagnostics'}")
            return None
        try:
            target, members = parse_cargo_metadata(result.stdout.decode("utf-8", "replace"), manifest)
        except _MetadataError as error:
            self.issues.append(error.issue)
            return None
        entry = (target, manifest)
        for member in (manifest, *members):
            self.metadata.setdefault(_key(member), entry)
        return entry

    def ancestry(self, path):
        """Identities of `path` and each existing ancestor, nearest first."""
        cached = self.ancestors.get(path)
        if cached is None:
            cached = []
            current = Path(path)
            for candidate in (current, *current.parents):
                try:
                    cached.append(_identity(candidate))
                except FileNotFoundError:
                    continue
            self.ancestors[path] = cached
        return cached

    def enclosing_checkout(self, resolved):
        """The nearest directory at or above `resolved` that holds a `.git` entry."""
        for candidate in (Path(resolved), *Path(resolved).parents):
            try:
                os.lstat(candidate / ".git")
            except (FileNotFoundError, NotADirectoryError):
                continue
            return candidate
        return None

    def add(self, configured, manifest, root):
        try:
            resolved, present = _resolve_existing(configured)
            identity = _identity(resolved) if present else None
            enclosing = self.enclosing_checkout(resolved)
            enclosing_identity = _identity(enclosing) if enclosing else None
            contained = [checkout for checkout in self.known
                         if present and identity in self.ancestry(checkout.resolved)]
        except OSError as error:
            self.issue(configured, "target-unreadable",
                       f"cannot establish whether the target is in scope: {error}")
            return
        users = (root.path,)

        def skip(reason, detail):
            existing = self.skipped.get(resolved)
            if existing is None:
                self.skipped[resolved] = TargetSkip(resolved, reason, detail, users)
            elif root.path not in existing.users:
                self.skipped[resolved] = TargetSkip(resolved, reason, detail, existing.users + users)

        if enclosing is not None and enclosing_identity == identity:
            skip("checkout-root", f"is the Git checkout at {enclosing}")
            return
        if contained:
            skip("contains-checkout", f"contains the Git checkout at {contained[0].path}")
            return
        if enclosing is not None and enclosing_identity not in self.selected:
            skip("unselected-checkout", f"is inside the unselected Git checkout at {enclosing}")
            return
        if present and self.search_contents:
            if identity not in self.nested:
                try:
                    self.nested[identity] = nested_checkout(resolved)
                except OSError as error:
                    self.nested[identity] = None
                    self.issue(resolved, "target-unreadable",
                               f"cannot search the target for nested Git checkouts: {error}")
                    self.unassessed.add(identity)
            if identity in self.unassessed:
                return
            if self.nested[identity] is not None:
                checkout, why = self.nested[identity]
                skip("contains-checkout", f"contains the Git checkout at {checkout}, "
                     + ("which a cleanup pass could delete" if why == REMOVABLE else "which holds Cargo build output"))
                return

        key = identity if present else ("absent", _key(resolved))
        target = self.targets.get(key)
        if target is None:
            self.targets[key] = Target(path=resolved, configured=configured, identity=identity,
                                       manifest=manifest, owner=root, users=[root])
            if present:
                self.target_ids.add(identity)
        elif all(user.identity != root.identity for user in target.users):
            target.users.append(root)

    def is_manifest(self, manifest, directory):
        """Whether `manifest` is a file; one that cannot be checked is an issue at `directory`."""
        try:
            return stat.S_ISREG(os.stat(manifest).st_mode)
        except (FileNotFoundError, NotADirectoryError):
            return False
        except OSError as error:
            self.issue(directory, "directory-unreadable", f"cannot check its Cargo manifest: {error}")
            return False

    def walk(self, root, has_manifest):
        """Yield nested manifests worth asking Cargo about, in sorted path order.

        Hidden directories, nested checkouts, symlinks, and output directories
        are not entered. A manifest qualifies when a `target` entry sits beside
        it, or, when the scope root has no manifest of its own, when it is the
        first manifest on its branch.
        """
        stack = [(root.scope, False)]
        while stack:
            directory, covered = stack.pop()
            try:
                with os.scandir(directory) as iterator:
                    entries = sorted(iterator, key=lambda entry: entry.name)
            except OSError as error:
                self.issue(directory, "directory-unreadable", f"cannot search for Cargo projects: {error}")
                continue
            names = {entry.name for entry in entries}
            if directory != root.scope:
                if ".git" in names:
                    continue
                manifest = os.path.join(directory, "Cargo.toml")
                if "Cargo.toml" in names and self.is_manifest(manifest, directory):
                    if "target" in names or not (has_manifest or covered):
                        yield manifest
                        covered = True
            children = []
            for entry in entries:
                if entry.name.startswith(".") or entry.name == "target":
                    continue
                try:
                    if not entry.is_dir(follow_symlinks=False):
                        continue
                    if self.target_ids:
                        metadata = entry.stat(follow_symlinks=False)
                        if (metadata.st_dev, metadata.st_ino) in self.target_ids:
                            continue
                except OSError as error:
                    self.issue(entry.path, "directory-unreadable", f"cannot inspect directory: {error}")
                    continue
                children.append((entry.path, covered))
            stack.extend(reversed(children))

    def collect(self, root):
        manifest = os.path.join(root.scope, "Cargo.toml")
        has_manifest = self.is_manifest(manifest, root.scope)
        if has_manifest:
            found = self.probe(manifest, root)
            if found:
                self.add(found[0], found[1], root)
        for nested in self.walk(root, has_manifest):
            found = self.probe(nested, root)
            if found:
                self.add(found[0], found[1], root)


def collect_targets(selection, *, cargo="cargo", search_contents=True):
    """Resolve the Cargo output of every selected root, one record per physical target.

    Targets appear in first-owner order: the selection's root order, and within
    a root its own manifest before nested ones in sorted path order. A target
    that is a checkout, contains a known checkout or any other checkout cleanup
    could harm (see `nested_checkout`), or lies inside a checkout that is not selected is
    reported in `skipped` and never cleaned. Each physical target is searched
    once; `search_contents=False` skips that search for callers that only
    protect the resolved paths.
    """
    collector = _Collector(selection, cargo, search_contents)
    for root in selection.roots:
        collector.collect(root)
    return TargetScope(targets=list(collector.targets.values()), skipped=list(collector.skipped.values()),
                       issues=collector.issues)


def revalidate_checkout(checkout, code="checkout", subject="the selected checkout"):
    """Confirm a selected `checkout` still is what discovery recorded.

    Returns None when unchanged, otherwise an `Issue` coded `{code}-missing`,
    `{code}-changed`, or `{code}-unreadable`. A Git checkout whose `.git`
    entry is gone counts as missing.
    """
    try:
        if _identity(checkout.resolved) != checkout.identity or (
                checkout.checkout and _identity(checkout.checkout) != checkout.checkout_identity):
            return Issue(checkout.path, f"{code}-changed", f"{subject} was replaced")
        if checkout.checkout:
            os.lstat(os.path.join(checkout.checkout, ".git"))
    except FileNotFoundError:
        return Issue(checkout.path, f"{code}-missing", f"{subject} no longer exists")
    except OSError as error:
        return Issue(checkout.path, f"{code}-unreadable", f"cannot confirm {subject}: {error}")
    return None


def revalidate(target):
    """Confirm `target` and its owner still are what discovery recorded.

    Run before each destructive pass. Returns None when unchanged, otherwise an
    `Issue` naming what moved; the target is then left in place. The target's
    other users are not checked here: losing one does not stop the owner's
    passes (see `revalidate_checkout`).
    """
    problem = revalidate_checkout(target.owner, "owner", "the checkout that uses this target")
    if problem is not None:
        return problem
    try:
        resolved, present = _resolve_existing(target.configured)
        identity = _identity(resolved) if present else None
    except OSError as error:
        return Issue(target.path, "target-unreadable", f"cannot confirm the target: {error}")
    if resolved != target.path or identity != target.identity:
        return Issue(target.path, "target-changed", "the target was moved, replaced, or created since discovery")
    return None


def check_primary_anchor(anchor, runner):
    """Return the primary checkout a schedule may anchor to, or raise naming why not.

    The primary is the first entry Git lists, even when it is bare or missing;
    a linked worktree is never substituted. Its `scripts/` must carry the
    contract marker in `runner` and every runtime file the runner loads.
    """
    worktrees = discover_worktrees(anchor)
    primary = worktrees.primary
    retry = (f"Update the primary checkout at {primary} to a revision with the current sweep scripts, "
             f"then rerun `just install-sweep`.")
    if worktrees.primary_state != "present":
        state = {"bare": "is a bare repository", "missing": "does not exist",
                 "prunable": "is a stale registration"}.get(worktrees.primary_state, "is not a usable checkout")
        raise ScopeError(primary, "primary-unusable", f"the primary checkout {state}. {retry}")
    checkout = worktrees.checkouts[0]
    outdated = []
    for name in (runner, *UNIX_CONTRACT_FILES):
        path = os.path.join(checkout.resolved, "scripts", name)
        try:
            with open(path, encoding="utf-8", errors="replace") as source:
                marked = any(line.rstrip("\r\n") == CONTRACT_MARKER for line in source)
        except OSError:
            marked = False
        if not marked:
            outdated.append(f"scripts/{name}")
    if outdated:
        raise ScopeError(primary, "primary-outdated",
                         f"the primary checkout lacks the current sweep scripts ({', '.join(outdated)}). {retry}")
    return checkout
