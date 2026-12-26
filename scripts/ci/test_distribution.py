#!/usr/bin/env python3
"""Tests for `distribution.py`: the strict policy loader, release and
verification preflight, the generated dist opt-in, plan validation, build
runners, build bundles, asset reconciliation, immutable publication, and tap
version decisions.

Policy cases start from the real `docs/deployment.yaml` and real
`cargo metadata` for this checkout, changing one value per case, so the
unedited control proves each edit is what changed the result. Requires the
pins in `requirements-distribution.txt`; a missing dependency fails the import
rather than skipping.
"""

from __future__ import annotations

import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import urllib.parse
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import distribution as d  # noqa: E402

REPO = Path(__file__).resolve().parents[2]
POLICY_PATH = REPO / "docs" / "deployment.yaml"
TAG_SHA = "1" * 40
MERGE_SHA = "2" * 40
MANIFEST_SHA = "ab" * 32


def r2(tag: str = "biscuit-hash-cli-v0.1.0", head: str = TAG_SHA, release_id: int = 42) -> d.R2Authorization:
    """The evidence client's recorded publication of `tag` at `head`."""
    return d.R2Authorization(tag, head, MANIFEST_SHA, 900, release_id)


def r2_fixture(head: str = TAG_SHA, release_id: int = 42) -> dict:
    return {"head": head, "manifest": {"sha256": MANIFEST_SHA, "bytes": 900}, "release_id": release_id}


def _real_metadata() -> str:
    result = subprocess.run(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
        cwd=REPO, capture_output=True, text=True, timeout=300, check=True,
    )
    return result.stdout


def _read(path: str) -> str | None:
    file = REPO / path
    return file.read_text(encoding="utf-8") if file.is_file() else None


METADATA = _real_metadata()
EXCLUDED = d.excluded_package_names((REPO / "Cargo.toml").read_text(encoding="utf-8"), _read)
WORKSPACE = d.load_workspace(METADATA, source="cargo metadata", excluded=EXCLUDED)
POLICY_TEXT = POLICY_PATH.read_text(encoding="utf-8")


def edit_entry(text: str, package: str, field: str, value: str | None) -> str:
    """Set (or with None, remove) one field in one flow-mapping entry of the
    real policy text."""
    block = re.search(rf"\n    {re.escape(package)}:\n        \{{\n(.*?)\n        \}}", text, re.S)
    assert block, package
    body = block.group(1)
    line = re.compile(rf"^            {re.escape(field)}:.*,$", re.M)
    if value is None:
        new_body, count = line.subn("", body)
        new_body = "\n".join(part for part in new_body.split("\n") if part)
    else:
        new_body, count = line.subn(f"            {field}: {value},", body)
    assert count == 1, (package, field)
    return text[: block.start(1)] + new_body + text[block.end(1):]


def approve(text: str, package: str, **channels: str) -> str:
    text = edit_entry(text, package, "approved", "true")
    for channel, value in channels.items():
        text = edit_entry(text, package, channel, value)
    return text


_PARSED: dict[tuple[str, str, frozenset[str]], d.Policy] = {}


def policy(text: str, source: str = "deployment.yaml", workspace: d.Workspace = WORKSPACE) -> d.Policy:
    """`parse_policy`, memoized because the pure-Python YAML parse of the
    real policy dominates the suite's time. The workspace enters a policy
    only through `Workspace.knows`, so the key holds the names it knows.
    Only successful parses are kept: every invalid case still parses and
    raises."""
    key = (text, source, frozenset(workspace.packages) | workspace.excluded)
    if key not in _PARSED:
        _PARSED[key] = d.parse_policy(text.encode("utf-8"), workspace, source=source)
    return _PARSED[key]


def release(tag: str, *, draft: bool = False, prerelease: bool = False) -> d.ReleaseState:
    return d.ReleaseState(tag, 42, draft, prerelease, f"{d.CANONICAL_URL}/releases/tag/{tag}")


def facts(tag: str = "biscuit-hash-cli-v0.1.0", **overrides) -> d.ReleaseFacts:
    values = dict(
        mode="release",
        repository=d.CANONICAL_REPOSITORY,
        tag=tag,
        release=release(tag),
        tag_commit=TAG_SHA,
        checkout_commit=TAG_SHA,
        publication_proof=r2(tag),
    )
    values.update(overrides)
    return d.ReleaseFacts(**values)


def policies(tagged: str, current: str | None = None) -> d.Policies:
    return d.Policies(current=policy(current if current is not None else tagged, "current"), tagged=policy(tagged, "tagged"))


def with_package(name: str, **changes) -> d.Workspace:
    packages = dict(WORKSPACE.packages)
    packages[name] = d.Package(**{**packages[name].__dict__, **changes})
    return d.Workspace(packages, WORKSPACE.excluded)


class YamlLoaderTests(unittest.TestCase):
    """Document shapes, decided once by `load_yaml` for every YAML input."""

    def load(self, text: str) -> d.Document:
        return d.load_yaml(text.encode("utf-8"), source="doc.yaml")

    def assertLocated(self, text: str, message: str, line: int | None = None) -> None:
        with self.assertRaises(d.DistributionError) as caught:
            self.load(text)
        self.assertIn(message, str(caught.exception))
        if line is not None:
            self.assertIn(f"doc.yaml:{line}:", str(caught.exception))

    def test_comments_and_flow_mappings_load(self) -> None:
        document = self.load("# c\npackages:\n    a: { crate: a, approved: false }  # trailing\n")
        self.assertEqual(document.value, {"packages": {"a": {"crate": "a", "approved": False}}})
        self.assertIn("doc.yaml:3:", document.where(["packages", "a", "approved"]))

    def test_duplicate_keys_are_refused_at_every_depth(self) -> None:
        self.assertLocated("a: 1\na: 2\n", "duplicate key", line=2)
        self.assertLocated("packages:\n  x: {}\n  x: {}\n", "packages.x: duplicate key", line=3)
        self.assertLocated("packages:\n  x: { brew: false, brew: true }\n", "packages.x.brew: duplicate key", line=2)

    def test_empty_value_and_null_are_null_not_absent(self) -> None:
        self.assertEqual(self.load("k:\n").value, {"k": None})
        self.assertEqual(self.load("k: null\n").value, {"k": None})
        self.assertEqual(self.load("k: ~\n").value, {"k": None})

    def test_only_lowercase_true_and_false_are_booleans(self) -> None:
        document = self.load("a: true\nb: false\nc: on\nd: yes\ne: True\nf: 'false'\n")
        self.assertEqual(document.value, {"a": True, "b": False, "c": "on", "d": "yes", "e": "True", "f": "false"})

    def test_a_second_document_is_refused(self) -> None:
        self.assertLocated("a: 1\n---\nb: 2\n", "invalid YAML")

    def test_trailing_invalid_content_is_refused(self) -> None:
        self.assertLocated("a: 1\n]garbage\n", "invalid YAML")

    def test_unsupported_tags_are_refused(self) -> None:
        self.assertLocated("a: !!binary aGk=\n", "unsupported tag")
        self.assertLocated("a: !custom x\n", "unsupported tag")
        self.assertLocated("a: !!set {x}\n", "unsupported tag")

    def test_merge_keys_are_refused(self) -> None:
        self.assertLocated("base: &b {x: 1}\nother:\n  <<: *b\n", "merge keys", line=3)

    def test_non_string_keys_are_refused(self) -> None:
        self.assertLocated("1: a\n", "keys must be strings")
        self.assertLocated("true: a\n", "keys must be strings")
        self.assertLocated("? [a]\n: b\n", "keys must be strings")

    def test_root_must_be_one_mapping(self) -> None:
        self.assertLocated("", "empty document")
        self.assertLocated("- a\n", "root must be a mapping")
        self.assertLocated("just text\n", "root must be a mapping")

    def test_aliases_resolve_and_recursion_is_refused(self) -> None:
        self.assertEqual(self.load("a: &x [1]\nb: *x\n").value, {"a": [1], "b": [1]})
        self.assertLocated("a: &x [*x]\n", "recursive alias")


class JsonAndTomlLoaderTests(unittest.TestCase):
    def test_json_shapes(self) -> None:
        self.assertEqual(d.load_json('{"name": "ünï"}', source="j"), {"name": "ünï"})
        self.assertIsNone(d.load_json("null", source="j"))
        for bad, message in (('{"a": 1, "a": 2}', "duplicate"), ('{"a": 1} x', "Extra data"),
                             ('{"a": NaN}', "NaN"), ('{"a": Infinity}', "Infinity"), ("{", "invalid JSON")):
            with self.subTest(bad=bad), self.assertRaisesRegex(d.DistributionError, message):
                d.load_json(bad, source="j")

    def test_toml_shapes(self) -> None:
        self.assertEqual(d.load_toml("", source="t"), {})
        self.assertEqual(d.load_toml("[a]\nb = 1\n", source="t"), {"a": {"b": 1}})
        for bad in ("a = 1\na = 2\n", "[a]\n[a]\n", "a = 1 x\n", "a = \n"):
            with self.subTest(bad=bad), self.assertRaisesRegex(d.DistributionError, "invalid TOML"):
                d.load_toml(bad, source="t")


class PolicyTests(unittest.TestCase):
    """`docs/deployment.yaml` field shapes; every invalid shape is a located
    error. Exceptions: absent `approved` and channels are false, and a null
    `crate` marks an unapproved, all-disabled entry."""

    def assertInvalid(self, text: str, message: str) -> d.DistributionError:
        with self.assertRaises(d.DistributionError) as caught:
            policy(text)
        self.assertIn(message, str(caught.exception))
        self.assertRegex(str(caught.exception), r"^deployment\.yaml:\d+:\d+: ")
        return caught.exception

    def test_the_real_policy_approves_only_the_assets_only_tools(self) -> None:
        loaded = d.load_policy(POLICY_PATH, WORKSPACE)
        self.assertGreater(len(loaded.entries), 60)
        self.assertEqual([name for name, entry in loaded.entries.items() if entry.approved],
                         ["ci-planner-cli", "evidence-client-cli"])
        self.assertEqual([name for name, entry in loaded.entries.items() if entry.channels], [])
        for package in d.ROSTER:
            self.assertIn(package, loaded.entries)
        self.assertEqual(loaded.raw, POLICY_PATH.read_bytes())

    def test_excluded_repository_packages_are_known_but_not_members(self) -> None:
        self.assertEqual(EXCLUDED, {"schematic-schema", "zed-dmls"})
        self.assertNotIn("zed-dmls", WORKSPACE.packages)
        policy(POLICY_TEXT)  # both have entries in the real policy

    def test_packages_shapes(self) -> None:
        self.assertInvalid("$schema: {}\n", "packages: is required")
        self.assertInvalid("packages:\n", "packages: must not be null")
        self.assertInvalid("packages: [a]\n", "packages: must be a mapping")
        self.assertEqual(policy("packages: {}\n").entries, {})

    def test_unknown_top_level_key_is_refused(self) -> None:
        self.assertInvalid(POLICY_TEXT + "extra: 1\n", "extra: unknown top-level key")

    def test_schema_and_types_are_optional_descriptions(self) -> None:
        # Their content is never interpreted: a description that reads like a
        # schema, or none at all, changes nothing.
        self.assertEqual(policy("$schema: 1\ntypes: [x]\npackages: {}\n").entries, {})
        self.assertEqual(policy("packages: {}\n").entries, {})

    def test_unknown_package_is_refused(self) -> None:
        self.assertInvalid(POLICY_TEXT.replace("    tabby:\n", "    tabbby:\n"), "packages.tabbby: is not a package")

    def test_entry_must_be_a_mapping(self) -> None:
        self.assertInvalid("packages:\n    tabby: true\n", "packages.tabby: must be a mapping")
        self.assertInvalid("packages:\n    tabby:\n", "packages.tabby: must not be null")

    def test_unknown_entry_field_is_refused(self) -> None:
        self.assertInvalid(edit_entry(POLICY_TEXT, "tabby", "snap", "false,\n            flatpak: false"), "packages.tabby.flatpak: unknown field")

    def test_crate_shapes(self) -> None:
        self.assertInvalid(edit_entry(POLICY_TEXT, "biscuit-hash-cli", "crate", None), "crate: is required")
        self.assertInvalid(edit_entry(POLICY_TEXT, "biscuit-hash-cli", "crate", "bh"), "must equal the package name")
        self.assertInvalid(edit_entry(POLICY_TEXT, "biscuit-hash-cli", "crate", "1"), "must be a string, found integer")
        self.assertInvalid(edit_entry(POLICY_TEXT, "biscuit-hash-cli", "crate", '""'), "must not be empty")
        nulled = edit_entry(POLICY_TEXT, "biscuit-hash-cli", "crate", "null")
        self.assertIsNone(policy(nulled).entries["biscuit-hash-cli"].crate)
        self.assertInvalid(approve(nulled, "biscuit-hash-cli"), "crate: is null, which only an unapproved entry may be")

    def test_approved_shapes(self) -> None:
        absent = edit_entry(POLICY_TEXT, "biscuit-hash-cli", "approved", None)
        self.assertFalse(policy(absent).entries["biscuit-hash-cli"].approved)
        self.assertTrue(policy(approve(POLICY_TEXT, "biscuit-hash-cli")).entries["biscuit-hash-cli"].approved)
        self.assertInvalid(edit_entry(POLICY_TEXT, "biscuit-hash-cli", "approved", "null"), "approved: must not be null")
        self.assertInvalid(edit_entry(POLICY_TEXT, "biscuit-hash-cli", "approved", ""), "approved: must not be null")
        self.assertInvalid(edit_entry(POLICY_TEXT, "biscuit-hash-cli", "approved", "'true'"), "must be true or false, found string")
        self.assertInvalid(edit_entry(POLICY_TEXT, "biscuit-hash-cli", "approved", "on"), "must be true or false, found string 'on'")
        self.assertInvalid(edit_entry(POLICY_TEXT, "biscuit-hash-cli", "approved", "1"), "found integer")
        self.assertInvalid(edit_entry(POLICY_TEXT, "biscuit-hash-cli", "approved", "[]"), "found list")

    def test_channel_shapes(self) -> None:
        approved = approve(POLICY_TEXT, "biscuit-hash-cli")
        entry = lambda text: policy(text).entries["biscuit-hash-cli"]  # noqa: E731
        self.assertEqual(entry(edit_entry(approved, "biscuit-hash-cli", "brew", None)).channels, {})
        self.assertEqual(entry(edit_entry(approved, "biscuit-hash-cli", "brew", "true")).channels, {"brew": "biscuit-hash-cli"})
        self.assertEqual(entry(edit_entry(approved, "biscuit-hash-cli", "brew", "bh")).channels, {"brew": "bh"})
        # A quoted "false" is a name, never a disabled channel.
        self.assertEqual(entry(edit_entry(approved, "biscuit-hash-cli", "brew", "'false'")).channels, {"brew": "false"})
        for value, message in (("null", "found null"), ("", "found null"), ("3", "found integer"),
                               ("[bh]", "found list"), ("'Bad Name'", "must match"), ('""', "must match")):
            with self.subTest(value=value):
                self.assertInvalid(edit_entry(approved, "biscuit-hash-cli", "brew", value), message)

    def test_every_channel_is_wired_to_the_shared_validator(self) -> None:
        approved = approve(POLICY_TEXT, "biscuit-hash-cli")
        for channel in d.CHANNELS:
            with self.subTest(channel=channel):
                self.assertEqual(policy(edit_entry(approved, "biscuit-hash-cli", channel, "true")).entries["biscuit-hash-cli"].channels, {channel: "biscuit-hash-cli"})
                self.assertInvalid(edit_entry(approved, "biscuit-hash-cli", channel, "7"), f"{channel}: must be true, false, or a name")

    def test_channel_on_an_unapproved_entry_is_refused(self) -> None:
        self.assertInvalid(edit_entry(POLICY_TEXT, "biscuit-hash-cli", "brew", "bh"), "brew: is enabled on an entry that is not approved")
        self.assertInvalid(edit_entry(POLICY_TEXT, "biscuit-hash-cli", "brew", "'false'"), "not approved")

    def test_channel_true_on_a_null_crate_is_refused(self) -> None:
        text = edit_entry(edit_entry(POLICY_TEXT, "tabby", "approved", "true"), "tabby", "brew", "true")
        self.assertInvalid(text, "crate is null")

    def test_duplicate_resolved_channel_names_are_refused(self) -> None:
        text = approve(approve(POLICY_TEXT, "biscuit-hash-cli", brew="bh"), "biscuit-file-cli", brew="bh")
        error = self.assertInvalid(text, "resolves to 'bh', already used by 'biscuit-file-cli'")
        self.assertIn("packages.biscuit-hash-cli.brew", str(error))
        # The same name in different channels is not a collision.
        policy(approve(approve(POLICY_TEXT, "biscuit-hash-cli", brew="bh"), "biscuit-file-cli", aur="bh"))


class DistBaseTests(unittest.TestCase):
    def test_the_checked_in_dist_configuration_is_the_reviewed_one(self) -> None:
        d.check_dist_base((REPO / "dist-workspace.toml").read_text(encoding="utf-8"))

    def test_a_changed_or_extra_setting_is_refused(self) -> None:
        text = (REPO / "dist-workspace.toml").read_text(encoding="utf-8")
        for edited, message in (
            (text.replace("precise-builds = true", "precise-builds = false"), "dist.precise-builds"),
            (text.replace('cargo-dist-version = "0.34.0"', 'cargo-dist-version = "0.33.1"'), "cargo-dist-version"),
            (text.replace("dist = false", 'dist = "false"'), "dist.dist"),
            (text.replace("[dist]\n", '[dist]\npublish-jobs = ["homebrew"]\n'), "dist.publish-jobs: is not a reviewed setting"),
            (text.replace('x86_64-unknown-linux-gnu = "2.35"', 'x86_64-unknown-linux-gnu = "2.34"'), "dist.min-glibc-version"),
            (text.replace('aarch64-unknown-linux-gnu = "2.35"\n', ""), "dist.min-glibc-version"),
            (text.replace('    "x86_64-unknown-linux-gnu",\n', ""), "dist.targets"),
        ):
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                d.check_dist_base(edited)


class WorkspaceTests(unittest.TestCase):
    def test_every_roster_package_ships_exactly_its_command(self) -> None:
        for package, command in d.ROSTER.items():
            with self.subTest(package=package):
                found = WORKSPACE.packages[package]
                ungated = [binary.name for binary in found.binaries if not binary.required_features]
                self.assertEqual(ungated, [command])
                self.assertEqual(found.repository, d.CANONICAL_URL)
                self.assertTrue(found.description and found.homepage)
                self.assertNotIn("dist", found.metadata or {})

    def test_worktree_helper_is_feature_gated(self) -> None:
        binaries = {binary.name: binary.required_features for binary in WORKSPACE.packages["git-wt-cli"].binaries}
        self.assertEqual(binaries, {"wt": (), "render_dirty_tree": ("terminal-tests",)})

    def test_metadata_shapes(self) -> None:
        document = json.loads(METADATA)
        package = next(p for p in document["packages"] if p["name"] == "biscuit-hash-cli")
        for key, value, message in (("repository", 3, "must be a string"), ("version", "1.2", "complete SemVer"),
                                    ("targets", [], "must not be empty"), ("metadata", [], "must be a mapping")):
            with self.subTest(key=key):
                edited = json.loads(METADATA)
                next(p for p in edited["packages"] if p["name"] == "biscuit-hash-cli")[key] = value
                with self.assertRaisesRegex(d.DistributionError, message):
                    d.load_workspace(json.dumps(edited), source="m")
        edited = json.loads(METADATA)
        del next(p for p in edited["packages"] if p["name"] == "biscuit-hash-cli")["repository"]
        with self.assertRaisesRegex(d.DistributionError, "repository: is required"):
            d.load_workspace(json.dumps(edited), source="m")
        self.assertIn("bh", [b.name for b in d.load_workspace(json.dumps(document), source="m").packages[package["name"]].binaries])


class SelectReleaseTests(unittest.TestCase):
    APPROVED = approve(POLICY_TEXT, "biscuit-hash-cli")

    def select(self, event: d.ReleaseFacts | None = None, tagged: str | None = None, current: str | None = None,
               workspace: d.Workspace = WORKSPACE) -> d.Preflight:
        tagged = self.APPROVED if tagged is None else tagged
        return d.select_release(event or facts(), d.Policies(policy(current if current is not None else tagged, "current", workspace), policy(tagged, "tagged", workspace)), workspace)

    def assertRefused(self, message: str, **kwargs) -> None:
        with self.assertRaises(d.DistributionError) as caught:
            self.select(**kwargs)
        self.assertIn(message, str(caught.exception))

    def test_a_one_entry_approval_selects_exactly_one_command(self) -> None:
        result = self.select()
        self.assertEqual(result.status, d.SELECTED)
        record = result.as_json()
        self.assertEqual(
            {k: record[k] for k in ("package", "command", "manifest_path", "version", "tag", "commit", "channels", "targets", "prerelease", "formula_update")},
            {"package": "biscuit-hash-cli", "command": "bh", "manifest_path": "biscuit-hash/cli/Cargo.toml",
             "version": "0.1.0", "tag": "biscuit-hash-cli-v0.1.0", "commit": TAG_SHA, "channels": {},
             "targets": list(d.TARGETS), "prerelease": False, "formula_update": False},
        )
        self.assertEqual(record["build_matrix"], [{"target": target} for target in d.TARGETS])
        self.assertEqual(record["publication_proof"], {"kind": "r2-authorization", "tag": "biscuit-hash-cli-v0.1.0",
                                                       "head": TAG_SHA, "manifest": {"sha256": MANIFEST_SHA, "bytes": 900},
                                                       "release_id": 42})
        self.assertEqual(record["tools"], {"dist": "0.34.0", "binstall": "1.26.2"})

    def test_every_roster_package_passes_its_manifest_checks_when_approved(self) -> None:
        for package, command in d.ROSTER.items():
            with self.subTest(package=package):
                version = WORKSPACE.packages[package].version
                result = self.select(facts(f"{package}-v{version}"), tagged=approve(POLICY_TEXT, package))
                self.assertEqual((result.status, result.record["command"]), (d.SELECTED, command))

    def test_the_real_policy_ignores_every_release(self) -> None:
        result = self.select(tagged=POLICY_TEXT)
        self.assertEqual(result.status, d.IGNORED)
        self.assertIn("not approved", result.reason)
        self.assertEqual(result.as_json()["build_matrix"], [])

    def test_library_integration_and_foreign_tags_are_ignored(self) -> None:
        for tag, reason in (("biscuit-hash-v0.1.0", "does not ship a binary"),
                            ("arcam-amp-integration-v0.1.0", "does not ship a binary"),
                            ("nothing-here-v1.0.0", "names no workspace package"),
                            ("v1.0.0", "names no workspace package")):
            with self.subTest(tag=tag):
                result = self.select(facts(tag, release=release(tag)))
                self.assertEqual((result.status, result.as_json()["build_matrix"]), (d.IGNORED, []))
                self.assertIn(reason, result.reason)

    def test_a_malformed_roster_tag_is_an_error(self) -> None:
        for tag in ("biscuit-hash-cli-v0.1", "biscuit-hash-cli-v", "biscuit-hash-cli-v01.0.0", "biscuit-hash-cli-vlatest"):
            with self.subTest(tag=tag):
                self.assertRefused("complete SemVer", event=facts(tag, release=release(tag)))

    def test_a_foreign_repository_is_ignored(self) -> None:
        self.assertEqual(self.select(facts(repository="someone/fork")).status, d.IGNORED)

    def test_current_approval_cannot_authorize_an_unapproved_tag(self) -> None:
        result = self.select(tagged=POLICY_TEXT, current=self.APPROVED)
        self.assertEqual(result.status, d.IGNORED)

    def test_revoked_approval_is_an_error(self) -> None:
        self.assertRefused("approval was revoked", tagged=self.APPROVED, current=POLICY_TEXT)

    def test_channels_must_be_enabled_in_both_policies(self) -> None:
        tagged = approve(POLICY_TEXT, "biscuit-hash-cli", brew="bh")
        record = self.select(tagged=tagged, current=self.APPROVED).record
        self.assertEqual((record["channels"], record["revoked_channels"]), ({}, ["brew"]))
        record = self.select(tagged=self.APPROVED, current=tagged).record
        self.assertEqual((record["channels"], record["revoked_channels"]), ({}, []))
        self.assertRefused("tagged policy names 'bh'", tagged=tagged, current=approve(POLICY_TEXT, "biscuit-hash-cli", brew="bhx"))

    def test_brew_is_selected_and_skips_the_formula_for_a_prerelease(self) -> None:
        tagged = approve(POLICY_TEXT, "biscuit-hash-cli", brew="bh")
        self.assertEqual(self.select(tagged=tagged).record["formula_update"], True)
        flagged = facts(release=release("biscuit-hash-cli-v0.1.0", prerelease=True))
        record = self.select(flagged, tagged=tagged).record
        self.assertEqual((record["prerelease"], record["formula_update"], record["channels"]), (True, False, {"brew": "bh"}))

    def test_a_semver_prerelease_tag_is_distributed_under_its_exact_version(self) -> None:
        workspace = with_package("biscuit-hash-cli", version="0.2.0-rc.1")
        tag = "biscuit-hash-cli-v0.2.0-rc.1"
        record = self.select(facts(tag, release=release(tag)), tagged=approve(POLICY_TEXT, "biscuit-hash-cli", brew="bh"), workspace=workspace).record
        self.assertEqual((record["version"], record["prerelease"], record["formula_update"]), ("0.2.0-rc.1", True, False))

    def test_unsupported_channels_are_refused_not_reported(self) -> None:
        for channel in ("install", "apt"):
            with self.subTest(channel=channel):
                self.assertRefused(f"{channel}: is enabled, but this workflow publishes only", tagged=approve(POLICY_TEXT, "biscuit-hash-cli", **{channel: "true"}))

    def test_binstall_channel_requires_the_package_name(self) -> None:
        self.assertRefused("installs by package name", tagged=approve(POLICY_TEXT, "biscuit-hash-cli", binstall="bh"))

    def test_binstall_channel_and_manifest_must_agree(self) -> None:
        self.assertRefused("disabled-strategies: must be ['quick-install', 'compile'] while the binstall channel is enabled",
                           tagged=approve(POLICY_TEXT, "biscuit-hash-cli", binstall="true"))
        metadata = {"binstall": {**d.BINSTALL_URLS, "disabled-strategies": list(d.BINSTALL_ENABLED_STRATEGIES)}}
        enabled = with_package("biscuit-hash-cli", metadata=metadata)
        self.assertEqual(self.select(tagged=approve(POLICY_TEXT, "biscuit-hash-cli", binstall="true"), workspace=enabled).record["channels"], {"binstall": "biscuit-hash-cli"})
        self.assertRaisesRegex(d.DistributionError, "while the binstall channel is disabled", self.select, workspace=enabled)
        for key in d.BINSTALL_URLS:
            with self.subTest(key=key):
                broken = with_package("biscuit-hash-cli", metadata={"binstall": {**metadata["binstall"], key: "x"}})
                self.assertRaisesRegex(d.DistributionError, f"binstall.{key}: must be", self.select, workspace=broken)
        self.assertRaisesRegex(d.DistributionError, "binstall: is required", self.select, workspace=with_package("biscuit-hash-cli", metadata=None))

    def test_a_checked_in_dist_opt_in_anywhere_is_refused(self) -> None:
        workspace = with_package("tabby" if "tabby" in WORKSPACE.packages else "biscuit-file-cli", metadata={"dist": {"dist": True}})
        self.assertRaisesRegex(d.DistributionError, "package.metadata.dist: is checked in", self.select, workspace=workspace)

    def test_manifest_checks(self) -> None:
        cases = (
            (dict(repository="https://github.com/yankeeinlondon/dockhand"), "package.repository: must be"),
            (dict(repository=None), "package.repository: must be"),
            (dict(description=None), "package.description: is required"),
            (dict(homepage=None), "package.homepage: is required"),
            (dict(binaries=(d.Binary("other", ()),)), "declares no 'bh' binary"),
            (dict(binaries=(d.Binary("bh", ("extra",)),)), "must not require features"),
            (dict(binaries=(d.Binary("bh", ()), d.Binary("helper", ()))), "[[bin]] helper: is built by default"),
            (dict(version="0.1.1"), "package.version: is '0.1.1' at the tagged commit"),
        )
        for change, message in cases:
            with self.subTest(change=change):
                with self.assertRaises(d.DistributionError) as caught:
                    self.select(workspace=with_package("biscuit-hash-cli", **change))
                self.assertIn(message, str(caught.exception))
        gated = (d.Binary("bh", ()), d.Binary("helper", ("test-fixtures",)))
        self.assertEqual(self.select(workspace=with_package("biscuit-hash-cli", binaries=gated)).status, d.SELECTED)

    def test_release_and_revision_checks(self) -> None:
        cases = (
            (dict(release=None), "no GitHub Release exists"),
            (dict(release=release("biscuit-hash-cli-v0.1.0", draft=True)), "is a draft"),
            (dict(release=release("other-v1.0.0")), "the Release names tag"),
            (dict(tag_commit=None), "does not exist"),
            (dict(checkout_commit="3" * 40), "but the checkout is"),
            (dict(publication_proof=None), "no evidence-client authorization records a published Release"),
            (dict(publication_proof=r2(head="4" * 40)), "but the evidence client authorized"),
            (dict(publication_proof=r2("biscuit-hash-cli-v0.0.9")), "but the evidence client authorized"),
            (dict(publication_proof=r2(release_id=43)), "but the evidence client recorded Release 43"),
            # A new direct release cannot rest on a legacy proposal, however valid.
            (dict(publication_proof=d.ProposalProof(17, TAG_SHA, MERGE_SHA)), "a newly published Release needs an evidence-client authorization"),
            (dict(mode="recovery", publication_proof=d.ProposalProof(17, "4" * 40, MERGE_SHA)), "release proposal #17 ended at"),
            (dict(mode="recovery", publication_proof=None), "and no merged release proposal ended there"),
        )
        for change, message in cases:
            with self.subTest(change=change):
                self.assertRefused(message, event=facts(**change))

    def test_missing_release_app_is_pending_setup(self) -> None:
        result = self.select(facts(publication_proof=d.PendingSetup("RELEASE_APP_BOT_LOGIN", "configure it")))
        self.assertEqual((result.status, result.as_json()["build_matrix"]), (d.PENDING_SETUP, []))
        self.assertIn("RELEASE_APP_BOT_LOGIN", result.reason)

    def test_manual_recovery_runs_the_same_checks(self) -> None:
        self.assertEqual(self.select(facts(mode="recovery")).record["mode"], "recovery")
        legacy = self.select(facts(mode="recovery", publication_proof=d.ProposalProof(17, TAG_SHA, MERGE_SHA)))
        self.assertEqual(legacy.record["publication_proof"],
                         {"kind": "legacy-proposal", "number": 17, "head_sha": TAG_SHA, "merge_sha": MERGE_SHA})
        self.assertRefused("is a draft", event=facts(mode="recovery", release=release("biscuit-hash-cli-v0.1.0", draft=True)))
        self.assertRefused("unknown mode", event=facts(mode="schedule"))


class FakeForge(d.Forge):
    def __init__(self, releases=None, tags=None, proposals=None, publications=None) -> None:
        self.releases, self.tags, self.proposals = releases or {}, tags or {}, proposals or {}
        self.publications = publications or {}
        self.calls: list[str] = []

    def r2_publication(self, tag):
        self.calls.append(f"r2 {tag}")
        return self.publications.get(tag)

    def release(self, tag):
        self.calls.append(f"release {tag}")
        return self.releases.get(tag)

    def tag_commit(self, tag):
        self.calls.append(f"tag {tag}")
        return self.tags.get(tag)

    def proposal(self, commit):
        self.calls.append(f"proposal {commit}")
        return self.proposals.get(commit)


def release_event(tag: str, *, action: str = "published", repository: str = d.CANONICAL_REPOSITORY) -> dict:
    return {
        "action": action,
        "release": {"id": 42, "tag_name": tag, "draft": False, "prerelease": False,
                    "html_url": f"{d.CANONICAL_URL}/releases/tag/{tag}", "target_commitish": "main"},
        "repository": {"full_name": repository},
    }


class GatherFactsTests(unittest.TestCase):
    TAG = "biscuit-hash-cli-v0.1.0"

    def forge(self) -> FakeForge:
        return FakeForge({self.TAG: release(self.TAG)}, {self.TAG: TAG_SHA}, {TAG_SHA: d.ProposalProof(17, TAG_SHA, MERGE_SHA)},
                         {self.TAG: r2(self.TAG)})

    def gather(self, event_name: str, payload, forge: d.Forge) -> d.ReleaseFacts | d.Preflight:
        return d.gather_facts(event_name, payload, source="event.json", repository=d.CANONICAL_REPOSITORY,
                              forge=forge, checkout_commit=TAG_SHA, tagged=WORKSPACE)

    def test_a_published_release_event_gathers_every_fact(self) -> None:
        gathered = self.gather("release", release_event(self.TAG), self.forge())
        self.assertEqual(gathered, facts())

    def test_manual_recovery_reads_the_release_from_the_forge(self) -> None:
        gathered = self.gather("workflow_dispatch", {"inputs": {"tag": self.TAG}}, self.forge())
        self.assertEqual(gathered, facts(mode="recovery"))

    def test_ignored_events_never_reach_the_forge(self) -> None:
        for name, payload in (("release", release_event(self.TAG, action="created")),
                              ("pull_request", {}),
                              ("release", release_event("biscuit-hash-v0.1.0"))):
            with self.subTest(name=name):
                forge = FakeForge()
                self.assertEqual(self.gather(name, payload, forge).status, d.IGNORED)
                self.assertEqual(forge.calls, [])

    def test_event_shapes_are_located(self) -> None:
        bad = release_event(self.TAG)
        bad["release"]["draft"] = "false"
        with self.assertRaisesRegex(d.DistributionError, r"event.json: release.draft: must be true or false"):
            self.gather("release", bad, self.forge())
        with self.assertRaisesRegex(d.DistributionError, r"inputs.tag: is required"):
            self.gather("workflow_dispatch", {"inputs": {}}, self.forge())
        with self.assertRaisesRegex(d.DistributionError, "repository.full_name"):
            self.gather("release", release_event(self.TAG, repository="other/repo"), self.forge())

    def test_the_api_must_agree_with_the_event(self) -> None:
        forge = self.forge()
        forge.releases[self.TAG] = d.ReleaseState(self.TAG, 99, False, False, "u")
        with self.assertRaisesRegex(d.DistributionError, "not the repository's Release"):
            self.gather("release", release_event(self.TAG), forge)


class StubbedGitHubForge(d.GitHubForge):
    def __init__(self, responses: dict, bot_login: str | None = "release-app[bot]",
                 client: d.EvidenceClientRunner | None = None) -> None:
        super().__init__(repository=d.CANONICAL_REPOSITORY, token=None, bot_login=bot_login, repo=REPO, client=client)
        self.responses = responses

    def _get(self, path: str):
        return self.responses.get(path, (404, None))


def proposal_pull(**changes) -> dict:
    pull = {
        "number": 17, "merged": True, "merge_commit_sha": MERGE_SHA,
        "labels": [{"name": "release"}],
        "base": {"ref": "main", "repo": {"full_name": d.CANONICAL_REPOSITORY}},
        "head": {"ref": "release-plz-2026-11-09", "sha": TAG_SHA, "repo": {"full_name": d.CANONICAL_REPOSITORY}},
        "user": {"login": "release-app[bot]", "type": "Bot"},
    }
    pull.update(changes)
    return pull


class GitHubProposalProofTests(unittest.TestCase):
    """The proof reuses the release path's own proposal identity checks."""

    LIST = f"/repos/{d.CANONICAL_REPOSITORY}/commits/{TAG_SHA}/pulls"
    PULL = f"/repos/{d.CANONICAL_REPOSITORY}/pulls/17"

    def test_the_merged_app_proposal_ending_at_the_tag_is_the_proof(self) -> None:
        forge = StubbedGitHubForge({self.LIST: (200, [{"number": 17}]), self.PULL: (200, proposal_pull())})
        self.assertEqual(forge.proposal(TAG_SHA), d.ProposalProof(17, TAG_SHA, MERGE_SHA))

    def test_no_proposal_or_another_head_is_no_proof(self) -> None:
        self.assertIsNone(StubbedGitHubForge({self.LIST: (200, [])}).proposal(TAG_SHA))
        other_head = proposal_pull(head={"ref": "release-plz-x", "sha": "5" * 40, "repo": {"full_name": d.CANONICAL_REPOSITORY}})
        self.assertIsNone(StubbedGitHubForge({self.LIST: (200, [{"number": 17}]), self.PULL: (200, other_head)}).proposal(TAG_SHA))

    def test_a_proposal_from_another_author_is_refused(self) -> None:
        forged = proposal_pull(user={"login": "someone", "type": "Bot"})
        forge = StubbedGitHubForge({self.LIST: (200, [{"number": 17}]), self.PULL: (200, forged)})
        with self.assertRaisesRegex(d.DistributionError, "pull request #17: pull_request.user.login"):
            forge.proposal(TAG_SHA)

    def test_api_failures_are_errors_not_absence(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, "unexpected HTTP 500"):
            StubbedGitHubForge({self.LIST: (500, None)}).proposal(TAG_SHA)

    def test_missing_release_app_identity_is_pending_setup(self) -> None:
        pending = StubbedGitHubForge({}, bot_login=None).proposal(TAG_SHA)
        self.assertIsInstance(pending, d.PendingSetup)
        self.assertEqual(pending.setting, "RELEASE_APP_BOT_LOGIN")

    def test_release_lookup_distinguishes_absence_from_failure(self) -> None:
        path = f"/repos/{d.CANONICAL_REPOSITORY}/releases/tags/biscuit-hash-cli-v0.1.0"
        self.assertIsNone(StubbedGitHubForge({}).release("biscuit-hash-cli-v0.1.0"))
        with self.assertRaisesRegex(d.DistributionError, "unexpected HTTP 502"):
            StubbedGitHubForge({path: (502, None)}).release("biscuit-hash-cli-v0.1.0")
        body = release_event("biscuit-hash-cli-v0.1.0")["release"]
        self.assertEqual(StubbedGitHubForge({path: (200, body)}).release("biscuit-hash-cli-v0.1.0"), release("biscuit-hash-cli-v0.1.0"))


class SelectionAndConfigTests(unittest.TestCase):
    def selected(self, **channels: str) -> dict:
        tagged = approve(POLICY_TEXT, "darkmatter-cli", **channels)
        result = d.select_release(facts("darkmatter-cli-v0.1.0"), policies(tagged), WORKSPACE)
        return result.as_json()

    def test_config_names_only_the_selected_package_and_command(self) -> None:
        selection = d.Selection.from_json(self.selected(brew="md"), source="s")
        config = d.render_dist_config(selection)
        self.assertEqual(config.manifest_path, "darkmatter/cli/Cargo.toml")
        overlay = d.load_toml(config.overlay, source="overlay")
        self.assertEqual(overlay, {"package": {"metadata": {"dist": {
            "dist": True, "formula": "md", "tap": d.HOMEBREW_TAP, "installers": ["shell", "homebrew"],
            "include": [".distribution/SOURCE.txt", ".distribution/THIRD-PARTY-NOTICES.md"],
            "binaries": {"*": ["md"]}}}}})
        # dist's installer reads the glibc floor from the workspace only, so a
        # package-level copy would be a silent no-op.
        self.assertNotIn("glibc", config.overlay)
        self.assertNotIn("darkmatter-argv-recorder", config.overlay)
        plain = d.load_toml(d.render_dist_config(d.Selection.from_json(self.selected(), source="s")).overlay, source="o")
        self.assertEqual(plain["package"]["metadata"]["dist"]["installers"], ["shell"])

    def test_only_a_selected_record_can_be_configured(self) -> None:
        record = self.selected()
        for change, message in ((dict(status="ignored"), "only a selected preflight result"),
                                (dict(command="darkmatter-argv-recorder"), "shipping command"),
                                (dict(package="biscuit-hash-cli"), "shipping command"),
                                (dict(targets=["x86_64-pc-windows-msvc"]), "targets: must be"),
                                (dict(channels={"apt": "md"}), "not a supported channel"),
                                (dict(commit="abc"), "40-digit")):
            with self.subTest(change=change), self.assertRaisesRegex(d.DistributionError, message):
                d.Selection.from_json({**record, **change}, source="s")
        with self.assertRaises(TypeError):
            d.render_dist_config(record)  # type: ignore[arg-type]


# Real `dist plan --output-format=json` output from pinned dist 0.34.0, run in a
# staged copy with the generated opt-in (bh plain; md with the brew channel).
PLAN_BH = REPO / "scripts/ci/fixtures/distribution/dist-plan-biscuit-hash-cli.json"
PLAN_MD_BREW = REPO / "scripts/ci/fixtures/distribution/dist-plan-darkmatter-cli-brew.json"
# A package whose directory holds a release-plz changelog, which dist adds.
PLAN_SNIFF_BREW = REPO / "scripts/ci/fixtures/distribution/dist-plan-sniff-detection-cli-brew.json"


def selection_for(package: str, **channels: str) -> d.Selection:
    tag = f"{package}-v{WORKSPACE.packages[package].version}"
    result = d.select_release(facts(tag), policies(approve(POLICY_TEXT, package, **channels)), WORKSPACE)
    return d.Selection.from_json(result.as_json(), source="s")


def edited(plan: dict, edit) -> dict:
    copy = json.loads(json.dumps(plan))
    edit(copy)
    return copy


class ValidatePlanTests(unittest.TestCase):
    """Each case is the real plan with one edit; the unedited plan is the control."""

    def setUp(self) -> None:
        self.bh = d.load_json(PLAN_BH.read_bytes(), source=PLAN_BH.name)
        self.md = d.load_json(PLAN_MD_BREW.read_bytes(), source=PLAN_MD_BREW.name)
        self.bh_selection = selection_for("biscuit-hash-cli")
        self.md_selection = selection_for("darkmatter-cli", brew="true")

    def test_the_real_plans_are_valid_controls(self) -> None:
        d.validate_plan(self.bh_selection, self.bh)
        d.validate_plan(self.md_selection, self.md)

    def test_the_real_plans_ship_one_command_with_notices(self) -> None:
        # Rule 6: `binaries` replaces the packageables, so darkmatter-cli's
        # gated helper binaries appear nowhere in the real plan.
        for plan, command in ((self.bh, "bh"), (self.md, "md")):
            for name, artifact in plan["artifacts"].items():
                if artifact["kind"] == "executable-zip":
                    self.assertEqual(sorted(a["name"] for a in artifact["assets"]),
                                     sorted(["LICENSE", "README.md", "SOURCE.txt", "THIRD-PARTY-NOTICES.md", command]), name)
        self.assertNotIn("recorder", json.dumps(self.md))

    def test_a_package_changelog_is_the_only_extra_document_accepted(self) -> None:
        sniff = d.load_json(PLAN_SNIFF_BREW.read_bytes(), source=PLAN_SNIFF_BREW.name)
        selection = selection_for("sniff-detection-cli", brew="sniff")
        d.validate_plan(selection, sniff)
        archive = "sniff-detection-cli-x86_64-unknown-linux-gnu.tar.xz"
        self.assertIn({"kind": "changelog", "name": "CHANGELOG.md"},
                      [{k: a[k] for k in ("kind", "name")} for a in sniff["artifacts"][archive]["assets"]])

        def rename(name: str, kind: str = "changelog"):
            def edit(plan: dict) -> None:
                for asset in plan["artifacts"][archive]["assets"]:
                    if asset["kind"] == "changelog":
                        asset.update(kind=kind, name=name, path=name)
            return edit

        for edit, message in ((rename("CHANGES.md"), "unexpected changelog asset 'CHANGES.md'"),
                              (rename("CHANGELOG.md", kind="unknown"), "unexpected unknown asset 'CHANGELOG.md'")):
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                d.validate_plan(selection, edited(sniff, edit))

    def test_channel_correspondence(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, r"unexpected \['darkmatter-cli\.rb'\]"):
            d.validate_plan(selection_for("darkmatter-cli"), self.md)
        with self.assertRaisesRegex(d.DistributionError, r"missing \['biscuit-hash-cli\.rb'\]"):
            d.validate_plan(selection_for("biscuit-hash-cli", brew="true"), self.bh)

    def test_one_edit_each_is_refused(self) -> None:
        archive = "biscuit-hash-cli-x86_64-unknown-linux-gnu.tar.xz"
        installer = "biscuit-hash-cli-installer.sh"
        github = lambda p: p["releases"][0]["hosting"]["github"]  # noqa: E731
        assets = lambda p: p["artifacts"][archive]["assets"]  # noqa: E731
        cases = (
            (lambda p: p.update(dist_version="0.33.1"), "dist_version: must be '0.34.0'"),
            (lambda p: p.update(announcement_tag="v0.1.0"), "announcement_tag: must be"),
            (lambda p: p.update(announcement_is_prerelease=True), "announcement_is_prerelease: must be false"),
            (lambda p: p.pop("announcement_is_prerelease"), "announcement_is_prerelease: is required"),
            (lambda p: p.update(announcement_is_prerelease="false"), "announcement_is_prerelease: must be true or false"),
            (lambda p: p["releases"].append(dict(p["releases"][0], app_name="darkmatter-cli")), "exactly one package, found 2"),
            (lambda p: p.update(releases=[]), "releases: must not be empty"),
            (lambda p: p.update(releases={}), "releases: must be a list"),
            (lambda p: p["releases"][0].update(app_name="darkmatter-cli"), "app_name: must be"),
            (lambda p: p["releases"][0].update(app_version="0.1.1"), "app_version: must be"),
            (lambda p: p["releases"][0].update(app_version=None), "app_version: must not be null"),
            (lambda p: github(p).update(artifact_base_url="https://example.com"), "artifact_base_url: must be"),
            (lambda p: github(p).update(artifact_download_path="/yankeeinlondon/rusty-biscuit/releases/latest/download"), "artifact_download_path: must be"),
            (lambda p: github(p).update(owner="someone"), "owner: must be"),
            (lambda p: p["releases"][0]["hosting"].update(axodotdev={}), "must host on GitHub only"),
            (lambda p: p["releases"][0]["artifacts"].append("biscuit-hash-cli-installer.ps1"), "unexpected ['biscuit-hash-cli-installer.ps1']"),
            (lambda p: p["releases"][0]["artifacts"].remove(archive), f"missing ['{archive}']"),
            (lambda p: p["releases"][0]["artifacts"].append(archive), "listed more than once: ['biscuit-hash-cli-x86_64-unknown-linux-gnu.tar.xz']"),
            (lambda p: p["artifacts"].pop(archive), f"names '{archive}', which artifacts does not define"),
            (lambda p: p["artifacts"][archive].update(kind="executable-msi"), "kind: must be 'executable-zip'"),
            (lambda p: p["artifacts"][archive].update(target_triples=["x86_64-unknown-linux-musl"]), "target_triples: must be"),
            (lambda p: p["artifacts"][archive].update(target_triples=["x86_64-unknown-linux-gnu", 7]), "target_triples[1]: must be a string"),
            (lambda p: p["artifacts"][archive].pop("checksum"), "checksum: is required"),
            (lambda p: assets(p).append({"name": "darkmatter-argv-recorder", "path": "darkmatter-argv-recorder", "kind": "executable"}), "must ship exactly ['bh']"),
            (lambda p: [a for a in assets(p) if a["kind"] == "executable"][0].update(name="bf", path="bf"), "must ship exactly ['bh']"),
            (lambda p: p["artifacts"][archive].update(assets=[a for a in assets(p) if a["kind"] != "license"]), "must include the root LICENSE"),
            (lambda p: p["artifacts"][archive].update(assets=[a for a in assets(p) if a["name"] != "SOURCE.txt"]), "must include the generated"),
            (lambda p: assets(p).append({"name": "fixture.json", "path": "fixture.json", "kind": "unknown"}), "unexpected unknown asset 'fixture.json'"),
            (lambda p: assets(p).append("README.md"), "assets[5]: must be a mapping"),
            (lambda p: p["artifacts"][installer]["target_triples"].pop(), "target_triples: must cover exactly"),
            (lambda p: p["artifacts"][installer].update(kind="executable-zip"), "kind: must be 'installer'"),
        )
        for edit, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                d.validate_plan(self.bh_selection, edited(self.bh, edit))

    def test_a_prerelease_plan_must_say_so(self) -> None:
        record = self.bh_selection.record | {"version": "0.1.0-rc.1", "tag": "biscuit-hash-cli-v0.1.0-rc.1"}
        selection = d.Selection.from_json(record, source="s")
        plan = edited(self.bh, lambda p: p.update(announcement_tag=selection.tag, announcement_is_prerelease=True))
        plan["releases"][0]["app_version"] = "0.1.0-rc.1"
        plan["releases"][0]["hosting"]["github"]["artifact_download_path"] = f"/{d.CANONICAL_REPOSITORY}/releases/download/{selection.tag}"
        d.validate_plan(selection, plan)
        plan["announcement_is_prerelease"] = False
        with self.assertRaisesRegex(d.DistributionError, "announcement_is_prerelease: must be true"):
            d.validate_plan(selection, plan)

    def test_a_non_mapping_plan_is_refused(self) -> None:
        for plan in ([], None, "plan"):
            with self.subTest(plan=plan), self.assertRaises(d.DistributionError):
                d.validate_plan(self.bh_selection, plan)


# Real `dist plan` output from pinned dist 0.34.0 for bh with the npm opt-in
# (`npm-scope = "@yankeeinlondon"`, `npm-package = "biscuit-hash-cli"`).
PLAN_BH_NPM = REPO / "scripts/ci/fixtures/distribution/dist-plan-biscuit-hash-cli-npm.json"
BH_NPM = "@yankeeinlondon/biscuit-hash-cli"


class RegistryPlanTests(unittest.TestCase):
    """The npm opt-in, the plan's raw npm wrapper, and the `sha256.sum` line
    dist writes for it. The unedited real plan is the control."""

    def setUp(self) -> None:
        self.plan = d.load_json(PLAN_BH_NPM.read_bytes(), source=PLAN_BH_NPM.name)
        self.npm = selection_for("biscuit-hash-cli", npm=f'"{BH_NPM}"')
        self.plain = selection_for("biscuit-hash-cli")

    def overlay(self, selection: d.Selection) -> dict:
        return d.load_toml(d.render_dist_config(selection).overlay, source="overlay")["package"]["metadata"]["dist"]

    def test_config_adds_the_npm_installer_with_scope_and_leaf(self) -> None:
        dist = self.overlay(self.npm)
        self.assertEqual(dist["installers"], ["shell", "npm"])
        self.assertEqual((dist["npm-scope"], dist["npm-package"]), ("@yankeeinlondon", "biscuit-hash-cli"))
        unscoped = self.overlay(selection_for("biscuit-hash-cli", npm="true"))
        self.assertEqual(unscoped["npm-package"], "biscuit-hash-cli")
        self.assertNotIn("npm-scope", unscoped)
        # uv wraps the release archives; dist has no PyPI installer to opt into.
        uv = self.overlay(selection_for("biscuit-hash-cli", uv="true"))
        self.assertEqual(uv["installers"], ["shell"])
        self.assertFalse({key for key in uv if key.startswith("npm")})

    def test_the_real_npm_plan_is_valid_only_with_npm_selected(self) -> None:
        d.validate_plan(self.npm, self.plan)
        self.assertEqual(d.expected_dist_artifacts(self.npm) - d.expected_release_assets(self.npm),
                         {"biscuit-hash-cli-npm-package.tar.gz"})
        self.assertEqual(d.expected_release_assets(self.npm), d.expected_release_assets(self.plain))
        with self.assertRaisesRegex(d.DistributionError, r"unexpected \['biscuit-hash-cli-npm-package.tar.gz'\]"):
            d.validate_plan(self.plain, self.plan)
        plain_plan = d.load_json(PLAN_BH.read_bytes(), source=PLAN_BH.name)
        with self.assertRaisesRegex(d.DistributionError, r"missing \['biscuit-hash-cli-npm-package.tar.gz'\]"):
            d.validate_plan(self.npm, plain_plan)

    def test_the_npm_wrapper_entry_is_an_installer_for_the_four_targets(self) -> None:
        name = "biscuit-hash-cli-npm-package.tar.gz"
        cases = (
            (lambda plan: plan["artifacts"][name].update(kind="executable-zip"), rf"artifacts\.{re.escape(name)}\.kind: must be 'installer'"),
            (lambda plan: plan["artifacts"][name]["target_triples"].pop(), rf"{re.escape(name)}\.target_triples: must cover exactly"),
            (lambda plan: plan["artifacts"][name].pop("target_triples"), rf"{re.escape(name)}\.target_triples: is required"),
            (lambda plan: plan["artifacts"].pop(name), "which artifacts does not define"),
        )
        for edit, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, message):
                d.validate_plan(self.npm, edited(self.plan, edit))

    def write_sums(self, directory: Path, raw: bytes, *lines: str) -> Path:
        (directory / "biscuit-hash-cli-npm-package.tar.gz").write_bytes(raw)
        archive = directory / "biscuit-hash-cli-aarch64-apple-darwin.tar.xz"
        archive.write_bytes(b"archive")
        archive_sum = f"{hashlib.sha256(b'archive').hexdigest()}  {archive.name}"
        (directory / f"{archive.name}.sha256").write_text(archive_sum + "\n", encoding="utf-8")
        (directory / "sha256.sum").write_text("\n".join([archive_sum, *lines, ""]) + "\n", encoding="utf-8")
        return directory / "biscuit-hash-cli-npm-package.tar.gz"

    def test_detaching_the_npm_line_checks_its_digest_and_keeps_the_rest(self) -> None:
        raw = b"raw npm wrapper"
        line = f"{hashlib.sha256(raw).hexdigest()} *biscuit-hash-cli-npm-package.tar.gz"
        with tempfile.TemporaryDirectory() as tmp:
            assets = Path(tmp)
            path = self.write_sums(assets, raw, line)
            before = (assets / "sha256.sum").read_text(encoding="utf-8")
            self.assertEqual(d.detach_npm_checksum(self.npm, assets, path), hashlib.sha256(raw).hexdigest())
            after = (assets / "sha256.sum").read_text(encoding="utf-8")
            self.assertEqual(after, before.replace(line + "\n", ""))
            self.assertEqual(sorted(d.read_checksums(assets)), ["biscuit-hash-cli-aarch64-apple-darwin.tar.xz"])
            with self.assertRaisesRegex(d.DistributionError, "exactly once, found 0"):
                d.detach_npm_checksum(self.npm, assets, path)

    def test_detaching_refuses_a_wrong_missing_or_repeated_line(self) -> None:
        raw = b"raw npm wrapper"
        good = f"{hashlib.sha256(raw).hexdigest()} *biscuit-hash-cli-npm-package.tar.gz"
        wrong = f"{'0' * 64} *biscuit-hash-cli-npm-package.tar.gz"
        for lines, message in (([wrong], r"sha256\.sum:2: names biscuit-hash-cli-npm-package\.tar\.gz 0{64}"),
                               ([], "exactly once, found 0"), ([good, good], "exactly once, found 2")):
            with self.subTest(lines=lines), tempfile.TemporaryDirectory() as tmp:
                path = self.write_sums(Path(tmp), raw, *lines)
                before = (Path(tmp) / "sha256.sum").read_bytes()
                with self.assertRaisesRegex(d.DistributionError, message):
                    d.detach_npm_checksum(self.npm, Path(tmp), path)
                self.assertEqual((Path(tmp) / "sha256.sum").read_bytes(), before, "a refusal leaves sha256.sum unchanged")
        with tempfile.TemporaryDirectory() as tmp:
            path = self.write_sums(Path(tmp), raw, good)
            with self.assertRaisesRegex(d.DistributionError, "selects no npm channel"):
                d.detach_npm_checksum(self.plain, Path(tmp), path)
            path.unlink()
            with self.assertRaisesRegex(d.DistributionError, "but .* is None"):
                d.detach_npm_checksum(self.npm, Path(tmp), path)


def fixture_git(root: Path, *args: str) -> str:
    return subprocess.run(
        ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid",
         "-c", "commit.gpgsign=false", *args],
        cwd=root, check=True, capture_output=True, text=True,
        env={**os.environ, "GIT_TERMINAL_PROMPT": "0"},
    ).stdout.strip()


MANIFEST = "biscuit-hash/cli/Cargo.toml"
MANIFEST_TEXT = '[package]\nname = "biscuit-hash-cli"\nversion = "0.1.0"\n\n[[bin]]\nname = "bh"\npath = "src/main.rs"\n'


class StageTests(unittest.TestCase):
    """A small committed repository stands in for the tagged checkout."""

    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        base = Path(self.tmp.name)
        self.source = base / "checkout"
        self.dest = base / "staging"
        self.notices = base / "notices.md"
        self.notices.write_text("# Third-party notices\n\nserde: MIT OR Apache-2.0\n", encoding="utf-8")
        files = {MANIFEST: MANIFEST_TEXT, "biscuit-hash/cli/src/main.rs": "fn main() {}\n",
                 "Cargo.lock": "version = 4\n", "LICENSE": "AGPL\n", "scripts/run.sh": "#!/bin/sh\n",
                 "darkmatter/tests/fixtures/data.bin": "\x00\x01"}
        for relative, text in files.items():
            (self.source / relative).parent.mkdir(parents=True, exist_ok=True)
            (self.source / relative).write_text(text, encoding="utf-8")
        (self.source / "scripts/run.sh").chmod(0o755)
        (self.source / "AGENTS.md").symlink_to("LICENSE")
        fixture_git(self.source, "init", "-q")
        fixture_git(self.source, "add", "-A")
        fixture_git(self.source, "commit", "-q", "-m", "tagged")
        (self.source / "target").mkdir()
        (self.source / "target/untracked.o").write_bytes(b"build output")
        self.commit = fixture_git(self.source, "rev-parse", "HEAD")
        self.selection = d.Selection.from_json(selection_for("biscuit-hash-cli").record | {"commit": self.commit}, source="s")

    def snapshot(self) -> dict[str, bytes]:
        return {p.relative_to(self.source).as_posix(): p.read_bytes() for p in self.source.rglob("*")
                if p.is_file() and ".git" not in p.relative_to(self.source).parts}

    def test_stage_copies_the_checkout_and_changes_only_the_opt_in(self) -> None:
        before = self.snapshot()
        staged = d.stage_distribution(self.selection, source=self.source, dest=self.dest, notices=self.notices)
        self.assertEqual(self.snapshot(), before, "the checkout must stay byte-clean")
        self.assertEqual(fixture_git(self.source, "status", "--porcelain"), "?? target/")
        self.assertEqual(staged.tracked_files, 7)
        self.assertEqual(staged.generated, ["biscuit-hash/cli/.distribution/SOURCE.txt", "biscuit-hash/cli/.distribution/THIRD-PARTY-NOTICES.md"])
        self.assertFalse((self.dest / "target").exists(), "untracked build output is never staged")
        self.assertFalse((self.dest / ".git").exists())
        self.assertEqual((self.dest / "Cargo.lock").read_bytes(), b"version = 4\n")
        self.assertTrue(os.access(self.dest / "scripts/run.sh", os.X_OK))
        self.assertEqual(os.readlink(self.dest / "AGENTS.md"), "LICENSE")
        manifest = (self.dest / MANIFEST).read_text(encoding="utf-8")
        self.assertTrue(manifest.startswith(MANIFEST_TEXT))
        # Round trip: the staged manifest parses, and its dist table is the rendered overlay.
        parsed = d.load_toml(manifest, source="staged")
        overlay = d.load_toml(d.render_dist_config(self.selection).overlay, source="overlay")
        self.assertEqual(parsed["package"]["metadata"], overlay["package"]["metadata"])
        self.assertEqual(parsed["bin"], [{"name": "bh", "path": "src/main.rs"}])
        source_txt = (self.dest / "biscuit-hash/cli/.distribution/SOURCE.txt").read_text(encoding="utf-8")
        self.assertIn(f"{d.CANONICAL_URL}/tree/biscuit-hash-cli-v0.1.0/biscuit-hash/cli", source_txt)
        self.assertIn(f"{d.CANONICAL_URL}/commit/{self.commit}", source_txt)
        self.assertEqual((self.dest / "biscuit-hash/cli/.distribution/THIRD-PARTY-NOTICES.md").read_bytes(), self.notices.read_bytes())
        self.assertIn("+[package.metadata.dist.binaries]", staged.overlay_diff)
        self.assertNotIn("\n-", staged.overlay_diff.split("@@", 2)[-1], "the diff only adds lines")

    def test_a_tampered_staging_tree_is_refused(self) -> None:
        d.stage_distribution(self.selection, source=self.source, dest=self.dest, notices=self.notices)
        paths = d.tracked_paths(self.source, self.commit)
        overlay = d.render_dist_config(self.selection).overlay
        generated = {f"biscuit-hash/cli/.distribution/{n}": (self.dest / "biscuit-hash/cli/.distribution" / n).read_bytes() for n in d.GENERATED_FILES}
        verify = lambda: d.verify_staging(self.source, self.dest, paths, MANIFEST, overlay, generated)  # noqa: E731
        verify()
        lock = self.dest / "Cargo.lock"
        lock.write_bytes(b"version = 3\n")
        with self.assertRaisesRegex(d.DistributionError, "staging Cargo.lock: differs from the tagged checkout"):
            verify()
        lock.write_bytes(b"version = 4\n")
        (self.dest / "biscuit-hash/cli/build.rs").write_text("fn main() {}\n")
        with self.assertRaisesRegex(d.DistributionError, r"extra \['biscuit-hash/cli/build.rs'\]"):
            verify()
        (self.dest / "biscuit-hash/cli/build.rs").unlink()
        (self.dest / MANIFEST).write_text(MANIFEST_TEXT + overlay.replace('"bh"', '"bh", "bf"'))
        with self.assertRaisesRegex(d.DistributionError, f"staging {MANIFEST}: differs"):
            verify()

    def test_refusals_before_anything_is_staged(self) -> None:
        other = d.Selection.from_json(self.selection.record | {"commit": "f" * 40}, source="s")
        with self.assertRaisesRegex(d.DistributionError, "not the selected commit"):
            d.stage_distribution(other, source=self.source, dest=self.dest, notices=self.notices)
        self.assertFalse(self.dest.exists())
        empty = self.notices.with_name("empty.md")
        empty.write_text(" \n")
        with self.assertRaisesRegex(d.DistributionError, "is empty; the archive must carry third-party notices"):
            d.stage_distribution(self.selection, source=self.source, dest=self.dest, notices=empty)
        with self.assertRaisesRegex(d.DistributionError, "cannot read the third-party notices"):
            d.stage_distribution(self.selection, source=self.source, dest=self.dest, notices=empty.with_name("absent.md"))
        self.dest.mkdir()
        (self.dest / "leftover").write_text("x")
        with self.assertRaisesRegex(d.DistributionError, "must be absent or empty"):
            d.stage_distribution(self.selection, source=self.source, dest=self.dest, notices=self.notices)
        with self.assertRaises(TypeError):
            d.stage_distribution(self.selection.record, source=self.source, dest=self.dest, notices=self.notices)  # type: ignore[arg-type]

    def test_a_dirty_or_reserved_checkout_is_refused(self) -> None:
        (self.source / "Cargo.lock").write_text("version = 3\n")
        with self.assertRaisesRegex(d.DistributionError, r"has tracked modifications: \['Cargo.lock'\]"):
            d.stage_distribution(self.selection, source=self.source, dest=self.dest, notices=self.notices)
        fixture_git(self.source, "checkout", "--", "Cargo.lock")
        reserved = self.source / "biscuit-hash/cli/.distribution/SOURCE.txt"
        reserved.parent.mkdir()
        reserved.write_text("checked in\n")
        fixture_git(self.source, "add", "-A", "biscuit-hash")
        fixture_git(self.source, "commit", "-q", "-m", "reserved")
        moved = d.Selection.from_json(self.selection.record | {"commit": fixture_git(self.source, "rev-parse", "HEAD")}, source="s")
        with self.assertRaisesRegex(d.DistributionError, "is reserved for generated files"):
            d.stage_distribution(moved, source=self.source, dest=self.dest, notices=self.notices)

    def test_a_manifest_without_a_final_newline_is_refused(self) -> None:
        (self.source / MANIFEST).write_text(MANIFEST_TEXT.rstrip("\n"))
        fixture_git(self.source, "commit", "-q", "-am", "no newline")
        moved = d.Selection.from_json(self.selection.record | {"commit": fixture_git(self.source, "rev-parse", "HEAD")}, source="s")
        with self.assertRaisesRegex(d.DistributionError, "must end with a newline"):
            d.stage_distribution(moved, source=self.source, dest=self.dest, notices=self.notices)


def sum_line(name: str, digit: str) -> str:
    return f"{digit * 64} *{name}\n"


def build_env(target: str, rustc: str = "rustc 1.98.1 (abc 2026-08-05)") -> dict:
    image = {"container": "ubuntu:22.04@sha256:" + "0" * 64} if "linux" in target else {"runner": "macos-15", "xcode": "Xcode 16.4"}
    return {"target": target, "rustc": rustc, "image": image}


class ProvenanceTests(unittest.TestCase):
    """Assets named by the real bh plan; checksum values are dist's, never computed here."""

    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.assets = Path(self.tmp.name)
        self.plan = d.load_json(PLAN_BH.read_bytes(), source=PLAN_BH.name)
        self.selection = selection_for("biscuit-hash-cli")
        lines = []
        names = sorted(n for n in d.expected_release_assets(self.selection) if n != "sha256.sum" and not n.endswith(".sha256"))
        for index, name in enumerate(names):
            (self.assets / name).write_bytes(b"x" * (index + 1))
            if name.endswith(".tar.xz"):
                digit = "0123456789"[index % 10]
                lines.append(sum_line(name, digit))
                (self.assets / f"{name}.sha256").write_text(sum_line(name, digit))
        lines.append(sum_line("biscuit-hash-cli-installer.sh", "a"))
        (self.assets / "sha256.sum").write_text("".join(lines))
        self.environments = [build_env(target) for target in d.TARGETS]

    def test_provenance_is_deterministic_and_complete(self) -> None:
        first = d.build_provenance(self.selection, self.plan, self.assets, self.environments)
        second = d.build_provenance(self.selection, self.plan, self.assets, list(reversed(self.environments)))
        self.assertEqual(json.dumps(first, sort_keys=True), json.dumps(second, sort_keys=True))
        self.assertEqual((first["tag"], first["commit"], first["tools"]), ("biscuit-hash-cli-v0.1.0", TAG_SHA, {"dist": "0.34.0", "rustc": "rustc 1.98.1 (abc 2026-08-05)"}))
        self.assertEqual([t["target"] for t in first["targets"]], list(d.TARGETS))
        names = [a["name"] for a in first["assets"]]
        self.assertEqual(names, sorted(d.expected_release_assets(self.selection)))
        by_name = {a["name"]: a for a in first["assets"]}
        archive = "biscuit-hash-cli-x86_64-apple-darwin.tar.xz"
        self.assertEqual(by_name[archive]["size"], (self.assets / archive).stat().st_size)
        self.assertEqual(by_name[archive]["sha256"], (self.assets / f"{archive}.sha256").read_text().split()[0])
        self.assertEqual(by_name["biscuit-hash-cli-installer.sh"]["sha256"], "a" * 64)
        self.assertIsNone(by_name["sha256.sum"]["sha256"])
        # No run URL, run ID, or time: those stay in the workflow artifacts.
        self.assertEqual(set(first), {"schema_version", "package", "command", "version", "tag", "commit", "source", "tools", "targets", "assets"})

    def test_inconsistent_inputs_are_refused(self) -> None:
        archive = "biscuit-hash-cli-aarch64-apple-darwin.tar.xz"
        sums = (self.assets / "sha256.sum").read_text()
        cases = (
            (lambda: (self.assets / archive).unlink(), f"missing ['{archive}']"),
            (lambda: (self.assets / "fixture.bin").write_bytes(b"x"), "unexpected ['fixture.bin']"),
            (lambda: (self.assets / f"{archive}.sha256").write_text(sum_line(archive, "f")), "disagrees with sha256.sum"),
            (lambda: (self.assets / f"{archive}.sha256").write_text(sum_line("other.tar.xz", "0")), "is not '<sha256>  biscuit-hash-cli"),
            (lambda: (self.assets / "sha256.sum").write_text(sums + "not a checksum line\n"), "is not '<sha256>  <name>'"),
            (lambda: (self.assets / "sha256.sum").write_text(sums + sums.splitlines(keepends=True)[0]), "twice"),
            (lambda: (self.assets / "sha256.sum").write_text("".join(l for l in sums.splitlines(keepends=True) if archive not in l)), "disagrees with sha256.sum"),
        )
        for damage, message in cases:
            with self.subTest(message=message):
                self.setUp()
                damage()
                with self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                    d.build_provenance(self.selection, self.plan, self.assets, self.environments)

    def test_dist_real_unified_checksum_file_is_read(self) -> None:
        # dist 0.34.0's own `sha256.sum` (one local build) ends with a blank line.
        real = (REPO / "scripts/distribution/fixtures/dist-sha256.sum").read_bytes()
        self.assertTrue(real.endswith(b"\n\n"))
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "sha256.sum").write_bytes(real)
            sums = d.read_checksums(Path(tmp))
        self.assertEqual(list(sums), ["biscuit-hash-cli-aarch64-apple-darwin.tar.xz"])

    def test_build_environments_must_cover_each_target_once_with_one_toolchain(self) -> None:
        envs = self.environments
        cases = (
            (envs[:3], "must cover"),
            (envs + [envs[0]], "once each"),
            (envs[:3] + [build_env(d.TARGETS[3], "rustc 1.99.0")], "one Rust toolchain"),
            (envs[:3] + [dict(envs[3], image={"container": 7})], "image.container: must be a string"),
            (envs[:3] + [dict(envs[3], image=None)], "image: must not be null"),
            (envs[:3] + [{k: v for k, v in envs[3].items() if k != "rustc"}], "rustc: is required"),
            (envs[:3] + [dict(envs[3], target="x86_64-pc-windows-msvc")], "target: must be one of"),
        )
        for environments, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                d.build_provenance(self.selection, self.plan, self.assets, environments)

    def test_a_plan_for_another_selection_is_refused(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, "announcement_tag: must be 'darkmatter-cli-v0.1.0'"):
            d.build_provenance(selection_for("darkmatter-cli"), self.plan, self.assets, self.environments)


class ReconcileAssetsTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        self.addCleanup(self.tmp.cleanup)
        self.content = {"a.tar.xz": b"A" * (d._CHUNK * 2 + 5), "sha256.sum": b"abc  a.tar.xz\n"}
        for name, data in self.content.items():
            (self.dir / name).write_bytes(data)
        self.expected = {name: self.dir / name for name in self.content}

    def remote(self, name: str, data: bytes) -> d.RemoteAsset:
        return d.RemoteAsset(name, len(data), 1, f"https://example.invalid/{name}")

    def reader(self, bodies: dict[str, bytes], chunk: int = 7):
        def read(asset: d.RemoteAsset):
            body = bodies[asset.name]
            for start in range(0, len(body), chunk):
                yield body[start:start + chunk]
        return read

    def test_first_upload_identical_partial_and_unrelated(self) -> None:
        self.assertEqual(d.reconcile_assets(self.expected, [], self.reader({})).as_json(),
                         {"reuse": [], "upload": ["a.tar.xz", "sha256.sum"], "conflicts": [], "unrelated": []})
        bodies = {"a.tar.xz": self.content["a.tar.xz"], "notes.txt": b"x"}
        existing = [self.remote(name, body) for name, body in bodies.items()]
        for chunk in (1, 7, d._CHUNK, d._CHUNK * 3):
            with self.subTest(chunk=chunk):
                plan = d.reconcile_assets(self.expected, existing, self.reader(bodies, chunk))
                self.assertEqual(plan.as_json(), {"reuse": ["a.tar.xz"], "upload": ["sha256.sum"], "conflicts": [], "unrelated": ["notes.txt"]})

    def test_different_bytes_conflict(self) -> None:
        changed = bytearray(self.content["a.tar.xz"])
        changed[-1] ^= 1
        plan = d.reconcile_assets(self.expected, [self.remote("a.tar.xz", bytes(changed))], self.reader({"a.tar.xz": bytes(changed)}))
        self.assertEqual(plan.conflicts, ["a.tar.xz"])
        shorter = self.content["a.tar.xz"][:-1]
        plan = d.reconcile_assets(self.expected, [self.remote("a.tar.xz", shorter)], self.reader({"a.tar.xz": shorter}))
        self.assertEqual(plan.conflicts, ["a.tar.xz"])

    def test_a_truncated_download_is_an_error(self) -> None:
        asset = self.remote("a.tar.xz", self.content["a.tar.xz"])
        with self.assertRaisesRegex(d.DistributionError, "download returned"):
            d.reconcile_assets(self.expected, [asset], self.reader({"a.tar.xz": self.content["a.tar.xz"][:-3]}))

    def test_remote_listing_shapes(self) -> None:
        self.assertEqual(d.remote_assets([], source="assets"), [])
        good = {"name": "a", "size": 1, "id": 2, "browser_download_url": "u"}
        self.assertEqual(d.remote_assets({"assets": [good]}, source="r")[0].name, "a")
        for listing, message in (([good, good], "duplicate asset"), ([dict(good, size=None)], "size: must not be null"),
                                 ([dict(good, size="1")], "must be an integer"), ([good, 3], r"\[1\]: must be a mapping"),
                                 ({"assets": None}, "assets: must not be null")):
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, message):
                d.remote_assets(listing, source="r")
        with self.assertRaisesRegex(d.DistributionError, "must not be empty"):
            d.reconcile_assets({}, [], self.reader({}))


class TapUpdateTests(unittest.TestCase):
    def test_versions_compare_numerically_and_never_downgrade(self) -> None:
        formula = b"class Bh < Formula\nend\n"
        cases = (
            ("0.10.0", None, "create"),
            ("0.10.0", "0.9.0", "update"),
            ("0.9.0", "0.10.0", "noop"),
            ("1.0.0", "1.0.0", "noop"),
            ("1.0.0-rc.1", "0.9.0", "skip"),
            ("1.0.0", "1.0.0-rc.1", "update"),
        )
        for candidate, installed, action in cases:
            with self.subTest(candidate=candidate, installed=installed):
                current = None if installed is None else d.FormulaVersion(installed, formula)
                self.assertEqual(d.select_tap_update(d.FormulaVersion(candidate, formula), current).action, action)

    def test_same_version_with_different_bytes_is_refused(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, "different contents"):
            d.select_tap_update(d.FormulaVersion("1.0.0", b"a"), d.FormulaVersion("1.0.0", b"b"))

    def test_invalid_versions_are_located(self) -> None:
        for candidate, installed, where in (("1.0", None, "candidate"), ("1.0.0", "", "installed"), ("1.0.0", "v1.0.0", "installed")):
            with self.subTest(candidate=candidate, installed=installed), self.assertRaisesRegex(d.DistributionError, where):
                d.select_tap_update(d.FormulaVersion(candidate, b""), None if installed is None else d.FormulaVersion(installed, b""))


class PreflightFixture:
    """A temporary directory holding a preflight's inputs for `main`: real
    metadata, a policy approving bh, its release event, and a forge fixture."""

    TAG = "biscuit-hash-cli-v0.1.0"

    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.dir = Path(self.tmp.name)
        (self.dir / "metadata.json").write_text(METADATA, encoding="utf-8")
        (self.dir / "approved.yaml").write_text(approve(POLICY_TEXT, "biscuit-hash-cli"), encoding="utf-8")
        (self.dir / "event.json").write_text(json.dumps(release_event(self.TAG)), encoding="utf-8")
        forge = {"releases": {self.TAG: release_event(self.TAG)["release"]}, "tags": {self.TAG: TAG_SHA},
                 "proposals": {TAG_SHA: {"number": 17, "head_sha": TAG_SHA, "merge_sha": MERGE_SHA}},
                 "publications": {self.TAG: r2_fixture()}}
        (self.dir / "forge.json").write_text(json.dumps(forge), encoding="utf-8")

    def run_main(self, *argv: str) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = d.main(list(argv), env={"GITHUB_REPOSITORY": d.CANONICAL_REPOSITORY})
        return code, out.getvalue(), err.getvalue()

    def preflight(self, policy_file: str = "approved.yaml", *extra: str) -> tuple[int, str, str]:
        return self.run_main(
            "preflight", "--event-name", "release", "--event-path", str(self.dir / "event.json"),
            "--tagged-root", str(REPO), "--current-root", str(REPO),
            "--tagged-metadata", str(self.dir / "metadata.json"), "--current-metadata", str(self.dir / "metadata.json"),
            "--tagged-policy", str(self.dir / policy_file), "--current-policy", str(self.dir / policy_file),
            "--forge-fixture", str(self.dir / "forge.json"), "--checkout-commit", TAG_SHA, *extra,
        )


class CliTests(PreflightFixture, unittest.TestCase):
    """Wiring through `main`: one positive and one located malformed case per
    loader; the full matrices run above."""

    def test_preflight_selects_and_snapshots_the_policies(self) -> None:
        code, out, _ = self.preflight("approved.yaml", "--snapshot-dir", str(self.dir / "snap"), "--output", str(self.dir / "selection.json"))
        self.assertEqual(code, 0)
        result = json.loads(out)
        self.assertEqual((result["status"], result["command"], len(result["build_matrix"])), ("selected", "bh", 4))
        self.assertEqual((self.dir / "snap" / "tagged-deployment.yaml").read_bytes(), (self.dir / "approved.yaml").read_bytes())
        code, out, _ = self.run_main("config", "--selection", str(self.dir / "selection.json"))
        self.assertEqual((code, json.loads(out)["manifest_path"]), (0, "biscuit-hash/cli/Cargo.toml"))

    def test_preflight_with_the_real_policy_is_ignored(self) -> None:
        (self.dir / "real.yaml").write_bytes(POLICY_PATH.read_bytes())
        code, out, _ = self.preflight("real.yaml")
        self.assertEqual((code, json.loads(out)["status"], json.loads(out)["build_matrix"]), (0, "ignored", []))

    def test_a_malformed_policy_is_a_located_error_and_selects_nothing(self) -> None:
        text = edit_entry(POLICY_TEXT, "biscuit-hash-cli", "approved", "null")
        (self.dir / "bad.yaml").write_text(text, encoding="utf-8")
        code, out, err = self.preflight("bad.yaml")
        self.assertEqual(code, 2)
        self.assertEqual(json.loads(out)["status"], "invalid")
        self.assertRegex(err, r"bad\.yaml:\d+:\d+: packages\.biscuit-hash-cli\.approved: must not be null")
        self.assertNotIn("build_matrix", json.loads(out))

    def test_a_malformed_event_and_forge_are_located(self) -> None:
        (self.dir / "event.json").write_text('{"action": "published", "action": "x"}', encoding="utf-8")
        code, _, err = self.preflight()
        self.assertEqual(code, 2)
        self.assertIn("event.json: invalid JSON: duplicate object key 'action'", err)
        (self.dir / "event.json").write_text(json.dumps(release_event(self.TAG)), encoding="utf-8")
        (self.dir / "forge.json").write_text('{"releases": {}, "tags": [], "proposals": {}}', encoding="utf-8")
        code, _, err = self.preflight()
        self.assertEqual(code, 2)
        self.assertIn("forge.json: tags: must be a mapping", err)

    def test_a_missing_repository_is_an_error_not_an_ignored_release(self) -> None:
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = d.main(["preflight", "--event-name", "release", "--event-path", str(self.dir / "event.json"),
                           "--tagged-root", str(REPO), "--current-root", str(REPO),
                           "--tagged-metadata", str(self.dir / "metadata.json"), "--current-metadata", str(self.dir / "metadata.json"),
                           "--forge-fixture", str(self.dir / "forge.json"), "--checkout-commit", TAG_SHA], env={})
        self.assertEqual((code, json.loads(out.getvalue())["status"]), (2, "invalid"))
        self.assertIn("GITHUB_REPOSITORY: is required", err.getvalue())

    def test_pending_evidence_client_exits_with_its_own_status(self) -> None:
        forge = json.loads((self.dir / "forge.json").read_text())
        forge["publications"][self.TAG] = "pending"
        (self.dir / "forge.json").write_text(json.dumps(forge), encoding="utf-8")
        code, out, _ = self.preflight()
        self.assertEqual((code, json.loads(out)["status"]), (3, "pending-setup"))

    def test_a_malformed_metadata_document_is_located(self) -> None:
        (self.dir / "metadata.json").write_text(METADATA + "x", encoding="utf-8")
        code, _, err = self.preflight()
        self.assertEqual(code, 2)
        self.assertIn("metadata.json: invalid JSON", err)

    def test_stage_and_provenance_commands(self) -> None:
        stage = StageTests("test_stage_copies_the_checkout_and_changes_only_the_opt_in")
        stage.setUp()
        self.addCleanup(stage.doCleanups)
        (self.dir / "selection.json").write_text(json.dumps(stage.selection.record), encoding="utf-8")
        args = ("stage", "--selection", str(self.dir / "selection.json"), "--source", str(stage.source),
                "--notices", str(stage.notices), "--record-dir", str(self.dir / "record"))
        code, out, _ = self.run_main(*args, "--dest", str(stage.dest))
        self.assertEqual((code, json.loads(out)["status"]), (0, "staged"))
        self.assertIn("+[package.metadata.dist]", (self.dir / "record/overlay.diff").read_text())
        self.assertEqual((self.dir / "record/dist-config.toml").read_text(), d.render_dist_config(stage.selection).overlay)
        (stage.source / "Cargo.lock").write_text("edited\n")
        code, out, err = self.run_main(*args, "--dest", str(self.dir / "second"))
        self.assertEqual((code, json.loads(out)["status"]), (2, "invalid"))
        self.assertIn("has tracked modifications: ['Cargo.lock']", err)
        self.assertFalse((self.dir / "second").exists())

        prov = ProvenanceTests("test_provenance_is_deterministic_and_complete")
        prov.setUp()
        self.addCleanup(prov.doCleanups)
        (self.dir / "bh.json").write_text(json.dumps(prov.selection.record), encoding="utf-8")
        envs = []
        for target, env in zip(d.TARGETS, prov.environments):
            (self.dir / f"{target}.json").write_text(json.dumps(env), encoding="utf-8")
            envs += ["--build-env", str(self.dir / f"{target}.json")]
        code, out, _ = self.run_main("provenance", "--selection", str(self.dir / "bh.json"), "--plan", str(PLAN_BH),
                                     "--assets-dir", str(prov.assets), *envs, "--write")
        self.assertEqual(code, 0)
        written = (prov.assets / d.PROVENANCE_NAME).read_text()
        self.assertEqual(json.loads(written), json.loads(out))
        # Rerunning beside the written record gives the same bytes: it is not an input.
        self.run_main("provenance", "--selection", str(self.dir / "bh.json"), "--plan", str(PLAN_BH),
                      "--assets-dir", str(prov.assets), *envs, "--write")
        self.assertEqual((prov.assets / d.PROVENANCE_NAME).read_text(), written)
        code, _, err = self.run_main("provenance", "--selection", str(self.dir / "bh.json"), "--plan", str(PLAN_BH),
                                     "--assets-dir", str(prov.assets), *envs[:6])
        self.assertEqual(code, 2)
        self.assertIn("build environments: must cover", err)

    def test_reconcile_and_tap_update_commands(self) -> None:
        built = self.dir / "built"
        built.mkdir()
        (built / "a.tar.xz").write_bytes(b"new")
        existing = self.dir / "existing"
        existing.mkdir()
        (existing / "a.tar.xz").write_bytes(b"old")
        (self.dir / "assets.json").write_text(json.dumps([{"name": "a.tar.xz", "size": 3, "id": 1, "browser_download_url": "u"}]), encoding="utf-8")
        code, out, _ = self.run_main("reconcile-assets", "--expected-dir", str(built), "--existing", str(self.dir / "assets.json"), "--existing-dir", str(existing))
        self.assertEqual((code, json.loads(out)["conflicts"]), (1, ["a.tar.xz"]))
        (self.dir / "f.rb").write_bytes(b"formula")
        code, out, _ = self.run_main("tap-update", "--candidate-version", "0.9.0", "--candidate-formula", str(self.dir / "f.rb"),
                                     "--installed-version", "0.10.0", "--installed-formula", str(self.dir / "f.rb"))
        self.assertEqual((code, json.loads(out)["action"]), (0, "noop"))
        code, _, err = self.run_main("tap-update", "--candidate-version", "0.9", "--candidate-formula", str(self.dir / "f.rb"))
        self.assertEqual(code, 2)
        self.assertIn("candidate formula version", err)


BUILD_IMAGES = REPO / ".github/distribution/build-images.json"
ENABLED_BINSTALL = {"binstall": {**d.BINSTALL_URLS, "disabled-strategies": list(d.BINSTALL_ENABLED_STRATEGIES)}}


def verification(package: str = "biscuit-hash-cli", channels: dict | None = None, workspace: d.Workspace = WORKSPACE) -> d.Selection:
    return d.Selection.from_json(d.select_verification(package, workspace, TAG_SHA, channels or {}).as_json(), source="verify")


class VerificationSelectionTests(unittest.TestCase):
    """A verification record builds like a release but can never publish."""

    def test_the_current_checkout_is_selected_without_publishing(self) -> None:
        result = d.select_verification("biscuit-hash-cli", WORKSPACE, TAG_SHA, {})
        self.assertEqual(result.status, d.SELECTED)
        record = result.as_json()
        self.assertEqual(
            {k: record[k] for k in ("package", "command", "version", "tag", "commit", "mode", "publishable", "release",
                                    "publication_proof", "channels", "revoked_channels", "formula_update", "prerelease", "targets")},
            {"package": "biscuit-hash-cli", "command": "bh", "version": "0.1.0", "tag": "biscuit-hash-cli-v0.1.0",
             "commit": TAG_SHA, "mode": "verify", "publishable": False, "release": None, "publication_proof": None,
             "channels": {}, "revoked_channels": [], "formula_update": False, "prerelease": False, "targets": list(d.TARGETS)},
        )
        # The later build steps accept it unchanged: config, plan, provenance.
        selection = d.Selection.from_json(record, source="verify")
        self.assertEqual(d.render_dist_config(selection).overlay, d.render_dist_config(selection_for("biscuit-hash-cli")).overlay)
        d.validate_plan(selection, d.load_json(PLAN_BH.read_bytes(), source="plan"))
        self.assertIn("/tree/biscuit-hash-cli-v0.1.0/", d.source_text(selection))

    def test_a_brew_fixture_name_is_validated_and_never_updates_the_formula(self) -> None:
        record = verification(channels={"brew": "bh"}).record
        self.assertEqual((record["channels"], record["formula_update"]), ({"brew": "bh"}, False))
        for name in ("Bad Name", "", "-x"):
            with self.subTest(name=name), self.assertRaisesRegex(d.DistributionError, r"^--brew: name .* must match"):
                d.select_verification("biscuit-hash-cli", WORKSPACE, TAG_SHA, {"brew": name})

    def test_binstall_must_agree_with_the_manifest(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, "disabled-strategies: must be .* while the binstall channel is enabled"):
            d.select_verification("biscuit-hash-cli", WORKSPACE, TAG_SHA, {"binstall": "biscuit-hash-cli"})
        enabled = with_package("biscuit-hash-cli", metadata=ENABLED_BINSTALL)
        record = verification(channels={"binstall": "biscuit-hash-cli"}, workspace=enabled).record
        self.assertEqual(record["channels"], {"binstall": "biscuit-hash-cli"})
        with self.assertRaisesRegex(d.DistributionError, "^--binstall: cargo-binstall installs by package name"):
            d.select_verification("biscuit-hash-cli", enabled, TAG_SHA, {"binstall": "bh"})

    def test_non_roster_unknown_and_malformed_inputs_are_located(self) -> None:
        cases = (
            (("biscuit-hash", TAG_SHA, {}), "--package: 'biscuit-hash' is not one of the packages that ship a binary"),
            (("no-such-package", TAG_SHA, {}), "--package: 'no-such-package' is not one of"),
            (("biscuit-hash-cli", "abc", {}), "--checkout-commit: must be a full 40-digit"),
            (("biscuit-hash-cli", TAG_SHA, {"apt": "bh"}), "--apt: is not a channel this workflow publishes"),
        )
        for (package, commit, channels), message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, "^" + re.escape(message)):
                d.select_verification(package, WORKSPACE, commit, channels)

    def test_manifest_checks_still_apply(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, "package.repository: must be"):
            d.select_verification("biscuit-hash-cli", with_package("biscuit-hash-cli", repository=None), TAG_SHA, {})

    def test_a_prerelease_manifest_is_a_prerelease(self) -> None:
        record = verification(workspace=with_package("biscuit-hash-cli", version="0.2.0-rc.1")).record
        self.assertEqual((record["tag"], record["prerelease"]), ("biscuit-hash-cli-v0.2.0-rc.1", True))

    def test_a_forged_publishable_flag_or_mode_is_refused(self) -> None:
        verify = verification().record
        released = selection_for("biscuit-hash-cli").record
        self.assertEqual((released["mode"], released["publishable"]), ("release", True))
        cases = (
            (verify | {"publishable": True}, "publishable: must be false for mode 'verify'"),
            (released | {"publishable": False}, "publishable: must be true for mode 'release'"),
            (released | {"publishable": "true"}, "publishable: must be true or false"),
            ({k: v for k, v in released.items() if k != "publishable"}, "publishable: is required"),
            (released | {"mode": "publish"}, "mode: must be one of"),
            ({k: v for k, v in released.items() if k != "mode"}, "mode: is required"),
        )
        for record, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                d.Selection.from_json(record, source="s")


SCOPED_NPM = "@yankeeinlondon/biscuit-hash-cli"


class RegistryChannelTests(unittest.TestCase):
    """`npm` and `uv` destinations: one name resolver for the policy,
    `verify-select`, and stored selections, and the stable-only rule wherever
    a registry channel is selected."""

    APPROVED = approve(POLICY_TEXT, "biscuit-hash-cli")

    def bh_channels(self, text: str, workspace: d.Workspace = WORKSPACE) -> dict[str, str]:
        return policy(text, workspace=workspace).entries["biscuit-hash-cli"].channels

    def assertPolicyInvalid(self, text: str, message: str, workspace: d.Workspace = WORKSPACE) -> str:
        with self.assertRaises(d.DistributionError) as caught:
            policy(text, workspace=workspace)
        self.assertIn(message, str(caught.exception))
        self.assertRegex(str(caught.exception), r"^deployment\.yaml:\d+:\d+: packages\.")
        return str(caught.exception)

    def select(self, tagged: str, current: str | None = None, *, version: str = "0.1.0",
               prerelease_release: bool = False) -> d.Preflight:
        workspace = WORKSPACE if version == "0.1.0" else with_package("biscuit-hash-cli", version=version)
        tag = f"biscuit-hash-cli-v{version}"
        event = facts(tag, release=release(tag, prerelease=prerelease_release))
        return d.select_release(event, d.Policies(policy(current if current is not None else tagged, "current", workspace),
                                                  policy(tagged, "tagged", workspace)), workspace)

    def test_npm_names_in_the_policy(self) -> None:
        valid = ("biscuit-hash-cli", SCOPED_NPM, "a.b_c-d", "1bh", "@x/http", "@x/node_modules", "a" * 214)
        for name in valid:
            with self.subTest(name=name):
                self.assertEqual(self.bh_channels(edit_entry(self.APPROVED, "biscuit-hash-cli", "npm", json.dumps(name, ensure_ascii=False))), {"npm": name})
        invalid = (
            ("Biscuit", "must be [@scope/]name"), (".hidden", "must be [@scope/]name"), ("_x", "must be [@scope/]name"),
            ("@Scope/x", "must be [@scope/]name"), ("@a/b/c", "must be [@scope/]name"), ("@/x", "must be [@scope/]name"),
            ("@x/", "must be [@scope/]name"), ("a/b", "must be [@scope/]name"), ("bísc", "must be [@scope/]name"),
            ("@scope", "must be @scope/name"), ("a" * 215, "longer than 214"), ("node_modules", "reserved by npm"),
            ("favicon.ico", "reserved by npm"), ("http", "reserved by npm"), ("child_process", "reserved by npm"),
        )
        for name, message in invalid:
            with self.subTest(name=name):
                error = self.assertPolicyInvalid(edit_entry(self.APPROVED, "biscuit-hash-cli", "npm", json.dumps(name, ensure_ascii=False)), message)
                self.assertIn(f"packages.biscuit-hash-cli.npm: name {name!r} ", error)

    def test_the_builtin_names_are_the_grammar_accepted_pinned_list(self) -> None:
        self.assertEqual(len(d.NPM_BUILTIN_NAMES), 42)
        for name in d.NPM_BUILTIN_NAMES | d.NPM_RESERVED_NAMES:
            with self.subTest(name=name):
                self.assertTrue(d._NPM_COMPONENT.fullmatch(name))
                self.assertEqual(d.resolve_channel_name("npm", f"@x/{name}"), f"@x/{name}")

    def test_pypi_names_are_stored_canonically(self) -> None:
        for name, canonical in (("Biscuit_Hash.CLI", "biscuit-hash-cli"), ("a__b..c-_d", "a-b-c-d"), ("bh", "bh"), ("X1", "x1")):
            with self.subTest(name=name):
                self.assertEqual(self.bh_channels(edit_entry(self.APPROVED, "biscuit-hash-cli", "uv", json.dumps(name, ensure_ascii=False))), {"uv": canonical})
        for name in ("-bh", "bh-", ".bh", "bh.", "_bh", "b h", "bísc", "@x/bh"):
            with self.subTest(name=name):
                self.assertPolicyInvalid(edit_entry(self.APPROVED, "biscuit-hash-cli", "uv", json.dumps(name, ensure_ascii=False)),
                                         f"packages.biscuit-hash-cli.uv: name {name!r} must be ASCII letters")

    def test_true_expands_to_the_crate_name_under_the_same_rule(self) -> None:
        self.assertEqual(self.bh_channels(edit_entry(edit_entry(self.APPROVED, "biscuit-hash-cli", "npm", "true"), "biscuit-hash-cli", "uv", "true")),
                         {"npm": "biscuit-hash-cli", "uv": "biscuit-hash-cli"})
        # Excluded packages are known to the policy, so they stand in for crate
        # names no workspace member has.
        workspace = d.Workspace(WORKSPACE.packages, WORKSPACE.excluded | {"http", "Odd_Name.CLI"})
        reserved = "packages:\n    http: { crate: http, approved: true, npm: true }\n"
        self.assertPolicyInvalid(reserved, "packages.http.npm: name 'http' is reserved by npm", workspace)
        odd = "packages:\n    Odd_Name.CLI: { crate: Odd_Name.CLI, approved: true, uv: true, npm: false }\n"
        self.assertEqual(policy(odd, workspace=workspace).entries["Odd_Name.CLI"].channels, {"uv": "odd-name-cli"})
        self.assertPolicyInvalid(odd.replace("npm: false", "npm: true"), "packages.Odd_Name.CLI.npm: name 'Odd_Name.CLI' must be", workspace)

    def test_registry_channel_yaml_shapes(self) -> None:
        # Duplicate keys, a second document, and trailing content are the
        # shared loader's (`YamlLoaderTests`).
        for channel in d.REGISTRY_CHANNELS:
            self.assertEqual(self.bh_channels(edit_entry(self.APPROVED, "biscuit-hash-cli", channel, None)), {})
            self.assertEqual(self.bh_channels(edit_entry(self.APPROVED, "biscuit-hash-cli", channel, "false")), {})
            for value, message in (("null", "must be true, false, or a name; found null"),
                                   ("", "must be true, false, or a name; found null"),
                                   ("3", "must be true, false, or a name; found integer"),
                                   ("[bh]", "must be true, false, or a name; found list"),
                                   ("{name: bh}", "must be true, false, or a name; found mapping"),
                                   ('""', "name '' must be")):
                with self.subTest(channel=channel, value=value):
                    self.assertPolicyInvalid(edit_entry(self.APPROVED, "biscuit-hash-cli", channel, value),
                                             f"packages.biscuit-hash-cli.{channel}: {message}")

    def test_install_is_only_true(self) -> None:
        self.assertPolicyInvalid(approve(POLICY_TEXT, "biscuit-hash-cli", install="foo"),
                                 "packages.biscuit-hash-cli.install: must be true or false; crates.io publishes under the crate name, not 'foo'")
        self.assertPolicyInvalid(approve(POLICY_TEXT, "biscuit-hash-cli", install="biscuit-hash-cli"), "install: must be true or false")
        tagged = approve(POLICY_TEXT, "biscuit-hash-cli", install="true")
        with self.assertRaisesRegex(d.DistributionError, r"install: is enabled, but this workflow publishes only binstall, brew, npm, uv"):
            self.select(tagged)

    def test_duplicate_destinations_compare_canonically(self) -> None:
        text = approve(approve(POLICY_TEXT, "biscuit-file-cli", uv='"Biscuit_Hash.CLI"'), "biscuit-hash-cli", uv="true")
        error = self.assertPolicyInvalid(text, "resolves to 'biscuit-hash-cli', already used by 'biscuit-file-cli'")
        self.assertIn("packages.biscuit-hash-cli.uv:", error)
        text = approve(approve(POLICY_TEXT, "biscuit-file-cli", npm=f'"{SCOPED_NPM}"'), "biscuit-hash-cli", npm=f'"{SCOPED_NPM}"')
        self.assertIn("packages.biscuit-hash-cli.npm:", self.assertPolicyInvalid(text, "already used by 'biscuit-file-cli'"))
        # One name in both registries is two destinations.
        policy(approve(approve(POLICY_TEXT, "biscuit-file-cli", npm="bh"), "biscuit-hash-cli", uv="bh"))

    def test_preflight_selects_registry_channels_in_canonical_form(self) -> None:
        tagged = approve(POLICY_TEXT, "biscuit-hash-cli", npm=f'"{SCOPED_NPM}"', uv='"Biscuit_Hash.CLI"')
        current = approve(POLICY_TEXT, "biscuit-hash-cli", npm=f'"{SCOPED_NPM}"', uv="true")
        record = self.select(tagged, current).record
        self.assertEqual((record["channels"], record["revoked_channels"], record["prerelease"], record["license"]),
                         ({"npm": SCOPED_NPM, "uv": "biscuit-hash-cli"}, [], False, "AGPL-3.0-only"))
        self.assertEqual(d.Selection.from_json(self.select(tagged, current).as_json(), source="s").channels, record["channels"])

    def test_a_changed_destination_between_policies_is_refused(self) -> None:
        for channel, tagged_name, current_name in (("uv", '"bh-one"', '"bh-two"'), ("npm", f'"{SCOPED_NPM}"', "true")):
            with self.subTest(channel=channel), self.assertRaisesRegex(d.DistributionError, rf"^current: packages\.biscuit-hash-cli\.{channel}: resolves to .*, but the tagged policy names"):
                self.select(approve(POLICY_TEXT, "biscuit-hash-cli", **{channel: tagged_name}),
                            approve(POLICY_TEXT, "biscuit-hash-cli", **{channel: current_name}))

    def test_an_unapproved_tag_is_ignored_whatever_the_current_registry_channels(self) -> None:
        self.assertEqual(self.select(POLICY_TEXT, approve(POLICY_TEXT, "biscuit-hash-cli", npm="true")).status, d.IGNORED)

    def test_current_revocation_drops_a_registry_channel_before_the_stable_rule(self) -> None:
        tagged = approve(POLICY_TEXT, "biscuit-hash-cli", npm="true", brew="bh")
        current = approve(POLICY_TEXT, "biscuit-hash-cli", brew="bh")
        record = self.select(tagged, current).record
        self.assertEqual((record["channels"], record["revoked_channels"]), ({"brew": "bh"}, ["npm"]))
        record = self.select(tagged, current, version="1.2.3-rc.1", prerelease_release=True).record
        self.assertEqual((record["channels"], record["revoked_channels"], record["prerelease"]), ({"brew": "bh"}, ["npm"], True))

    def test_registry_channels_require_a_stable_version_and_release(self) -> None:
        cases = (
            (dict(version="1.2.3-rc.1"), r"^tag biscuit-hash-cli-v1\.2\.3-rc\.1: is '1\.2\.3-rc\.1', but registry channels \({}\) receive only stable versions"),
            (dict(version="1.2.3+build.5"), r"^tag biscuit-hash-cli-v1\.2\.3\+build\.5: is '1\.2\.3\+build\.5', but registry channels \({}\) receive only stable"),
            (dict(prerelease_release=True), r"^release biscuit-hash-cli-v0\.1\.0: is flagged prerelease, but registry channels \({}\) receive only stable releases"),
        )
        for channels in ({"npm": "true"}, {"uv": "true"}, {"npm": "true", "uv": "true", "brew": "bh"}):
            active = ", ".join(sorted(set(channels) & {"npm", "uv"}))
            for change, pattern in cases:
                with self.subTest(channels=channels, change=change), self.assertRaisesRegex(d.DistributionError, pattern.format(active)):
                    self.select(approve(POLICY_TEXT, "biscuit-hash-cli", **channels), **change)
        # The existing routes keep their prerelease handling.
        brew = approve(POLICY_TEXT, "biscuit-hash-cli", brew="bh")
        for change in (dict(version="1.2.3-rc.1"), dict(version="1.2.3+build.5"), dict(prerelease_release=True)):
            with self.subTest(brew=change):
                self.assertEqual(self.select(brew, **change).status, d.SELECTED)

    def test_a_manifest_mismatch_is_still_refused_with_a_registry_channel(self) -> None:
        tagged = approve(POLICY_TEXT, "biscuit-hash-cli", npm="true")
        with self.assertRaisesRegex(d.DistributionError, r"package\.version: is '0\.1\.1' at the tagged commit"):
            d.select_release(facts(), policies(tagged), with_package("biscuit-hash-cli", version="0.1.1"))

    def test_stored_registry_selections(self) -> None:
        record = self.select(approve(POLICY_TEXT, "biscuit-hash-cli", npm=f'"{SCOPED_NPM}"', uv="true")).as_json()
        self.assertEqual(d.Selection.from_json(record, source="s").license, "AGPL-3.0-only")
        without = {k: v for k, v in record.items() if k != "license"}
        cases = (
            (record | {"channels": {"uv": "Biscuit_Hash.CLI"}}, "s: channels.uv: must be the canonical name 'biscuit-hash-cli', found 'Biscuit_Hash.CLI'"),
            (record | {"channels": {"npm": "Bad"}}, "s: channels.npm: name 'Bad' must be [@scope/]name"),
            (record | {"channels": {"brew": "Bad Name"}}, "s: channels.brew: name 'Bad Name' must match"),
            (without, "s: license: is absent, but the uv channel needs the package's license"),
            (record | {"license": None}, "s: license: is null, but the uv channel needs"),
            (record | {"license": ""}, "s: license: must not be empty"),
            (record | {"license": 7}, "s: license: must be a string, found integer"),
            (record | {"version": "0.1.0-rc.1"}, "s: version: is '0.1.0-rc.1', but registry channels (npm, uv) receive only stable versions"),
            (record | {"version": "0.1.0+build.5"}, "s: version: is '0.1.0+build.5'"),
            (record | {"prerelease": True}, "s: prerelease: is flagged prerelease, but registry channels (npm, uv)"),
            ({k: v for k, v in record.items() if k != "prerelease"}, "s: prerelease: is required"),
        )
        for edited_record, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, "^" + re.escape(message)):
                d.Selection.from_json(edited_record, source="s")
        # Legacy records predate `license`; without uv it may be absent or null.
        plain = self.select(self.APPROVED).as_json()
        for legacy in ({k: v for k, v in plain.items() if k != "license"}, plain | {"license": None},
                       plain | {"license": None, "channels": {"npm": "biscuit-hash-cli"}}):
            with self.subTest(legacy=legacy.get("license", "absent"), channels=legacy["channels"]):
                d.Selection.from_json(legacy, source="s")
        with self.assertRaisesRegex(d.DistributionError, r"^s: license: must be a string"):
            d.Selection.from_json(plain | {"license": []}, source="s")

    def test_verification_names_resolve_like_the_policy(self) -> None:
        record = verification(channels={"npm": SCOPED_NPM, "uv": "Biscuit_Hash.CLI"}).record
        self.assertEqual((record["channels"], record["license"]), ({"npm": SCOPED_NPM, "uv": "biscuit-hash-cli"}, "AGPL-3.0-only"))
        for channels, message in (({"npm": "http"}, "--npm: name 'http' is reserved by npm"),
                                  ({"npm": "@scope"}, "--npm: name '@scope' must be @scope/name"),
                                  ({"uv": "bh-"}, "--uv: name 'bh-' must be ASCII letters"),
                                  ({"uv": 7}, "--uv: must be a name, found integer"),
                                  ({"install": "true"}, "--install: is not a channel this workflow publishes")):
            with self.subTest(channels=channels), self.assertRaisesRegex(d.DistributionError, "^" + re.escape(message)):
                d.select_verification("biscuit-hash-cli", WORKSPACE, TAG_SHA, channels)
        prerelease = with_package("biscuit-hash-cli", version="0.2.0-rc.1")
        with self.assertRaisesRegex(d.DistributionError, r"^biscuit-hash/cli/Cargo\.toml: package\.version: is '0\.2\.0-rc\.1', but registry channels \(uv\) receive only stable"):
            d.select_verification("biscuit-hash-cli", prerelease, TAG_SHA, {"uv": "bh"})
        self.assertTrue(verification(channels={"brew": "bh"}, workspace=prerelease).record["prerelease"])

    def test_every_new_record_carries_the_manifest_license(self) -> None:
        self.assertEqual(WORKSPACE.packages["biscuit-hash-cli"].license, "AGPL-3.0-only")
        bootstrap = d.select_bootstrap(policy(POLICY_TEXT), WORKSPACE, TAG_SHA).record
        self.assertEqual(bootstrap["license"], WORKSPACE.packages["evidence-client-cli"].license)
        self.assertEqual(verification().record["license"], "AGPL-3.0-only")
        self.assertIsNone(d.select_verification("biscuit-hash-cli", with_package("biscuit-hash-cli", license=None), TAG_SHA, {}).record["license"])


class BuildMatrixTests(unittest.TestCase):
    def setUp(self) -> None:
        self.images = d.load_json(BUILD_IMAGES.read_bytes(), source="images")
        self.selection = selection_for("biscuit-hash-cli")

    def test_the_real_build_images_name_every_runner_in_target_order(self) -> None:
        self.assertEqual(d.build_matrix(self.selection, self.images, source="images"), [
            {"target": "aarch64-apple-darwin", "runner": "macos-15", "os": "macos"},
            {"target": "x86_64-apple-darwin", "runner": "macos-15-intel", "os": "macos"},
            {"target": "aarch64-unknown-linux-gnu", "runner": "ubuntu-22.04-arm", "os": "linux"},
            {"target": "x86_64-unknown-linux-gnu", "runner": "ubuntu-22.04", "os": "linux"},
        ])

    def test_one_edit_each_is_located(self) -> None:
        cases = (
            (lambda i: i["targets"].pop("x86_64-apple-darwin"), "images: targets.x86_64-apple-darwin: is required"),
            (lambda i: i["targets"]["aarch64-unknown-linux-gnu"].update(runner=""), "targets.aarch64-unknown-linux-gnu.runner: must not be empty"),
            (lambda i: i["targets"]["aarch64-unknown-linux-gnu"].pop("runner"), "targets.aarch64-unknown-linux-gnu.runner: is required"),
            (lambda i: i["targets"]["aarch64-apple-darwin"].update(os="linux"), "targets.aarch64-apple-darwin.os: must be 'macos'"),
            (lambda i: i.update(targets=None), "targets: must not be null"),
        )
        for edit, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                d.build_matrix(self.selection, edited(self.images, edit), source="images")


def built_assets(case: unittest.TestCase) -> ProvenanceTests:
    """`ProvenanceTests`' faked dist outputs, plus the provenance record
    `provenance --write` renders from them."""
    prov = ProvenanceTests("test_provenance_is_deterministic_and_complete")
    prov.setUp()
    case.addCleanup(prov.doCleanups)
    record = d.build_provenance(prov.selection, prov.plan, prov.assets, prov.environments)
    (prov.assets / d.PROVENANCE_NAME).write_bytes(d.render_json(record))
    return prov


RUN_ID = 1001


def run_document(**changes) -> dict:
    run = {"id": RUN_ID, "path": ".github/workflows/distribute-binaries.yml@refs/heads/main",
           "repository": {"full_name": d.CANONICAL_REPOSITORY, "private": False}, "conclusion": "failure",
           "head_sha": "9" * 40, "status": "completed"}
    run.update(changes)
    return run


def jobs_document(package_conclusion="success") -> dict:
    return {"total_count": 3, "jobs": [
        {"name": "Preflight", "conclusion": "success", "id": 1},
        {"name": "Package", "conclusion": package_conclusion, "id": 2},
        {"name": "Upload", "conclusion": "failure", "id": 3},
    ]}


class BundleTests(unittest.TestCase):
    def setUp(self) -> None:
        self.prov = built_assets(self)
        self.selection = self.prov.selection
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.bundle = Path(tmp.name) / "bundle"
        self.record = d.write_bundle(self.selection, self.prov.plan, self.prov.assets, self.prov.environments, RUN_ID, self.bundle)

    def check(self, fresh: d.Selection | None = None, **kwargs) -> d.Bundle:
        kwargs.setdefault("current_run_id", RUN_ID)
        return d.check_bundle(self.bundle, fresh or self.selection, **kwargs)

    def test_round_trip(self) -> None:
        names = d.bundle_assets(self.selection)
        self.assertEqual(sorted(p.name for p in self.bundle.iterdir()), sorted(d.BUNDLE_ENTRIES))
        self.assertEqual(self.record | {"assets": {}}, {
            "schema_version": 1, "package": "biscuit-hash-cli", "version": "0.1.0", "tag": "biscuit-hash-cli-v0.1.0",
            "commit": TAG_SHA, "run_id": RUN_ID, "assets": {}})
        self.assertEqual(set(self.record["assets"]), names)
        self.assertEqual(d.load_json((self.bundle / "bundle.json").read_bytes(), source="b"), self.record)
        found = self.check()
        self.assertEqual((found.run_id, set(found.assets), found.selection.record), (RUN_ID, names, self.selection.record))
        for name, path in found.assets.items():
            self.assertEqual(path.read_bytes(), (self.prov.assets / name).read_bytes(), name)
        self.assertEqual(sorted(p.name for p in (self.bundle / "build-env").iterdir()), sorted(f"{t}.json" for t in d.TARGETS))

    def test_a_bundle_is_never_written_over_another_or_from_an_inconsistent_build(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, "must be absent or empty"):
            d.write_bundle(self.selection, self.prov.plan, self.prov.assets, self.prov.environments, RUN_ID, self.bundle)
        target = self.bundle.with_name("second")
        provenance = self.prov.assets / d.PROVENANCE_NAME
        provenance.write_bytes(provenance.read_bytes().replace(b'"schema_version": 1', b'"schema_version": 2'))
        with self.assertRaisesRegex(d.DistributionError, "distribution-provenance.json: differs from the record"):
            d.write_bundle(self.selection, self.prov.plan, self.prov.assets, self.prov.environments, RUN_ID, target)
        provenance.unlink()
        with self.assertRaisesRegex(d.DistributionError, r"missing \['distribution-provenance.json'\]"):
            d.write_bundle(self.selection, self.prov.plan, self.prov.assets, self.prov.environments, RUN_ID, target)
        for run_id in (0, -1, True, "1001"):
            with self.subTest(run_id=run_id), self.assertRaisesRegex(d.DistributionError, "--run-id: must be a positive integer"):
                d.write_bundle(self.selection, self.prov.plan, self.prov.assets, self.prov.environments, run_id, target)
        self.assertFalse(target.exists())

    def test_one_edit_each_is_refused(self) -> None:
        archive = "biscuit-hash-cli-aarch64-apple-darwin.tar.xz"
        assets = lambda: self.bundle / "assets"  # noqa: E731

        def rewrite(path: Path, edit) -> None:
            value = d.load_json(path.read_bytes(), source=path.name)
            edit(value)
            path.write_bytes(d.render_json(value))

        cases = (
            (lambda: None, dict(fresh=d.Selection.from_json(self.selection.record | {"commit": "3" * 40}, source="s")),
             f"selection.json: commit: is '{TAG_SHA}', but the fresh selection is '{'3' * 40}'"),
            (lambda: None, dict(fresh=selection_for("biscuit-hash-cli", brew="bh")), "selection.json: channels"),
            (lambda: None, dict(fresh=verification()), "selection.json: publishable: is True, but the fresh selection is False"),
            (lambda: (assets() / archive).unlink(), {}, f"missing ['{archive}']"),
            (lambda: (assets() / "extra.bin").write_bytes(b"x"), {}, "unexpected ['extra.bin']"),
            (lambda: (self.bundle / "notes.txt").write_bytes(b"x"), {}, "unexpected ['notes.txt']"),
            (lambda: (self.bundle / "build-env" / "x86_64-unknown-linux-gnu.json").unlink(), {}, "missing ['x86_64-unknown-linux-gnu.json']"),
            (lambda: rewrite(self.bundle / "build-env" / "x86_64-unknown-linux-gnu.json", lambda e: e.update(target="aarch64-unknown-linux-gnu")),
             {}, "x86_64-unknown-linux-gnu.json: target: must be 'x86_64-unknown-linux-gnu'"),
            (lambda: rewrite(self.bundle / "bundle.json", lambda b: b["assets"].update({archive: 99})), {}, f"assets.{archive}: records 99 bytes"),
            (lambda: (assets() / archive).write_bytes(b"truncated"), {}, f"assets.{archive}: records"),
            (lambda: rewrite(self.bundle / "bundle.json", lambda b: b["assets"].pop(archive)), {}, "must list exactly"),
            (lambda: rewrite(self.bundle / "bundle.json", lambda b: b.update(commit="3" * 40)), {}, "bundle.json: commit: is '333"),
            (lambda: rewrite(self.bundle / "bundle.json", lambda b: b.update(run_id="1001")), {}, "run_id: must be an integer"),
            (lambda: rewrite(self.bundle / "plan.json", lambda p: p.update(announcement_tag="v0.1.0")), {}, "announcement_tag: must be"),
            (lambda: (assets() / d.PROVENANCE_NAME).write_bytes((assets() / d.PROVENANCE_NAME).read_bytes().replace(b'"schema_version": 1', b'"schema_version": 2')),
             {}, "distribution-provenance.json: differs from the record"),
            (lambda: None, dict(current_run_id=2002), "names run 1001, not this run; a reused bundle needs that run's API documents"),
            (lambda: None, dict(current_run_id=None), "names run 1001, not this run"),
            (lambda: None, dict(current_run_id=2002, run=run_document()), "a reused bundle needs"),
            (lambda: None, dict(current_run_id=2002, run=run_document(), jobs=jobs_document("failure")), "jobs[1].conclusion: is 'failure'"),
            (lambda: None, dict(current_run_id=2002, run=run_document(), jobs=jobs_document(None)), "jobs[1].conclusion: is null"),
            (lambda: None, dict(current_run_id=2002, run=run_document(), jobs={"jobs": [{"name": "package", "conclusion": "success"}]}),
             "exactly one 'Package' job (the latest attempt), found 0"),
            (lambda: None, dict(current_run_id=2002, run=run_document(path=".github/workflows/ci.yml@refs/heads/main"), jobs=jobs_document()), "path: is '.github/workflows/ci.yml"),
            (lambda: None, dict(current_run_id=2002, run=run_document(path=".github/workflows/distribute-binaries.yml.bak"), jobs=jobs_document()), "path: is"),
            (lambda: None, dict(current_run_id=2002, run=run_document(repository={"full_name": "someone/fork"}), jobs=jobs_document()), "repository.full_name: is 'someone/fork'"),
            (lambda: None, dict(current_run_id=2002, run=run_document(id=1002), jobs=jobs_document()), "id: is 1002, but the bundle names run 1001"),
        )
        for damage, kwargs, message in cases:
            with self.subTest(message=message):
                self.setUp()
                damage()
                with self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                    self.check(**kwargs)

    def test_a_reused_bundle_with_its_successful_package_job_is_accepted(self) -> None:
        # Unknown API fields are ignored; the run's own conclusion is not read.
        found = self.check(current_run_id=2002, run=run_document(path=".github/workflows/distribute-binaries.yml"), jobs=jobs_document())
        self.assertEqual(found.run_id, RUN_ID)
        d.check_bundle_run(run_document(), jobs_document(), RUN_ID)


DISTRIBUTION_SCRIPTS = REPO / "scripts/distribution"
NPM_RAW_FIXTURE = REPO / "scripts/distribution/fixtures/npm/biscuit-hash-cli-npm-package.tar.gz"


def _distribution_module(name: str):
    """A `scripts/distribution` helper, imported for its production writer:
    the bundle tests check real npm and wheel payloads, never hand-made ones."""
    if str(DISTRIBUTION_SCRIPTS) not in sys.path:
        sys.path.insert(0, str(DISTRIBUTION_SCRIPTS))
    return __import__(name)


def _xz_archive(path: Path, root: str, files: dict[str, bytes]) -> None:
    import tarfile

    with tarfile.open(path, "w:xz") as tar:
        for name, data in sorted(files.items()):
            info = tarfile.TarInfo(f"{root}/{name}")
            info.size, info.mode = len(data), 0o755 if "." not in name else 0o644
            tar.addfile(info, io.BytesIO(data))


class RegistryBundleTests(unittest.TestCase):
    """Schema-2 bundles: the hardened npm package and four wheels beside the
    Release assets. The payloads come from `npm_package.py` and
    `pypi_wheel.py` over real `.tar.xz` archives; the unedited bundle is the
    control, and each case makes one edit."""

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.tagged = approve(POLICY_TEXT, "biscuit-hash-cli", npm=f'"{BH_NPM}"', uv="true")
        self.selection = self.select(self.tagged)
        self.plan = d.load_json(PLAN_BH_NPM.read_bytes(), source=PLAN_BH_NPM.name)
        self.assets = self.root / "assets"
        self.registries = self.root / "registries"
        self.commands = self.build_assets(self.selection)
        self.environments = [build_env(target) for target in d.TARGETS]
        self.build_registries(self.selection, self.registries)
        self.bundle = self.root / "bundle"
        self.record = d.write_bundle(self.selection, self.plan, self.assets, self.environments, RUN_ID, self.bundle,
                                     registries=self.registries)

    def select(self, tagged: str, current: str | None = None) -> d.Selection:
        result = d.select_release(facts("biscuit-hash-cli-v0.1.0"), policies(tagged, current), WORKSPACE)
        return d.Selection.from_json(result.as_json(), source="s")

    def build_assets(self, selection: d.Selection) -> dict[str, bytes]:
        self.assets.mkdir()
        source = d.source_text(selection).encode()
        commands, lines = {}, []
        for target in selection.targets:
            name = d.archive_name(selection.package, target)
            commands[target] = f"#!/bin/sh\necho bh {target}\n".encode()
            _xz_archive(self.assets / name, f"{selection.package}-{target}",
                        {"bh": commands[target], "LICENSE": b"license\n", "README.md": b"readme\n",
                         "SOURCE.txt": source, "THIRD-PARTY-NOTICES.md": b"notices\n"})
            line = f"{hashlib.sha256((self.assets / name).read_bytes()).hexdigest()}  {name}\n"
            (self.assets / f"{name}.sha256").write_text(line)
            lines.append(line)
        (self.assets / f"{selection.package}-installer.sh").write_bytes(b"#!/bin/sh\n")
        (self.assets / "sha256.sum").write_text("".join(lines))
        record = d.build_provenance(selection, self.plan, self.assets, [build_env(t) for t in d.TARGETS])
        (self.assets / d.PROVENANCE_NAME).write_bytes(d.render_json(record))
        return commands

    def build_registries(self, selection: d.Selection, registries: Path, commands: dict[str, bytes] | None = None) -> None:
        npm_package = _distribution_module("npm_package")
        pypi_wheel = _distribution_module("pypi_wheel")
        if "npm" in selection.channels:
            npm_package.harden(NPM_RAW_FIXTURE, selection.record, d.read_checksums(self.assets), registries / "npm")
        if "uv" in selection.channels:
            chosen = pypi_wheel.parse_selection(selection.record)
            (registries / "uv").mkdir(parents=True)
            (registries / "audits").mkdir()
            for target in selection.targets:
                members = {"bh": (commands or self.commands)[target], "LICENSE": b"license\n",
                           "THIRD-PARTY-NOTICES.md": b"notices\n", "SOURCE.txt": d.source_text(selection).encode()}
                tag = f"py3-none-{d.WHEEL_PLATFORMS[target]}"
                (registries / "uv" / pypi_wheel.wheel_filename(chosen, tag)).write_bytes(pypi_wheel.wheel_bytes(chosen, members, tag))
                (registries / "audits" / f"{target}.json").write_text(json.dumps({"target": target}))

    def check(self, fresh: d.Selection | None = None) -> d.Bundle:
        return d.check_bundle(self.bundle, fresh or self.selection, current_run_id=RUN_ID)

    def rewrite(self, edit) -> None:
        path = self.bundle / "bundle.json"
        value = d.load_json(path.read_bytes(), source=path.name)
        edit(value)
        path.write_bytes(d.render_json(value))

    def test_round_trip_records_every_payload_digest(self) -> None:
        self.assertEqual(self.record["schema_version"], 2)
        self.assertEqual(sorted(p.name for p in self.bundle.iterdir()), sorted(d.BUNDLE_ENTRIES | {"registries"}))
        wheels = sorted(d.wheel_name(self.selection, target) for target in d.TARGETS)
        self.assertEqual(wheels, sorted([
            "biscuit_hash_cli-0.1.0-py3-none-macosx_15_0_arm64.whl", "biscuit_hash_cli-0.1.0-py3-none-macosx_15_0_x86_64.whl",
            "biscuit_hash_cli-0.1.0-py3-none-manylinux_2_35_aarch64.whl", "biscuit_hash_cli-0.1.0-py3-none-manylinux_2_35_x86_64.whl"]))
        registries = self.record["registries"]
        self.assertEqual(set(registries), {"npm", "uv"})
        self.assertEqual(registries["npm"]["name"], BH_NPM)
        tgz = self.bundle / "registries/npm/biscuit-hash-cli-npm-package.tgz"
        self.assertEqual(registries["npm"]["files"], {tgz.name: {"size": tgz.stat().st_size, "sha256": hashlib.sha256(tgz.read_bytes()).hexdigest()}})
        self.assertEqual((registries["uv"]["name"], sorted(registries["uv"]["files"])), ("biscuit-hash-cli", wheels))
        for target in d.TARGETS:
            entry = registries["uv"]["files"][d.wheel_name(self.selection, target)]
            audit = self.bundle / "registries/audits" / f"{target}.json"
            self.assertEqual(set(entry), {"size", "sha256", "audit_sha256"})
            self.assertEqual(entry["audit_sha256"], hashlib.sha256(audit.read_bytes()).hexdigest())
        found = self.check()
        self.assertEqual({channel: sorted(files) for channel, files in found.registries.items()},
                         {"npm": [tgz.name], "uv": wheels})
        # The Release assets and provenance are the GitHub files only.
        self.assertEqual(set(found.assets), d.bundle_assets(selection_for("biscuit-hash-cli")))

    def test_a_build_without_registries_stays_schema_1(self) -> None:
        plain = selection_for("biscuit-hash-cli")
        with self.assertRaisesRegex(d.DistributionError, r"--registries-dir: is required exactly when .* names \[\]"):
            d.write_bundle(plain, d.load_json(PLAN_BH.read_bytes(), source="p"), self.assets, self.environments, RUN_ID,
                           self.root / "other", registries=self.registries)
        with self.assertRaisesRegex(d.DistributionError, r"names \['npm', 'uv'\]"):
            d.write_bundle(self.selection, self.plan, self.assets, self.environments, RUN_ID, self.root / "other")
        self.assertFalse((self.root / "other").exists())

    def test_a_revoked_registry_keeps_its_payload_and_nothing_else_differs(self) -> None:
        revoked = self.select(self.tagged, approve(POLICY_TEXT, "biscuit-hash-cli", uv="true"))
        self.assertEqual((revoked.channels, revoked.revoked_channels), ({"uv": "biscuit-hash-cli"}, ["npm"]))
        found = self.check(revoked)
        self.assertEqual(found.selection.channels, self.selection.channels, "the stored identity is kept for readback")
        self.assertEqual(sorted(found.registries), ["npm", "uv"], "the revoked payload stays in the bundle, unpublished")
        # A revoked list naming a channel the fresh selection still holds
        # changes nothing.
        forged = d.Selection.from_json(revoked.record | {"revoked_channels": ["npm", "uv"]}, source="s")
        self.check(forged)

    def test_a_changed_or_newly_enabled_destination_never_borrows_old_bytes(self) -> None:
        cases = (
            (self.select(approve(POLICY_TEXT, "biscuit-hash-cli", npm='"@yankeeinlondon/other-cli"', uv="true")), "channels"),
            (self.select(approve(POLICY_TEXT, "biscuit-hash-cli", npm=f'"{BH_NPM}"', uv="true", brew="bh")), "channels"),
            (self.select(approve(POLICY_TEXT, "biscuit-hash-cli", npm=f'"{BH_NPM}"')), "channels"),
            (d.Selection.from_json(self.selection.record | {"revoked_channels": ["brew"], "channels": {"npm": BH_NPM}}, source="s"), "channels"),
            (d.Selection.from_json(self.selection.record | {"commit": "3" * 40}, source="s"), "commit"),
            (d.Selection.from_json(self.selection.record | {"version": "0.1.1", "tag": "biscuit-hash-cli-v0.1.1"}, source="s"), "version"),
        )
        for fresh, key in cases:
            with self.subTest(fresh=fresh.channels, key=key), self.assertRaisesRegex(d.DistributionError, rf"selection\.json: {key}: is"):
                self.check(fresh)
        # A plain (schema-1) bundle never gains a registry by a fresh selection.
        plain_root = self.root / "plain"
        plain = selection_for("biscuit-hash-cli")
        d.write_bundle(plain, d.load_json(PLAN_BH.read_bytes(), source="p"), self.assets, self.environments, RUN_ID, plain_root)
        with self.assertRaisesRegex(d.DistributionError, r"selection\.json: channels: is \{\}"):
            d.check_bundle(plain_root, self.selection, current_run_id=RUN_ID)

    def test_one_edit_each_is_refused(self) -> None:
        tgz = lambda: self.bundle / "registries/npm/biscuit-hash-cli-npm-package.tgz"  # noqa: E731
        arm = d.wheel_name(self.selection, "aarch64-apple-darwin")
        wheel = lambda: self.bundle / "registries/uv" / arm  # noqa: E731

        def flip(path: Path) -> None:
            data = bytearray(path.read_bytes())
            data[len(data) // 2] ^= 1
            path.write_bytes(bytes(data))

        def substitute_command() -> None:
            # A wheel rebuilt around other bytes, with the record updated to match.
            other = self.root / "substitute"
            self.build_registries(self.selection, other, {**self.commands, "aarch64-apple-darwin": b"#!/bin/sh\necho other\n"})
            wheel().write_bytes((other / "uv" / arm).read_bytes())
            self.rewrite(lambda b: b["registries"]["uv"]["files"][arm].update(
                size=wheel().stat().st_size, sha256=hashlib.sha256(wheel().read_bytes()).hexdigest()))

        def wrong_embedded_sums() -> None:
            other = self.root / "resum"
            sums = d.read_checksums(self.bundle / "assets")
            name = d.archive_name("biscuit-hash-cli", "x86_64-apple-darwin")
            _distribution_module("npm_package").harden(NPM_RAW_FIXTURE, self.selection.record, {**sums, name: "0" * 64}, other)
            tgz().write_bytes((other / tgz().name).read_bytes())
            self.rewrite(lambda b: b["registries"]["npm"]["files"][tgz().name].update(
                size=tgz().stat().st_size, sha256=hashlib.sha256(tgz().read_bytes()).hexdigest()))

        cases = (
            (lambda: flip(tgz()), "is not a readable npm package"),
            (lambda: tgz().write_bytes(tgz().read_bytes() + b"\0" * 512), "registries.npm.files.biscuit-hash-cli-npm-package.tgz.size: records a size other"),
            (wrong_embedded_sums, "supportedPlatforms.x86_64-apple-darwin.sha256: must be the bundled"),
            (lambda: wheel().unlink(), f"missing ['{arm}']"),
            (lambda: (self.bundle / "registries/uv/extra.whl").write_bytes(b"x"), "unexpected ['extra.whl']"),
            (lambda: (self.bundle / "registries/audits/aarch64-apple-darwin.json").unlink(), "missing ['aarch64-apple-darwin.json']"),
            (lambda: (self.bundle / "registries/audits/aarch64-apple-darwin.json").write_text('{"changed": true}'), f"files.{arm}.audit_sha256: is"),
            (lambda: (self.bundle / "registries/audits/aarch64-apple-darwin.json").write_text('{"a": 1, "a": 2}'), "invalid JSON: duplicate object key"),
            (lambda: (self.bundle / "registries/notes").mkdir(), "unexpected ['notes']"),
            (lambda: flip(wheel()), "is not a readable wheel"),
            (substitute_command, "differs from the command in the bundled archive"),
            (lambda: self.rewrite(lambda b: b.update(schema_version=1)), "schema_version: must be 2"),
            (lambda: self.rewrite(lambda b: b.pop("registries")), "registries: is required"),
            (lambda: self.rewrite(lambda b: b.update(registries=None)), "registries: must not be null"),
            (lambda: self.rewrite(lambda b: b.update(registries={})), "registries: must not be empty"),
            (lambda: self.rewrite(lambda b: b.update(registries=[])), "registries: must be a mapping, found list"),
            (lambda: self.rewrite(lambda b: b["registries"].pop("uv")), "registries: must record exactly ['npm', 'uv']"),
            (lambda: self.rewrite(lambda b: b["registries"]["npm"].update(name="@yankeeinlondon/other")), "registries.npm.name: must be"),
            (lambda: self.rewrite(lambda b: b["registries"]["npm"].update(extra=1)), "registries.npm.extra: unknown field"),
            (lambda: self.rewrite(lambda b: b["registries"]["npm"].update(files={})), "registries.npm.files: must not be empty"),
            (lambda: self.rewrite(lambda b: b["registries"]["uv"]["files"][arm].pop("audit_sha256")), f"files.{arm}.audit_sha256: is required"),
            (lambda: self.rewrite(lambda b: b["registries"]["uv"]["files"][arm].update(sha256="A" * 64)), f"files.{arm}.sha256: must be a lowercase SHA-256"),
            (lambda: self.rewrite(lambda b: b["registries"]["uv"]["files"][arm].update(size="12")), f"files.{arm}.size: must be an integer"),
            (lambda: self.rewrite(lambda b: b["registries"]["uv"]["files"].pop(arm)), "registries.uv.files: must list exactly"),
            (lambda: self.rewrite(lambda b: b.update(commit="3" * 40)), "bundle.json: commit: is '333"),
            (lambda: self.rewrite(lambda b: b.update(version="0.1.1")), "bundle.json: version: is '0.1.1'"),
        )
        for damage, message in cases:
            with self.subTest(message=message):
                shutil.rmtree(self.bundle)
                d.write_bundle(self.selection, self.plan, self.assets, self.environments, RUN_ID, self.bundle, registries=self.registries)
                damage()
                with self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                    self.check()

    def test_a_schema_1_bundle_refuses_a_registry_record(self) -> None:
        plain_root = self.root / "plain"
        plain = selection_for("biscuit-hash-cli")
        d.write_bundle(plain, d.load_json(PLAN_BH.read_bytes(), source="p"), self.assets, self.environments, RUN_ID, plain_root)
        self.assertEqual(d.check_bundle(plain_root, plain, current_run_id=RUN_ID).registries, {})
        path = plain_root / "bundle.json"
        value = d.load_json(path.read_bytes(), source="b")
        path.write_bytes(d.render_json(value | {"registries": {}}))
        with self.assertRaisesRegex(d.DistributionError, "registries: unknown field"):
            d.check_bundle(plain_root, plain, current_run_id=RUN_ID)
        (plain_root / "registries").mkdir()
        with self.assertRaisesRegex(d.DistributionError, r"unexpected \['registries'\]"):
            d.check_bundle(plain_root, plain, current_run_id=RUN_ID)


class FakePublishForge(d.PublishForge):
    """Release state for the selected bh release, with assets held as bytes.
    Every call is recorded; `upload_asset` is the only write."""

    def __init__(self, selection: d.Selection, existing: dict[str, bytes] | None = None) -> None:
        self.tag = selection.tag
        self.releases = {self.tag: release(self.tag)}
        self.tags = {self.tag: TAG_SHA}
        self.proposals = {TAG_SHA: d.ProposalProof(17, TAG_SHA, MERGE_SHA)}
        self.publications = {self.tag: r2(self.tag)}
        self.assets = dict(existing or {})
        self.races: dict[str, bytes] = {}
        self.truncated: set[str] = set()
        self.calls: list[tuple[str, object]] = []

    def release(self, tag):
        self.calls.append(("release", tag))
        return self.releases.get(tag)

    def tag_commit(self, tag):
        self.calls.append(("tag", tag))
        return self.tags.get(tag)

    def proposal(self, commit):
        self.calls.append(("proposal", commit))
        return self.proposals.get(commit)

    def r2_publication(self, tag):
        self.calls.append(("r2", tag))
        return self.publications.get(tag)

    def list_assets(self, release_id):
        self.calls.append(("list", release_id))
        return [d.RemoteAsset(name, len(body), index, f"https://example.invalid/{name}") for index, (name, body) in enumerate(sorted(self.assets.items()))]

    def read_asset(self, asset):
        self.calls.append(("read", asset.name))
        body = self.assets[asset.name]
        if asset.name in self.truncated:
            body = body[:-1]
        for start in range(0, len(body), 3):
            yield body[start:start + 3]

    def upload_asset(self, release_id, name, path):
        self.calls.append(("upload", name))
        if name in self.races:
            self.assets[name] = self.races.pop(name)
            raise d.AssetExists(name)
        self.assets[name] = path.read_bytes()
        return d.RemoteAsset(name, len(self.assets[name]), 99, f"https://example.invalid/{name}")

    def uploads(self) -> list[str]:
        return [name for kind, name in self.calls if kind == "upload"]


class PublishTests(unittest.TestCase):
    APPROVED = approve(POLICY_TEXT, "biscuit-hash-cli")

    def setUp(self) -> None:
        self.prov = built_assets(self)
        self.selection = self.prov.selection
        self.assets = {path.name: path for path in self.prov.assets.iterdir()}
        self.local = {name: path.read_bytes() for name, path in self.assets.items()}
        self.order = d.upload_order(self.selection)
        self.forge = FakePublishForge(self.selection)

    def publish(self, *, selection: d.Selection | None = None, assets=None, current: str | None = None, fresh_rebuild: bool = False) -> d.PublishResult:
        current_policy = policy(self.APPROVED if current is None else current, "current")
        return d.publish_release_assets(selection or self.selection, self.assets if assets is None else assets, self.forge,
                                        lambda: current_policy, fresh_rebuild=fresh_rebuild)

    def assertNoEffect(self, message: str, error=d.DistributionError, **kwargs) -> None:
        before = dict(self.forge.assets)
        with self.assertRaises(error) as caught:
            self.publish(**kwargs)
        self.assertIn(message, str(caught.exception))
        self.assertEqual((self.forge.uploads(), self.forge.assets), ([], before))

    def test_the_upload_order_puts_provenance_last(self) -> None:
        self.assertEqual(self.order[:8], sorted(n for n in self.local if ".tar.xz" in n))
        self.assertEqual(self.order[8:], ["sha256.sum", "biscuit-hash-cli-installer.sh", d.PROVENANCE_NAME])
        brew = d.upload_order(selection_for("biscuit-hash-cli", brew="bh"))
        self.assertEqual(brew[-2:], ["bh.rb", d.PROVENANCE_NAME])

    def test_first_upload_attaches_everything_in_order(self) -> None:
        result = self.publish()
        self.assertEqual(result.as_json(), {"status": "published", "tag": "biscuit-hash-cli-v0.1.0", "release_id": 42,
                                            "reused": [], "uploaded": self.order, "unrelated": []})
        self.assertEqual(self.forge.uploads(), self.order)
        self.assertEqual(self.forge.assets, self.local)
        # Every identity is rechecked before the first listing or write.
        first_list = self.forge.calls.index(("list", 42))
        self.assertEqual(self.forge.calls[:first_list], [("release", self.forge.tag), ("tag", self.forge.tag), ("r2", self.forge.tag)])

    def test_an_identical_retry_uploads_nothing(self) -> None:
        self.forge.assets = dict(self.local)
        result = self.publish()
        self.assertEqual((result.reused, result.uploaded, self.forge.uploads()), (sorted(self.local), [], []))

    def test_a_partial_release_receives_only_the_missing_assets(self) -> None:
        self.forge.assets = {name: self.local[name] for name in self.order[:3]}
        result = self.publish()
        self.assertEqual((result.reused, result.uploaded), (sorted(self.order[:3]), self.order[3:]))
        self.assertEqual(self.forge.uploads(), self.order[3:])
        self.assertEqual(self.forge.assets, self.local)

    def test_a_conflict_uploads_nothing(self) -> None:
        name = self.order[0]
        self.forge.assets = {name: bytes(len(self.local[name]))}
        before = dict(self.forge.assets)
        with self.assertRaises(d.AssetConflict) as caught:
            self.publish()
        self.assertEqual(caught.exception.conflicts, [name])
        self.assertEqual((self.forge.uploads(), self.forge.assets), ([], before))

    def test_a_truncated_download_is_an_error(self) -> None:
        self.forge.assets = {self.order[0]: self.local[self.order[0]]}
        self.forge.truncated.add(self.order[0])
        self.assertNoEffect("download returned")

    def test_a_verification_selection_never_reaches_the_forge(self) -> None:
        self.assertNoEffect("is 'verify'; only a publishable release or recovery selection uploads assets", selection=verification())
        self.assertEqual(self.forge.calls, [])

    def test_revoked_approval_or_channel_has_no_effect(self) -> None:
        self.assertNoEffect("packages.biscuit-hash-cli.approved: approval was revoked after preflight", current=POLICY_TEXT)
        brew = selection_for("biscuit-hash-cli", brew="bh")
        formula = self.prov.assets / "bh.rb"
        formula.write_bytes(b"class Bh < Formula\nend\n")
        assets = {**self.assets, "bh.rb": formula}
        self.assertNoEffect("packages.biscuit-hash-cli.brew: resolved to 'bh' at preflight but is now None", selection=brew, assets=assets)
        self.assertNoEffect("but is now 'bhx'", selection=brew, assets=assets, current=approve(POLICY_TEXT, "biscuit-hash-cli", brew="bhx"))
        self.assertEqual(self.forge.calls, [])
        self.forge.assets = {}
        self.assertEqual(self.publish(selection=brew, assets=assets, current=approve(POLICY_TEXT, "biscuit-hash-cli", brew="bh")).uploaded[-2:],
                         ["bh.rb", d.PROVENANCE_NAME])

    def test_identity_races_have_no_effect(self) -> None:
        tag = self.forge.tag
        cases = (
            (lambda f: f.releases.pop(tag), "no GitHub Release exists"),
            (lambda f: f.releases.update({tag: d.ReleaseState(tag, 99, False, False, "u")}), "is Release 99, but preflight selected Release 42"),
            (lambda f: f.releases.update({tag: release(tag, draft=True)}), "is a draft"),
            (lambda f: f.tags.update({tag: "3" * 40}), "a published tag is never moved"),
            (lambda f: f.tags.pop(tag), "does not exist"),
            (lambda f: f.publications.update({tag: d.R2Authorization(tag, TAG_SHA, "cd" * 32, 900, 42)}), "but preflight proved"),
            (lambda f: f.publications.update({tag: r2(tag, release_id=99)}), "but the evidence client recorded Release 99"),
            (lambda f: f.publications.pop(tag), "no evidence-client authorization records a published Release"),
        )
        for damage, message in cases:
            with self.subTest(message=message):
                self.forge = FakePublishForge(self.selection)
                damage(self.forge)
                self.assertNoEffect(message)
                self.assertNotIn(("list", 42), self.forge.calls)
        self.forge = FakePublishForge(self.selection)
        self.forge.publications[tag] = d.PendingSetup("--evidence-client", "configure it")
        self.assertNoEffect("--evidence-client", error=d.PendingSetup)

    def test_a_selection_without_release_identity_is_refused(self) -> None:
        record = self.selection.record | {"release": None}
        self.assertNoEffect("selection: release: must be a mapping, found null", selection=d.Selection.from_json(record, source="s"))
        self.assertNoEffect("must be exactly the bundle's", assets={k: v for k, v in self.assets.items() if k != d.PROVENANCE_NAME})
        self.assertEqual(self.forge.calls, [])

    def test_a_fresh_rebuild_of_a_partial_release_is_refused(self) -> None:
        self.forge.assets = {self.order[0]: self.local[self.order[0]]}
        self.assertNoEffect("a partial release needs its original build bundle: rerun with the bundle run id", fresh_rebuild=True)
        self.assertFalse([call for call in self.forge.calls if call[0] == "read"])
        self.forge = FakePublishForge(self.selection)
        self.assertEqual(self.publish(fresh_rebuild=True).uploaded, self.order)

    def test_an_upload_race_with_identical_bytes_is_reused(self) -> None:
        name = self.order[2]
        self.forge.races[name] = self.local[name]
        result = self.publish()
        self.assertIn(name, result.reused)
        self.assertEqual(result.uploaded, [n for n in self.order if n != name])
        self.assertEqual(self.forge.assets, self.local)

    def test_an_upload_race_with_different_bytes_is_a_conflict(self) -> None:
        name = self.order[2]
        self.forge.races[name] = b"other writer"
        with self.assertRaises(d.AssetConflict) as caught:
            self.publish()
        self.assertEqual(caught.exception.conflicts, [name])
        self.assertEqual(self.forge.uploads(), self.order[:3])
        self.assertNotIn(d.PROVENANCE_NAME, self.forge.assets, "an incomplete set never gains its provenance")

    def test_unrelated_assets_are_untouched_and_reported(self) -> None:
        self.forge.assets = {"notes.txt": b"release notes attachment"}
        result = self.publish()
        self.assertEqual(result.unrelated, ["notes.txt"])
        self.assertEqual(self.forge.assets["notes.txt"], b"release notes attachment")
        self.assertNotIn(("read", "notes.txt"), self.forge.calls)
        self.assertNotIn("notes.txt", self.forge.uploads())


def distribution_proof(tag: str, state: str = "proven", head: str = TAG_SHA, release_id: int = 42) -> dict:
    """What `evidence-client release distribution-proof --output json` prints."""
    proof = None
    if state == "proven":
        proof = {"kind": "r2-authorization", "tag": tag, "head": head,
                 "manifest": {"sha256": MANIFEST_SHA, "bytes": 900}, "release_id": release_id}
    reasons = {"proven": [], "absent": ["no-manifest: none"], "unpublished": ["release-missing: none"],
               "conflict": ["tag-conflict: elsewhere"]}[state]
    return {"kind": "distribution_proof", "schema_version": 1, "repository_id": 1131837348, "tag": tag,
            "state": state, "proof": proof, "reasons": reasons}


def proof_answer(state: str = "proven", **changes):
    """A fake client answer: exit 0 exactly for a proven tag."""
    return lambda tag: (0 if state == "proven" else 1, json.dumps(distribution_proof(tag, state, **changes)))


class FakeClientProcess:
    """The evidence client behind `EvidenceClientRunner`: `answer(tag)` is
    `(exit status, stdout)`; every argv is recorded."""

    def __init__(self, answer) -> None:
        self.answer, self.calls = answer, []

    def run(self, argv, *, cwd, env=None):
        self.calls.append(list(argv))
        code, out = self.answer(argv[argv.index("--tag") + 1])
        return subprocess.CompletedProcess(argv, code, out, "")


def stub_client(answer=None) -> d.EvidenceClientRunner:
    answer = answer or proof_answer()
    return d.EvidenceClientRunner(FakeClientProcess(answer), "evidence-client", repo=REPO, env={})


class StubbedPublishGitHub(d.GitHubPublishForge):
    """The real GitHub adapter with its transport stubbed: every request it
    would make is recorded with its method."""

    def __init__(self, remote: dict[str, bytes]) -> None:
        super().__init__(repository=d.CANONICAL_REPOSITORY, token="token", bot_login="release-app[bot]", repo=REPO,
                         client=stub_client())
        tag = "biscuit-hash-cli-v0.1.0"
        self.responses = {
            f"/repos/{d.CANONICAL_REPOSITORY}/releases/tags/{tag}": (200, release_event(tag)["release"]),
            f"/repos/{d.CANONICAL_REPOSITORY}/commits/{TAG_SHA}/pulls": (200, [{"number": 17}]),
            f"/repos/{d.CANONICAL_REPOSITORY}/pulls/17": (200, proposal_pull()),
        }
        self.remote = remote
        self.requests: list[tuple[str, str]] = []

    def _get(self, path):
        self.requests.append(("GET", path))
        if path.startswith(f"/repos/{d.CANONICAL_REPOSITORY}/releases/42/assets?"):
            return 200, [{"name": n, "size": len(b), "id": i, "browser_download_url": f"https://example.invalid/{n}", "state": "uploaded"}
                         for i, (n, b) in enumerate(sorted(self.remote.items()))]
        return self.responses.get(path, (404, None))

    def _upload(self, url, path):
        self.requests.append(("POST", url))
        name = urllib.parse.unquote(url.split("?name=", 1)[1])
        if name in self.remote:
            return 422, {"message": "Validation Failed", "errors": [{"resource": "ReleaseAsset", "code": "already_exists", "field": "name"}]}
        self.remote[name] = path.read_bytes()
        return 201, {"name": name, "size": len(self.remote[name]), "id": 7, "browser_download_url": f"https://example.invalid/{name}"}

    def tag_commit(self, tag):
        self.requests.append(("git ls-remote", tag))
        return TAG_SHA

    def read_asset(self, asset):
        yield self.remote[asset.name]


class GitHubPublishForgeTests(unittest.TestCase):
    def test_publication_only_reads_and_attaches_assets(self) -> None:
        prov = built_assets(self)
        assets = {path.name: path for path in prov.assets.iterdir()}
        forge = StubbedPublishGitHub({})
        result = d.publish_release_assets(prov.selection, assets, forge, lambda: policy(approve(POLICY_TEXT, "biscuit-hash-cli")), fresh_rebuild=False)
        self.assertEqual(result.uploaded, d.upload_order(prov.selection))
        self.assertEqual({method for method, _ in forge.requests}, {"GET", "POST", "git ls-remote"})
        posts = [url for method, url in forge.requests if method == "POST"]
        prefix = f"https://uploads.github.com/repos/{d.CANONICAL_REPOSITORY}/releases/42/assets?name="
        self.assertEqual(posts, [prefix + urllib.parse.quote(name, safe="") for name in result.uploaded])
        # A second run races nothing and writes nothing.
        forge.requests.clear()
        self.assertEqual(d.publish_release_assets(prov.selection, assets, forge, lambda: policy(approve(POLICY_TEXT, "biscuit-hash-cli")), fresh_rebuild=False).uploaded, [])
        self.assertNotIn("POST", {method for method, _ in forge.requests})

    def test_already_exists_is_the_only_tolerated_upload_failure(self) -> None:
        forge = StubbedPublishGitHub({"a.tar.xz": b"x"})
        path = REPO / "LICENSE"
        with self.assertRaises(d.AssetExists):
            forge.upload_asset(42, "a.tar.xz", path)
        forge._upload = lambda url, p: (422, {"errors": [{"code": "invalid"}]})  # type: ignore[method-assign]
        with self.assertRaisesRegex(d.DistributionError, "unexpected HTTP 422"):
            forge.upload_asset(42, "b.tar.xz", path)
        forge._upload = lambda url, p: (422, None)  # type: ignore[method-assign]
        with self.assertRaisesRegex(d.DistributionError, "unexpected HTTP 422"):
            forge.upload_asset(42, "b.tar.xz", path)

    def test_the_module_has_no_release_edit_or_delete_request(self) -> None:
        source = (REPO / "scripts/ci/distribution.py").read_text(encoding="utf-8")
        for method in ("PATCH", "DELETE", "PUT"):
            self.assertNotIn(f'method="{method}"', source)
        self.assertEqual(re.findall(r'method="(\w+)"', source), ["POST"])


CLIENT = "evidence-client-cli"
PLANNER = "ci-planner-cli"
BOT = "release-app[bot]"
BOOT_SHA = "7" * 40
BOOT_RUN = 5150
ZIP_NAME = f"{CLIENT}-{d.MSVC_TARGET}.zip"
NOTE_REF = f"refs/notes/ci-local/macos-latest@{'e' * 40}"


class GitHubR2ProofTests(unittest.TestCase):
    """The `r2-authorization` proof is the client's read-only `release
    distribution-proof`."""

    TAG = "biscuit-hash-cli-v0.1.0"

    def proof(self, answer):
        process = FakeClientProcess(answer)
        forge = StubbedGitHubForge({}, client=d.EvidenceClientRunner(process, "evidence-client", repo=REPO, env={}))
        return forge.r2_publication(self.TAG), process

    def test_a_proven_tag_is_the_proof(self) -> None:
        proof, process = self.proof(proof_answer())
        self.assertEqual(proof, r2(self.TAG))
        self.assertEqual(process.calls, [["evidence-client", "release", "distribution-proof", "--tag", self.TAG,
                                          "--repo", str(REPO), "--output", "json"]])

    def test_the_reviewed_proof_cites_the_guard_and_proven_base(self) -> None:
        document = distribution_proof(self.TAG)
        reviewed = {"base": "c" * 40, "pr": 6, "guard": {"sha256": "d" * 64, "bytes": 600}}
        document["proof"]["approval"] = reviewed
        proof, _ = self.proof(lambda tag: (0, json.dumps(document)))
        self.assertEqual(proof.as_json(), document["proof"])
        for bad, location in [
            (None, ".proof.approval"),
            ({"base": document["proof"]["head"], "pr": 6, "guard": reviewed["guard"]}, ".proof.approval.base"),
            ({**reviewed, "pr": True}, ".proof.approval.pr"),
            ({**reviewed, "guard": {"sha256": "bad", "bytes": 600}}, ".proof.approval.guard"),
        ]:
            document["proof"]["approval"] = bad
            with self.subTest(bad=bad), self.assertRaisesRegex(d.DistributionError, location):
                self.proof(lambda tag: (0, json.dumps(document)))

    def test_an_absent_or_unpublished_tag_is_no_proof(self) -> None:
        for state in ("absent", "unpublished"):
            with self.subTest(state):
                self.assertIsNone(self.proof(proof_answer(state))[0])

    def test_a_conflict_invalid_input_or_outage_is_an_error_not_absence(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, "conflict: tag-conflict"):
            self.proof(proof_answer("conflict"))
        for code, message in ((2, "no evidence store is configured"), (7, "R2 unavailable")):
            with self.subTest(code), self.assertRaisesRegex(d.DistributionError, f"exited {code}: {message}"):
                self.proof(lambda tag: (code, json.dumps({"error": {"exit_code": code, "message": message}})))

    def test_an_exit_status_that_disagrees_with_the_state_is_refused(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, "exited 1 with state 'proven'"):
            self.proof(lambda tag: (1, json.dumps(distribution_proof(tag))))
        with self.assertRaisesRegex(d.DistributionError, "exited 0 with state 'absent'"):
            self.proof(lambda tag: (0, json.dumps(distribution_proof(tag, "absent"))))

    def test_every_malformed_proof_is_refused_at_its_location(self) -> None:
        def edited(edit):
            document = distribution_proof(self.TAG)
            edit(document)
            return lambda tag: (0, json.dumps(document))

        cases = {
            "not JSON": (lambda tag: (0, "{"), "is not JSON"),
            "an extra member": (edited(lambda d_: d_.update(extra=1)), "exactly"),
            "another kind": (edited(lambda d_: d_.update(kind="publication_record")), "not distribution_proof"),
            "another version": (edited(lambda d_: d_.update(schema_version=2)), "not distribution_proof"),
            "a boolean version": (edited(lambda d_: d_.update(schema_version=True)), "not distribution_proof"),
            "another repository": (edited(lambda d_: d_.update(repository_id=1)), r"\.repository_id"),
            "another tag": (edited(lambda d_: d_.update(tag="other-v1.0.0")), r"\.tag"),
            "an unknown state": (edited(lambda d_: d_.update(state="maybe")), r"\.state"),
            "reasons not strings": (edited(lambda d_: d_.update(reasons=[1])), r"\.reasons"),
            "a proof on another tag": (edited(lambda d_: d_["proof"].update(tag="other-v1.0.0")), r"\.proof\.tag"),
            "a short head": (edited(lambda d_: d_["proof"].update(head="abc")), r"\.proof\.head"),
            "a manifest without bytes": (edited(lambda d_: d_["proof"].update(manifest={"sha256": MANIFEST_SHA})),
                                         r"\.proof\.manifest"),
            "a short digest": (edited(lambda d_: d_["proof"]["manifest"].update(sha256="ab")), r"\.proof\.manifest\.sha256"),
            "a zero release": (edited(lambda d_: d_["proof"].update(release_id=0)), r"\.proof\.release_id"),
            "a proof on an absent tag": (lambda tag: (1, json.dumps({**distribution_proof(tag, "absent"),
                                                                     "proof": distribution_proof(tag)["proof"]})),
                                         r"\.proof"),
        }
        for name, (answer, location) in cases.items():
            with self.subTest(name), self.assertRaisesRegex(d.DistributionError, location):
                self.proof(answer)

    def test_no_client_is_pending_setup(self) -> None:
        pending = StubbedGitHubForge({}).r2_publication(self.TAG)
        self.assertIsInstance(pending, d.PendingSetup)
        self.assertEqual(pending.setting, "--evidence-client")


class GatherProofTests(unittest.TestCase):
    """A release event consults only the evidence client; recovery alone may
    fall back to a historical proposal. The Release body is never read."""

    TAG = "biscuit-hash-cli-v0.1.0"

    def forge(self, publications=None) -> FakeForge:
        return FakeForge({self.TAG: release(self.TAG)}, {self.TAG: TAG_SHA},
                         {TAG_SHA: d.ProposalProof(17, TAG_SHA, MERGE_SHA)}, publications)

    def test_a_release_never_consults_a_legacy_proposal(self) -> None:
        forge = self.forge()
        self.assertIsNone(d.gather_proof("release", self.TAG, TAG_SHA, release(self.TAG), forge))
        self.assertEqual(forge.calls, [f"r2 {self.TAG}"])

    def test_recovery_prefers_the_client_and_falls_back_to_the_proposal(self) -> None:
        forge = self.forge({self.TAG: r2(self.TAG)})
        self.assertEqual(d.gather_proof("recovery", self.TAG, TAG_SHA, release(self.TAG), forge), r2(self.TAG))
        self.assertEqual(forge.calls, [f"r2 {self.TAG}"])
        self.assertEqual(d.gather_proof("recovery", self.TAG, TAG_SHA, release(self.TAG), self.forge()),
                         d.ProposalProof(17, TAG_SHA, MERGE_SHA))

    def test_a_release_body_claim_is_never_a_proof(self) -> None:
        event = release_event(self.TAG)
        event["release"]["body"] = ("Authorized by evidence-client release authorize.\n"
                                    f'{json.dumps(distribution_proof(self.TAG))}\n'
                                    f"client-bootstrap certificate: {'a' * 64}")
        forge = self.forge()
        gathered = d.gather_facts("release", event, source="event.json", repository=d.CANONICAL_REPOSITORY,
                                  forge=forge, checkout_commit=TAG_SHA, tagged=WORKSPACE)
        self.assertIsNone(gathered.publication_proof)
        with self.assertRaisesRegex(d.DistributionError, "no evidence-client authorization records a published Release"):
            d.select_release(gathered, policies(approve(POLICY_TEXT, "biscuit-hash-cli")), WORKSPACE)


def bootstrap_certificate(**changes) -> dict:
    certificate = {
        "kind": d.BOOTSTRAP_CERTIFICATE_KIND, "schema_version": 1, "repository": d.CANONICAL_REPOSITORY,
        "tag": d.BOOTSTRAP_TAG, "source_commit": BOOT_SHA, "run": {"id": BOOT_RUN, "attempt": 2},
        "release_app": BOT,
        "old_verifier": {"plan_sha256": "c" * 64, "selected_ids": ["evidence-client-cli/macos-latest/L1"],
                         "note_refs": [NOTE_REF]},
        "artifacts": [{"name": ZIP_NAME, "sha256": "d" * 64}],
    }
    certificate.update(changes)
    return certificate


def bootstrap_run(**changes) -> dict:
    run = {"id": BOOT_RUN, "run_attempt": 2, "repository": {"full_name": d.CANONICAL_REPOSITORY}, "head_branch": "main",
           "event": "workflow_dispatch", "head_sha": BOOT_SHA, "path": f"{d.BOOTSTRAP_WORKFLOW}@refs/heads/main"}
    run.update(changes)
    return run


def bootstrap_jobs(**conclusions) -> dict:
    jobs = [{"name": name, "conclusion": conclusions.get(name, "success")} for name in d.BOOTSTRAP_REQUIRED_JOBS]
    return {"total_count": len(jobs), "jobs": jobs}


def bootstrap_artifacts(expired: bool = False, name: str = d.BOOTSTRAP_CERTIFICATE_ARTIFACT) -> dict:
    return {"total_count": 1, "artifacts": [{"name": name, "expired": expired}]}


class BootstrapForge(FakeForge):
    def __init__(self, bot_login: str | None = BOT) -> None:
        super().__init__()
        self.bot_login = bot_login
        self.run, self.jobs, self.artifacts = bootstrap_run(), bootstrap_jobs(), bootstrap_artifacts()

    def workflow_run(self, run_id):
        self.calls.append(f"run {run_id}")
        return self.run if run_id == self.run.get("id") else None

    def workflow_jobs(self, run_id, attempt):
        self.calls.append(f"jobs {run_id}/{attempt}")
        return self.jobs

    def run_artifacts(self, run_id):
        self.calls.append(f"artifacts {run_id}")
        return self.artifacts


def boot_release(author: str | None = BOT) -> d.ReleaseState:
    return d.ReleaseState(d.BOOTSTRAP_TAG, 77, False, False, f"{d.CANONICAL_URL}/releases/tag/{d.BOOTSTRAP_TAG}", author)


class BootstrapProofTests(unittest.TestCase):
    """`client-bootstrap`: only `evidence-client-cli-v0.1.0`, validated from
    the certificate and GitHub's record of the run that stored it."""

    def verify(self, certificate=None, *, forge=None, tag=d.BOOTSTRAP_TAG, commit=BOOT_SHA, release_state=None):
        body = certificate if isinstance(certificate, bytes) else json.dumps(certificate or bootstrap_certificate()).encode()
        return d.verify_bootstrap(body, source="certificate.json", tag=tag, commit=commit,
                                  release=release_state or boot_release(), forge=forge or BootstrapForge())

    def test_the_control_certificate_is_the_proof(self) -> None:
        body = json.dumps(bootstrap_certificate()).encode()
        proof = self.verify(body)
        self.assertEqual(proof, d.ClientBootstrap(d.BOOTSTRAP_TAG, BOOT_RUN, 2, BOOT_SHA, d.hashlib.sha256(body).hexdigest(),
                                                  "c" * 64, ("evidence-client-cli/macos-latest/L1",),
                                                  (NOTE_REF,), ((ZIP_NAME, "d" * 64),)))
        self.assertEqual(proof.as_json()["kind"], "client-bootstrap")
        d.check_publication_proof(proof, "release", d.BOOTSTRAP_TAG, BOOT_SHA, boot_release())

    def test_each_certificate_field_is_validated(self) -> None:
        cases = (
            (dict(kind="release_authorization"), "kind: must be"),
            (dict(schema_version=2), "schema_version: must be 1"),
            (dict(extra=True), "extra"),
            (dict(repository="someone/fork"), "repository: must be"),
            (dict(tag="evidence-client-cli-v0.1.1"), "proves only evidence-client-cli-v0.1.0"),
            (dict(source_commit="abc"), "source_commit"),
            (dict(run={"id": 0, "attempt": 2}), "must name a positive run id"),
            (dict(run={"id": BOOT_RUN}), "run.attempt: is required"),
            (dict(release_app="someone[bot]"), "not the release App"),
            (dict(release_app=None), "release_app: must not be null"),
            (dict(old_verifier={"plan_sha256": "C" * 64, "selected_ids": ["x"], "note_refs": [NOTE_REF]}), "64 lowercase hex"),
            (dict(old_verifier={"plan_sha256": "c" * 64, "selected_ids": [], "note_refs": [NOTE_REF]}), "selected_ids"),
            (dict(old_verifier={"plan_sha256": "c" * 64, "selected_ids": ["x"], "note_refs": [f"refs/heads/x@{'e' * 40}"]}), "must be a refs/notes/ ref"),
            (dict(old_verifier={"plan_sha256": "c" * 64, "selected_ids": ["x"], "note_refs": ["refs/notes/ci-local/macos-latest"]}), "`<ref>@<sha>`"),
            (dict(artifacts=[]), "artifacts"),
            (dict(artifacts=[{"name": ZIP_NAME, "sha256": "d" * 64}] * 2), "duplicate artifact"),
            (dict(artifacts=[{"name": ZIP_NAME, "sha256": "short"}]), "64 lowercase hex"),
        )
        for change, message in cases:
            with self.subTest(change=change), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                self.verify(bootstrap_certificate(**change))
        with self.assertRaisesRegex(d.DistributionError, "duplicate"):
            self.verify(b'{"kind": "a", "kind": "b"}')

    def test_another_tag_is_refused_even_with_a_valid_certificate(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, "this run distributes evidence-client-cli-v0.2.0"):
            self.verify(tag="evidence-client-cli-v0.2.0")
        proof = self.verify()
        with self.assertRaisesRegex(d.DistributionError, "proves only evidence-client-cli-v0.1.0"):
            d.check_publication_proof(proof, "release", "biscuit-hash-cli-v0.1.0", BOOT_SHA, boot_release())

    def test_the_tag_and_release_must_be_the_bootstrap_runs(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, "but the bootstrap run built"):
            self.verify(commit="8" * 40)
        with self.assertRaisesRegex(d.DistributionError, "was not published by the release App"):
            self.verify(release_state=boot_release(author="someone"))
        with self.assertRaisesRegex(d.DistributionError, "was not published by the release App"):
            self.verify(release_state=boot_release(author=None))

    def test_the_run_record_must_be_the_default_branch_bootstrap_dispatch(self) -> None:
        cases = (
            (dict(head_branch="feature"), "head_branch: must be 'main'"),
            (dict(event="push"), "event: must be 'workflow_dispatch'"),
            (dict(head_sha="8" * 40), "head_sha: must be"),
            (dict(repository={"full_name": "someone/fork"}), "repository.full_name: must be"),
            (dict(run_attempt=1), "run_attempt: must be 2"),
            (dict(path=".github/workflows/release-plz.yml@refs/heads/main"), "only .github/workflows/evidence-client-bootstrap.yml"),
        )
        for change, message in cases:
            forge = BootstrapForge()
            forge.run = bootstrap_run(**change)
            with self.subTest(change=change), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                self.verify(forge=forge)
        forge = BootstrapForge()
        forge.run = bootstrap_run(id=BOOT_RUN + 1)
        with self.assertRaisesRegex(d.DistributionError, "does not exist"):
            self.verify(forge=forge)

    def test_every_required_job_must_succeed_once(self) -> None:
        for name in d.BOOTSTRAP_REQUIRED_JOBS:
            forge = BootstrapForge()
            forge.jobs = bootstrap_jobs(**{name: "failure"})
            with self.subTest(failed=name), self.assertRaisesRegex(d.DistributionError, "job must succeed"):
                self.verify(forge=forge)
            forge = BootstrapForge()
            forge.jobs = {"total_count": 1, "jobs": [job for job in bootstrap_jobs()["jobs"] if job["name"] != name]}
            with self.subTest(missing=name), self.assertRaisesRegex(d.DistributionError, "found 0"):
                self.verify(forge=forge)

    def test_the_certificate_must_be_stored_unexpired(self) -> None:
        for artifacts in (bootstrap_artifacts(expired=True), bootstrap_artifacts(name="other"),
                          {"total_count": 0, "artifacts": []}):
            forge = BootstrapForge()
            forge.artifacts = artifacts
            with self.subTest(artifacts=artifacts), self.assertRaisesRegex(d.DistributionError, "unexpired"):
                self.verify(forge=forge)

    def test_an_unknown_release_app_is_pending_setup(self) -> None:
        forge = BootstrapForge(bot_login=None)
        pending = self.verify(forge=forge)
        self.assertIsInstance(pending, d.PendingSetup)
        self.assertEqual(pending.setting, "RELEASE_APP_BOT_LOGIN")
        self.assertEqual(forge.calls, [])

    def test_a_certificate_replaces_the_client_lookup(self) -> None:
        forge = BootstrapForge()
        body = json.dumps(bootstrap_certificate()).encode()
        proof = d.gather_proof("release", d.BOOTSTRAP_TAG, BOOT_SHA, boot_release(), forge, certificate=body)
        self.assertIsInstance(proof, d.ClientBootstrap)
        self.assertNotIn(f"r2 {d.BOOTSTRAP_TAG}", forge.calls)


class AssetsOnlyClientTests(unittest.TestCase):
    """The evidence client ships GitHub Release assets only, for the four
    default targets plus an x86_64 MSVC ZIP; no other package changes."""

    def test_the_client_alone_adds_the_msvc_zip(self) -> None:
        selection = selection_for(CLIENT)
        self.assertEqual(selection.targets, [*d.TARGETS, d.MSVC_TARGET])
        self.assertEqual(selection.record["build_matrix"], [{"target": target} for target in selection.targets])
        self.assertEqual(d.archive_name(CLIENT, d.MSVC_TARGET), ZIP_NAME)
        self.assertIn(ZIP_NAME, d.expected_release_assets(selection))
        self.assertIn(f"{ZIP_NAME}.sha256", d.expected_release_assets(selection))
        self.assertEqual(d.installer_targets(selection), list(d.TARGETS))
        self.assertEqual(verification(CLIENT).targets, [*d.TARGETS, d.MSVC_TARGET])
        for package in d.ROSTER:
            if package != CLIENT:
                with self.subTest(package=package):
                    self.assertEqual(d.package_targets(package), d.TARGETS)

    def test_a_selection_must_carry_its_packages_targets(self) -> None:
        record = selection_for(CLIENT).record
        with self.assertRaisesRegex(d.DistributionError, "targets: must be"):
            d.Selection.from_json({**record, "targets": list(d.TARGETS)}, source="s")

    def test_the_msvc_build_needs_a_pinned_windows_runner(self) -> None:
        images = d.load_json(BUILD_IMAGES.read_bytes(), source="images")
        selection = selection_for(CLIENT)
        unpinned = edited(images, lambda i: i["targets"].pop(d.MSVC_TARGET))
        with self.assertRaisesRegex(d.DistributionError, f"targets.{d.MSVC_TARGET}: is required"):
            d.build_matrix(selection, unpinned, source="images")
        pinned = edited(images, lambda i: i["targets"].update({d.MSVC_TARGET: {"runner": "windows-2025", "os": "windows"}}))
        self.assertEqual(d.build_matrix(selection, pinned, source="images")[-1],
                         {"target": d.MSVC_TARGET, "runner": "windows-2025", "os": "windows"})
        wrong = edited(images, lambda i: i["targets"].update({d.MSVC_TARGET: {"runner": "ubuntu-22.04", "os": "linux"}}))
        with self.assertRaisesRegex(d.DistributionError, "must be 'windows'"):
            d.build_matrix(selection, wrong, source="images")

    def test_no_package_manager_channel_is_accepted(self) -> None:
        for channel in ("brew", "binstall"):
            with self.subTest(channel=channel), self.assertRaisesRegex(d.DistributionError, "GitHub Release assets only"):
                d.select_release(facts(d.BOOTSTRAP_TAG), policies(approve(POLICY_TEXT, CLIENT, **{channel: "true"})), WORKSPACE)
            with self.subTest(verify=channel), self.assertRaisesRegex(d.DistributionError, "GitHub Release assets only"):
                d.select_verification(CLIENT, WORKSPACE, TAG_SHA, {channel: CLIENT})
        with self.assertRaisesRegex(d.DistributionError, "package.metadata.binstall: must be absent"):
            d.select_release(facts(d.BOOTSTRAP_TAG), policies(approve(POLICY_TEXT, CLIENT)),
                             with_package(CLIENT, metadata=ENABLED_BINSTALL))

    def test_only_the_assets_only_tools_are_exempt_from_the_first_chain(self) -> None:
        empty = ledger(ledger_text())
        self.assertEqual(d.ASSETS_ONLY, {CLIENT, PLANNER})
        self.assertIsNone(d.check_rollout(CLIENT, empty))
        self.assertIsNone(d.check_rollout(PLANNER, empty))
        for package in d.ROSTER:
            if package not in (CLIENT, PLANNER, d.FIRST_PACKAGE):
                with self.subTest(package=package), self.assertRaisesRegex(d.DistributionError, "cannot be distributed before"):
                    d.check_rollout(package, empty)

    def test_a_client_rollout_entry_records_all_five_targets(self) -> None:
        tag = d.BOOTSTRAP_TAG
        result = d.select_release(facts(tag), policies(approve(POLICY_TEXT, CLIENT)), WORKSPACE)
        entry = d.rollout_candidate(d.Selection.from_json(result.as_json(), source="s"), run_id=LEDGER_RUN_ID, **NO_CHANNELS)
        self.assertEqual(sorted(entry["targets"]), sorted([*d.TARGETS, d.MSVC_TARGET]))
        self.assertEqual(ledger(ledger_text([bh_entry(), entry])).verified[-1].package, CLIENT)
        short = {**entry, "targets": {target: "pass" for target in d.TARGETS}}
        with self.assertRaisesRegex(d.DistributionError, d.MSVC_TARGET):
            ledger(ledger_text([short]))


class BootstrapPublishForge(BootstrapForge, d.PublishForge):
    """A bootstrap Release that starts with no assets; uploads are kept."""

    def __init__(self) -> None:
        super().__init__()
        self.uploads: list[str] = []
        self.stored: dict[str, bytes] = {}

    def list_assets(self, release_id):
        return [d.RemoteAsset(name, len(body), index, f"https://example.invalid/{name}")
                for index, (name, body) in enumerate(sorted(self.stored.items()))]

    def read_asset(self, asset):
        yield self.stored[asset.name]

    def upload_asset(self, release_id, name, path):
        self.uploads.append(name)
        self.stored[name] = path.read_bytes()
        return d.RemoteAsset(name, len(self.stored[name]), 1, f"https://example.invalid/{name}")


class BootstrapUploadTests(unittest.TestCase):
    """Upload rechecks a bootstrap proof from the certificate and requires its
    artifact digests to be the bundle's bytes."""

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)
        self.zip = self.dir / ZIP_NAME
        self.zip.write_bytes(b"client zip bytes")
        self.certificate = json.dumps(bootstrap_certificate(
            artifacts=[{"name": ZIP_NAME, "sha256": d.hashlib.sha256(b"client zip bytes").hexdigest()}])).encode()

    def selection(self) -> tuple[d.Selection, BootstrapPublishForge]:
        forge = BootstrapPublishForge()
        forge.releases = {d.BOOTSTRAP_TAG: boot_release()}
        forge.tags = {d.BOOTSTRAP_TAG: BOOT_SHA}
        gathered = d.gather_facts("workflow_dispatch", {"inputs": {"tag": d.BOOTSTRAP_TAG}}, source="event.json",
                                  repository=d.CANONICAL_REPOSITORY, forge=forge, checkout_commit=BOOT_SHA,
                                  tagged=WORKSPACE, certificate=self.certificate)
        result = d.select_release(gathered, policies(approve(POLICY_TEXT, CLIENT)), WORKSPACE)
        self.assertEqual(result.record["publication_proof"]["kind"], "client-bootstrap")
        return d.Selection.from_json(result.as_json(), source="s"), forge

    def test_preflight_records_the_bootstrap_proof(self) -> None:
        selection, forge = self.selection()
        self.assertEqual(selection.record["publication_proof"]["artifacts"][0]["name"], ZIP_NAME)
        self.assertNotIn(f"r2 {d.BOOTSTRAP_TAG}", forge.calls)
        self.assertNotIn(f"proposal {BOOT_SHA}", forge.calls)

    def test_upload_refuses_assets_the_certificate_does_not_name(self) -> None:
        selection, forge = self.selection()
        assets = {name: self.dir / name for name in d.bundle_assets(selection)}
        for name, path in assets.items():
            if name != ZIP_NAME:
                path.write_bytes(name.encode())
        self.zip.write_bytes(b"rebuilt, different bytes")
        with self.assertRaisesRegex(d.DistributionError, f"asset {re.escape(ZIP_NAME)}: is not the bootstrap certificate's artifact"):
            d.publish_release_assets(selection, assets, forge, lambda: policy(approve(POLICY_TEXT, CLIENT), "current"),
                                     fresh_rebuild=True, certificate=self.certificate)
        # Without the certificate nothing proves the bootstrap Release.
        with self.assertRaisesRegex(d.DistributionError, "no evidence-client authorization records a published Release"):
            d.publish_release_assets(selection, assets, forge, lambda: policy(approve(POLICY_TEXT, CLIENT), "current"),
                                     fresh_rebuild=True, certificate=None)
        self.assertEqual(forge.uploads, [])
        self.zip.write_bytes(b"client zip bytes")
        d.publish_release_assets(selection, assets, forge, lambda: policy(approve(POLICY_TEXT, CLIENT), "current"),
                                 fresh_rebuild=True, certificate=self.certificate)
        self.assertEqual(sorted(forge.uploads), sorted(assets))


def client_plan() -> dict:
    """The real bh plan rewritten for the evidence client's five targets: the
    four tarballs plus the MSVC ZIP, whose executable dist names by its
    command and stores with `.exe`."""
    plan = json.loads(PLAN_BH.read_text(encoding="utf-8").replace("biscuit-hash-cli", CLIENT))
    for artifact in plan["artifacts"].values():
        for asset in artifact.get("assets", []):
            if asset["kind"] == "executable":
                asset.update(name="evidence-client", path="evidence-client")
    linux = f"{CLIENT}-x86_64-unknown-linux-gnu.tar.xz"
    windows = json.loads(json.dumps(plan["artifacts"][linux]))
    windows.update(name=ZIP_NAME, target_triples=[d.MSVC_TARGET], checksum=f"{ZIP_NAME}.sha256")
    for asset in windows["assets"]:
        if asset["kind"] == "executable":
            asset["path"] = "evidence-client.exe"
    plan["artifacts"][ZIP_NAME] = windows
    plan["artifacts"][f"{ZIP_NAME}.sha256"] = dict(plan["artifacts"][f"{linux}.sha256"], name=f"{ZIP_NAME}.sha256",
                                                    target_triples=[d.MSVC_TARGET])
    plan["releases"][0]["artifacts"] += [ZIP_NAME, f"{ZIP_NAME}.sha256"]
    return plan


def write_assets(selection: d.Selection, directory: Path) -> list[dict]:
    """Faked dist outputs for every asset `selection` publishes, with dist's
    checksum files, plus the provenance record; returns the build
    environments."""
    lines = []
    names = sorted(n for n in d.expected_release_assets(selection) if n != "sha256.sum" and not n.endswith(".sha256"))
    for index, name in enumerate(names):
        (directory / name).write_bytes(name.encode() * (index + 1))
        if name.endswith((".tar.xz", ".zip")):
            digit = "0123456789"[index % 10]
            lines.append(sum_line(name, digit))
            (directory / f"{name}.sha256").write_text(sum_line(name, digit))
    lines.append(sum_line(f"{selection.package}-installer.sh", "a"))
    (directory / "sha256.sum").write_text("".join(lines))
    environments = [build_env(target) for target in selection.targets]
    record = d.build_provenance(selection, client_plan(), directory, environments)
    (directory / d.PROVENANCE_NAME).write_bytes(d.render_json(record))
    return environments


def boot_selection(text: str = POLICY_TEXT, workspace: d.Workspace = WORKSPACE, commit: str = BOOT_SHA) -> d.Selection:
    result = d.select_bootstrap(policy(text, "current", workspace), workspace, commit)
    return d.Selection.from_json(result.as_json(), source="bootstrap selection")


class ClientApprovalTests(unittest.TestCase):
    """The committed policy approves the evidence client with every channel
    disabled; no other package is approved, widened, or exempted."""

    def test_the_real_policy_selects_the_client_with_no_channel(self) -> None:
        result = d.select_release(facts(d.BOOTSTRAP_TAG), policies(POLICY_TEXT), WORKSPACE)
        self.assertEqual(result.status, d.SELECTED)
        self.assertEqual((result.record["channels"], result.record["revoked_channels"], result.record["formula_update"]),
                         ({}, [], False))
        self.assertEqual(result.record["targets"], [*d.TARGETS, d.MSVC_TARGET])
        d.check_policy_rollout(policy(POLICY_TEXT), d.load_rollout(REPO / d.ROLLOUT_LEDGER))
        entry = d.rollout_candidate(d.Selection.from_json(result.as_json(), source="s"), run_id=LEDGER_RUN_ID, **NO_CHANNELS)
        self.assertEqual((entry["channels"]["brew"], entry["channels"]["binstall"]), ("disabled", "disabled"))

    def test_the_real_policy_still_ignores_every_other_release(self) -> None:
        for package in d.ROSTER:
            if package not in (CLIENT, PLANNER):
                with self.subTest(package=package):
                    tag = f"{package}-v{WORKSPACE.packages[package].version}"
                    result = d.select_release(facts(tag), policies(POLICY_TEXT), WORKSPACE)
                    self.assertEqual(result.status, d.IGNORED)

    def test_no_other_package_gains_a_windows_target(self) -> None:
        for package in d.ROSTER:
            if package == CLIENT:
                continue
            with self.subTest(package=package):
                selection = selection_for(package)
                self.assertEqual(selection.targets, list(d.TARGETS))
                self.assertNotIn("targets =", d.render_dist_config(selection).overlay)
                self.assertFalse(any(name.endswith(".zip") for name in d.expected_release_assets(selection)))
                with self.assertRaisesRegex(d.DistributionError, "targets: must be"):
                    d.Selection.from_json({**selection.record, "targets": [*d.TARGETS, d.MSVC_TARGET]}, source="s")
        overlay = d.render_dist_config(selection_for(CLIENT)).overlay
        self.assertIn(f'targets = {json.dumps([*d.TARGETS, d.MSVC_TARGET])}', overlay)

    def test_the_real_build_images_pin_the_windows_runner(self) -> None:
        images = d.load_json(BUILD_IMAGES.read_bytes(), source="images")
        matrix = d.build_matrix(selection_for(CLIENT), images, source="images")
        self.assertEqual(matrix[-1], {"target": d.MSVC_TARGET, "runner": "windows-2022", "os": "windows"})
        self.assertEqual([entry["target"] for entry in d.build_matrix(selection_for("biscuit-hash-cli"), images, source="images")],
                         list(d.TARGETS))


class PlannerRegistrationTests(unittest.TestCase):
    """The CI planner is registered like the evidence client: approved for
    GitHub Release assets only, for the four default targets with no Windows
    asset, and release-eligible, so publication can produce the assets the
    planner pin names."""

    def planner_facts(self) -> d.ReleaseFacts:
        return facts(f"{PLANNER}-v{WORKSPACE.packages[PLANNER].version}")

    def test_the_real_policy_selects_the_planner_with_no_channel_and_four_targets(self) -> None:
        result = d.select_release(self.planner_facts(), policies(POLICY_TEXT), WORKSPACE)
        self.assertEqual(result.status, d.SELECTED)
        self.assertEqual((result.record["command"], result.record["channels"], result.record["formula_update"]),
                         ("ci-planner", {}, False))
        self.assertEqual(result.record["targets"], list(d.TARGETS))
        self.assertNotIn(d.MSVC_TARGET, result.record["targets"])
        selection = d.Selection.from_json(result.as_json(), source="s")
        self.assertEqual(d.installer_targets(selection), list(d.TARGETS))
        self.assertFalse(any(name.endswith(".zip") for name in d.expected_release_assets(selection)))
        self.assertEqual(d.expected_release_assets(selection),
                         {f"{PLANNER}-installer.sh", "sha256.sum"}
                         | {f"{PLANNER}-{target}.tar.xz" for target in d.TARGETS}
                         | {f"{PLANNER}-{target}.tar.xz.sha256" for target in d.TARGETS})
        with self.assertRaisesRegex(d.DistributionError, "targets: must be"):
            d.Selection.from_json({**result.as_json(), "targets": [*d.TARGETS, d.MSVC_TARGET]}, source="s")
        entry = d.rollout_candidate(selection, run_id=LEDGER_RUN_ID, **NO_CHANNELS)
        self.assertEqual(sorted(entry["targets"]), sorted(d.TARGETS))
        self.assertEqual((entry["channels"]["brew"], entry["channels"]["binstall"]), ("disabled", "disabled"))

    def test_no_package_manager_channel_is_accepted(self) -> None:
        for channel in ("brew", "binstall", "npm", "uv"):
            with self.subTest(channel=channel), self.assertRaisesRegex(d.DistributionError, "GitHub Release assets only"):
                d.select_release(self.planner_facts(), policies(approve(POLICY_TEXT, PLANNER, **{channel: "true"})),
                                 WORKSPACE)
            with self.subTest(verify=channel), self.assertRaisesRegex(d.DistributionError, "GitHub Release assets only"):
                d.select_verification(PLANNER, WORKSPACE, TAG_SHA, {channel: PLANNER})
        with self.assertRaisesRegex(d.DistributionError, "package.metadata.binstall: must be absent"):
            d.select_release(self.planner_facts(), policies(POLICY_TEXT), with_package(PLANNER, metadata=ENABLED_BINSTALL))

    def test_tagged_and_current_policies_must_both_approve(self) -> None:
        unapproved = edit_entry(POLICY_TEXT, PLANNER, "approved", "false")
        self.assertEqual(d.select_release(self.planner_facts(), policies(unapproved, current=POLICY_TEXT),
                                          WORKSPACE).status, d.IGNORED)
        with self.assertRaisesRegex(d.DistributionError, "approval was revoked"):
            d.select_release(self.planner_facts(), policies(POLICY_TEXT, current=unapproved), WORKSPACE)

    def test_the_ledger_tracks_the_planner_without_the_first_chain(self) -> None:
        real = d.load_rollout(REPO / d.ROLLOUT_LEDGER)
        self.assertIn(("live-release", PLANNER), real.pending)
        self.assertIsNone(d.check_rollout(PLANNER, real))
        d.check_policy_rollout(policy(POLICY_TEXT), real)

    def test_the_release_and_distribution_rosters_agree(self) -> None:
        import release_path

        shipped = release_path.load_release_config((REPO / "release-plz.toml").read_text(encoding="utf-8"))
        self.assertEqual(shipped.enabled, release_path.APPROVED_RELEASE_SET)
        approved = {name for name, entry in policy(POLICY_TEXT).entries.items() if entry.approved}
        # A distribution-approved package that release-plz never tags could
        # never produce the assets a pin names.
        self.assertLessEqual(approved, set(release_path.APPROVED_RELEASE_SET))
        self.assertLessEqual(d.ASSETS_ONLY, approved)
        self.assertIn(PLANNER, release_path.APPROVED_RELEASE_SET)
        self.assertEqual(d.ROSTER[PLANNER], "ci-planner")


class ClientPlanTests(unittest.TestCase):
    """The client's plan carries the MSVC ZIP; each edit is refused."""

    def setUp(self) -> None:
        self.plan = client_plan()
        self.selection = selection_for(CLIENT)

    def test_the_five_target_plan_is_valid(self) -> None:
        d.validate_plan(self.selection, self.plan)
        d.validate_plan(boot_selection(), self.plan)

    def test_each_windows_edit_is_refused(self) -> None:
        exe = lambda p: [a for a in p["artifacts"][ZIP_NAME]["assets"] if a["kind"] == "executable"][0]  # noqa: E731
        cases = (
            (lambda p: exe(p).update(path="evidence-client"), "must be 'evidence-client.exe'"),
            (lambda p: exe(p).update(path="bin/evidence-client.exe"), "must be a single file name"),
            (lambda p: exe(p).update(path="..\\evidence-client.exe"), "must be a single file name"),
            (lambda p: p["artifacts"][ZIP_NAME].update(target_triples=["x86_64-pc-windows-gnu"]), "target_triples: must be"),
            (lambda p: p["releases"][0]["artifacts"].remove(ZIP_NAME), f"missing ['{ZIP_NAME}']"),
            (lambda p: p["artifacts"][ZIP_NAME].update(checksum="sha256.sum"), "checksum: must be"),
            (lambda p: p["artifacts"][f"{CLIENT}-installer.sh"]["target_triples"].append(d.MSVC_TARGET), "must cover exactly"),
        )
        for edit, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                d.validate_plan(self.selection, edited(self.plan, edit))
        # A Unix tarball keeps its executable's bare name.
        tar = f"{CLIENT}-x86_64-unknown-linux-gnu.tar.xz"
        bare = edited(self.plan, lambda p: [a for a in p["artifacts"][tar]["assets"] if a["kind"] == "executable"][0]
                      .update(path="evidence-client.exe"))
        with self.assertRaisesRegex(d.DistributionError, "must be 'evidence-client'"):
            d.validate_plan(self.selection, bare)

    def test_a_missing_zip_is_a_visible_provenance_failure(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            write_assets(self.selection, Path(tmp))
            (Path(tmp) / ZIP_NAME).unlink()
            with self.assertRaisesRegex(d.DistributionError, re.escape(f"missing ['{ZIP_NAME}']")):
                d.build_provenance(self.selection, self.plan, Path(tmp), [build_env(t) for t in self.selection.targets])


class BootstrapSelectionTests(unittest.TestCase):
    """`bootstrap-select`: the pre-tag build of the bootstrap tag, whose
    bundle a later release preflight of that tag accepts."""

    def test_the_selection_matches_the_release_preflights_bundle_identity(self) -> None:
        selection = boot_selection()
        self.assertEqual((selection.mode, selection.publishable, selection.tag, selection.commit, selection.release),
                         ("bootstrap", True, d.BOOTSTRAP_TAG, BOOT_SHA, None))
        release_record = d.select_release(facts(d.BOOTSTRAP_TAG, tag_commit=BOOT_SHA, checkout_commit=BOOT_SHA,
                                                publication_proof=r2(d.BOOTSTRAP_TAG, head=BOOT_SHA)),
                                          policies(POLICY_TEXT), WORKSPACE).as_json()
        for key in d.BUNDLE_IDENTITY:
            self.assertEqual(selection.record[key], release_record[key], key)

    def test_a_bootstrap_bundle_is_reused_by_the_tags_release_selection(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            assets, bundle = Path(tmp) / "assets", Path(tmp) / "bundle"
            assets.mkdir()
            environments = write_assets(boot_selection(), assets)
            d.write_bundle(boot_selection(), client_plan(), assets, environments, RUN_ID, bundle)
            fresh = d.Selection.from_json(d.select_release(
                facts(d.BOOTSTRAP_TAG, tag_commit=BOOT_SHA, checkout_commit=BOOT_SHA,
                      publication_proof=r2(d.BOOTSTRAP_TAG, head=BOOT_SHA)),
                policies(POLICY_TEXT), WORKSPACE).as_json(), source="s")
            found = d.check_bundle(bundle, fresh, current_run_id=RUN_ID + 1, run=run_document(), jobs=jobs_document())
            self.assertEqual(found.run_id, RUN_ID)

    def test_refusals(self) -> None:
        unapproved = edit_entry(POLICY_TEXT, CLIENT, "approved", "false")
        cases = (
            (lambda: boot_selection(unapproved), "approved: must be true to bootstrap the client"),
            (lambda: boot_selection(edit_entry(POLICY_TEXT, CLIENT, "brew", "true")), "ships GitHub Release assets only"),
            (lambda: boot_selection(workspace=with_package(CLIENT, version="0.2.0")), "only evidence-client-cli-v0.1.0 is bootstrapped"),
            (lambda: boot_selection(workspace=with_package(CLIENT, metadata=ENABLED_BINSTALL)), "package.metadata.binstall: must be absent"),
            (lambda: boot_selection(commit="main"), "--checkout-commit: must be a full 40-digit commit SHA"),
        )
        for build, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                build()

    def test_a_bootstrap_selection_is_never_published_or_rolled_out(self) -> None:
        selection = boot_selection()
        with self.assertRaisesRegex(d.DistributionError, "is 'bootstrap'; only a publishable release or recovery selection"):
            d.publish_release_assets(selection, {}, BootstrapPublishForge(), lambda: policy(POLICY_TEXT), fresh_rebuild=False)


def plan_document(head: str = BOOT_SHA, cells: list | None = None) -> bytes:
    if cells is None:
        cells = [{"package": CLIENT, "environment": "ubuntu-latest", "gate": "lint"}]
        cells += [{"package": CLIENT, "environment": env, "gate": "L1"} for env in d.BOOTSTRAP_ENVIRONMENTS]
    return d.render_json({"schema_version": 3, "head": head, "base": "0" * 40, "cells": cells})


def accepted_cells(*environments: str) -> list:
    chosen = environments or d.BOOTSTRAP_ENVIRONMENTS
    return [{"package": CLIENT, "environment": env, "gate": "L1", "outcome": "pass",
             "evidence": {"ref": f"refs/notes/ci-local/{env}", "observation": f"obs-{env}"}}
            for env in chosen]


def ci_run(**changes) -> dict:
    run = {"id": 4242, "path": ".github/workflows/ci.yml@refs/heads/main", "repository": {"full_name": d.CANONICAL_REPOSITORY},
           "head_branch": "main", "event": "push", "head_sha": BOOT_SHA, "status": "completed", "conclusion": "success"}
    run.update(changes)
    return run


class BootstrapCertificateTests(unittest.TestCase):
    """The certificate the bootstrap verify job writes from the old verifier's
    accepted cells and the bootstrap bundle, before the tag exists."""

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)
        assets = self.dir / "assets"
        assets.mkdir()
        self.selection = boot_selection()
        environments = write_assets(self.selection, assets)
        self.bundle = self.dir / "bundle"
        d.write_bundle(self.selection, client_plan(), assets, environments, RUN_ID, self.bundle)

    def certify(self, **changes):
        values = dict(plan=plan_document(), plan_source="plan.json", accepted=accepted_cells(), accepted_source="accepted.json",
                      note_refs=[NOTE_REF], bundle=self.bundle, run_id=BOOT_RUN, run_attempt=2, release_app=BOT, ci_run=ci_run())
        values.update(changes)
        selection = values.pop("selection", self.selection)
        return d.bootstrap_certificate(selection, **values)

    def test_the_control_certificate_binds_plan_cells_notes_and_every_bundle_asset(self) -> None:
        certificate = self.certify()
        self.assertEqual(set(certificate), d.BOOTSTRAP_CERTIFICATE_FIELDS)
        self.assertEqual(certificate["old_verifier"]["plan_sha256"], d.hashlib.sha256(plan_document()).hexdigest())
        self.assertEqual(certificate["old_verifier"]["selected_ids"], sorted(
            [f"{CLIENT}/ubuntu-latest/lint=ci-run:4242"]
            + [f"{CLIENT}/{env}/L1=obs-{env}" for env in d.BOOTSTRAP_ENVIRONMENTS]))
        self.assertEqual(certificate["old_verifier"]["note_refs"], [NOTE_REF])
        names = [artifact["name"] for artifact in certificate["artifacts"]]
        self.assertEqual(names, sorted(d.bundle_assets(self.selection)))
        self.assertIn(ZIP_NAME, names)
        zip_digest = d.hashlib.sha256((self.bundle / "assets" / ZIP_NAME).read_bytes()).hexdigest()
        self.assertIn({"name": ZIP_NAME, "sha256": zip_digest}, certificate["artifacts"])
        self.assertEqual((certificate["run"], certificate["source_commit"], certificate["release_app"]),
                         ({"id": BOOT_RUN, "attempt": 2}, BOOT_SHA, BOT))

    def test_the_certificate_proves_the_release_and_its_bundle_uploads(self) -> None:
        body = d.render_json(self.certify())
        forge = BootstrapPublishForge()
        forge.releases = {d.BOOTSTRAP_TAG: boot_release()}
        forge.tags = {d.BOOTSTRAP_TAG: BOOT_SHA}
        gathered = d.gather_facts("release", {"action": "published", "repository": {"full_name": d.CANONICAL_REPOSITORY},
                                              "release": {"tag_name": d.BOOTSTRAP_TAG, "id": 77, "draft": False, "prerelease": False,
                                                          "html_url": "u", "author": {"login": BOT}}},
                                  source="event.json", repository=d.CANONICAL_REPOSITORY, forge=forge,
                                  checkout_commit=BOOT_SHA, tagged=WORKSPACE, certificate=body)
        result = d.select_release(gathered, policies(POLICY_TEXT), WORKSPACE)
        fresh = d.Selection.from_json(result.as_json(), source="s")
        bundle = d.check_bundle(self.bundle, fresh, current_run_id=BOOT_RUN, run=run_document(), jobs=jobs_document())
        d.publish_release_assets(fresh, bundle.assets, forge, lambda: policy(POLICY_TEXT), fresh_rebuild=False, certificate=body)
        self.assertEqual(sorted(forge.uploads), sorted(d.bundle_assets(fresh)))
        self.assertEqual(forge.uploads[-1], d.PROVENANCE_NAME)

    def test_unproven_cells_are_refused_and_named(self) -> None:
        cases = (
            (dict(accepted=accepted_cells("ubuntu-latest", "macos-latest")), f"['{CLIENT}/windows-latest/L1', '{CLIENT}/wsl2-ubuntu/L1']"),
            (dict(ci_run=None), f"['{CLIENT}/ubuntu-latest/lint']"),
            (dict(accepted=[dict(accepted_cells()[0], outcome="fail")]), "an accepted cell passed"),
            (dict(accepted={"cells": []}), "must be the old verifier's accepted-cell list"),
        )
        for change, message in cases:
            with self.subTest(change=change), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                self.certify(**change)

    def test_the_ci_run_must_be_mains_successful_push_at_the_commit(self) -> None:
        for change, message in ((dict(event="pull_request"), "event: must be 'push'"),
                                (dict(head_sha="8" * 40), "head_sha: must be"),
                                (dict(conclusion="failure"), "conclusion: must be 'success'"),
                                (dict(head_branch="feature"), "head_branch: must be 'main'"),
                                (dict(path=".github/workflows/release-plz.yml"), "is '.github/workflows/release-plz.yml', not")):
            with self.subTest(change=change), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                self.certify(ci_run=ci_run(**change))

    def test_the_plan_must_cover_four_environments_at_the_commit(self) -> None:
        three = [{"package": CLIENT, "environment": env, "gate": "L1"} for env in d.BOOTSTRAP_ENVIRONMENTS[:3]]
        cases = (
            (dict(plan=plan_document(cells=three)), "plans no evidence-client-cli cell on ['wsl2-ubuntu']"),
            (dict(plan=plan_document(head="8" * 40)), "head: must be the bootstrap commit"),
            (dict(plan=plan_document(cells=[{"package": CLIENT, "environment": "ubuntu-latest", "gate": "fuzz"}])), "no bootstrap verifier proves"),
            (dict(plan=b"{"), "plan.json"),
        )
        for change, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                self.certify(**change)

    def test_other_inputs_are_refused(self) -> None:
        cases = (
            (dict(note_refs=[]), "at least one final note ref"),
            (dict(note_refs=["refs/notes/ci-local/macos-latest"]), "must be `<refs/notes/...>@<sha>`"),
            (dict(selection=selection_for(CLIENT)), "only the evidence-client-cli-v0.1.0 bootstrap build is certified"),
        )
        for change, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                self.certify(**change)
        with self.assertRaises(d.PendingSetup):
            self.certify(release_app=" ")
        # A bundle missing an asset is a visible failure, never a shorter certificate.
        (self.bundle / "assets" / ZIP_NAME).unlink()
        with self.assertRaisesRegex(d.DistributionError, re.escape(f"missing ['{ZIP_NAME}']")):
            self.certify()


def run_listing(*runs: dict) -> dict:
    return {"total_count": len(runs), "workflow_runs": list(runs)}


def listed_run(**changes) -> dict:
    run = {"id": BOOT_RUN, "head_sha": BOOT_SHA, "event": "workflow_dispatch", "head_branch": "main", "status": "completed",
           "conclusion": "success", "repository": {"full_name": d.CANONICAL_REPOSITORY},
           "path": f"{d.BOOTSTRAP_WORKFLOW}"}
    run.update(changes)
    return run


class BootstrapRunTests(unittest.TestCase):
    """`bootstrap-run` finds the bootstrap dispatch from GitHub's run listing."""

    def test_the_one_successful_or_running_dispatch_at_the_commit(self) -> None:
        listing = run_listing(listed_run(), listed_run(id=1, conclusion="failure"), listed_run(id=2, head_sha="8" * 40))
        self.assertEqual(d.bootstrap_run(listing, BOOT_SHA, source="runs"), (BOOT_RUN, True))
        running = run_listing(listed_run(status="in_progress", conclusion=None))
        self.assertEqual(d.bootstrap_run(running, BOOT_SHA, source="runs"), (BOOT_RUN, False))

    def test_none_two_or_a_foreign_run_is_refused(self) -> None:
        cases = (
            (run_listing(), "found 0"),
            (run_listing(listed_run(conclusion="failure")), "found 0"),
            (run_listing(listed_run(), listed_run(id=BOOT_RUN + 1)), "found 2"),
            (run_listing(listed_run(head_branch="feature")), "head_branch: must be 'main'"),
            (run_listing(listed_run(event="push")), "event: must be 'workflow_dispatch'"),
            (run_listing(listed_run(path=".github/workflows/ci.yml")), "not .github/workflows/evidence-client-bootstrap.yml"),
            (run_listing(listed_run(repository={"full_name": "someone/fork"})), "repository.full_name: must be"),
            ({"runs": []}, "workflow_runs: is required"),
        )
        for listing, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                d.bootstrap_run(listing, BOOT_SHA, source="runs")


class BootstrapCommandTests(unittest.TestCase):
    """CLI wiring for bootstrap-select, bootstrap-run, and bootstrap-certificate."""

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)
        (self.dir / "metadata.json").write_text(METADATA, encoding="utf-8")

    def run_main(self, *argv: str, env: dict | None = None) -> tuple[int, dict, str]:
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = d.main(list(argv), env=env or {})
        return code, json.loads(out.getvalue()), err.getvalue()

    def write(self, name: str, value) -> Path:
        path = self.dir / name
        path.write_bytes(value if isinstance(value, bytes) else d.render_json(value))
        return path

    def test_select_run_and_certificate_commands(self) -> None:
        code, record, _ = self.run_main("bootstrap-select", "--root", str(REPO), "--metadata", str(self.dir / "metadata.json"),
                                        "--checkout-commit", BOOT_SHA, "--output", str(self.dir / "selection.json"))
        self.assertEqual((code, record["mode"], record["tag"], len(record["build_matrix"])), (0, "bootstrap", d.BOOTSTRAP_TAG, 5))
        code, _, err = self.run_main("bootstrap-select", "--root", str(REPO), "--metadata", str(self.dir / "metadata.json"),
                                     "--checkout-commit", BOOT_SHA, "--policy",
                                     str(self.write("p.yaml", edit_entry(POLICY_TEXT, CLIENT, "approved", "false").encode())))
        self.assertEqual(code, 2)
        self.assertIn("must be true to bootstrap the client", err)

        code, found, _ = self.run_main("bootstrap-run", "--runs", str(self.write("runs.json", run_listing(listed_run()))),
                                       "--commit", BOOT_SHA)
        self.assertEqual((code, found), (0, {"run_id": BOOT_RUN, "completed": True}))
        code, _, err = self.run_main("bootstrap-run", "--runs", str(self.dir / "runs.json"), "--commit", "8" * 40)
        self.assertEqual(code, 2)
        self.assertIn("found 0", err)

        selection = d.Selection.from_json(record, source="s")
        assets = self.dir / "assets"
        assets.mkdir()
        environments = write_assets(selection, assets)
        d.write_bundle(selection, client_plan(), assets, environments, RUN_ID, self.dir / "bundle")
        args = ("bootstrap-certificate", "--selection", str(self.dir / "selection.json"),
                "--plan", str(self.write("plan.json", plan_document())), "--accepted", str(self.write("accepted.json", accepted_cells())),
                "--ci-run", str(self.write("ci-run.json", ci_run())), "--note-ref", NOTE_REF, "--bundle", str(self.dir / "bundle"),
                "--run-id", str(BOOT_RUN), "--run-attempt", "2", "--output", str(self.dir / "certificate.json"))
        code, certificate, _ = self.run_main(*args, env={"RELEASE_APP_BOT_LOGIN": BOT})
        self.assertEqual((code, certificate["kind"]), (0, d.BOOTSTRAP_CERTIFICATE_KIND))
        self.assertEqual((self.dir / "certificate.json").read_bytes(), d.render_json(certificate))
        code, out, err = self.run_main(*args)
        self.assertEqual((code, out["status"]), (3, d.PENDING_SETUP))
        self.assertIn("RELEASE_APP_BOT_LOGIN", err)


def offline_main(root: Path, *, metadata: Path | None = None, **_) -> d.MainPolicy:
    """`read_main_policy` without Git: `root` as main already checked out,
    with the real ledger. `ReadMainPolicyTests` covers the fetch."""
    workspace = d._workspace(root, metadata)
    return d.MainPolicy("0" * 40, d.load_policy(root / "docs/deployment.yaml", workspace),
                        d.load_rollout(REPO / d.ROLLOUT_LEDGER))


class NewCommandTests(unittest.TestCase):
    """CLI wiring for verify-select, build-matrix, bundle, check-bundle, and
    publish's refusals; the matrices run in-process above."""

    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.dir = Path(self.tmp.name)
        (self.dir / "metadata.json").write_text(METADATA, encoding="utf-8")
        self.enterContext(mock.patch.object(d, "read_main_policy", offline_main))

    def run_main(self, *argv: str, env: dict | None = None) -> tuple[int, dict, str]:
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = d.main(list(argv), env={"GITHUB_REPOSITORY": d.CANONICAL_REPOSITORY} if env is None else env)
        return code, json.loads(out.getvalue()), err.getvalue()

    def verify_select(self, *extra: str) -> tuple[int, dict, str]:
        return self.run_main("verify-select", "--root", str(REPO), "--metadata", str(self.dir / "metadata.json"),
                             "--checkout-commit", TAG_SHA, *extra)

    def write(self, name: str, value) -> Path:
        (self.dir / name).write_bytes(d.render_json(value))
        return self.dir / name

    def test_verify_select_and_build_matrix(self) -> None:
        code, record, _ = self.verify_select("--package", "biscuit-hash-cli", "--brew", "bh", "--output", str(self.dir / "verify.json"))
        self.assertEqual((code, record["mode"], record["publishable"], record["channels"]), (0, "verify", False, {"brew": "bh"}))
        code, out, _ = self.run_main("build-matrix", "--selection", str(self.dir / "verify.json"), "--images", str(BUILD_IMAGES))
        self.assertEqual((code, [e["runner"] for e in out["build_matrix"]]), (0, ["macos-15", "macos-15-intel", "ubuntu-22.04-arm", "ubuntu-22.04"]))
        self.assertEqual(list(out), ["build_matrix"])
        linux = ("build-matrix", "--images", str(BUILD_IMAGES), "--linux-only", "--selection")
        code, out, _ = self.run_main(*linux, str(self.dir / "verify.json"))
        self.assertEqual((code, [e["runner"] for e in out["build_matrix"]]), (0, ["ubuntu-22.04-arm", "ubuntu-22.04"]))
        code, _, err = self.run_main(*linux, str(self.write("release.json", {**record, "mode": "release", "publishable": True})))
        self.assertEqual(code, 2)
        self.assertIn("--linux-only: applies to a verification build only", err)

        code, out, err = self.verify_select("--package", "biscuit-hash")
        self.assertEqual((code, out["status"]), (2, "invalid"))
        self.assertIn("--package: 'biscuit-hash' is not one of the packages that ship a binary", err)
        code, _, err = self.verify_select("--package", "biscuit-hash-cli", "--binstall")
        self.assertEqual(code, 2)
        self.assertIn("while the binstall channel is enabled", err)
        images = d.load_json(BUILD_IMAGES.read_bytes(), source="i")
        images["targets"]["x86_64-unknown-linux-gnu"]["runner"] = " "
        code, _, err = self.run_main("build-matrix", "--selection", str(self.dir / "verify.json"), "--images", str(self.write("images.json", images)))
        self.assertEqual(code, 2)
        self.assertIn("images.json: targets.x86_64-unknown-linux-gnu.runner: must not be empty", err)

    def test_bundle_and_check_bundle(self) -> None:
        prov = built_assets(self)
        selection = self.write("selection.json", prov.selection.record)
        envs = []
        for env in prov.environments:
            envs += ["--build-env", str(self.write(f"{env['target']}.json", env))]
        bundle = self.dir / "bundle"
        base = ("bundle", "--selection", str(selection), "--plan", str(PLAN_BH), "--assets-dir", str(prov.assets), *envs)
        code, out, err = self.run_main(*base, "--run-id", "x1", "--output-dir", str(bundle))
        self.assertEqual(code, 2)
        self.assertIn("--run-id: must be a positive workflow run id, found 'x1'", err)
        self.assertFalse(bundle.exists())
        code, out, _ = self.run_main(*base, "--run-id", str(RUN_ID), "--output-dir", str(bundle))
        self.assertEqual((code, out["status"], out["run_id"]), (0, "bundled", RUN_ID))

        check = ("check-bundle", "--bundle", str(bundle), "--selection", str(selection))
        code, out, _ = self.run_main(*check, "--current-run-id", str(RUN_ID))
        self.assertEqual((code, out["status"], out["reused"], len(out["assets"])), (0, "valid", False, 11))
        code, out, err = self.run_main(*check, "--current-run-id", "2002")
        self.assertEqual(code, 2)
        self.assertIn("a reused bundle needs that run's API documents (--run and --jobs)", err)
        run_docs = ("--run", str(self.write("run.json", run_document())), "--jobs", str(self.write("jobs.json", jobs_document())))
        code, out, _ = self.run_main(*check, "--current-run-id", "2002", *run_docs)
        self.assertEqual((code, out["reused"]), (0, True))
        self.write("jobs.json", jobs_document("cancelled"))
        code, _, err = self.run_main(*check, "--current-run-id", "2002", *run_docs)
        self.assertEqual(code, 2)
        self.assertIn("jobs.json: jobs[1].conclusion: is 'cancelled'", err)

    def current_root(self) -> Path:
        """A default-branch stand-in whose policy approves bh."""
        root = self.dir / "current"
        if root.exists():
            return root
        for relative in ("Cargo.toml", "schematic/schema/Cargo.toml", "darkmatter/dmls/zed-dmls/Cargo.toml"):
            (root / relative).parent.mkdir(parents=True, exist_ok=True)
            (root / relative).write_bytes((REPO / relative).read_bytes())
        (root / "docs").mkdir()
        (root / "docs/deployment.yaml").write_text(approve(POLICY_TEXT, "biscuit-hash-cli"), encoding="utf-8")
        return root

    def publish(self, selection: Path, bundle: Path, env: dict) -> tuple[int, dict, str]:
        return self.run_main("publish", "--selection", str(selection), "--bundle", str(bundle), "--current-root", str(self.current_root()),
                             "--current-metadata", str(self.dir / "metadata.json"), env=env)

    def test_publish_refuses_verification_and_foreign_repositories_before_any_network(self) -> None:
        env = {"GITHUB_REPOSITORY": d.CANONICAL_REPOSITORY, "GITHUB_TOKEN": "t", "RELEASE_APP_BOT_LOGIN": "release-app[bot]"}
        absent = self.dir / "no-bundle"
        with mock.patch.object(d, "GitHubPublishForge", side_effect=AssertionError("no forge")), \
             mock.patch.object(d.urllib.request, "urlopen", side_effect=AssertionError("no network")):
            code, out, err = self.publish(self.write("verify.json", verification().record), absent, env)
            self.assertEqual((code, out["status"]), (2, "invalid"))
            self.assertIn("verify.json: mode: is 'verify'; verification builds are never published", err)
            # A forged flag fails earlier, at the record itself.
            code, _, err = self.publish(self.write("forged.json", verification().record | {"publishable": True}), absent, env)
            self.assertEqual(code, 2)
            self.assertIn("publishable: must be false for mode 'verify'", err)
            release_selection = self.write("release.json", selection_for("biscuit-hash-cli").record)
            for repository in ("someone/fork", ""):
                with self.subTest(repository=repository):
                    code, _, err = self.publish(release_selection, absent, env | {"GITHUB_REPOSITORY": repository})
                    self.assertEqual(code, 2)
                    self.assertIn(f"GITHUB_REPOSITORY: is {repository!r}; only {d.CANONICAL_REPOSITORY} publishes", err)
            code, _, err = self.publish(release_selection, absent, {k: v for k, v in env.items() if k != "GITHUB_TOKEN"})
            self.assertIn("GITHUB_TOKEN: is required", err)

    def test_publish_exit_codes_through_the_command(self) -> None:
        prov = built_assets(self)
        bundle = self.dir / "bundle"
        d.write_bundle(prov.selection, prov.plan, prov.assets, prov.environments, RUN_ID, bundle)
        selection = self.write("release.json", prov.selection.record)
        env = {"GITHUB_REPOSITORY": d.CANONICAL_REPOSITORY, "GITHUB_TOKEN": "t"}
        conflicted = FakePublishForge(prov.selection, {"sha256.sum": b"different"})
        with mock.patch.object(d, "GitHubPublishForge", return_value=conflicted):
            code, out, _ = self.publish(selection, bundle, env)
        self.assertEqual((code, out["status"], out["conflicts"], conflicted.uploads()), (1, "refused", ["sha256.sum"], []))
        pending = FakePublishForge(prov.selection)
        pending.publications[pending.tag] = d.PendingSetup("--evidence-client", "configure it")
        with mock.patch.object(d, "GitHubPublishForge", return_value=pending):
            code, out, _ = self.publish(selection, bundle, env)
        self.assertEqual((code, out["status"], pending.uploads()), (3, "pending-setup", []))
        fresh = FakePublishForge(prov.selection)
        with mock.patch.object(d, "GitHubPublishForge", return_value=fresh) as factory:
            code, out, _ = self.publish(selection, bundle, env)
        self.assertEqual((code, out["status"], out["uploaded"][-1]), (0, "published", d.PROVENANCE_NAME))
        self.assertEqual(factory.call_args.kwargs["repository"], d.CANONICAL_REPOSITORY)



# ---------------------------------------------------------------------------
# Input robustness: one shape matrix per shared validator, then one valid
# control and one invalid shape per wired field, at public results
# ---------------------------------------------------------------------------


ABSENT = object()  # a field missing from its mapping



class FieldValidatorTests(unittest.TestCase):
    """Every shared validator against absent, null, wrong whole type, and
    empty; collections also against one invalid member in a mixed list and
    all-invalid members. The wired-field tests below prove each field reaches
    its validator."""

    def check(self, read, value, message: str | None, expected=None) -> None:
        fields = d.Fields(d.Document("doc", {"k": value} if value is not ABSENT else {}))
        if message is None:
            self.assertEqual(read(fields, ["k"]), value if expected is None else expected)
            return
        with self.assertRaises(d.DistributionError) as caught:
            read(fields, ["k"])
        self.assertRegex(str(caught.exception), r"^doc: k(\[\d+\])?: ")
        self.assertIn(message, str(caught.exception))

    def matrix(self, read, cases) -> None:
        for value, message in cases:
            with self.subTest(value=value):
                self.check(read, value, message)

    def test_required_nonempty_string(self) -> None:
        self.matrix(lambda f, p: f.string(p), (
            ("bh", None), (ABSENT, "k: is required"), (None, "k: must not be null"), (7, "must be a string, found integer"),
            (True, "found boolean"), (["bh"], "found list"), ({}, "found mapping"), ("", "must not be empty"), ("  ", "must not be empty")))

    def test_string_list(self) -> None:
        self.matrix(lambda f, p: f.strings(p, allow_empty=False), (
            (["a", "b"], None), (ABSENT, "k: is required"), (None, "must not be null"), ("a", "must be a list, found string"),
            ({}, "must be a list, found mapping"), ([], "must not be empty"),
            (["a", 7], "k[1]: must be a string, found integer"), (["a", ""], "k[1]: must not be empty"),
            ([7, None], "k[0]: must be a string, found integer"), ([None, None], "k[0]: must not be null")))
        self.check(lambda f, p: f.strings(p, allow_empty=True), [], None)

    def test_record_list(self) -> None:
        self.matrix(lambda f, p: f.records(p, allow_empty=False), (
            ([{"a": 1}], None), (ABSENT, "k: is required"), (None, "must not be null"), ({"a": 1}, "must be a list, found mapping"),
            ("x", "found string"), ([], "must not be empty"),
            ([{"a": 1}, 3], "k[1]: must be a mapping, found integer"), ([None, "x"], "k[0]: must be a mapping, found null")))
        self.check(lambda f, p: f.records(p, allow_empty=True), [], None)

    def test_mapping(self) -> None:
        self.matrix(lambda f, p: f.mapping(p), (
            ({"a": 1}, None), (ABSENT, "k: is required"), (None, "must not be null"), ([], "must be a mapping, found list"),
            ("x", "found string"), (1, "found integer")))
        # An empty mapping is a valid shape (`packages: {}`, no channels); a
        # caller that needs members says so, as build-env `image` does.
        self.check(lambda f, p: f.mapping(p), {}, None)

    def test_boolean(self) -> None:
        self.matrix(lambda f, p: f.boolean(p), (
            (True, None), (False, None), (ABSENT, "k: is required"), (None, "must not be null"),
            ("true", "must be true or false, found string 'true'"), (1, "found integer 1"), ([], "found list"), ("", "found string ''")))
        # Only an absent field takes a default; an explicit null never does.
        self.check(lambda f, p: f.boolean(p, default=False), ABSENT, None, expected=False)
        self.check(lambda f, p: f.boolean(p, default=False), None, "must not be null")

    def test_integer(self) -> None:
        self.matrix(lambda f, p: f.integer(p), (
            (42, None), (ABSENT, "k: is required"), (None, "must not be null"), ("42", "must be an integer, found string"),
            (True, "found boolean"), (4.0, "found number"), ("", "found string")))

    def test_commit_id(self) -> None:
        self.matrix(lambda f, p: f.sha(p), (
            (TAG_SHA, None), (ABSENT, "k: is required"), (None, "must not be null"), (1, "must be a string"),
            ("", "must not be empty"), ("abc123", "full 40-digit commit SHA"), ("A" * 40, "full 40-digit"), ("1" * 41, "full 40-digit")))

    def test_semver(self) -> None:
        read = lambda f, p: str(f.version(p))  # noqa: E731
        self.matrix(read, (
            ("0.1.0", None), ("1.0.0-rc.1", None), (ABSENT, "k: is required"), (None, "must not be null"), (1, "must be a string"),
            ("", "must not be empty"), ("1.2", "complete SemVer"), ("v1.0.0", "complete SemVer"), ("01.0.0", "complete SemVer")))

    def test_asset_name(self) -> None:
        self.matrix(lambda f, p: f.asset_name(p), (
            ("bh", None), ("biscuit-hash-cli-x86_64-apple-darwin.tar.xz", None), (ABSENT, "k: is required"), (None, "must not be null"),
            (7, "must be a string"), ("", "must not be empty"), ("bin/bh", "must be a single file name"),
            ("../bh", "single file name"), ("..", "single file name"), (".", "single file name"), ("a\\b", "single file name")))

    def test_a_wrong_shaped_ancestor_is_located_at_the_ancestor(self) -> None:
        for root, path, message in ((None, ["k"], "doc: must be a mapping, found null"),
                                    ([], ["k"], "doc: must be a mapping, found list"),
                                    ({"r": None}, ["r", "id"], "doc: r: must be a mapping, found null"),
                                    ({"r": {}}, ["r", "a", "b"], "doc: r.a: is required"),
                                    ({"r": {"a": "x"}}, ["r", "a", 0], "doc: r.a: must be a list, found string")):
            with self.subTest(root=root, path=path), self.assertRaises(d.DistributionError) as caught:
                d.Fields(d.Document("doc", root)).string(path)
            self.assertEqual(str(caught.exception), message)
        # A defaulted boolean under a null parent is not silently its default.
        with self.assertRaisesRegex(d.DistributionError, "^doc: r: must be a mapping, found null$"):
            d.Fields(d.Document("doc", {"r": None})).boolean(["r", "approved"], default=False)


class LoaderGapTests(unittest.TestCase):
    """Loader shapes not already in the YAML, JSON, and TOML matrices above."""

    def test_json(self) -> None:
        self.assertEqual(d.load_json('{"n": "\\u00fc\\ud83d\\ude00", "m": "ü"}'.encode("utf-8"), source="j"), {"n": "ü\U0001F600", "m": "ü"})
        for bad, message in (('{"a": -Infinity}', "-Infinity"), (b'{"a": "\xff"}', "can't decode byte 0xff"), ("", "Expecting value"),
                             ('{"a": {"b": 1, "b": 1}}', "duplicate object key 'b'"), ("[1] [2]", "Extra data")):
            with self.subTest(bad=bad), self.assertRaisesRegex(d.DistributionError, "^j: " + re.escape("invalid JSON") + ".*" + re.escape(message)):
                d.load_json(bad, source="j")

    def test_a_null_json_root_where_a_mapping_is_required_is_located(self) -> None:
        for read, source in ((lambda v: d.Selection.from_json(v, source="selection.json"), "selection.json"),
                             (lambda v: d.validate_plan(selection_for("biscuit-hash-cli"), v), "dist plan"),
                             (lambda v: d.remote_assets(v, source="assets.json"), "assets.json"),
                             (lambda v: d.FixtureForge(v, source="forge.json"), "forge.json"),
                             (lambda v: d.load_workspace("null", source="metadata.json"), "metadata.json")):
            with self.subTest(source=source), self.assertRaises(d.DistributionError) as caught:
                read(None)
            self.assertEqual(str(caught.exception), f"{source}: must be a mapping, found null")

    def test_toml(self) -> None:
        self.assertEqual(d.load_toml(b"[workspace]\nexclude = []\n", source="t"), {"workspace": {"exclude": []}})
        self.assertEqual(d.load_toml("# only a comment\n", source="t"), {})
        for bad, message in (("a.b = 1\n[a]\nb = 2\n", "invalid TOML"), ("[a]\nb = 1\n[a.b]\n", "invalid TOML"),
                             ('a = "x"\n[[a]]\n', "invalid TOML"), (b"a = '\xff'\n", "not UTF-8")):
            with self.subTest(bad=bad), self.assertRaisesRegex(d.DistributionError, "^t: " + re.escape(message)):
                d.load_toml(bad, source="t")

    def test_yaml_is_utf8(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, "^doc.yaml: not UTF-8"):
            d.load_yaml(b"packages: {a: '\xff'}\n", source="doc.yaml")


def metadata_with(edit) -> str:
    """The real `cargo metadata` with one edit to biscuit-hash-cli's entry."""
    document = json.loads(METADATA)
    edit(document, next(p for p in document["packages"] if p["name"] == "biscuit-hash-cli"))
    return json.dumps(document)


class WiredFieldTests(unittest.TestCase):
    """Each load-bearing field: the unedited real document is the valid
    control, and one invalid shape proves the field reaches its validator."""

    def assertCases(self, read, cases) -> None:
        for edit, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                read(edit)

    def test_metadata_fields(self) -> None:
        bh_index = [p["name"] for p in json.loads(METADATA)["packages"]].index("biscuit-hash-cli")
        at = f"packages[{bh_index}]"
        load = lambda edit: d.load_workspace(metadata_with(edit), source="m", excluded=EXCLUDED)  # noqa: E731
        self.assertEqual(load(lambda doc, pkg: None).packages["biscuit-hash-cli"], WORKSPACE.packages["biscuit-hash-cli"])
        self.assertCases(load, (
            (lambda doc, pkg: doc.update(workspace_root=None), "m: workspace_root: must not be null"),
            (lambda doc, pkg: doc.update(workspace_members=[]), "m: workspace_members: must not be empty"),
            (lambda doc, pkg: doc.update(packages={}), "m: packages: must be a list, found mapping"),
            (lambda doc, pkg: pkg.update(id=7), f"m: {at}.id: must be a string"),
            (lambda doc, pkg: pkg.update(name=""), f"m: {at}.name: must not be empty"),
            (lambda doc, pkg: pkg.update(manifest_path=None), f"m: {at}.manifest_path: must not be null"),
            (lambda doc, pkg: pkg.update(manifest_path="/elsewhere/Cargo.toml"), f"m: {at}.manifest_path: is outside the workspace root"),
            (lambda doc, pkg: pkg.update(description=7), f"m: {at}.description: must be a string"),
            (lambda doc, pkg: pkg.update(homepage=""), f"m: {at}.homepage: must not be empty"),
            (lambda doc, pkg: pkg.pop("metadata"), f"m: {at}.metadata: is required"),
            (lambda doc, pkg: pkg["targets"][0].update(kind="bin"), f"m: {at}.targets[0].kind: must be a list, found string"),
            (lambda doc, pkg: pkg["targets"][0].update(name=None), f"m: {at}.targets[0].name: must not be null"),
            (lambda doc, pkg: pkg["targets"][0].update({"required-features": None}), f"m: {at}.targets[0].required-features: must not be null"),
            (lambda doc, pkg: pkg["targets"][0].update({"required-features": ["ok", 3]}), f"m: {at}.targets[0].required-features[1]: must be a string"),
            (lambda doc, pkg: doc["packages"].append(dict(pkg)), "duplicate workspace package 'biscuit-hash-cli'"),
        ))

    def test_binstall_settings(self) -> None:
        select = lambda metadata: d.select_verification("biscuit-hash-cli", with_package("biscuit-hash-cli", metadata=metadata), TAG_SHA, {})  # noqa: E731
        disabled = {"binstall": {**d.BINSTALL_URLS, "disabled-strategies": list(d.BINSTALL_DISABLED_STRATEGIES)}}
        self.assertEqual(select(disabled).status, d.SELECTED)
        self.assertCases(select, (
            ({"binstall": None}, "binstall: must not be null"),
            ({"binstall": {**disabled["binstall"], "disabled-strategies": "compile"}}, "disabled-strategies: must be a list, found string"),
            ({"binstall": {**disabled["binstall"], "pkg-fmt": 1}}, "binstall.pkg-fmt: must be a string"),
        ))

    def test_release_event_fields(self) -> None:
        tag = GatherFactsTests.TAG
        gather = lambda edit: d.gather_facts("release", edited(release_event(tag), edit), source="event.json",  # noqa: E731
                                             repository=d.CANONICAL_REPOSITORY, forge=GatherFactsTests().forge(),
                                             checkout_commit=TAG_SHA, tagged=WORKSPACE)
        self.assertEqual(gather(lambda e: None), facts())
        self.assertCases(gather, (
            (lambda e: e.update(action=7), "event.json: action: must be a string"),
            (lambda e: e.update(release=None), "event.json: release: must be a mapping, found null"),
            (lambda e: e["release"].pop("tag_name"), "event.json: release.tag_name: is required"),
            (lambda e: e["release"].update(tag_name=None), "release.tag_name: must not be null"),
            (lambda e: e["release"].update(tag_name=7), "release.tag_name: must be a string"),
            (lambda e: e["release"].update(tag_name=""), "release.tag_name: must not be empty"),
            (lambda e: e["release"].update(tag_name="biscuit-hash-cli-v0.1"), "tag biscuit-hash-cli-v0.1: must be a complete SemVer"),
            (lambda e: e["release"].update(id="42"), "release.id: must be an integer"),
            (lambda e: e["release"].update(prerelease=None), "release.prerelease: must not be null"),
            (lambda e: e["release"].update(html_url=""), "release.html_url: must not be empty"),
            (lambda e: e.update(repository=None), "event.json: repository: must be a mapping, found null"),
        ))
        with self.assertRaisesRegex(d.DistributionError, "^event.json: inputs.tag: must not be empty"):
            d.gather_facts("workflow_dispatch", {"inputs": {"tag": ""}}, source="event.json", repository=d.CANONICAL_REPOSITORY,
                           forge=FakeForge(), checkout_commit=TAG_SHA, tagged=WORKSPACE)

    def test_forge_fixture_fields(self) -> None:
        tag = GatherFactsTests.TAG
        good = {"releases": {tag: release_event(tag)["release"]}, "tags": {tag: TAG_SHA},
                "proposals": {TAG_SHA: {"number": 17, "head_sha": TAG_SHA, "merge_sha": MERGE_SHA}}}

        def read(edit):
            forge = d.FixtureForge(edited(good, edit), source="forge.json")
            return forge.release(tag), forge.tag_commit(tag), forge.proposal(TAG_SHA)

        self.assertEqual(read(lambda f: None), (release(tag), TAG_SHA, d.ProposalProof(17, TAG_SHA, MERGE_SHA)))
        self.assertCases(read, (
            (lambda f: f.pop("proposals"), "forge.json: proposals: is required"),
            (lambda f: f["releases"][tag].update(id=None), f"releases.{tag}.id: must not be null"),
            (lambda f: f["releases"][tag].update(draft="false"), f"releases.{tag}.draft: must be true or false"),
            (lambda f: f["tags"].update({tag: "abc"}), f"tags.{tag}: must be a full 40-digit commit SHA"),
            (lambda f: f["proposals"][TAG_SHA].update(number="17"), "number: must be an integer"),
            (lambda f: f["proposals"][TAG_SHA].update(head_sha=TAG_SHA[:7]), "head_sha: must be a full 40-digit"),
            (lambda f: f["proposals"][TAG_SHA].pop("merge_sha"), "merge_sha: is required"),
            (lambda f: f["proposals"].update({TAG_SHA: "pendng"}), f"proposals.{TAG_SHA}: must be a mapping, found string"),
        ))

    def test_selection_fields(self) -> None:
        record = selection_for("biscuit-hash-cli").record
        load = lambda edit: d.Selection.from_json(edited(record, edit), source="s")  # noqa: E731
        self.assertEqual(load(lambda r: None).record, record)
        self.assertCases(load, (
            # Target identifiers: the whole matrix, at the field every build step reads.
            (lambda r: r.pop("targets"), "s: targets: is required"),
            (lambda r: r.update(targets=None), "s: targets: must not be null"),
            (lambda r: r.update(targets="x86_64-unknown-linux-gnu"), "s: targets: must be a list, found string"),
            (lambda r: r.update(targets=[]), "s: targets: must not be empty"),
            (lambda r: r.update(targets=[d.TARGETS[0], 7]), "s: targets[1]: must be a string"),
            (lambda r: r.update(targets=[7, None]), "s: targets[0]: must be a string"),
            (lambda r: r.update(targets=["x86_64-pc-windows-msvc"]), "s: targets: must be"),
            (lambda r: r.update(targets=list(reversed(d.TARGETS))), "s: targets: must be"),
            (lambda r: r.update(manifest_path=7), "s: manifest_path: must be a string"),
            (lambda r: r.update(version="0.1"), "s: version: must be a complete SemVer"),
            (lambda r: r.update(tag=None), "s: tag: must not be null"),
            (lambda r: r.update(formula_update="false"), "s: formula_update: must be true or false"),
            (lambda r: r.update(channels=None), "s: channels: must not be null"),
            (lambda r: r.update(channels={"brew": ""}), "s: channels.brew: must not be empty"),
        ))

    def test_plan_target_and_asset_path_fields(self) -> None:
        plan = d.load_json(PLAN_BH.read_bytes(), source="plan")
        selection = selection_for("biscuit-hash-cli")
        archive = "biscuit-hash-cli-aarch64-apple-darwin.tar.xz"
        validate = lambda edit: d.validate_plan(selection, edited(plan, edit))  # noqa: E731
        validate(lambda p: None)
        bh = lambda p: next(a for a in p["artifacts"][archive]["assets"] if a["kind"] == "executable")  # noqa: E731
        self.assertCases(validate, (
            (lambda p: p["artifacts"][archive].update(target_triples=[]), f"artifacts.{archive}.target_triples: must not be empty"),
            (lambda p: p["artifacts"][archive].update(target_triples=None), "target_triples: must not be null"),
            (lambda p: bh(p).update(path="../bh"), "path: must be a single file name, found '../bh'"),
            (lambda p: bh(p).update(path="bin/bh"), "path: must be a single file name"),
            (lambda p: bh(p).update(path="bf"), "path: must be 'bh', at the archive's top level"),
            (lambda p: bh(p).pop("path"), "path: is required"),
            (lambda p: bh(p).update(name="/bh"), "name: must be a single file name"),
        ))

    def test_remote_asset_fields(self) -> None:
        good = {"name": "a.tar.xz", "size": 1, "id": 2, "browser_download_url": "https://example.invalid/a", "state": "uploaded"}
        load = lambda edit: d.remote_assets([edited(good, edit)], source="assets.json")  # noqa: E731
        # Unknown GitHub fields (`state`) are ignored.
        self.assertEqual(load(lambda a: None), [d.RemoteAsset("a.tar.xz", 1, 2, "https://example.invalid/a")])
        self.assertCases(load, (
            (lambda a: a.update(name="dir/a.tar.xz"), "assets.json: [0].name: must be a single file name"),
            (lambda a: a.update(name=""), "[0].name: must not be empty"),
            (lambda a: a.update(size=-1), "[0].size: must not be negative"),
            (lambda a: a.update(id="2"), "[0].id: must be an integer"),
            (lambda a: a.update(browser_download_url=None), "[0].browser_download_url: must not be null"),
        ))
        with self.assertRaisesRegex(d.DistributionError, r"^assets.json: \[1\]: must be a mapping, found string"):
            d.remote_assets([good, "b.tar.xz"], source="assets.json")
        with self.assertRaisesRegex(d.DistributionError, r"^assets.json: \[0\]: must be a mapping, found integer"):
            d.remote_assets([1, 2], source="assets.json")

    def test_build_environment_fields(self) -> None:
        prov = ProvenanceTests("test_provenance_is_deterministic_and_complete")
        prov.setUp()
        self.addCleanup(prov.doCleanups)
        envs = prov.environments
        build = lambda last: d.build_provenance(prov.selection, prov.plan, prov.assets, envs[:3] + [last])  # noqa: E731
        build(envs[3])
        self.assertCases(build, (
            ({k: v for k, v in envs[3].items() if k != "target"}, "build environment 3: target: is required"),
            (dict(envs[3], target=None), "build environment 3: target: must not be null"),
            (dict(envs[3], target=""), "build environment 3: target: must not be empty"),
            (dict(envs[3], image={}), "build environment 3: image: must not be empty"),
            (dict(envs[3], rustc=7), "build environment 3: rustc: must be a string"),
        ))
        with self.assertRaisesRegex(d.DistributionError, "^build environment 0: must be a mapping, found null"):
            d.build_provenance(prov.selection, prov.plan, prov.assets, [None])

    def test_root_manifest_exclude_field(self) -> None:
        self.assertEqual(d.excluded_package_names("[workspace]\nmembers = []\n", _read), set())
        for text, message in (("[workspace]\nexclude = \"zed\"\n", "workspace.exclude: must be a list"),
                              ("[workspace]\nexclude = [\"no/such/dir\"]\n", "workspace.exclude[0]: no/such/dir/Cargo.toml does not exist"),
                              ("[workspace]\nexclude = [1]\n", "workspace.exclude[0]: must be a string"),
                              ("workspace = 1\n", "workspace: must be a mapping, found integer"),
                              ("[package]\nname = \"x\"\n", "workspace: is required")):
            with self.subTest(text=text), self.assertRaisesRegex(d.DistributionError, "^Cargo.toml: " + re.escape(message)):
                d.excluded_package_names(text, _read)


class ExceptionContractTests(unittest.TestCase):
    """The only places where absence or emptiness is not an error, and the
    nearby cases that stay errors."""

    def test_an_empty_policy_is_valid_and_ignores_every_release(self) -> None:
        empty = policy("packages: {}\n")
        self.assertEqual(empty.entries, {})
        result = d.select_release(facts(), d.Policies(current=empty, tagged=empty), WORKSPACE)
        self.assertEqual((result.status, result.as_json()["build_matrix"]), (d.IGNORED, []))
        self.assertIn("not approved", result.reason)

    def test_empty_collections_on_a_selected_distribution_are_errors(self) -> None:
        prov = built_assets(self)
        with self.assertRaisesRegex(d.DistributionError, "build environments: must cover"):
            d.build_provenance(prov.selection, prov.plan, prov.assets, [])
        empty_dir = Path(tempfile.mkdtemp())
        self.addCleanup(empty_dir.rmdir)
        with self.assertRaisesRegex(d.DistributionError, "must hold exactly the planned assets; unexpected \\[\\], missing"):
            d.build_provenance(prov.selection, prov.plan, empty_dir, prov.environments)
        forge = FakePublishForge(prov.selection)
        with self.assertRaisesRegex(d.DistributionError, "^assets: must be exactly the bundle's"):
            d.publish_release_assets(prov.selection, {}, forge, lambda: policy(approve(POLICY_TEXT, "biscuit-hash-cli"), "current"), fresh_rebuild=False)
        self.assertEqual(forge.calls, [])

    def test_a_404_is_an_error_for_the_proof_and_the_release_assets(self) -> None:
        tag = GatherFactsTests.TAG
        listing = f"/repos/{d.CANONICAL_REPOSITORY}/commits/{TAG_SHA}/pulls"
        with self.assertRaisesRegex(d.DistributionError, "unexpected HTTP 404"):
            StubbedGitHubForge({}).proposal(TAG_SHA)
        with self.assertRaisesRegex(d.DistributionError, "pulls/17: unexpected HTTP 404"):
            StubbedGitHubForge({listing: (200, [{"number": 17}])}).proposal(TAG_SHA)
        forge = StubbedPublishGitHub({})
        forge._get = lambda path: (404, None)  # type: ignore[method-assign]
        with self.assertRaisesRegex(d.DistributionError, "releases/42/assets.*unexpected HTTP 404"):
            forge.list_assets(42)
        # A Release lookup's 404 reads as absence only to be refused: the
        # selected tag must have its Release.
        self.assertIsNone(StubbedGitHubForge({}).release(tag))
        with self.assertRaisesRegex(d.DistributionError, f"^release {tag}: no GitHub Release exists"):
            d.select_release(facts(release=None), policies(approve(POLICY_TEXT, "biscuit-hash-cli")), WORKSPACE)

    def test_uploading_without_a_token_is_refused_before_any_request(self) -> None:
        forge = d.GitHubPublishForge(repository=d.CANONICAL_REPOSITORY, token=None, bot_login="release-app[bot]", repo=REPO)
        with mock.patch.object(d.urllib.request, "urlopen", side_effect=AssertionError("no network")), \
             self.assertRaisesRegex(d.DistributionError, "^GITHUB_TOKEN: is required to upload release assets"):
            forge.upload_asset(42, "a.tar.xz", REPO / "LICENSE")


class MissingInputTests(unittest.TestCase):
    """Missing or irregular files are located invalid input (exit 2), never a
    crash and never silently skipped."""

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)

    def run_main(self, *argv: str) -> tuple[int, dict, str]:
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = d.main(list(argv), env={"GITHUB_REPOSITORY": d.CANONICAL_REPOSITORY})
        return code, json.loads(out.getvalue()), err.getvalue()

    def test_a_missing_or_empty_build_bundle_is_refused(self) -> None:
        selection = self.dir / "selection.json"
        selection.write_bytes(d.render_json(selection_for("biscuit-hash-cli").record))
        empty = self.dir / "empty"
        empty.mkdir()
        for bundle, message in ((self.dir / "absent", "absent: cannot read the build bundle"),
                                (empty, "empty: must hold exactly ['assets', 'build-env', 'bundle.json', 'plan.json', 'selection.json']")):
            with self.subTest(bundle=bundle.name):
                code, out, err = self.run_main("check-bundle", "--bundle", str(bundle), "--selection", str(selection), "--current-run-id", "1")
                self.assertEqual((code, out["status"]), (2, "invalid"))
                self.assertIn(message, err)

    def test_a_subdirectory_among_assets_is_refused_not_skipped(self) -> None:
        prov = built_assets(self)
        (prov.assets / "nested").mkdir()
        with self.assertRaisesRegex(d.DistributionError, "nested: must be a regular file"):
            d.build_provenance(prov.selection, prov.plan, prov.assets, prov.environments)
        built = self.dir / "built"
        (built / "nested").mkdir(parents=True)
        (built / "a.tar.xz").write_bytes(b"a")
        (self.dir / "assets.json").write_text("[]", encoding="utf-8")
        code, out, err = self.run_main("reconcile-assets", "--expected-dir", str(built), "--existing", str(self.dir / "assets.json"))
        self.assertEqual((code, out["status"]), (2, "invalid"))
        self.assertIn("built/nested: must be a regular file", err)
        (built / "nested").rmdir()
        code, out, _ = self.run_main("reconcile-assets", "--expected-dir", str(built), "--existing", str(self.dir / "assets.json"))
        self.assertEqual((code, out["upload"]), (0, ["a.tar.xz"]))

    def test_unreadable_inputs_are_invalid_not_a_crash(self) -> None:
        missing = self.dir / "missing"
        cases = (
            (("tap-update", "--candidate-version", "1.0.0", "--candidate-formula", str(missing)), "missing: cannot read"),
            (("reconcile-assets", "--expected-dir", str(missing), "--existing", str(missing)), "missing: cannot read"),
            (("validate-plan", "--selection", str(missing), "--plan", str(PLAN_BH)), "missing: cannot read"),
        )
        for argv, message in cases:
            with self.subTest(command=argv[0]):
                code, out, err = self.run_main(*argv)
                self.assertEqual((code, out["status"]), (2, "invalid"))
                self.assertIn(message, err)


class LoaderWiringTests(PreflightFixture, unittest.TestCase):
    """Per loader through `main`: a positive fixture, and a located malformed
    case after which no adapter (forge, network, subprocess) was launched."""

    def setUp(self) -> None:
        super().setUp()
        self.fixture_forge = self.enterContext(mock.patch.object(d, "FixtureForge", wraps=d.FixtureForge))
        self.enterContext(mock.patch.object(d, "read_main_policy", offline_main))
        for target, name in ((d, "GitHubForge"), (d, "GitHubPublishForge"), (d.urllib.request, "urlopen"), (d.subprocess, "run")):
            self.enterContext(mock.patch.object(target, name, side_effect=AssertionError(f"{name} launched")))

    def assertRefusedBeforeAdapters(self, result: tuple[int, str, str], message: str) -> None:
        code, out, err = result
        self.assertEqual((code, json.loads(out)["status"]), (2, "invalid"))
        self.assertRegex(err, message)
        self.assertEqual(self.fixture_forge.call_count, 0)

    def test_yaml_policy(self) -> None:
        code, out, _ = self.preflight()
        self.assertEqual((code, json.loads(out)["status"], self.fixture_forge.call_count), (0, "selected", 1))
        self.fixture_forge.reset_mock()
        (self.dir / "bad.yaml").write_text(POLICY_TEXT + "packages: {}\n", encoding="utf-8")
        self.assertRefusedBeforeAdapters(self.preflight("bad.yaml"), r"bad\.yaml:\d+:\d+: packages: duplicate key")
        self.assertRefusedBeforeAdapters(self.preflight("absent.yaml"), r"absent\.yaml: cannot read")

    def test_json_event_and_metadata(self) -> None:
        (self.dir / "event.json").write_text(json.dumps(release_event(self.TAG)) + " trailing", encoding="utf-8")
        self.assertRefusedBeforeAdapters(self.preflight(), r"event\.json: invalid JSON: Extra data")
        (self.dir / "event.json").write_text(json.dumps(release_event(self.TAG)), encoding="utf-8")
        (self.dir / "metadata.json").write_text(metadata_with(lambda doc, pkg: pkg.update(version=None)), encoding="utf-8")
        self.assertRefusedBeforeAdapters(self.preflight(), r"metadata\.json: packages\[\d+\]\.version: must not be null")

    def test_json_forge_fixture(self) -> None:
        (self.dir / "forge.json").write_text('{"releases": {}, "tags": {}, "proposals": {}, "tags": {}}', encoding="utf-8")
        self.assertRefusedBeforeAdapters(self.preflight(), r"forge\.json: invalid JSON: duplicate object key 'tags'")

    def test_toml_root_manifest(self) -> None:
        current = self.dir / "current"
        current.mkdir()
        (current / "Cargo.toml").write_text("[workspace]\nexclude = [\n", encoding="utf-8")
        argv = ["preflight", "--event-name", "release", "--event-path", str(self.dir / "event.json"),
                "--tagged-root", str(REPO), "--current-root", str(current),
                "--tagged-metadata", str(self.dir / "metadata.json"), "--current-metadata", str(self.dir / "metadata.json"),
                "--tagged-policy", str(self.dir / "approved.yaml"), "--current-policy", str(self.dir / "approved.yaml"),
                "--forge-fixture", str(self.dir / "forge.json"), "--checkout-commit", TAG_SHA]
        self.assertRefusedBeforeAdapters(self.run_main(*argv), r"current/Cargo\.toml: invalid TOML")
        (current / "Cargo.toml").unlink()
        self.assertRefusedBeforeAdapters(self.run_main(*argv), r"current/Cargo\.toml: cannot read")
        (current / "Cargo.toml").write_bytes((REPO / "Cargo.toml").read_bytes())
        self.assertRefusedBeforeAdapters(self.run_main(*argv), r"workspace\.exclude\[\d+\]: .* does not exist")

    def test_json_selection_and_plan(self) -> None:
        selection = self.dir / "selection.json"
        selection.write_bytes(d.render_json(selection_for("biscuit-hash-cli").record))
        code, out, _ = self.run_main("validate-plan", "--selection", str(selection), "--plan", str(PLAN_BH))
        self.assertEqual((code, json.loads(out)), (0, {"status": "valid", "tag": "biscuit-hash-cli-v0.1.0"}))
        plan = self.dir / "plan.json"
        plan.write_text(PLAN_BH.read_text(encoding="utf-8").replace('"dist_version"', '"dist_version": NaN, "x"', 1), encoding="utf-8")
        self.assertRefusedBeforeAdapters(self.run_main("validate-plan", "--selection", str(selection), "--plan", str(plan)),
                                         r"plan\.json: invalid JSON: invalid JSON constant NaN")
        selection.write_text('{"status": "selected"', encoding="utf-8")
        self.assertRefusedBeforeAdapters(self.run_main("validate-plan", "--selection", str(selection), "--plan", str(PLAN_BH)),
                                         r"selection\.json: invalid JSON")

    def test_verify_select_registry_names(self) -> None:
        def verify_select(*extra: str) -> tuple[int, str, str]:
            return self.run_main("verify-select", "--package", "biscuit-hash-cli", "--root", str(REPO),
                                 "--metadata", str(self.dir / "metadata.json"), "--checkout-commit", TAG_SHA, *extra)

        code, out, _ = verify_select("--npm", SCOPED_NPM, "--uv", "Biscuit_Hash.CLI")
        self.assertEqual((code, json.loads(out)["channels"]), (0, {"npm": SCOPED_NPM, "uv": "biscuit-hash-cli"}))
        code, out, _ = verify_select("--npm", "", "--uv", "")
        self.assertEqual((code, json.loads(out)["channels"]), (0, {}))
        self.assertRefusedBeforeAdapters(verify_select("--npm", SCOPED_NPM, "--uv=-bh"), r"^distribution: --uv: name '-bh' must be ASCII letters")
        self.assertRefusedBeforeAdapters(verify_select("--npm", "node_modules"), r"^distribution: --npm: name 'node_modules' is reserved by npm")

    def test_publish_inputs_launch_no_forge(self) -> None:
        prov = built_assets(self)
        bundle = self.dir / "bundle"
        d.write_bundle(prov.selection, prov.plan, prov.assets, prov.environments, RUN_ID, bundle)
        selection = self.dir / "release.json"
        selection.write_bytes(d.render_json(prov.selection.record))
        current = self.dir / "current"
        for relative in ("Cargo.toml", "schematic/schema/Cargo.toml", "darkmatter/dmls/zed-dmls/Cargo.toml"):
            (current / relative).parent.mkdir(parents=True, exist_ok=True)
            (current / relative).write_bytes((REPO / relative).read_bytes())
        (current / "docs").mkdir()
        (current / "docs/deployment.yaml").write_text(edit_entry(approve(POLICY_TEXT, "biscuit-hash-cli"), "biscuit-hash-cli", "brew", "null"), encoding="utf-8")

        def publish(selection_path: Path, bundle_path: Path) -> tuple[int, str, str]:
            out, err = io.StringIO(), io.StringIO()
            with redirect_stdout(out), redirect_stderr(err):
                code = d.main(["publish", "--selection", str(selection_path), "--bundle", str(bundle_path), "--current-root", str(current),
                               "--current-metadata", str(self.dir / "metadata.json")],
                              env={"GITHUB_REPOSITORY": d.CANONICAL_REPOSITORY, "GITHUB_TOKEN": "t"})
            return code, out.getvalue(), err.getvalue()

        self.assertRefusedBeforeAdapters(publish(selection, bundle),
                                         r"deployment\.yaml:\d+:\d+: packages\.biscuit-hash-cli\.brew: must be true, false, or a name; found null")
        (current / "docs/deployment.yaml").write_text(approve(POLICY_TEXT, "biscuit-hash-cli"), encoding="utf-8")
        self.assertRefusedBeforeAdapters(publish(selection, self.dir / "absent"), r"absent: cannot read the build bundle")
        broken = self.dir / "broken.json"
        broken.write_text('{"status": "selected", "status": "selected"}', encoding="utf-8")
        self.assertRefusedBeforeAdapters(publish(broken, bundle), r"broken\.json: invalid JSON: duplicate object key")


LEDGER_RUN_ID = 9001


def selected(package: str = "biscuit-hash-cli", *, prerelease: bool = False, **channels: str) -> d.Selection:
    tag = f"{package}-v{WORKSPACE.packages[package].version}"
    workspace = with_package(package, metadata=ENABLED_BINSTALL) if "binstall" in channels else WORKSPACE
    approved = approve(POLICY_TEXT, package, **channels)
    tagged = d.Policies(current=policy(approved, "current", workspace), tagged=policy(approved, "tagged", workspace))
    result = d.select_release(facts(tag, release=release(tag, prerelease=prerelease)), tagged, workspace)
    return d.Selection.from_json(result.as_json(), source="selection")


# Job results of a run whose package enables no optional channel.
NO_CHANNELS = {"install": "success", "binstall": "skipped", "tap": "skipped", "brew_install": "skipped", "formula_current": None}
# Job results of a run that installed through every channel on every target.
EVERY_CHANNEL = {"install": "success", "binstall": "success", "tap": "success", "brew_install": "success", "formula_current": True}


def bh_entry(**changes) -> dict:
    """A verified bh entry that proves the complete chain: every channel `pass`."""
    entry = d.rollout_candidate(selected(brew="bh", binstall="true"), run_id=LEDGER_RUN_ID, **EVERY_CHANNEL)
    entry.update(changes)
    return entry


def bh_partial_entry(**changes) -> dict:
    """A valid bh ledger record from a run with both optional channels disabled."""
    entry = d.rollout_candidate(selected(), run_id=LEDGER_RUN_ID, **NO_CHANNELS)
    entry.update(changes)
    return entry


def other_version(entry: dict, version: str, run_id: int) -> dict:
    tag = f"{entry['package']}-v{version}"
    return {**entry, "version": version, "tag": tag, "run_id": run_id,
            "run_url": f"{d.CANONICAL_URL}/actions/runs/{run_id}", "release_url": f"{d.CANONICAL_URL}/releases/tag/{tag}"}


def ledger_text(verified: list | None = None, pending: list | None = None, **top) -> str:
    doc = {"first_package": "biscuit-hash-cli", "verified": verified if verified is not None else [],
           "pending": pending if pending is not None else []}
    doc.update(top)
    return json.dumps(doc)


def ledger(text: str) -> d.RolloutLedger:
    return d.parse_rollout(text.encode("utf-8"), source="rollout.json")


def successful_run(**changes) -> dict:
    run = {"id": LEDGER_RUN_ID, "repository": {"full_name": d.CANONICAL_REPOSITORY}, "path": d.DISTRIBUTION_WORKFLOW,
           "status": "completed", "conclusion": "success", "event": "release"}
    run.update(changes)
    return run


class RolloutLedgerTests(unittest.TestCase):
    """`.github/distribution/rollout.json`: the shared validators' matrices
    run in `FieldValidatorTests`; here each field gets a control and one
    invalid shape, and the gate is exercised through its public results."""

    def test_the_real_ledger_records_pending_setup_and_permits_only_bh(self) -> None:
        real = d.parse_rollout((REPO / ".github" / "distribution" / "rollout.json").read_bytes(), source="rollout.json")
        self.assertEqual((real.first_package, real.verified), ("biscuit-hash-cli", ()))
        self.assertEqual({package for _, package in real.pending}, set(d.ROSTER))
        self.assertIn(("live-release", "biscuit-hash-cli"), real.pending)
        d.check_policy_rollout(policy(POLICY_PATH.read_text(encoding="utf-8")), real)
        self.assertIsNone(d.check_rollout("biscuit-hash-cli", real))
        with self.assertRaisesRegex(d.DistributionError, "biscuit-file-cli cannot be distributed before the first biscuit-hash-cli release is verified"):
            d.check_rollout("biscuit-file-cli", real)

    def test_a_candidate_round_trips_through_the_ledger_and_permits_widening(self) -> None:
        entry = bh_entry()
        self.assertEqual(entry["channels"], {"archive": "pass", "shell-installer": "pass", "brew": "pass", "binstall": "pass"})
        self.assertEqual(entry["run_url"], f"{d.CANONICAL_URL}/actions/runs/{LEDGER_RUN_ID}")
        text = ledger_text([entry])
        first = ledger(text)
        again = ledger(json.dumps(json.loads(text), indent=2))
        self.assertEqual(first.verified, again.verified)
        permitted = d.check_rollout("darkmatter-cli", first)
        self.assertEqual((permitted.tag, permitted.commit, permitted.run_id), (entry["tag"], TAG_SHA, LEDGER_RUN_ID))
        d.check_policy_rollout(policy(approve(POLICY_TEXT, "darkmatter-cli")), first)
        self.assertEqual(first.verified[0].channels, tuple((channel, "pass") for channel in d.ROLLOUT_CHANNELS))

    def test_the_newest_verified_first_package_entry_is_used(self) -> None:
        newer = other_version(bh_entry(), "0.2.0", 7)
        self.assertEqual(d.check_rollout("git-wt-cli", ledger(ledger_text([bh_entry(), newer]))).run_id, 7)

    def test_an_entry_with_any_channel_not_installed_is_a_record_but_never_the_first_chain(self) -> None:
        """A disabled or unchanged channel is a valid ledger record of that
        release; it is not proof of the complete chain, so it unlocks nothing."""
        partial = bh_partial_entry()
        self.assertEqual(partial["channels"], {"archive": "pass", "shell-installer": "pass", "brew": "disabled", "binstall": "disabled"})
        complete = bh_entry()["channels"]
        for name, channels in (
            ("both disabled", partial["channels"]),
            ("brew disabled", {**complete, "brew": "disabled"}),
            ("brew unchanged", {**complete, "brew": "unchanged"}),
            ("binstall disabled", {**complete, "binstall": "disabled"}),
        ):
            with self.subTest(name):
                records = ledger(ledger_text([bh_entry(channels=channels)]))  # parses: a valid record
                with self.assertRaisesRegex(
                        d.DistributionError,
                        r"^rollout\.json: darkmatter-cli cannot be distributed before the first biscuit-hash-cli release proves the "
                        r"complete chain: no verified biscuit-hash-cli entry records every channel as 'pass' "
                        r"\(verified\[0\] biscuit-hash-cli-v0\.1\.0 records (brew|binstall) "):
                    d.check_rollout("darkmatter-cli", records)
                with self.assertRaisesRegex(d.DistributionError, r"packages\.darkmatter-cli\.approved: .*proves the complete chain"):
                    d.check_policy_rollout(policy(approve(POLICY_TEXT, "darkmatter-cli")), records)
                self.assertIsNone(d.check_rollout("biscuit-hash-cli", records))

    def test_a_newer_incomplete_entry_does_not_hide_an_older_complete_chain(self) -> None:
        newer = other_version(bh_partial_entry(), "0.2.0", 7)
        mixed = ledger(ledger_text([newer, bh_entry()]))
        self.assertEqual(d.check_rollout("darkmatter-cli", mixed).run_id, LEDGER_RUN_ID)
        newest_complete = other_version(bh_entry(), "0.3.0", 8)
        self.assertEqual(d.check_rollout("darkmatter-cli", ledger(ledger_text([newer, bh_entry(), newest_complete]))).run_id, 8)

    def test_empty_lists_are_valid_and_permit_nothing_but_bh(self) -> None:
        empty = ledger(ledger_text())
        self.assertEqual((empty.verified, empty.pending), ((), ()))
        with self.assertRaises(d.DistributionError):
            d.check_rollout("sniff-detection-cli", empty)

    def test_only_a_verified_first_package_entry_permits_widening(self) -> None:
        other = d.rollout_candidate(selected("biscuit-file-cli"), run_id=LEDGER_RUN_ID, **NO_CHANNELS)
        pending = [{"name": "live-release", "package": "biscuit-hash-cli", "reason": "not yet"}]
        with self.assertRaisesRegex(d.DistributionError, r"rollout\.json: .*no verified biscuit-hash-cli entry"):
            d.check_rollout("tree-hugger-cli", ledger(ledger_text([other], pending)))

    def test_an_approval_without_the_first_chain_is_located_at_the_approval(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, r"current:\d+:\d+: packages\.claudine-cli\.approved: claudine-cli cannot be distributed"):
            d.check_policy_rollout(policy(approve(POLICY_TEXT, "claudine-cli"), "current"), ledger(ledger_text()))

    def test_every_invalid_field_shape_is_a_located_error(self) -> None:
        pending = {"name": "approval", "package": "biscuit-hash-cli", "reason": "r"}
        targets = {target: "pass" for target in d.TARGETS}
        cases = [
            (json.dumps({"verified": [], "pending": []}), r"rollout\.json: first_package: is required"),
            (ledger_text(first_package="biscuit-file-cli"), r"first_package: must be 'biscuit-hash-cli'"),
            (ledger_text(extra=1), r"rollout\.json: extra: unknown field"),
            (json.dumps({"first_package": "biscuit-hash-cli", "verified": None, "pending": []}), r"verified: must not be null"),
            (json.dumps({"first_package": "biscuit-hash-cli", "verified": {}, "pending": []}), r"verified: must be a list, found mapping"),
            (ledger_text([bh_entry(), 3]), r"verified\[1\]: must be a mapping, found integer"),
            (ledger_text([3]), r"verified\[0\]: must be a mapping"),
            (ledger_text([bh_entry(notes="x")]), r"verified\[0\]\.notes: unknown field"),
            (ledger_text([{k: v for k, v in bh_entry().items() if k != "commit"}]), r"verified\[0\]\.commit: is required"),
            (ledger_text([bh_entry(package="biscuit-hash")]), r"verified\[0\]\.package: 'biscuit-hash' does not ship a binary"),
            (ledger_text([bh_entry(version="0.1")]), r"verified\[0\]\.version"),
            (ledger_text([bh_entry(tag="biscuit-hash-cli-v9.9.9")]), r"verified\[0\]\.tag: must be biscuit-hash-cli-v0\.1\.0"),
            (ledger_text([bh_entry(commit="abc")]), r"verified\[0\]\.commit: must be a full 40-digit commit SHA"),
            (ledger_text([bh_entry(run_id="9001")]), r"verified\[0\]\.run_id: must be an integer, found string"),
            (ledger_text([bh_entry(run_id=0)]), r"verified\[0\]\.run_id: must be a positive run id"),
            (ledger_text([bh_entry(run_url="https://example.com/run")]), r"verified\[0\]\.run_url: must be https://github\.com/"),
            (ledger_text([bh_entry(release_url=f"{d.CANONICAL_URL}/releases/latest")]), r"verified\[0\]\.release_url: must be"),
            (ledger_text([bh_entry(targets={k: v for k, v in targets.items() if k != "x86_64-apple-darwin"})]), r"targets\.x86_64-apple-darwin: is required"),
            (ledger_text([bh_entry(targets={**targets, "x86_64-pc-windows-msvc": "pass"})]), r"targets\.x86_64-pc-windows-msvc: unknown field"),
            (ledger_text([bh_entry(targets={**targets, "x86_64-apple-darwin": "pending"})]), r"targets\.x86_64-apple-darwin: must be 'pass'"),
            (ledger_text([bh_entry(targets=None)]), r"verified\[0\]\.targets: must not be null"),
            (ledger_text([bh_entry(channels={**bh_entry()["channels"], "archive": "disabled"})]), r"channels\.archive: must be one of \['pass'\]"),
            (ledger_text([bh_entry(channels={**bh_entry()["channels"], "binstall": "unchanged"})]), r"channels\.binstall: must be one of"),
            (ledger_text([bh_entry(channels={**bh_entry()["channels"], "brew": False})]), r"channels\.brew: must be a string, found boolean"),
            (ledger_text([bh_entry(), bh_entry()]), r"verified\[1\]\.tag: biscuit-hash-cli-v0\.1\.0 is already recorded"),
            (json.dumps({"first_package": "biscuit-hash-cli", "verified": [], "pending": None}), r"pending: must not be null"),
            (ledger_text(pending=[{**pending, "name": "Not A Slug"}]), r"pending\[0\]\.name: must match"),
            (ledger_text(pending=[{**pending, "package": "playa"}]), r"pending\[0\]\.package: 'playa' does not ship a binary"),
            (ledger_text(pending=[{**pending, "reason": ""}]), r"pending\[0\]\.reason: must not be empty"),
            (ledger_text(pending=[pending, pending]), r"pending\[1\]\.name: 'approval' is already pending for biscuit-hash-cli"),
            ('{"first_package": "biscuit-hash-cli", "first_package": "biscuit-hash-cli", "verified": [], "pending": []}', r"duplicate object key"),
            (ledger_text() + "x", r"rollout\.json: invalid JSON"),
        ]
        ledger(ledger_text([bh_entry()], [pending]))  # the unedited control
        for text, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, message):
                ledger(text)

    def test_the_run_must_be_the_canonical_workflow_and_successful(self) -> None:
        entry = ledger(ledger_text([bh_entry()])).verified[0]
        d.check_rollout_run(successful_run(), entry, source="run")
        d.check_rollout_run(successful_run(path=f"{d.DISTRIBUTION_WORKFLOW}@refs/heads/main"), entry, source="run")
        for run, message in (
            (successful_run(id=1), r"run: id: is 1, but the ledger names run 9001"),
            (successful_run(repository={"full_name": "someone/fork"}), r"repository\.full_name: is 'someone/fork'"),
            (successful_run(path=".github/workflows/ci.yml"), r"path: is '\.github/workflows/ci\.yml'"),
            (successful_run(status="in_progress", conclusion=None), r"conclusion: is not set"),
            (successful_run(conclusion="failure"), r"conclusion: is 'failure'"),
            ({k: v for k, v in successful_run().items() if k != "conclusion"}, r"run: conclusion: is required"),
        ):
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, message):
                d.check_rollout_run(run, entry, source="run")


class RolloutCandidateTests(unittest.TestCase):
    """The entry a publishing run proposes, from its jobs' results. A channel
    is `pass` only when the job that installs through it succeeded."""

    def candidate(self, selection: d.Selection | None = None, **results) -> dict:
        return d.rollout_candidate(selection or selected(), run_id=LEDGER_RUN_ID, **{**NO_CHANNELS, **results})

    def test_channel_results_follow_the_installation_jobs(self) -> None:
        brew = selected(brew="bh")
        both = selected(brew="bh", binstall="true")
        installed = {"tap": "success", "brew_install": "success", "formula_current": True}
        for name, selection, results, expected in (
            ("nothing enabled", selected(), {}, ("disabled", "disabled")),
            ("brew installed", brew, installed, ("pass", "disabled")),
            ("both installed", both, {**installed, "binstall": "success"}, ("pass", "pass")),
            ("binstall only", selected(binstall="true"), {"binstall": "success"}, ("disabled", "pass")),
            ("older retry under a newer formula", brew, {"tap": "success", "formula_current": False}, ("unchanged", "disabled")),
            ("prerelease", selected(prerelease=True, brew="bh"), {}, ("unchanged", "disabled")),
        ):
            with self.subTest(name):
                entry = self.candidate(selection, **results)
                self.assertEqual((entry["channels"]["brew"], entry["channels"]["binstall"]), expected)
                self.assertEqual(entry["targets"], {target: "pass" for target in d.TARGETS})

    def test_a_run_that_did_not_prove_every_enabled_route_proposes_nothing(self) -> None:
        brew = selected(brew="bh")
        prerelease = selected(prerelease=True, brew="bh")
        for selection, results, message in (
            (None, {"install": "failure"}, "install: is 'failure'"),
            (None, {"install": "skipped"}, "install: is 'skipped'"),
            (brew, {"tap": "skipped"}, "homebrew-tap: is 'skipped'; an enabled channel's job must be 'success'"),
            (brew, {"tap": "failure"}, "homebrew-tap: is 'failure'"),
            # Publishing the formula is not installing it.
            (brew, {"tap": "success", "formula_current": True},
             "brew-install: is 'skipped'; the Homebrew installation of a formula the tap holds at this version must be 'success'"),
            (brew, {"tap": "success", "brew_install": "failure", "formula_current": True}, "brew-install: is 'failure'"),
            (brew, {"tap": "success", "brew_install": "cancelled", "formula_current": True}, "brew-install: is 'cancelled'"),
            (brew, {"tap": "success", "brew_install": "success", "formula_current": False},
             "brew-install: is 'success'; the Homebrew installation under a newer formula must be 'skipped'"),
            (brew, {"tap": "success", "brew_install": "success"}, "formula-current: is not set"),
            (None, {"tap": "success"}, "homebrew-tap: is 'success'; a disabled channel's job must be 'skipped'"),
            (None, {"brew_install": "success"}, "brew-install: is 'success'; a disabled channel's job must be 'skipped'"),
            (None, {"formula_current": True}, "formula-current: is True, but the tap job did not run"),
            (prerelease, {"tap": "success"}, "homebrew-tap: is 'success'; a release that does not update the formula"),
            (prerelease, {"brew_install": "success"}, "brew-install: is 'success'; a release that does not update the formula"),
            (selected(binstall="true"), {"binstall": "cancelled"}, "binstall: is 'cancelled'"),
            (selected(binstall="true"), {"binstall": "skipped"}, "binstall: is 'skipped'; an enabled channel's job must be 'success'"),
            (None, {"binstall": "success"}, "binstall: is 'success'; a disabled channel's job must be 'skipped'"),
            (None, {"install": "passed"}, "--install: must be one of"),
            (None, {"brew_install": "ok"}, "--brew-install: must be one of"),
            (verification(), {}, "a verification run proves no rollout"),
        ):
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                self.candidate(selection, **results)

    def test_only_a_run_that_installed_every_channel_proposes_the_first_chain(self) -> None:
        """The candidate the workflow writes from each shape of run, through
        the ledger and the widening gate."""
        brew, both = selected(brew="bh"), selected(brew="bh", binstall="true")
        for name, selection, results, unlocks in (
            ("both channels disabled", selected(), {}, False),
            ("brew installed, binstall disabled", brew, {"tap": "success", "brew_install": "success", "formula_current": True}, False),
            ("older retry", both, {"tap": "success", "formula_current": False, "binstall": "success"}, False),
            ("every channel installed", both, {**EVERY_CHANNEL}, True),
        ):
            with self.subTest(name):
                records = ledger(ledger_text([self.candidate(selection, **results)]))
                if unlocks:
                    self.assertEqual(d.check_rollout("darkmatter-cli", records).run_id, LEDGER_RUN_ID)
                else:
                    with self.assertRaisesRegex(d.DistributionError, "proves the complete chain"):
                        d.check_rollout("darkmatter-cli", records)


class RolloutPreflightTests(PreflightFixture, unittest.TestCase):
    """The gate through `main`: a package other than bh is refused until the
    ledger names a verified bh run that GitHub reports successful."""

    def setUp(self) -> None:
        super().setUp()
        version = WORKSPACE.packages["darkmatter-cli"].version
        self.tag = f"darkmatter-cli-v{version}"
        (self.dir / "md.yaml").write_text(approve(POLICY_TEXT, "darkmatter-cli"), encoding="utf-8")
        (self.dir / "md-event.json").write_text(json.dumps(release_event(self.tag)), encoding="utf-8")
        self.forge = {"releases": {self.tag: release_event(self.tag)["release"]}, "tags": {self.tag: TAG_SHA},
                      "proposals": {TAG_SHA: {"number": 17, "head_sha": TAG_SHA, "merge_sha": MERGE_SHA}},
                      "publications": {self.tag: r2_fixture()},
                      "runs": {str(LEDGER_RUN_ID): successful_run()}}
        self.write_ledger(ledger_text([bh_entry()]))

    def write_ledger(self, text: str) -> None:
        (self.dir / "rollout.json").write_text(text, encoding="utf-8")

    def md_preflight(self) -> tuple[int, dict, str]:
        (self.dir / "md-forge.json").write_text(json.dumps(self.forge), encoding="utf-8")
        code, out, err = self.run_main(
            "preflight", "--event-name", "release", "--event-path", str(self.dir / "md-event.json"),
            "--tagged-root", str(REPO), "--current-root", str(REPO),
            "--tagged-metadata", str(self.dir / "metadata.json"), "--current-metadata", str(self.dir / "metadata.json"),
            "--tagged-policy", str(self.dir / "md.yaml"), "--current-policy", str(self.dir / "md.yaml"),
            "--forge-fixture", str(self.dir / "md-forge.json"), "--checkout-commit", TAG_SHA,
            "--rollout", str(self.dir / "rollout.json"),
        )
        return code, json.loads(out), err

    def assertRefused(self, pattern: str) -> None:
        code, result, err = self.md_preflight()
        self.assertEqual((code, result["status"]), (2, "invalid"))
        self.assertNotIn("build_matrix", result)
        self.assertRegex(err, pattern)

    def test_a_verified_bh_run_permits_the_second_package(self) -> None:
        code, result, _ = self.md_preflight()
        self.assertEqual((code, result["status"], result["command"]), (0, "selected", "md"))

    def test_an_incomplete_bh_chain_refuses_the_second_package_before_any_run_lookup(self) -> None:
        self.write_ledger(ledger_text([bh_partial_entry()]))
        self.forge["runs"] = {}
        self.assertRefused(r"rollout\.json: darkmatter-cli cannot be distributed before the first biscuit-hash-cli release proves "
                           r"the complete chain: .*verified\[0\] biscuit-hash-cli-v0\.1\.0 records brew 'disabled', binstall 'disabled'")

    def test_without_a_verified_bh_entry_the_second_package_is_refused(self) -> None:
        self.write_ledger(ledger_text(pending=[{"name": "live-release", "package": "biscuit-hash-cli", "reason": "r"}]))
        self.assertRefused(r"rollout\.json: darkmatter-cli cannot be distributed before the first biscuit-hash-cli release is verified")

    def test_the_bh_run_must_exist_and_have_succeeded(self) -> None:
        self.forge["runs"] = {}
        self.assertRefused(r"names run 9001, which does not exist")
        self.forge["runs"] = {str(LEDGER_RUN_ID): successful_run(conclusion="failure")}
        self.assertRefused(r"run 9001: conclusion: is 'failure'")
        del self.forge["runs"]
        self.assertRefused(r"md-forge\.json: runs: is required")

    def test_a_malformed_ledger_is_located_even_for_bh(self) -> None:
        self.write_ledger('{"first_package": "biscuit-hash-cli", "verified": [], "verified": [], "pending": []}')
        code, out, err = self.preflight("approved.yaml", "--rollout", str(self.dir / "rollout.json"))
        self.assertEqual((code, json.loads(out)["status"]), (2, "invalid"))
        self.assertIn("rollout.json: invalid JSON: duplicate object key 'verified'", err)

    def test_an_ignored_release_does_not_need_the_ledger(self) -> None:
        (self.dir / "real.yaml").write_bytes(POLICY_PATH.read_bytes())
        code, out, _ = self.preflight("real.yaml", "--rollout", str(self.dir / "absent.json"))
        self.assertEqual((code, json.loads(out)["status"]), (0, "ignored"))

    def candidate_main(self, selection: d.Selection, *results: str, run_id: str = str(LEDGER_RUN_ID)) -> tuple[int, dict, str]:
        (self.dir / "selection.json").write_text(json.dumps(selection.record), encoding="utf-8")
        code, out, err = self.run_main("rollout-candidate", "--selection", str(self.dir / "selection.json"), "--run-id", run_id,
                                       *results, "--output", str(self.dir / "candidate.json"))
        return code, json.loads(out), err

    def test_the_candidate_command_writes_an_entry_the_ledger_accepts(self) -> None:
        every = ("--install", "success", "--binstall", "success", "--tap", "success", "--brew-install", "success",
                 "--formula-current", "true")
        code, _, _ = self.candidate_main(selected(brew="bh", binstall="true"), *every)
        self.assertEqual(code, 0)
        self.write_ledger(ledger_text([json.loads((self.dir / "candidate.json").read_text())]))
        self.assertEqual(self.md_preflight()[0], 0)
        code, out, _ = self.candidate_main(selected(brew="bh", binstall="true"), *every, run_id="x")
        self.assertEqual((code, out["status"]), (2, "invalid"))

    def test_the_candidate_command_reads_the_tap_output_strictly(self) -> None:
        none = ("--install", "success", "--binstall", "skipped", "--tap", "skipped", "--brew-install", "skipped")
        code, out, _ = self.candidate_main(selected(), *none, "--formula-current", "")
        self.assertEqual((code, out["channels"]["brew"]), (0, "disabled"))
        self.write_ledger(ledger_text([out]))
        self.assertRefused(r"proves the complete chain")
        for value, pattern in (("yes", r"--formula-current: must be one of \['', 'false', 'true'\], found 'yes'"),
                               ("True", r"--formula-current: must be one of"),
                               ("true", r"formula-current: is True, but the tap job did not run")):
            with self.subTest(value=value):
                code, out, err = self.candidate_main(selected(), *none, "--formula-current", value)
                self.assertEqual((code, out["status"]), (2, "invalid"))
                self.assertRegex(err, pattern)
        err = io.StringIO()
        with self.assertRaises(SystemExit) as caught, redirect_stderr(err), redirect_stdout(io.StringIO()):
            d.main(["rollout-candidate", "--selection", str(self.dir / "selection.json"), "--run-id", str(LEDGER_RUN_ID), *none])
        self.assertEqual(caught.exception.code, 2)
        self.assertIn("the following arguments are required: --formula-current", err.getvalue())


# ---------------------------------------------------------------------------
# Registry rollout: ledger `registries`, the per-channel gates, receipts, the
# candidate, and fresh authorization before each write
# ---------------------------------------------------------------------------

BF_NPM = "@yankeeinlondon/biscuit-file-cli"
MD_NPM = "@yankeeinlondon/darkmatter-cli"
BF_RUN, MD_RUN = 9002, 9003


def registry_record(name: str, package: str = "biscuit-hash-cli") -> dict:
    return {"name": name, "publication": "complete", "targets": {target: "pass" for target in d.package_targets(package)}}


def bf_entry(run_id: int = BF_RUN, **registries: dict) -> dict:
    """A verified bf entry (no optional channel), with `registries` when given."""
    entry = other_version(d.rollout_candidate(selected("biscuit-file-cli"), run_id=run_id, **NO_CHANNELS),
                          WORKSPACE.packages["biscuit-file-cli"].version, run_id)
    if registries:
        entry["registries"] = registries
    return entry


def runs(*ids: int, **overrides: dict) -> dict:
    found = {str(run_id): successful_run(id=run_id) for run_id in ids}
    for run_id, changes in overrides.items():
        found[run_id.lstrip("r")].update(changes)
    return found


def npm_chain() -> list[dict]:
    """bh's complete chain with its npm pass, then bf's npm pass."""
    return [bh_entry(registries={"npm": registry_record(BH_NPM)}), bf_entry(npm=registry_record(BF_NPM, "biscuit-file-cli"))]


class RegistryLedgerTests(unittest.TestCase):
    """The optional `registries` field of a verified entry."""

    def test_an_entry_records_registries_beside_its_unchanged_channels(self) -> None:
        entry = bh_entry(registries={"npm": registry_record(BH_NPM), "uv": registry_record("biscuit-hash-cli")})
        parsed = ledger(ledger_text([entry])).verified[0]
        self.assertEqual(parsed.registries, (("npm", BH_NPM), ("uv", "biscuit-hash-cli")))
        self.assertEqual((parsed.registry("npm"), parsed.incomplete), (BH_NPM, []))
        legacy = ledger(ledger_text([bh_entry()])).verified[0]
        self.assertEqual((legacy.registries, legacy.registry("npm")), ((), None))
        # A registry pass never stands in for an original channel.
        partial = ledger(ledger_text([bh_partial_entry(registries={"npm": registry_record(BH_NPM)})])).verified[0]
        self.assertEqual(partial.incomplete, ["brew 'disabled'", "binstall 'disabled'"])

    def test_every_invalid_registries_shape_is_located(self) -> None:
        good = registry_record(BH_NPM)
        targets = good["targets"]
        cases = [
            (None, r"verified\[0\]\.registries: must not be null"),
            ([], r"verified\[0\]\.registries: must be a mapping, found list"),
            ("npm", r"verified\[0\]\.registries: must be a mapping, found string"),
            ({}, r"verified\[0\]\.registries: must not be empty; omit the field"),
            ({"pypi": good}, r"registries\.pypi: is not a registry channel"),
            ({"npm": good, "brew": good}, r"registries\.brew: is not a registry channel"),
            ({"npm": None}, r"registries\.npm: must not be null"),
            ({"npm": "complete"}, r"registries\.npm: must be a mapping, found string"),
            ({"npm": {**good, "run": 1}}, r"registries\.npm\.run: unknown field"),
            ({"npm": {k: v for k, v in good.items() if k != "name"}}, r"registries\.npm\.name: is required"),
            ({"npm": {k: v for k, v in good.items() if k != "publication"}}, r"registries\.npm\.publication: is required"),
            ({"npm": {k: v for k, v in good.items() if k != "targets"}}, r"registries\.npm\.targets: is required"),
            ({"npm": {**good, "name": None}}, r"registries\.npm\.name: must not be null"),
            ({"npm": {**good, "name": 7}}, r"registries\.npm\.name: must be a string, found integer"),
            ({"npm": {**good, "name": ""}}, r"registries\.npm\.name: must not be empty"),
            ({"npm": {**good, "name": "Bad Name"}}, r"registries\.npm\.name: name 'Bad Name' must be"),
            ({"uv": registry_record("Biscuit_Hash.CLI")}, r"registries\.uv\.name: must be the canonical name 'biscuit-hash-cli'"),
            ({"npm": {**good, "publication": "partial"}}, r"registries\.npm\.publication: must be 'complete'"),
            ({"npm": {**good, "publication": True}}, r"registries\.npm\.publication: must be a string, found boolean"),
            ({"npm": {**good, "targets": None}}, r"registries\.npm\.targets: must not be null"),
            ({"npm": {**good, "targets": ["aarch64-apple-darwin"]}}, r"registries\.npm\.targets: must be a mapping, found list"),
            ({"npm": {**good, "targets": {}}}, r"registries\.npm\.targets\.aarch64-apple-darwin: is required"),
            ({"npm": {**good, "targets": {k: v for k, v in targets.items() if k != "x86_64-unknown-linux-gnu"}}},
             r"targets\.x86_64-unknown-linux-gnu: is required"),
            ({"npm": {**good, "targets": {**targets, d.MSVC_TARGET: "pass"}}}, rf"targets\.{d.MSVC_TARGET}: unknown field"),
            ({"npm": {**good, "targets": {**targets, "aarch64-apple-darwin": "fail"}}}, r"targets\.aarch64-apple-darwin: must be 'pass'"),
            ({"npm": {**good, "targets": {**targets, "aarch64-apple-darwin": 1}}}, r"targets\.aarch64-apple-darwin: must be a string, found integer"),
        ]
        ledger(ledger_text([bh_entry(registries={"npm": good})]))  # the unedited control
        for registries, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, rf"^rollout\.json: .*{message}"):
                ledger(ledger_text([bh_entry(registries=registries)]))

    def test_the_real_ledger_is_unchanged_and_still_valid(self) -> None:
        real = d.load_rollout(REPO / d.ROLLOUT_LEDGER)
        self.assertEqual(real.verified, ())
        d.check_policy_rollout(policy(POLICY_PATH.read_text(encoding="utf-8")), real)


class RegistryGateTests(unittest.TestCase):
    """Rule 4: within each requested registry channel bh proves first, then
    bf, then the rest; the first complete chain is required in every case."""

    def test_who_needs_what_in_one_channel(self) -> None:
        base_only = [bh_entry()]
        bh_npm = [bh_entry(registries={"npm": registry_record(BH_NPM)})]
        for package, entries, permitted, message in (
            ("biscuit-hash-cli", base_only, True, None),
            ("biscuit-hash-cli", [bh_partial_entry()], False,
             "biscuit-hash-cli cannot publish to npm before the first biscuit-hash-cli release proves the complete chain"),
            ("biscuit-hash-cli", [], False, "biscuit-hash-cli cannot publish to npm before the first biscuit-hash-cli release is verified"),
            ("biscuit-file-cli", base_only, False,
             "biscuit-file-cli cannot publish to npm before a verified biscuit-hash-cli entry records a npm pass: "
             "no verified biscuit-hash-cli entry has registries.npm"),
            ("biscuit-file-cli", bh_npm, True, None),
            ("darkmatter-cli", bh_npm, False,
             "darkmatter-cli cannot publish to npm before a verified biscuit-file-cli entry records a npm pass"),
            ("darkmatter-cli", [bh_entry(), bf_entry(npm=registry_record(BF_NPM, "biscuit-file-cli"))], False,
             "darkmatter-cli cannot publish to npm before a verified biscuit-hash-cli entry records a npm pass"),
            ("darkmatter-cli", npm_chain(), True, None),
        ):
            with self.subTest(package=package, entries=len(entries), permitted=permitted):
                records = ledger(ledger_text(entries))
                if permitted:
                    d.rollout_supporters(package, records, ("npm",))
                else:
                    with self.assertRaisesRegex(d.DistributionError, rf"^rollout\.json: {re.escape(message)}"):
                        d.rollout_supporters(package, records, ("npm",))

    def test_supporters_are_the_distinct_newest_entries(self) -> None:
        # bh's complete chain and its npm pass are one entry here.
        records = ledger(ledger_text(npm_chain()))
        self.assertEqual([entry.run_id for entry in d.rollout_supporters("darkmatter-cli", records, ("npm",))], [LEDGER_RUN_ID, BF_RUN])
        self.assertEqual([entry.run_id for entry in d.rollout_supporters("darkmatter-cli", records)], [LEDGER_RUN_ID])
        self.assertEqual(d.rollout_supporters("biscuit-hash-cli", records), ())
        self.assertEqual([entry.run_id for entry in d.rollout_supporters("biscuit-hash-cli", records, ("npm", "brew"))], [LEDGER_RUN_ID])
        # A newer bf pass under another destination still counts.
        renamed = other_version(bf_entry(npm=registry_record("bf-renamed", "biscuit-file-cli")), "9.0.0", 9100)
        records = ledger(ledger_text([*npm_chain(), renamed]))
        self.assertEqual([entry.run_id for entry in d.rollout_supporters("git-wt-cli", records, ("npm",))], [LEDGER_RUN_ID, 9100])

    def test_each_channel_is_gated_alone(self) -> None:
        """A uv blocker stops only uv: npm, GitHub assets, and brew proceed."""
        records = ledger(ledger_text(npm_chain()))
        d.rollout_supporters("darkmatter-cli", records, ("npm",))
        d.rollout_supporters("darkmatter-cli", records, ("brew", "binstall"))
        with self.assertRaisesRegex(d.DistributionError, "darkmatter-cli cannot publish to uv before a verified biscuit-hash-cli entry records a uv pass"):
            d.rollout_supporters("darkmatter-cli", records, ("npm", "uv"))

    def gate(self, entries: list[dict], forge_runs: dict, channels=("npm",), package: str = "darkmatter-cli") -> None:
        forge = d.FixtureForge({"releases": {}, "tags": {}, "proposals": {}, "runs": forge_runs}, source="forge.json")
        d.gate_rollout(d.Preflight(d.SELECTED, "selected", "t", {"package": package}), ledger(ledger_text(entries)), forge, channels)

    def test_the_gate_confirms_every_supporting_run(self) -> None:
        self.gate(npm_chain(), runs(LEDGER_RUN_ID, BF_RUN))
        with self.assertRaisesRegex(d.DistributionError, rf"verified biscuit-file-cli-v.* names run {BF_RUN}, which does not exist"):
            self.gate(npm_chain(), runs(LEDGER_RUN_ID))
        with self.assertRaisesRegex(d.DistributionError, rf"^run {BF_RUN}: conclusion: is 'failure'"):
            self.gate(npm_chain(), runs(LEDGER_RUN_ID, BF_RUN, **{f"r{BF_RUN}": {"conclusion": "failure"}}))
        with self.assertRaisesRegex(d.DistributionError, rf"^run {LEDGER_RUN_ID}: conclusion: is 'cancelled'"):
            self.gate(npm_chain(), runs(LEDGER_RUN_ID, BF_RUN, **{f"r{LEDGER_RUN_ID}": {"conclusion": "cancelled"}}))
        with self.assertRaisesRegex(d.DistributionError, "before a verified biscuit-file-cli entry records a npm pass"):
            self.gate(npm_chain()[:1], runs(LEDGER_RUN_ID))

    def test_legacy_base_evidence_still_permits_preflight(self) -> None:
        """Without channels the gate is unchanged: the bh chain alone, one run."""
        self.gate([bh_entry()], runs(LEDGER_RUN_ID), channels=())
        self.gate([bh_entry()], runs(LEDGER_RUN_ID), channels=("brew", "binstall"))
        self.gate([], {}, channels=(), package="biscuit-hash-cli")
        with self.assertRaisesRegex(d.DistributionError, "biscuit-hash-cli cannot publish to npm before the first biscuit-hash-cli release is verified"):
            self.gate([], {}, package="biscuit-hash-cli")

    def test_policy_check_locates_a_registry_blocker_at_its_channel(self) -> None:
        npm_md = approve(POLICY_TEXT, "darkmatter-cli", npm=f'"{MD_NPM}"')
        d.check_policy_rollout(policy(npm_md, "current"), ledger(ledger_text(npm_chain())))
        with self.assertRaisesRegex(d.DistributionError, r"^current:\d+:\d+: packages\.darkmatter-cli\.npm: darkmatter-cli cannot publish to npm "
                                                         r"before a verified biscuit-file-cli entry"):
            d.check_policy_rollout(policy(npm_md, "current"), ledger(ledger_text(npm_chain()[:1])))
        bh_npm = approve(POLICY_TEXT, "biscuit-hash-cli", npm=f'"{BH_NPM}"')
        with self.assertRaisesRegex(d.DistributionError, r"packages\.biscuit-hash-cli\.npm: biscuit-hash-cli cannot publish to npm before the first"):
            d.check_policy_rollout(policy(bh_npm, "current"), ledger(ledger_text()))
        # The base approval still reports first, at `approved`.
        with self.assertRaisesRegex(d.DistributionError, r"packages\.darkmatter-cli\.approved: "):
            d.check_policy_rollout(policy(npm_md, "current"), ledger(ledger_text()))


SHA_A, SHA_B = "a" * 64, "b" * 64
NPM_FILE = d.npm_package_name("biscuit-hash-cli")


def publication_receipt(**changes) -> dict:
    receipt = {"kind": "registry_publication", "schema_version": 1, "channel": "npm", "status": "complete",
               "package": "biscuit-hash-cli", "version": "0.1.0", "tag": "biscuit-hash-cli-v0.1.0", "commit": TAG_SHA,
               "name": BH_NPM, "run_id": LEDGER_RUN_ID, "route": "trusted", "dist_tag": "latest",
               "files": {NPM_FILE: {"size": 10, "sha256": SHA_A, "outcome": "uploaded", "remote_sha256": SHA_A}}, "reason": None}
    receipt.update(changes)
    return receipt


def install_receipt(target: str = "aarch64-apple-darwin", **changes) -> dict:
    receipt = {"kind": "registry_install", "schema_version": 1, "channel": "npm", "mode": "public", "environment": "native",
               "package": "biscuit-hash-cli", "version": "0.1.0", "tag": "biscuit-hash-cli-v0.1.0", "commit": TAG_SHA,
               "name": BH_NPM, "target": target, "run_id": LEDGER_RUN_ID, "result": "pass", "command_sha256": SHA_B,
               "reason": None, "transcript": [{"argv": ["bh", "--version"], "exit": 0, "stdout": "bh 0.1.0\n", "stderr": ""}]}
    receipt.update(changes)
    return receipt


def file_record(**changes) -> dict:
    return {**publication_receipt()["files"][NPM_FILE], **changes}


class ReceiptTests(unittest.TestCase):
    """The two receipt validators: an unedited control, then every shape."""

    def assertInvalid(self, parse, payload, message: str) -> None:
        with self.subTest(message=message), self.assertRaisesRegex(d.DistributionError, rf"^r\.json: (files\.[^:]*)?{message}"):
            parse(payload, source="r.json")

    def test_publication_controls(self) -> None:
        parsed = d.parse_publication_receipt(publication_receipt(), source="r.json")
        self.assertEqual((parsed.identity.channel, parsed.status, parsed.files[NPM_FILE].outcome, parsed.dist_tag), ("npm", "complete", "uploaded", "latest"))
        for changes in (
            {"dist_tag": None, "route": None, "files": {NPM_FILE: file_record(outcome="reused")}},
            {"dist_tag": "release-0.1.0"},
            {"route": "first-publish"},
            {"status": "partial", "reason": "one missing", "files": {NPM_FILE: file_record(), "b.tgz": file_record(outcome="missing", remote_sha256=None)}},
            {"status": "pending", "reason": "quota", "files": {NPM_FILE: file_record(outcome="missing", remote_sha256=None)}},
            {"status": "failed", "reason": "network", "files": {NPM_FILE: file_record(outcome="missing", remote_sha256=None)}},
            {"status": "conflict", "reason": "bytes differ", "files": {NPM_FILE: file_record(outcome="conflict", remote_sha256=SHA_B)}},
            {"status": "conflict", "reason": "metadata digest differs", "files": {NPM_FILE: file_record(outcome="conflict", remote_sha256=None)}},
            {"channel": "uv", "name": "biscuit-hash-cli", "dist_tag": None, "files": {"w.whl": file_record(size=0)}},
        ):
            with self.subTest(changes=sorted(changes)):
                d.parse_publication_receipt(publication_receipt(**changes), source="r.json")

    def test_every_invalid_publication_shape_is_located(self) -> None:
        parse = d.parse_publication_receipt
        for payload, message in (
            (None, r"must not be null"),
            ([], r"must be a mapping, found list"),
            ({}, r"channel: is required"),
            (publication_receipt(extra=1), r"extra: unknown field"),
            *[({k: v for k, v in publication_receipt().items() if k != key}, rf"{key}: is required") for key in sorted(d.PUBLICATION_FIELDS)],
            (publication_receipt(kind="registry_install"), r"kind: must be 'registry_publication'"),
            (publication_receipt(schema_version=2), r"schema_version: must be 1"),
            (publication_receipt(schema_version="1"), r"schema_version: must be an integer, found string"),
            (publication_receipt(channel="brew"), r"channel: must be one of \['npm', 'uv'\]"),
            (publication_receipt(channel=None), r"channel: must not be null"),
            (publication_receipt(status="done"), r"status: must be one of"),
            (publication_receipt(package="biscuit-hash"), r"package: 'biscuit-hash' does not ship a binary"),
            (publication_receipt(version="0.1"), r"version: must be a complete SemVer"),
            (publication_receipt(version=1), r"version: must be a string, found integer"),
            (publication_receipt(tag="biscuit-hash-cli-v9.9.9"), r"tag: must be biscuit-hash-cli-v0\.1\.0"),
            (publication_receipt(commit="abc"), r"commit: must be a full 40-digit commit SHA"),
            (publication_receipt(name="Bad Name"), r"name: name 'Bad Name' must be"),
            (publication_receipt(name=None), r"name: must not be null"),
            (publication_receipt(channel="uv", name="Biscuit_Hash", dist_tag=None), r"name: must be the canonical name 'biscuit-hash'"),
            (publication_receipt(run_id=0), r"run_id: must be a positive workflow run id"),
            (publication_receipt(run_id=None), r"run_id: must not be null"),
            (publication_receipt(run_id=True), r"run_id: must be an integer, found boolean"),
            (publication_receipt(route="token"), r"route: must be one of \['trusted', 'first-publish'\]"),
            (publication_receipt(route=1), r"route: must be a string, found integer"),
            (publication_receipt(dist_tag="next"), r"dist_tag: must be null or one of \['latest', 'release-0\.1\.0'\], found 'next'"),
            (publication_receipt(dist_tag="release-0.2.0"), r"dist_tag: must be null or one of"),
            (publication_receipt(dist_tag=""), r"dist_tag: must not be empty"),
            (publication_receipt(channel="uv", name="biscuit-hash-cli", dist_tag="latest"), r"dist_tag: must be null for uv"),
            (publication_receipt(files=None), r"files: must not be null"),
            (publication_receipt(files=[]), r"files: must be a mapping, found list"),
            (publication_receipt(files={}), r"files: must not be empty"),
            (publication_receipt(files={"../x": file_record()}), r"files\.\.\./x: must be a single file name"),
            (publication_receipt(files={NPM_FILE: None}), rf"files\.{re.escape(NPM_FILE)}: must not be null"),
            (publication_receipt(files={NPM_FILE: "uploaded"}), r": must be a mapping, found string"),
            (publication_receipt(files={NPM_FILE: file_record(extra=1)}), r"\.extra: unknown field"),
            (publication_receipt(files={NPM_FILE: {k: v for k, v in file_record().items() if k != "remote_sha256"}}), r"\.remote_sha256: is required"),
            (publication_receipt(files={NPM_FILE: file_record(size=-1)}), r"\.size: must not be negative"),
            (publication_receipt(files={NPM_FILE: file_record(size=1.5)}), r"\.size: must be an integer, found number"),
            (publication_receipt(files={NPM_FILE: file_record(sha256="A" * 64)}), r"\.sha256: must be 64 lowercase hex digits"),
            (publication_receipt(files={NPM_FILE: file_record(sha256=None)}), r"\.sha256: must not be null"),
            (publication_receipt(files={NPM_FILE: file_record(outcome="skipped")}), r"\.outcome: must be one of"),
            (publication_receipt(files={NPM_FILE: file_record(remote_sha256="x")}), r"\.remote_sha256: must be 64 lowercase hex digits"),
            (publication_receipt(files={NPM_FILE: file_record(remote_sha256=SHA_B)}), r"\.remote_sha256: must be the file's sha256 a+ for an 'uploaded' file"),
            (publication_receipt(files={NPM_FILE: file_record(outcome="reused", remote_sha256=None)}), r"\.remote_sha256: must be the file's sha256"),
            (publication_receipt(status="pending", reason="r", files={NPM_FILE: file_record(outcome="missing")}), r"\.remote_sha256: must be null for a 'missing' file"),
            (publication_receipt(status="conflict", reason="r", files={NPM_FILE: file_record(outcome="conflict")}), r"\.remote_sha256: equals the file's sha256"),
            # The status follows the file outcomes.
            (publication_receipt(status="partial", reason="r"), r"status: is 'partial', but file outcomes \['uploaded'\] make it one of \['complete'\]"),
            (publication_receipt(files={NPM_FILE: file_record(outcome="missing", remote_sha256=None)}), r"status: is 'complete', but .* one of \['pending', 'failed'\]"),
            (publication_receipt(status="partial", reason="r", files={NPM_FILE: file_record(outcome="missing", remote_sha256=None)}), r"status: is 'partial'"),
            (publication_receipt(status="partial", reason="r", files={NPM_FILE: file_record(), "b": file_record(outcome="conflict", remote_sha256=SHA_B)}),
             r"status: is 'partial', but .* one of \['conflict'\]"),
            (publication_receipt(status="conflict", reason="r"), r"status: is 'conflict'"),
            (publication_receipt(reason="all good"), r"reason: must be null for a 'complete' receipt"),
            (publication_receipt(status="pending", files={NPM_FILE: file_record(outcome="missing", remote_sha256=None)}), r"reason: must explain a 'pending' receipt"),
            (publication_receipt(status="pending", reason="", files={NPM_FILE: file_record(outcome="missing", remote_sha256=None)}), r"reason: must not be empty"),
        ):
            self.assertInvalid(parse, payload, message)

    def test_install_controls(self) -> None:
        parsed = d.parse_install_receipt(install_receipt(), source="r.json")
        self.assertEqual((parsed.target, parsed.mode, parsed.environment, parsed.result), ("aarch64-apple-darwin", "public", "native", "pass"))
        for changes in ({"mode": "fixture", "run_id": None}, {"environment": "wsl2", "target": "x86_64-unknown-linux-gnu"},
                        {"result": "fail", "command_sha256": None, "reason": "refused", "transcript": []},
                        {"transcript": [{"argv": ["npm", ""], "exit": -9, "stdout": "", "stderr": ""}]},
                        {"channel": "uv", "name": "biscuit-hash-cli"}):
            with self.subTest(changes=sorted(changes)):
                d.parse_install_receipt(install_receipt(**changes), source="r.json")

    def test_every_invalid_install_shape_is_located(self) -> None:
        step = install_receipt()["transcript"][0]
        for payload, message in (
            (None, r"must not be null"),
            ("x", r"must be a mapping, found string"),
            (install_receipt(extra=1), r"extra: unknown field"),
            *[({k: v for k, v in install_receipt().items() if k != key}, rf"{key}: is required") for key in sorted(d.INSTALL_FIELDS)],
            (install_receipt(kind="registry_publication"), r"kind: must be 'registry_install'"),
            (install_receipt(mode="dry-run"), r"mode: must be one of \['public', 'fixture'\]"),
            (install_receipt(mode=None), r"mode: must not be null"),
            (install_receipt(environment="wsl"), r"environment: must be one of \['native', 'wsl2'\]"),
            (install_receipt(target=d.MSVC_TARGET), r"target: must be one of"),
            (install_receipt(target=None), r"target: must not be null"),
            (install_receipt(run_id=0), r"run_id: must be a positive workflow run id or null"),
            (install_receipt(run_id="1"), r"run_id: must be an integer, found string"),
            (install_receipt(result="ok"), r"result: must be one of \['pass', 'fail'\]"),
            (install_receipt(command_sha256="z" * 64), r"command_sha256: must be 64 lowercase hex digits"),
            (install_receipt(command_sha256=None), r"command_sha256: must name the installed command's digest for a 'pass'"),
            (install_receipt(reason="fine"), r"reason: must be null for a 'pass' receipt"),
            (install_receipt(result="fail", reason=None), r"reason: must explain a 'fail' receipt"),
            (install_receipt(transcript=None), r"transcript: must not be null"),
            (install_receipt(transcript={}), r"transcript: must be a list, found mapping"),
            (install_receipt(transcript=[]), r"transcript: must not be empty"),
            (install_receipt(transcript=[step, "npm install"]), r"transcript\[1\]: must be a mapping, found string"),
            (install_receipt(transcript=[{**step, "cwd": "/"}]), r"transcript\[0\]\.cwd: unknown field"),
            (install_receipt(transcript=[{k: v for k, v in step.items() if k != "exit"}]), r"transcript\[0\]\.exit: is required"),
            (install_receipt(transcript=[{**step, "argv": []}]), r"transcript\[0\]\.argv: must not be empty"),
            (install_receipt(transcript=[{**step, "argv": "bh --version"}]), r"transcript\[0\]\.argv: must be a list, found string"),
            (install_receipt(transcript=[{**step, "argv": ["bh", 1]}]), r"transcript\[0\]\.argv\[1\]: must be a string, found integer"),
            (install_receipt(transcript=[{**step, "argv": ["", "x"]}]), r"transcript\[0\]\.argv\[0\]: must not be empty"),
            (install_receipt(transcript=[{**step, "argv": [None]}]), r"transcript\[0\]\.argv\[0\]: must not be null"),
            (install_receipt(transcript=[{**step, "exit": None}]), r"transcript\[0\]\.exit: must not be null"),
            (install_receipt(transcript=[{**step, "exit": "0"}]), r"transcript\[0\]\.exit: must be an integer"),
            (install_receipt(transcript=[{**step, "stdout": None}]), r"transcript\[0\]\.stdout: must not be null"),
            (install_receipt(transcript=[{**step, "stderr": 0}]), r"transcript\[0\]\.stderr: must be a string, found integer"),
            (install_receipt(version="0.1.0-rc.1", tag="biscuit-hash-cli-v0.1.0"), r"tag: must be biscuit-hash-cli-v0\.1\.0-rc\.1"),
        ):
            self.assertInvalid(d.parse_install_receipt, payload, message)

    def test_receipts_load_by_kind_from_any_depth(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "distribution-npm-publication").mkdir()
            (root / "distribution-npm-publication" / "receipt.json").write_bytes(d.render_json(publication_receipt()))
            (root / "npm-install-aarch64").mkdir()
            (root / "npm-install-aarch64" / "install.json").write_bytes(d.render_json(install_receipt()))
            (root / "notes.txt").write_text("ignored: not JSON by name")
            loaded = d.load_receipts(root)
            self.assertEqual([type(receipt).__name__ for receipt in loaded], ["PublicationReceipt", "InstallReceipt"])
            (root / "other.json").write_bytes(d.render_json({"kind": "tap_report"}))
            with self.assertRaisesRegex(d.DistributionError, r"other\.json: kind: must be one of \['registry_install', 'registry_publication'\], found 'tap_report'"):
                d.load_receipts(root)
            (root / "other.json").write_text('{"kind": "registry_install", "kind": "x"}')
            with self.assertRaisesRegex(d.DistributionError, r"other\.json: invalid JSON: duplicate object key 'kind'"):
                d.load_receipts(root)
            (root / "other.json").write_bytes(d.render_json([]))
            with self.assertRaisesRegex(d.DistributionError, r"other\.json: must be a mapping, found list"):
                d.load_receipts(root)
            (root / "other.json").unlink()
            with self.assertRaisesRegex(d.DistributionError, r"absent: is not a directory"):
                d.load_receipts(root / "absent")


class RegistryCandidateTests(unittest.TestCase):
    """Rule 5: a registry channel enters the candidate only from successful
    jobs and this run's complete, identity-matching receipts."""

    FILES = {"npm": {NPM_FILE: (10, SHA_A)}}

    def setUp(self) -> None:
        self.selection = selected(npm=f'"{BH_NPM}"')
        self.receipts = [publication_receipt()] + [install_receipt(target) for target in d.TARGETS]

    def candidate(self, receipts=None, files=FILES, selection=None, **results) -> dict:
        parsed = [(d.parse_publication_receipt if r["kind"] == "registry_publication" else d.parse_install_receipt)(r, source=f"r{i}.json")
                  for i, r in enumerate(self.receipts if receipts is None else receipts)]
        jobs = {"npm_publish": "success", "npm_install": "success", **results}
        return d.rollout_candidate(selection or self.selection, run_id=LEDGER_RUN_ID, **NO_CHANNELS, **jobs,
                                   receipts=parsed, registry_files=files)

    def test_a_complete_npm_run_records_its_registry(self) -> None:
        entry = self.candidate()
        self.assertEqual(entry["registries"], {"npm": registry_record(BH_NPM)})
        parsed = ledger(ledger_text([entry])).verified[0]
        self.assertEqual(parsed.registries, (("npm", BH_NPM),))
        # Fixture, WSL2, and unselected-channel receipts are not counted.
        noise = [install_receipt(mode="fixture", run_id=None), install_receipt(environment="wsl2", target="x86_64-unknown-linux-gnu"),
                 install_receipt(channel="uv", name="biscuit-hash-cli", run_id=1),
                 publication_receipt(channel="uv", name="biscuit-hash-cli", dist_tag=None, run_id=1)]
        self.assertEqual(self.candidate(self.receipts + noise), entry)

    def test_no_registry_keeps_the_legacy_candidate_byte_identical(self) -> None:
        entry = d.rollout_candidate(selected(), run_id=LEDGER_RUN_ID, **NO_CHANNELS)
        self.assertNotIn("registries", entry)
        self.assertEqual(d.rollout_candidate(selected(), run_id=LEDGER_RUN_ID, **NO_CHANNELS,
                                             receipts=[d.parse_install_receipt(install_receipt(), source="r")]), entry)

    def test_failed_or_mismatched_evidence_proposes_nothing(self) -> None:
        publication, installs = self.receipts[0], self.receipts[1:]
        missing_file = {"status": "partial", "reason": "r", "files": {NPM_FILE: file_record(), "x.tgz": file_record(outcome="missing", remote_sha256=None)}}
        for name, kwargs, message in (
            ("publish failed", {"npm_publish": "failure"}, "npm-publish: is 'failure'; an enabled registry channel's job must be 'success'"),
            ("install cancelled", {"npm_install": "cancelled"}, "npm-install: is 'cancelled'"),
            ("install skipped", {"npm_install": "skipped"}, "npm-install: is 'skipped'"),
            ("unselected channel ran", {"uv_publish": "success"}, "pypi-publish: is 'success'; a disabled channel's job must be 'skipped'"),
            ("unknown result", {"uv_install": "ok"}, "--uv-install: must be one of"),
            ("no bundle", {"files": None}, "--bundle: is required"),
            ("no publication", {"receipts": installs}, "npm publication: needs exactly one receipt from this run, found []"),
            ("two publications", {"receipts": [publication, publication, *installs]}, "needs exactly one receipt"),
            ("partial", {"receipts": [publication_receipt(**missing_file), *installs]}, "status: is 'partial'; only a complete publication"),
            ("another run", {"receipts": [publication_receipt(run_id=1), *installs]}, "run_id: is 1, not this run's 9001"),
            ("another name", {"receipts": [publication_receipt(name="@other/bh"), *installs]}, "but this run's npm release is"),
            ("another commit", {"receipts": [publication_receipt(commit="3" * 40), *installs]}, "but this run's npm release is"),
            ("other files", {"files": {"npm": {"other.tgz": (10, SHA_A)}}}, "files: must be exactly the bundle's ['other.tgz']"),
            ("other bytes", {"files": {"npm": {NPM_FILE: (10, SHA_B)}}}, f"files.{NPM_FILE}: records 10 bytes {SHA_A}, but the bundle's file is 10 bytes {SHA_B}"),
            ("other size", {"files": {"npm": {NPM_FILE: (11, SHA_A)}}}, "but the bundle's file is 11 bytes"),
            ("a target missing", {"receipts": [publication, *installs[:3]]}, "npm install: has no public native passing receipt from this run for ['x86_64-unknown-linux-gnu']"),
            ("only fixtures", {"receipts": [publication, *[install_receipt(t, mode="fixture") for t in d.TARGETS]]}, "has no public native passing receipt"),
            ("a failed target", {"receipts": [publication, *installs[:3], install_receipt("x86_64-unknown-linux-gnu", result="fail", reason="r")]},
             "result: is 'fail'; every target's install must pass"),
            ("a duplicate target", {"receipts": [publication, *installs, install_receipt()]}, "target: aarch64-apple-darwin is already proved by"),
            ("an install of another run", {"receipts": [publication, *installs[:3], install_receipt("x86_64-unknown-linux-gnu", run_id=None)]},
             "run_id: is None, not this run's 9001"),
        ):
            with self.subTest(name), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                self.candidate(**kwargs)

    def test_both_registries_are_recorded_only_when_both_succeed(self) -> None:
        selection = selected(npm=f'"{BH_NPM}"', uv='"biscuit-hash-cli"')
        wheels = sorted(d.expected_registry_files(selection, "uv"))
        files = {"npm": {NPM_FILE: (10, SHA_A)}, "uv": {wheel: (20, SHA_A) for wheel in wheels}}

        def wheel_record(outcome: str = "uploaded") -> dict:
            return file_record(size=20, outcome=outcome, remote_sha256=None if outcome == "missing" else SHA_A)

        def uv_publication(**changes) -> dict:
            return publication_receipt(**{"channel": "uv", "name": "biscuit-hash-cli", "dist_tag": None,
                                          "files": {wheel: wheel_record() for wheel in wheels}, **changes})

        uv_installs = [install_receipt(target, channel="uv", name="biscuit-hash-cli") for target in d.TARGETS]
        receipts = [*self.receipts, uv_publication(), *uv_installs]
        jobs = {"uv_publish": "success", "uv_install": "success"}
        entry = self.candidate(receipts, files, selection, **jobs)
        self.assertEqual(entry["registries"], {"npm": registry_record(BH_NPM), "uv": registry_record("biscuit-hash-cli")})
        self.assertEqual(ledger(ledger_text([entry])).verified[0].registries, (("npm", BH_NPM), ("uv", "biscuit-hash-cli")))

        # A PyPI failure mints nothing, however npm went; npm's own receipts
        # stay in its artifacts. A partial or pending PyPI write is never a pass.
        partial = {wheel: wheel_record("uploaded" if index == 0 else "missing") for index, wheel in enumerate(wheels)}
        pending = {wheel: wheel_record("missing") for wheel in wheels}
        for name, kwargs, message in (
            ("publisher failed", {**jobs, "uv_publish": "failure"}, "pypi-publish: is 'failure'; an enabled registry channel's job must be 'success'"),
            ("publisher cancelled", {**jobs, "uv_publish": "cancelled"}, "pypi-publish: is 'cancelled'"),
            ("install failed", {**jobs, "uv_install": "failure"}, "pypi-install: is 'failure'"),
            ("install skipped", {**jobs, "uv_install": "skipped"}, "pypi-install: is 'skipped'"),
            ("partial write", {**jobs, "receipts": [*self.receipts, uv_publication(status="partial", reason="r", files=partial), *uv_installs]},
             "status: is 'partial'; only a complete publication"),
            ("pending quota", {**jobs, "receipts": [*self.receipts, uv_publication(status="pending", reason="r", route=None, files=pending), *uv_installs]},
             "status: is 'pending'; only a complete publication"),
            ("a uv target missing", {**jobs, "receipts": [*self.receipts, uv_publication(), *uv_installs[:3]]},
             "uv install: has no public native passing receipt from this run for ['x86_64-unknown-linux-gnu']"),
            ("npm's receipt for uv", {**jobs, "receipts": [*self.receipts, *uv_installs]}, "uv publication: needs exactly one receipt"),
        ):
            with self.subTest(name), self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                self.candidate(kwargs.pop("receipts", receipts), files, selection, **kwargs)

    def test_the_command_reads_receipts_and_the_bundle(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            payload = root / "bundle" / d.REGISTRIES_DIR / "npm"
            payload.mkdir(parents=True)
            (payload / NPM_FILE).write_bytes(b"0123456789")
            digest = hashlib.sha256(b"0123456789").hexdigest()
            receipts = root / "receipts"
            for index, receipt in enumerate([publication_receipt(files={NPM_FILE: file_record(sha256=digest, remote_sha256=digest)}),
                                             *self.receipts[1:]]):
                (receipts / f"artifact-{index}").mkdir(parents=True)
                (receipts / f"artifact-{index}" / "receipt.json").write_bytes(d.render_json(receipt))
            (root / "selection.json").write_bytes(d.render_json(self.selection.record))
            base = ["rollout-candidate", "--selection", str(root / "selection.json"), "--run-id", str(LEDGER_RUN_ID),
                    "--install", "success", "--binstall", "skipped", "--tap", "skipped", "--brew-install", "skipped", "--formula-current", ""]

            def run(*extra: str) -> tuple[int, dict, str]:
                out, err = io.StringIO(), io.StringIO()
                with redirect_stdout(out), redirect_stderr(err):
                    code = d.main([*base, *extra], env={})
                return code, json.loads(out.getvalue()), err.getvalue()

            jobs = ("--npm-publish", "success", "--npm-install", "success")
            code, out, _ = run(*jobs, "--receipts", str(receipts), "--bundle", str(root / "bundle"))
            self.assertEqual((code, out["registries"]), (0, {"npm": registry_record(BH_NPM)}))
            code, out, err = run(*jobs, "--receipts", str(receipts))
            self.assertEqual((code, out["status"]), (2, "invalid"))
            self.assertIn("--bundle: is required: the selection publishes to ['npm']", err)
            code, _, err = run("--receipts", str(receipts), "--bundle", str(root / "bundle"))
            self.assertIn("npm-publish: is 'skipped'", err)
            (payload / "extra.tgz").write_bytes(b"x")
            code, _, err = run(*jobs, "--receipts", str(receipts), "--bundle", str(root / "bundle"))
            self.assertIn("npm: must hold exactly the npm payload; unexpected ['extra.tgz']", err)
            (payload / "extra.tgz").unlink()
            (receipts / "artifact-0" / "receipt.json").write_text('{"kind": "registry_publication",')
            code, _, err = run(*jobs, "--receipts", str(receipts), "--bundle", str(root / "bundle"))
            self.assertRegex(err, r"artifact-0/receipt\.json: invalid JSON")


def git(root: Path, *args: str) -> str:
    env = {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_SYSTEM": os.devnull, "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t",
           "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t", "PATH": os.environ.get("PATH", "")}
    return subprocess.run(["git", "-C", str(root), *args], check=True, capture_output=True, text=True, env=env).stdout.strip()


class ReadMainPolicyTests(unittest.TestCase):
    """`read_main_policy` against a local repository standing in for canonical main."""

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)
        (self.dir / "metadata.json").write_text(METADATA, encoding="utf-8")
        self.remote = self.dir / "main"
        for relative in ("Cargo.toml", "schematic/schema/Cargo.toml", "darkmatter/dmls/zed-dmls/Cargo.toml", d.ROLLOUT_LEDGER):
            (self.remote / relative).parent.mkdir(parents=True, exist_ok=True)
            (self.remote / relative).write_bytes((REPO / relative).read_bytes())
        (self.remote / "docs").mkdir()
        self.commit_policy(approve(POLICY_TEXT, "biscuit-hash-cli"), init=True)
        self.checkout = self.dir / "checkout"
        self.checkout.mkdir()
        git(self.checkout, "init", "--quiet")

    def commit_policy(self, text: str, init: bool = False) -> str:
        (self.remote / "docs/deployment.yaml").write_text(text, encoding="utf-8")
        if init:
            git(self.remote, "init", "--quiet", "--initial-branch=main")
        git(self.remote, "add", "-A")
        git(self.remote, "commit", "--quiet", "--no-gpg-sign", "-m", "policy")
        return git(self.remote, "rev-parse", "HEAD")

    def read(self) -> d.MainPolicy:
        return d.read_main_policy(self.checkout, remote=self.remote.as_uri(), metadata=self.dir / "metadata.json")

    def test_each_read_fetches_mains_current_revision(self) -> None:
        first = self.read()
        self.assertEqual(first.commit, git(self.remote, "rev-parse", "HEAD"))
        self.assertTrue(first.policy.entries["biscuit-hash-cli"].approved)
        self.assertEqual(first.ledger.verified, ())
        self.assertRegex(first.policy.source, rf"^main@{first.commit} .*docs/deployment\.yaml$")
        revoked = self.commit_policy(POLICY_TEXT)
        second = self.read()
        self.assertEqual(second.commit, revoked)
        self.assertFalse(second.policy.entries["biscuit-hash-cli"].approved)

    def test_failures_are_located_errors(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, r"^git fetch \(.*checkout\): "):
            d.read_main_policy(self.checkout, remote=(self.dir / "absent").as_uri(), metadata=self.dir / "metadata.json")
        self.commit_policy("packages: [")
        with self.assertRaisesRegex(d.DistributionError, r"^main@[0-9a-f]{40} .*deployment\.yaml"):
            self.read()
        self.commit_policy(approve(POLICY_TEXT, "biscuit-hash-cli"))
        (self.remote / d.ROLLOUT_LEDGER).unlink()
        git(self.remote, "commit", "--quiet", "--no-gpg-sign", "-am", "drop ledger")
        with self.assertRaisesRegex(d.DistributionError, r"rollout\.json: cannot read"):
            self.read()


class AuthorizeForge(FakePublishForge):
    def __init__(self, selection: d.Selection, workflow_runs: dict | None = None) -> None:
        super().__init__(selection)
        self.runs = workflow_runs or {}

    def workflow_run(self, run_id):
        self.calls.append(("run", run_id))
        return self.runs.get(str(run_id))


class AuthorizeWriteTests(unittest.TestCase):
    """Rule 11: every external write is authorized by main read at that moment."""

    def setUp(self) -> None:
        self.selection = selected("darkmatter-cli", npm=f'"{MD_NPM}"')
        self.forge = AuthorizeForge(self.selection, runs(LEDGER_RUN_ID, BF_RUN))
        self.main = d.MainPolicy("0" * 40, policy(approve(POLICY_TEXT, "darkmatter-cli", npm=f'"{MD_NPM}"'), "main"),
                                 ledger(ledger_text(npm_chain())))
        self.reads = 0

    def read_main(self) -> d.MainPolicy:
        self.reads += 1
        return self.main

    def authorize(self, selection: d.Selection | None = None, channels=("npm",)) -> d.ReleaseState:
        return d.authorize_write(selection or self.selection, self.forge, self.read_main, channels=channels)

    def test_a_permitted_write_returns_the_release(self) -> None:
        state = self.authorize()
        self.assertEqual((state.release_id, state.tag, self.reads), (42, self.selection.tag, 1))
        self.assertEqual([call for call in self.forge.calls if call[0] == "run"], [("run", LEDGER_RUN_ID), ("run", BF_RUN)])

    def test_main_now_decides(self) -> None:
        for name, text, message in (
            ("revoked approval", POLICY_TEXT, "main: packages.darkmatter-cli.approved: approval was revoked after preflight"),
            ("revoked channel", approve(POLICY_TEXT, "darkmatter-cli"), "packages.darkmatter-cli.npm: resolved to '@yankeeinlondon/darkmatter-cli' at preflight but is now None"),
            ("renamed", approve(POLICY_TEXT, "darkmatter-cli", npm='"@other/md"'), "but is now '@other/md'"),
        ):
            with self.subTest(name):
                self.main = d.MainPolicy("0" * 40, policy(text, "main"), self.main.ledger)
                self.forge.calls.clear()
                with self.assertRaisesRegex(d.DistributionError, re.escape(message)):
                    self.authorize()
                self.assertEqual(self.forge.calls, [])

    def test_only_the_named_channel_is_rechecked(self) -> None:
        both = selected("darkmatter-cli", npm=f'"{MD_NPM}"', brew="md")
        self.main = d.MainPolicy("0" * 40, policy(approve(POLICY_TEXT, "darkmatter-cli", npm=f'"{MD_NPM}"'), "main"), self.main.ledger)
        self.forge = AuthorizeForge(both, runs(LEDGER_RUN_ID, BF_RUN))
        self.authorize(both)
        with self.assertRaisesRegex(d.DistributionError, "packages.darkmatter-cli.brew: resolved to 'md'"):
            self.authorize(both, channels=("brew",))

    def test_refusals(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, r"selection: channels\.uv: is not selected"):
            self.authorize(channels=("uv",))
        with self.assertRaisesRegex(d.DistributionError, "channels: name at least one channel"):
            self.authorize(channels=())
        self.assertEqual(self.reads, 0)
        self.main = d.MainPolicy("0" * 40, self.main.policy, ledger(ledger_text(npm_chain()[:1])))
        with self.assertRaisesRegex(d.DistributionError, "darkmatter-cli cannot publish to npm before a verified biscuit-file-cli entry"):
            self.authorize()
        self.main = d.MainPolicy("0" * 40, self.main.policy, ledger(ledger_text(npm_chain())))
        self.forge.runs = runs(LEDGER_RUN_ID, BF_RUN, **{f"r{BF_RUN}": {"conclusion": "failure"}})
        with self.assertRaisesRegex(d.DistributionError, rf"run {BF_RUN}: conclusion: is 'failure'"):
            self.authorize()
        self.forge = AuthorizeForge(self.selection, runs(LEDGER_RUN_ID, BF_RUN))
        self.forge.tags[self.selection.tag] = "3" * 40
        with self.assertRaisesRegex(d.DistributionError, "a published tag is never moved"):
            self.authorize()
        self.forge = AuthorizeForge(self.selection, runs(LEDGER_RUN_ID, BF_RUN))
        self.forge.releases[self.selection.tag] = release(self.selection.tag, draft=True)
        with self.assertRaisesRegex(d.DistributionError, "is a draft"):
            self.authorize()
        prerelease = d.Selection(self.selection.record | {"prerelease": True})
        with self.assertRaisesRegex(d.DistributionError, r"selection: prerelease: is flagged prerelease"):
            self.authorize(prerelease)
        with self.assertRaisesRegex(d.DistributionError, "only a publishable release or recovery selection"):
            self.authorize(d.Selection(self.selection.record | {"mode": "verify", "publishable": False}))
        with self.assertRaises(TypeError):
            d.authorize_write(self.selection.record, self.forge, self.read_main, channels=("npm",))

    def test_a_release_marked_prerelease_after_preflight_refuses_every_registry(self) -> None:
        """The saved selection says stable; the Release as fetched now decides."""
        for channel, name in (("npm", BH_NPM), ("uv", "biscuit-hash-cli")):
            with self.subTest(channel):
                selection = selected(**{channel: json.dumps(name)})
                forge = AuthorizeForge(selection, runs(LEDGER_RUN_ID))
                main = d.MainPolicy("0" * 40, policy(approve(POLICY_TEXT, "biscuit-hash-cli", **{channel: json.dumps(name)}), "main"),
                                    ledger(ledger_text([bh_entry()])))
                self.assertFalse(d.authorize_write(selection, forge, lambda: main, channels=(channel,)).prerelease)
                forge.releases[selection.tag] = release(selection.tag, prerelease=True)
                forge.calls.clear()
                with self.assertRaisesRegex(d.DistributionError, rf"release {selection.tag}: prerelease: is flagged prerelease, "
                                                                 rf"but registry channels \({channel}\) receive only stable releases"):
                    d.authorize_write(selection, forge, lambda: main, channels=(channel,))
                self.assertFalse(selection.record["prerelease"])
                # Refused before the rollout gate reads any supporting run.
                self.assertEqual([call for call in forge.calls if call[0] == "run"], [])

    def test_a_late_prerelease_flag_still_permits_an_archive_write(self) -> None:
        """Archive channels keep their prerelease handling."""
        both = selected(npm=json.dumps(BH_NPM), brew="bh")
        forge = AuthorizeForge(both, runs(LEDGER_RUN_ID))
        main = d.MainPolicy("0" * 40, policy(approve(POLICY_TEXT, "biscuit-hash-cli", npm=json.dumps(BH_NPM), brew="bh"), "main"),
                            ledger(ledger_text([bh_entry()])))
        forge.releases[both.tag] = release(both.tag, prerelease=True)
        self.assertTrue(d.authorize_write(both, forge, lambda: main, channels=("brew",)).prerelease)
        with self.assertRaisesRegex(d.DistributionError, "is flagged prerelease"):
            d.authorize_write(both, forge, lambda: main, channels=("brew", "npm"))

    def test_a_revocation_between_two_writes_stops_the_second(self) -> None:
        """A publisher authorizes before each write; main changes in between."""
        writes = []
        for _ in range(2):
            try:
                self.authorize()
            except d.DistributionError as error:
                self.assertIn("approval was revoked", str(error))
                break
            writes.append("write")
            self.main = d.MainPolicy("1" * 40, policy(POLICY_TEXT, "main"), self.main.ledger)
        self.assertEqual((writes, self.reads), (["write"], 2))

    def test_the_production_authorizer_is_wired_to_main_and_github(self) -> None:
        env = {"GITHUB_REPOSITORY": d.CANONICAL_REPOSITORY, "GITHUB_TOKEN": "t", "RELEASE_APP_BOT_LOGIN": "app[bot]"}
        with mock.patch.object(d, "authorize_write") as authorize, mock.patch.object(d, "read_main_policy") as read:
            check = d.registry_authorizer(self.selection, "npm", current_root=Path("main"), env=env, evidence_client=None)
            authorize.assert_not_called()
            check()
            check()
            self.assertEqual(authorize.call_count, 2)
            args, kwargs = authorize.call_args
            self.assertEqual((args[0], kwargs["channels"]), (self.selection, ("npm",)))
            self.assertIsInstance(args[1], d.GitHubForge)
            self.assertEqual((args[1].repository, args[1].token, args[1].bot_login, args[1].client), (d.CANONICAL_REPOSITORY, "t", "app[bot]", None))
            args[2]()
            read.assert_called_once_with(Path("main"))
        with self.assertRaisesRegex(d.DistributionError, "GITHUB_REPOSITORY: is 'someone/fork'"):
            d.registry_authorizer(self.selection, "npm", current_root=Path("main"), env={**env, "GITHUB_REPOSITORY": "someone/fork"}, evidence_client=None)
        with self.assertRaisesRegex(d.DistributionError, "channel: must be one of"):
            d.registry_authorizer(self.selection, "brew", current_root=Path("main"), env=env, evidence_client=None)


class PublishRevocationTests(unittest.TestCase):
    """Rule 11 for the Release asset upload: main is read before each upload."""

    def setUp(self) -> None:
        self.prov = built_assets(self)
        self.selection = self.prov.selection
        self.assets = {path.name: path for path in self.prov.assets.iterdir()}
        self.order = d.upload_order(self.selection)
        self.forge = FakePublishForge(self.selection)
        self.reads = 0

    def publish(self, revoke_at: int, text: str = POLICY_TEXT) -> None:
        approved, revoked = policy(approve(POLICY_TEXT, "biscuit-hash-cli"), "main"), policy(text, "main")

        def read() -> d.Policy:
            self.reads += 1
            return revoked if self.reads >= revoke_at else approved

        d.publish_release_assets(self.selection, self.assets, self.forge, read, fresh_rebuild=False)

    def test_each_upload_reads_main_first(self) -> None:
        self.publish(revoke_at=10_000)
        self.assertEqual(self.reads, 1 + len(self.order))
        self.forge = FakePublishForge(self.selection, {name: path.read_bytes() for name, path in self.assets.items()})
        self.reads = 0
        self.publish(revoke_at=10_000)
        self.assertEqual(self.reads, 1, "a retry with nothing missing writes nothing and reads once")

    def test_a_revocation_mid_run_stops_the_next_upload(self) -> None:
        with self.assertRaisesRegex(d.DistributionError, r"main: packages\.biscuit-hash-cli\.approved: approval was revoked after preflight; nothing more is written"):
            self.publish(revoke_at=4)
        self.assertEqual(self.forge.uploads(), self.order[:2])
        self.assertNotIn(d.PROVENANCE_NAME, self.forge.assets)

    def test_a_channel_revocation_mid_run_stops_the_next_upload(self) -> None:
        brew = selection_for("biscuit-hash-cli", brew="bh")
        formula = self.prov.assets / "bh.rb"
        formula.write_bytes(b"class Bh < Formula\nend\n")
        self.selection, self.assets = brew, {**self.assets, "bh.rb": formula}
        self.order = d.upload_order(brew)
        self.forge = FakePublishForge(brew)
        approved = policy(approve(POLICY_TEXT, "biscuit-hash-cli", brew="bh"), "main")
        revoked = policy(approve(POLICY_TEXT, "biscuit-hash-cli"), "main")
        reads = iter([approved, approved] + [revoked] * 100)
        with self.assertRaisesRegex(d.DistributionError, r"packages\.biscuit-hash-cli\.brew: resolved to 'bh' at preflight but is now None"):
            d.publish_release_assets(brew, self.assets, self.forge, lambda: next(reads), fresh_rebuild=False)
        self.assertEqual(self.forge.uploads(), self.order[:1])


if __name__ == "__main__":
    unittest.main()
