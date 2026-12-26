#!/usr/bin/env python3
"""Put every artifact a pattern selects into its own `<dest>/<name>/` directory.

`actions/download-artifact` (v4 through v7) extracts each pattern match into
`<path>/<name>/`, except when exactly one artifact matches: that one is
extracted straight into `<path>`, with nothing left to say which artifact it
was, even with `merge-multiple: false`. Every reader of a pattern download in
this repository (the run report, the run record, an area's coverage audit,
its binding verifier, runner-loss attribution, and the rollup) finds an
artifact by its directory name, so a run that published one matching artifact
read as if it had published none.

This module is the one place that layout is decided; the composite action
`.github/actions/download-artifacts` is its only caller in a workflow. Each
form below yields one directory per artifact, named exactly as GitHub lists
it, for zero, one, and many matches:

* `anchor` and `normalize`, around an in-run (current attempt) download. The
  job first uploads its own anchor artifact, whose name is unique to the job
  and attempt, and adds that name to the download pattern. Once the listing
  holds the anchor, the real matches are never alone, and each arrives in its
  own named directory. With no real match the anchor is the lone match and its
  member sits at the root, which is how zero matches is told apart. `normalize`
  checks that the anchor is there in one of those two shapes, drops it, and
  moves every other directory into the destination.
* `listed`, between the two. The in-run listing can lag an upload finalized
  moments earlier, and a listing without the anchor may lack other artifacts
  too. It prints `true` when the download holds the anchor; otherwise it
  clears the download and prints `false`, and the action downloads once more.
* `fetch`, for a run-wide download (`run-id` plus a token). It lists the run's
  artifacts through the REST API exactly as the action's `findBy` path does
  (newest artifact ID per name wins, the same pattern semantics) and extracts
  each selected ZIP into `<dest>/<name>/`, checking the listed SHA-256 digest
  when GitHub reports one. A run-wide listing is eventually consistent, so an
  anchor uploaded seconds earlier might be missing from it; `fetch` needs no
  anchor.

An artifact placed where a directory of the same name already exists is
extracted over it, member by member, as the action does for an overlay.

Python 3.9 stdlib only. Needs `gh` (authenticated with `GH_TOKEN`) for
`fetch`.

## Examples

```bash
python3 scripts/ci/artifact_dirs.py anchor --name ci-download-anchor-report-1 \\
    --dir "$RUNNER_TEMP/anchor" --pattern 'ci-results-*'
python3 scripts/ci/artifact_dirs.py normalize --download "$RUNNER_TEMP/download" \\
    --anchor ci-download-anchor-report-1 --dest ci-artifacts
python3 scripts/ci/artifact_dirs.py fetch --repo owner/name --run-id 900 \\
    --pattern '{ci-results-*,build-status-*}' --dest record-inputs/artifacts
```

## Exit status

`0` every selected artifact is in its directory (or none was selected), `1` a
refusal: an unrecognized download layout, an unsafe name or member, a digest
mismatch, or an unreadable or incomplete listing. The reason is on stderr.
"""
from __future__ import annotations

import argparse
import fnmatch
import hashlib
import io
import json
import os
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path, PurePosixPath
from typing import Any, Callable, Optional

ANCHOR_MEMBER = "download-anchor.json"
#: Run-wide listing bounds. A full-scope run uploads at least 1,144 artifacts
#: (four from each of its 286 executing L1 cells) before lint and check
#: proofs, builds, and area results, and a rerun uploads its jobs' artifacts
#: again; 100 pages of 100 hold several full attempts while still bounding
#: the API calls one listing costs. Kept
#: equal to `PAGE_SIZE` and `ARTIFACT_MAX_PAGES` in evidence-client's
#: `hosted.rs` and to `hosted_observations.py`'s bounds.
PAGE_SIZE = 100
MAX_PAGES = 100

Fetch = Callable[[str], bytes]


class LayoutError(Exception):
    """A download this module refuses to attribute or place."""


def patterns_of(pattern: str) -> list[str]:
    """The alternatives of a download pattern: `{a,b}` or one glob.

    The workflows only ever write one flat brace list or a plain glob, so a
    nested or partial brace is refused rather than guessed at.
    """
    if pattern.startswith("{") and pattern.endswith("}"):
        alternatives = pattern[1:-1].split(",")
    else:
        alternatives = [pattern]
    if any(not part or "{" in part or "}" in part for part in alternatives):
        raise LayoutError(f"pattern {pattern!r} must be one glob or one flat {{a,b,...}} list")
    return alternatives


def matches(pattern: str, name: str) -> bool:
    return any(fnmatch.fnmatchcase(name, part) for part in patterns_of(pattern))


def with_anchor(pattern: str, anchor: str) -> str:
    """`pattern` widened by the anchor's exact name, as one flat brace list."""
    return "{" + ",".join([*patterns_of(pattern), anchor]) + "}"


def _checked_name(name: str) -> str:
    if not name or name in (".", "..") or "/" in name or "\\" in name or name.startswith("."):
        raise LayoutError(f"{name!r} is not an artifact name this module will place")
    return name


def write_anchor(directory: Path, name: str) -> Path:
    _checked_name(name)
    directory.mkdir(parents=True, exist_ok=True)
    path = directory / ANCHOR_MEMBER
    path.write_text(json.dumps({"anchor": name}) + "\n", encoding="utf-8")
    return path


def _anchor_names(path: Path, name: str) -> bool:
    try:
        return json.loads(path.read_text(encoding="utf-8")) == {"anchor": name}
    except (OSError, UnicodeDecodeError, ValueError):
        return False


def _merge(source: Path, target: Path) -> None:
    """Move `source`'s tree onto `target`, a member replacing its namesake."""
    if not target.exists():
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.move(str(source), str(target))
        return
    if not target.is_dir():
        raise LayoutError(f"{target} exists and is not a directory")
    for entry in sorted(source.iterdir()):
        destination = target / entry.name
        if entry.is_dir() and not entry.is_symlink():
            _merge(entry, destination)
        else:
            if destination.is_dir() and not destination.is_symlink():
                shutil.rmtree(destination)
            shutil.move(str(entry), str(destination))
    source.rmdir()


def normalize(download: Path, anchor: str, dest: Path) -> list[str]:
    """Place an anchored in-run download's artifacts under `dest`; their names.

    ## Returns

    The placed artifact names, sorted; empty when only the anchor matched.
    """
    _checked_name(anchor)
    if not download.is_dir():
        raise LayoutError(f"{download} does not exist, so the download did not finish")
    entries = sorted(download.iterdir())
    root_anchor = download / ANCHOR_MEMBER
    if root_anchor.is_file():
        if [entry.name for entry in entries] != [ANCHOR_MEMBER] or not _anchor_names(root_anchor, anchor):
            raise LayoutError(
                f"{download}: the anchor {anchor} is at the root, so it was the only match, "
                f"yet the root holds {[entry.name for entry in entries]}"
            )
        root_anchor.unlink()
        return []
    files = [entry.name for entry in entries if not entry.is_dir() or entry.is_symlink()]
    if files:
        raise LayoutError(
            f"{download}: {files} sit at the root beside no anchor, so a lone artifact was "
            "flattened and its name is unknown"
        )
    anchored = download / anchor / ANCHOR_MEMBER
    if not anchored.is_file() or not _anchor_names(anchored, anchor):
        raise LayoutError(
            f"{download}: the anchor {anchor} was not downloaded, so the layout cannot be "
            "attributed (was it uploaded before the download, and named in its pattern?)"
        )
    shutil.rmtree(download / anchor)
    placed = []
    for entry in entries:
        if entry.name == anchor:
            continue
        _merge(entry, dest / _checked_name(entry.name))
        placed.append(entry.name)
    return placed


def listed(download: Path, anchor: str) -> bool:
    """Whether the download holds `anchor`; when it does not, the download is cleared."""
    _checked_name(anchor)
    if any(_anchor_names(path / ANCHOR_MEMBER, anchor) for path in (download, download / anchor)):
        return True
    if download.exists():
        shutil.rmtree(download)
    return False


def gh_fetch(path: str) -> bytes:
    """`gh api <path>` as bytes; `GH_TOKEN` authenticates it on a runner."""
    try:
        result = subprocess.run(["gh", "api", path], capture_output=True, timeout=300, check=False)
    except (OSError, subprocess.SubprocessError) as error:
        raise LayoutError(f"gh api {path} could not run: {error}") from error
    if result.returncode != 0:
        detail = result.stderr.decode("utf-8", "replace").strip().splitlines()
        raise LayoutError(f"gh api {path} failed: {detail[-1] if detail else result.returncode}")
    return result.stdout


def list_artifacts(repo: str, run_id: int, get: Fetch) -> list[dict[str, Any]]:
    """Every artifact of the run, page by page, up to `MAX_PAGES`.

    The listing is complete when it holds the page's `total_count` entries,
    so a full last page ends it without another request. A short page before
    that, a page past `PAGE_SIZE`, or a `total_count` that is not a
    non-negative integer or exceeds `MAX_PAGES * PAGE_SIZE` is refused.
    """
    found: list[dict[str, Any]] = []
    for page in range(1, MAX_PAGES + 1):
        body = get(f"repos/{repo}/actions/runs/{run_id}/artifacts?per_page={PAGE_SIZE}&page={page}")
        where = f"the artifact listing of run {run_id} (page {page})"
        try:
            document = json.loads(body)
            batch, total = document.get("artifacts"), document.get("total_count")
        except (ValueError, AttributeError) as error:
            raise LayoutError(f"{where} is not a listing: {error}") from error
        if not isinstance(batch, list) or not all(isinstance(entry, dict) for entry in batch):
            raise LayoutError(f"{where} has no artifacts list")
        if not isinstance(total, int) or isinstance(total, bool) or total < 0:
            raise LayoutError(f"{where}: total_count must be a non-negative integer, not {total!r}")
        if total > MAX_PAGES * PAGE_SIZE:
            raise LayoutError(f"run {run_id} lists {total} artifacts, more than {MAX_PAGES * PAGE_SIZE}")
        if len(batch) > PAGE_SIZE:
            raise LayoutError(f"{where} holds more than {PAGE_SIZE} artifacts")
        found.extend(batch)
        if len(found) > total or (len(found) < total and len(batch) < PAGE_SIZE):
            raise LayoutError(f"{where}: total_count is {total}, but {len(found)} artifacts are listed")
        if len(found) == total:
            return found
    raise LayoutError(f"run {run_id} lists more than {MAX_PAGES * PAGE_SIZE} artifacts")


def select(listing: list[dict[str, Any]], pattern: str) -> list[dict[str, Any]]:
    """The newest listed artifact (highest ID) of each matching name."""
    newest: dict[str, dict[str, Any]] = {}
    for artifact in listing:
        name, identifier = artifact.get("name"), artifact.get("id")
        if not isinstance(name, str) or not isinstance(identifier, int) or isinstance(identifier, bool):
            raise LayoutError(f"the listing holds an artifact without a name and ID: {artifact!r}")
        if matches(pattern, name) and (name not in newest or identifier > newest[name]["id"]):
            newest[name] = artifact
    return [newest[name] for name in sorted(newest)]


def _extract(archive: bytes, target: Path) -> None:
    with zipfile.ZipFile(io.BytesIO(archive)) as zipped:
        for info in zipped.infolist():
            member = PurePosixPath(info.filename.replace("\\", "/"))
            if member.is_absolute() or ".." in member.parts:
                raise LayoutError(f"member {info.filename!r} would leave its artifact directory")
            if info.is_dir():
                (target / member).mkdir(parents=True, exist_ok=True)
                continue
            path = target / member
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(zipped.read(info))


def fetch(repo: str, run_id: int, pattern: str, dest: Path, scratch: Path, get: Fetch = gh_fetch) -> list[str]:
    """Download the run-wide newest artifact of each matching name into `dest`.

    ## Returns

    The placed artifact names, sorted. An expired artifact is skipped with a
    notice: it can no longer be read, which its reader reports as missing.
    """
    placed = []
    for artifact in select(list_artifacts(repo, run_id, get), pattern):
        name = _checked_name(artifact["name"])
        if artifact.get("expired") is True:
            print(f"artifact_dirs: {name} ({artifact['id']}) has expired; skipped", file=sys.stderr)
            continue
        archive = get(f"repos/{repo}/actions/artifacts/{artifact['id']}/zip")
        digest = artifact.get("digest")
        if isinstance(digest, str) and digest.startswith("sha256:"):
            actual = hashlib.sha256(archive).hexdigest()
            if actual != digest[len("sha256:"):]:
                raise LayoutError(f"{name} ({artifact['id']}) is listed as {digest} but downloaded as sha256:{actual}")
        staged = scratch / name
        if staged.exists():
            shutil.rmtree(staged)
        staged.mkdir(parents=True)
        _extract(archive, staged)
        _merge(staged, dest / name)
        placed.append(name)
    return placed


def main(argv: Optional[list[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    actions = parser.add_subparsers(dest="action", required=True)
    anchor = actions.add_parser("anchor", help="write this job's anchor member and print the widened pattern")
    anchor.add_argument("--name", required=True)
    anchor.add_argument("--dir", type=Path, required=True)
    anchor.add_argument("--pattern", required=True)
    probe = actions.add_parser("listed", help="print whether the download holds the anchor, clearing it when not")
    probe.add_argument("--download", type=Path, required=True)
    probe.add_argument("--anchor", required=True)
    place = actions.add_parser("normalize", help="move an anchored in-run download into <dest>/<name>/")
    place.add_argument("--download", type=Path, required=True)
    place.add_argument("--anchor", required=True)
    place.add_argument("--dest", type=Path, required=True)
    wide = actions.add_parser("fetch", help="download a run's newest matching artifacts into <dest>/<name>/")
    wide.add_argument("--repo", required=True)
    wide.add_argument("--run-id", type=int, required=True)
    wide.add_argument("--pattern", required=True)
    wide.add_argument("--dest", type=Path, required=True)
    wide.add_argument("--scratch", type=Path, default=None)
    args = parser.parse_args(argv)
    try:
        if args.action == "anchor":
            widened = with_anchor(args.pattern, args.name)
            write_anchor(args.dir, args.name)
            print(widened)
            return 0
        if args.action == "listed":
            print("true" if listed(args.download, args.anchor) else "false")
            return 0
        if args.action == "normalize":
            names = normalize(args.download, args.anchor, args.dest)
        else:
            scratch = args.scratch or Path(os.environ.get("RUNNER_TEMP", args.dest.parent)) / "artifact-dirs-fetch"
            names = fetch(args.repo, args.run_id, args.pattern, args.dest, scratch)
    except LayoutError as error:
        print(f"artifact_dirs: {error}", file=sys.stderr)
        return 1
    print(f"artifact_dirs: {len(names)} artifact(s) under {args.dest}: {', '.join(names) or '(none)'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
