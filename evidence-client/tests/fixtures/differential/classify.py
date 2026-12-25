#!/usr/bin/env python3
"""Write the differential fixture's expected changes from proven causes.

    python3 -I evidence-client/tests/fixtures/differential/classify.py SECTIONS

`SECTIONS` holds the per-scenario sections the `differential` tests write
when `EVIDENCE_CLIENT_DIFFERENTIAL_OUT` names it. Every difference between
the two verifiers (unexplained or already expected) is classified again from
the fixture alone, and `expected/<class>.json` is rewritten with the entries
whose cause is proven. A difference no rule proves stays unexplained, and the
report then fails: it is a defect to fix in Rust, never an entry to add here.

Standard library only. Each rule reads facts the Python recorded
(`python.json`: its decisions and its own gate-input identities) or the notes
and report inventory in `manifest.json`; none reads anything the Rust side
decided except the difference itself. See evidence-client/docs/differential.md.
"""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent

CLASSES = {
    "identity-keyed-lookup": (
        "The import files each note observation under the input keys its own commit proves: the cell's "
        "gate-input identity there and that commit's exact tree. A head's lookup reads only the head's "
        "keys. Evidence whose identity and tree both differ from the head's is therefore never a Rust "
        "candidate, while the Python reads every annotated ancestor's note and reports a rejection for "
        "each observation it cannot use, before or while finding that its inputs differ. Such evidence "
        "is never accepted by either verifier, so only rejection diagnostics differ. Each entry names "
        "the commits and the identities the Python itself computed."
    ),
    "durable-blob-availability": (
        "The Python accepts a host-dir report on provenance when its directory is not on the verifying "
        "host, and refuses one whose directory is there but whose file is gone. The import instead "
        "copies the bytes it can read into the evidence store as durable blobs and marks the rest "
        "unavailable, and the Rust side decides from the store. A report directory absent on the "
        "capturing host is therefore accepted by the Python and refused by Rust; a report whose bytes "
        "the import stored and whose files were later pruned is refused by the Python and accepted by "
        "Rust."
    ),
}


def load(name: str) -> Any:
    return json.loads((HERE / name).read_text(encoding="utf-8"))


def git(repo: Path, *args: str, data: bytes | None = None) -> str:
    return subprocess.run(["git", "-C", str(repo), *args], input=data, capture_output=True, check=True).stdout.decode().strip()


def rebuild(manifest: dict[str, Any], into: Path) -> Path:
    repo = into / "repo"
    repo.mkdir()
    git(repo, "init", "-q")
    git(repo, "index-pack", "--stdin", data=(HERE / "objects.pack").read_bytes())
    for reference, oid in sorted(manifest["refs"].items()):
        git(repo, "update-ref", reference, oid)
    (repo / ".git" / "shallow").write_text("".join(f"{oid}\n" for oid in manifest["window"]["boundary"]), encoding="utf-8")
    return repo


class Facts:
    """The fixture's notes, report inventory, and ancestry."""

    def __init__(self, manifest: dict[str, Any], python: dict[str, Any], repo: Path) -> None:
        self.manifest = manifest
        self.python = python
        self.repo = repo
        self.directories = set(manifest["reports"]["directories"])
        self.files = set(manifest["reports"]["files"])
        #: `(environment, commit, observation)` per note observation. A
        #: commit's `ci-local` and `ci-remote` notes often hold the same
        #: observation; it is one piece of evidence, listed once.
        self.observations: list[tuple[str, str, dict[str, Any]]] = []
        seen: set[tuple[str, str, str]] = set()
        for reference, kept in sorted(manifest["notes"].items()):
            environment = reference.rsplit("/", 1)[1]
            for commit, blob in sorted(kept.items()):
                document = json.loads(git(repo, "cat-file", "blob", blob))
                for observation in document.get("observations") or []:
                    if (environment, commit, observation["observation_id"]) in seen:
                        continue
                    seen.add((environment, commit, observation["observation_id"]))
                    self.observations.append((environment, commit, observation))
        self.ancestry: dict[tuple[str, str], bool] = {}

    def is_ancestor(self, commit: str, head: str) -> bool:
        key = (commit, head)
        if key not in self.ancestry:
            done = subprocess.run(["git", "-C", str(self.repo), "merge-base", "--is-ancestor", commit, head], capture_output=True)
            self.ancestry[key] = done.returncode == 0
        return self.ancestry[key]

    def by_prefix(self, prefix: str) -> list[tuple[str, str, dict[str, Any]]]:
        return [entry for entry in self.observations if entry[2]["observation_id"].startswith(prefix)]

    def host_reports(self, observation: dict[str, Any]) -> tuple[str | None, list[str]]:
        directory = ((observation.get("producer") or {}).get("host") or {}).get("report_dir")
        names = [report["path"] for report in observation.get("reports") or [] if report.get("store") == "host-dir"]
        return directory, names


def split_key(key: str) -> tuple[str, str, str]:
    cell, _, rest = key.partition(" ")
    code, _, subject = rest.partition(" ")
    return cell, code, subject


def hidden(identities: dict[str, Any], commit: str) -> tuple[bool, str]:
    """Whether a lookup at the head can read evidence observed on `commit`,
    and the facts that say so."""
    head = identities["head"]
    there = identities["commits"].get(commit)
    if there is None:
        return False, f"{commit[:9]} carries no observation of this cell"
    differs = there["tree"] != head["tree"] and (head["identity"] is None or there["identity"] != head["identity"])
    if head["identity"] is None:
        why = f"{commit[:9]} tested tree {there['tree'][:12]}, the head's is {head['tree'][:12]}, and the plan declares no closure"
    else:
        why = (f"on {commit[:9]} the Python's gate-input identity is {str(there['identity'])[:12]}, the head's is "
               f"{head['identity'][:12]}, and the trees differ")
    return differs, why


def classify_rejection(facts: Facts, scenario: dict[str, Any], identities: dict[str, Any], key: str,
                       python: Any, rust: Any) -> tuple[str, str] | None:
    cell, code, subject = split_key(key)
    package, environment, gate = cell.split("/")
    head = scenario["head"]
    if cell not in identities:
        return None
    if subject.startswith("observation "):
        prefix = subject.split(" ", 1)[1]
        found = [entry for entry in facts.by_prefix(prefix)
                 if entry[0] == environment and entry[2]["cell"]["package"] == package and entry[2]["cell"]["gate"] == gate]
        commits = sorted({commit for _, commit, _ in found})
    elif subject.startswith("on "):
        prefix = subject.split(" ", 1)[1]
        commits = sorted(commit for commit in identities[cell]["commits"] if commit.startswith(prefix))
        found = []
    else:
        commits, found = [], []
    if code == "failed-cell" and not subject:
        failing = [(commit, observation) for env, commit, observation in facts.observations
                   if env == environment and observation["cell"]["package"] == package and observation["cell"]["gate"] == gate
                   and observation["completion"] == "complete" and observation["cell"]["completion"] == "complete"
                   and observation["cell"]["outcome"] != "pass" and facts.is_ancestor(commit, head)]
        verdicts = [(commit, observation, *hidden(identities[cell], commit)) for commit, observation in failing]
        unseen = [entry for entry in verdicts if entry[2]]
        if (python or 0) != len(failing) or (python or 0) - (rust or 0) != len(unseen) or not unseen:
            return None
        listed = "; ".join(f"observation {observation['observation_id'][:12]}: {why}" for _, observation, _, why in unseen)
        return "identity-keyed-lookup", (f"the Python reports each of the {len(failing)} failures of this cell on "
                                         f"the head's ancestors; {len(unseen)} are under other keys ({listed})")
    if not commits:
        return None
    verdicts = [(commit, *hidden(identities[cell], commit)) for commit in commits]
    if rust is None and all(differs for _, differs, _ in verdicts):
        return "identity-keyed-lookup", "; ".join(why for _, _, why in verdicts)
    if any(differs for _, differs, _ in verdicts):
        return None
    # The evidence is under the head's own keys, so both verifiers read it.
    return classify_durable_rejection(facts, scenario, code, found, python, rust)


def classify_durable_rejection(facts: Facts, scenario: dict[str, Any], code: str,
                               found: list[tuple[str, str, dict[str, Any]]], python: Any, rust: Any) -> tuple[str, str] | None:
    if code != "observation-report-unavailable" or len(found) == 0:
        return None
    observation = found[0][2]
    directory, names = facts.host_reports(observation)
    if directory is None or not names:
        return None
    stored = all(f"{directory}\n{name}" in facts.files for name in names)
    ident = observation["observation_id"][:12]
    if python is None and rust is not None and directory not in facts.directories:
        return "durable-blob-availability", (f"observation {ident}'s report directory {directory} was not on the capturing "
                                             "host: the Python accepts it on provenance, and the import had no bytes to store")
    if python is not None and rust is None and scenario["pruned_reports"] and directory in facts.directories and stored:
        return "durable-blob-availability", (f"observation {ident}'s reports were stored as durable blobs at import; this "
                                             "scenario's view keeps the directory and drops the files, so only the Python refuses")
    return None


def classify_accepted(facts: Facts, scenario: dict[str, Any], decisions: dict[str, Any], key: str,
                      python: Any, rust: Any, rejections: dict[str, Any]) -> tuple[str, str] | None:
    if python is not None and rust is None:
        entry = next((accepted for accepted in decisions["accepted"]
                      if f"{accepted['package']}/{accepted['environment']}/{accepted['gate']}" == key), None)
        if entry is None or entry["evidence"].get("schema_version") == 1:
            return None
        directory = entry["evidence"].get("host", {}).get("report_dir")
        observation = entry["evidence"]["observation"][:12]
        refused = rejections.get(f"{key} observation-report-unavailable observation {observation}")
        if directory and directory not in facts.directories and refused and refused[0] is None:
            return "durable-blob-availability", (f"the Python accepted observation {observation} on provenance because "
                                                 f"{directory} is not on the capturing host; the import stored no bytes, "
                                                 "so Rust refuses it as unretained")
        return None
    if python is None and rust is not None and scenario["pruned_reports"]:
        refused = [(name, values) for name, values in rejections.items()
                   if name.startswith(f"{key} observation-report-unavailable observation ") and values[1] is None]
        if len(refused) == 1:
            prefix = refused[0][0].rsplit(" ", 1)[1]
            found = [entry for entry in facts.by_prefix(prefix) if entry[0] == key.split("/")[1]]
            if found:
                directory, names = facts.host_reports(found[0][2])
                if directory in facts.directories and names and all(f"{directory}\n{name}" in facts.files for name in names):
                    return "durable-blob-availability", (f"Rust accepted observation {prefix} from the blobs the import "
                                                         "stored; this scenario pruned its files, so the Python refuses it")
    return None


def main() -> int:
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    sections = Path(sys.argv[1])
    manifest, python = load("manifest.json"), load("python.json")
    scenarios = {scenario["name"]: scenario for scenario in manifest["scenarios"]}
    entries: dict[str, list[dict[str, Any]]] = {name: [] for name in CLASSES}
    left = 0
    with tempfile.TemporaryDirectory(prefix="differential-classify-") as work:
        facts = Facts(manifest, python, rebuild(manifest, Path(work)))
        for path in sorted(sections.glob("*.json")):
            name = path.stem
            section = json.loads(path.read_text(encoding="utf-8"))
            differences = section["unexplained"] + section["expected_changes"]
            if name not in scenarios:
                left += len(differences)
                continue
            scenario, decisions = scenarios[name], python["scenarios"][name]
            identities = decisions["identities"]
            by_dimension: dict[str, dict[str, tuple[Any, Any]]] = {}
            for difference in differences:
                by_dimension.setdefault(difference["dimension"], {})[difference["key"]] = (difference["python"], difference["rust"])
            rejections = by_dimension.get("rejections", {})
            accepted_classes: dict[str, str] = {}
            for dimension in ("accepted", "rejections", "scope", "selected", "conflicts", "blockers", "certification"):
                for key, (before, after) in sorted(by_dimension.get(dimension, {}).items()):
                    verdict = None
                    if dimension == "rejections":
                        verdict = classify_rejection(facts, scenario, identities, key, before, after)
                    elif dimension == "accepted":
                        verdict = classify_accepted(facts, scenario, decisions, key, before, after, rejections)
                        if verdict:
                            accepted_classes[key] = verdict[0]
                    elif dimension == "scope" and key in accepted_classes:
                        verdict = accepted_classes[key], "follows the accepted-cell difference for this cell"
                    if verdict is None:
                        left += 1
                        print(f"unexplained: {name} {dimension} {key}: python {before!r}, rust {after!r}", file=sys.stderr)
                        continue
                    entries[verdict[0]].append({"scenario": name, "dimension": dimension, "key": key,
                                                "python": before, "rust": after, "why": verdict[1]})
    (HERE / "expected").mkdir(exist_ok=True)
    for path in (HERE / "expected").glob("*.json"):
        path.unlink()
    for name, found in entries.items():
        if found:
            document = {"class": name, "justification": CLASSES[name], "entries": found}
            (HERE / "expected" / f"{name}.json").write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("expected changes: " + ", ".join(f"{name} {len(found)}" for name, found in entries.items()) + f"; {left} unexplained")
    return 1 if left else 0


if __name__ == "__main__":
    sys.exit(main())
