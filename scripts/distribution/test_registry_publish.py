#!/usr/bin/env python3
"""Tests for `registry_publish.py`: npm planning, byte reconciliation, the
single guarded write, and the publication receipt, through an in-process fake
registry, a fake npm runner, and a recorded sleep. Nothing here touches the
network or runs npm."""

from __future__ import annotations

import hashlib
import io
import json
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from typing import Any, Callable
from unittest import mock

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
sys.path.insert(0, str(HERE))
import npm_package  # noqa: E402
import pypi_wheel  # noqa: E402
import registry_publish as rp  # noqa: E402
import distribution as d  # noqa: E402
import test_distribution as td  # noqa: E402  (the shared authorization's fixtures)

NAME = "@yankeeinlondon/biscuit-hash-cli"
VERSION = "0.1.0"
RUN_ID = 77
PACKUMENT_URL = "https://registry.npmjs.org/@yankeeinlondon%2fbiscuit-hash-cli"
TARBALL_URL = "https://registry.npmjs.org/@yankeeinlondon/biscuit-hash-cli/-/biscuit-hash-cli-0.1.0.tgz"
RECEIPT_KEYS = {"kind", "schema_version", "channel", "status", "package", "version", "tag", "commit", "name", "run_id",
                "route", "dist_tag", "files", "reason"}
FILE_KEYS = {"size", "sha256", "outcome", "remote_sha256"}
TOKEN = "npm_SECRETTOKENVALUE"
OIDC = {"ACTIONS_ID_TOKEN_REQUEST_URL": "https://token.actions.example/x", "ACTIONS_ID_TOKEN_REQUEST_TOKEN": "oidc-request"}
BASE_ENV = {"PATH": "/usr/bin:/bin", "HOME": "/home/runner", "NODE_AUTH_TOKEN": "setup-node-token", "NPM_TOKEN": "t",
            "npm_config_//registry.npmjs.org/:_authToken": "x", "NPM_CONFIG_IGNORE_SCRIPTS": "false",
            "npm_config_userconfig": "/home/runner/.npmrc"}

_TMP = tempfile.TemporaryDirectory()
BUILD = Path(_TMP.name)


def release_record(**changes: Any) -> dict:
    record = d.load_json((HERE / "fixtures/npm/selection.json").read_bytes(), source="selection.json")
    record.update(mode="release", publishable=True, reason="release biscuit-hash-cli-v0.1.0")
    record.update(changes)
    return record


def _build_bundle(root: Path = BUILD, record: dict | None = None) -> tuple[d.Selection, Path]:
    """A real schema-2 bundle: archives with stand-in commands, dist's real
    plan, the npm payload `npm_package.harden` writes from the checked-in
    raw dist package, and, for a uv selection, `pypi_wheel`'s wheels of
    the same commands."""
    selection = d.Selection.from_json(record or release_record(), source="selection")
    plan = d.load_json((REPO / "scripts/ci/fixtures/distribution/dist-plan-biscuit-hash-cli-npm.json").read_bytes(), source="plan")
    assets = root / "assets"
    assets.mkdir(parents=True)
    source = d.source_text(selection).encode()
    lines = []
    for target in selection.targets:
        name = d.archive_name(selection.package, target)
        with tarfile.open(assets / name, "w:xz") as tar:
            members = {"bh": f"#!/bin/sh\necho {target}\n".encode(), "LICENSE": b"l\n", "README.md": b"r\n",
                       "SOURCE.txt": source, "THIRD-PARTY-NOTICES.md": b"n\n"}
            for member, data in sorted(members.items()):
                info = tarfile.TarInfo(f"{selection.package}-{target}/{member}")
                info.size, info.mode = len(data), 0o755 if "." not in member else 0o644
                tar.addfile(info, io.BytesIO(data))
        line = f"{hashlib.sha256((assets / name).read_bytes()).hexdigest()}  {name}\n"
        (assets / f"{name}.sha256").write_text(line)
        lines.append(line)
    (assets / f"{selection.package}-installer.sh").write_bytes(b"#!/bin/sh\n")
    (assets / "sha256.sum").write_text("".join(lines))
    environments = [{"target": target, "rustc": "rustc 1.98.1 (abc 2026-08-05)",
                     "image": {"container": "ubuntu:22.04@sha256:" + "0" * 64} if "linux" in target else {"runner": "macos-15", "xcode": "Xcode 16.4"}}
                    for target in d.TARGETS]
    (assets / d.PROVENANCE_NAME).write_bytes(d.render_json(d.build_provenance(selection, plan, assets, environments)))
    npm_package.harden(HERE / "fixtures/npm/biscuit-hash-cli-npm-package.tar.gz", selection.record, d.read_checksums(assets),
                       root / "registries" / "npm")
    if "uv" in selection.channels:
        chosen = pypi_wheel.parse_selection(selection.record)
        (root / "registries/uv").mkdir()
        (root / "registries/audits").mkdir()
        for target in selection.targets:
            members = {"bh": f"#!/bin/sh\necho {target}\n".encode(), "LICENSE": b"l\n", "THIRD-PARTY-NOTICES.md": b"n\n",
                       "SOURCE.txt": source}
            tag = f"py3-none-{d.WHEEL_PLATFORMS[target]}"
            (root / "registries/uv" / pypi_wheel.wheel_filename(chosen, tag)).write_bytes(pypi_wheel.wheel_bytes(chosen, members, tag))
            (root / "registries/audits" / f"{target}.json").write_text(json.dumps({"target": target}))
    d.write_bundle(selection, plan, assets, environments, RUN_ID, root / "bundle", registries=root / "registries")
    return selection, root / "bundle"


SELECTION, BUNDLE = _build_bundle()
TGZ = BUNDLE / "registries/npm/biscuit-hash-cli-npm-package.tgz"
TGZ_BYTES = TGZ.read_bytes()
TGZ_SHA = hashlib.sha256(TGZ_BYTES).hexdigest()
OTHER_BYTES = b"different bytes"


def tearDownModule() -> None:
    _TMP.cleanup()


def response(status: int, body: bytes = b"", **headers: str) -> rp.Response:
    return rp.Response(status, {key.lower(): value for key, value in headers.items()}, [body] if body else [])


class FakeNpm:
    """The public registry: a packument (or 404) and tarballs by URL.
    `queued[url]` overrides the next responses for that URL, in order; an
    exception there is raised as a transport error."""

    def __init__(self) -> None:
        self.document: dict | None = None
        self.tarballs: dict[str, bytes] = {}
        self.queued: dict[str, list[Any]] = {}
        self.requests: list[str] = []

    def add(self, version: str, data: bytes, *, latest: bool = True, name: str = NAME) -> None:
        if self.document is None:
            self.document = {"name": name, "versions": {}, "dist-tags": {}}
        url = rp.npm_tarball_url(name, version)
        self.document["versions"][version] = {"name": name, "version": version, "dist": {"tarball": url}}
        if latest:
            self.document["dist-tags"]["latest"] = version
        self.tarballs[url] = data

    def transport(self, url: str, headers: dict) -> rp.Response:
        self.requests.append(url)
        if self.queued.get(url):
            item = self.queued[url].pop(0)
            if isinstance(item, Exception):
                raise item
            return item
        if url == PACKUMENT_URL:
            assert headers["Accept"] == "application/json"
            return response(404) if self.document is None else response(200, json.dumps(self.document).encode())
        if url in self.tarballs:
            return response(200, self.tarballs[url])
        return response(404)

    def registry(self, sleep: Callable[[float], None]) -> rp.NpmRegistry:
        return rp.NpmRegistry(rp.RegistryReader(rp.NPM_HOST, transport=self.transport, sleep=sleep))


class FakeRunner:
    """npm: `--version` answers `version`; `publish` runs `on_publish`
    (default: the registry accepts the file with the requested tag)."""

    def __init__(self, registry: FakeNpm, *, version: str = rp.NPM_VERSION,
                 on_publish: Callable[[list[str], dict], subprocess.CompletedProcess] | None = None) -> None:
        self.registry = registry
        self.version = version
        self.on_publish = on_publish
        self.calls: list[dict] = []

    def __call__(self, argv: list[str], *, env: dict, cwd: Path, timeout: float) -> subprocess.CompletedProcess:
        userconfig = Path(env["NPM_CONFIG_USERCONFIG"]).read_text()
        self.calls.append({"argv": list(argv), "env": dict(env), "cwd": cwd, "userconfig": userconfig})
        if argv[1] == "--version":
            return subprocess.CompletedProcess(argv, 0, self.version + "\n", "")
        if self.on_publish:
            return self.on_publish(argv, env)
        tag = argv[argv.index("--tag") + 1]
        self.registry.add(VERSION, Path(argv[2]).read_bytes(), latest=tag == "latest")
        return subprocess.CompletedProcess(argv, 0, "+ @yankeeinlondon/biscuit-hash-cli@0.1.0\n", "")

    @property
    def publishes(self) -> list[dict]:
        return [call for call in self.calls if call["argv"][1] == "publish"]


def failed_write(text: str) -> Callable[[list[str], dict], subprocess.CompletedProcess]:
    return lambda argv, env: subprocess.CompletedProcess(argv, 1, "", text)


class SharedGuard:
    """The real shared authorization (`authorize_write`) for one registry
    channel, against `test_distribution`'s approved bh selection, main, and
    ledger; that selection names the same package, version, tag, and
    destination as this suite's bundle. After `flip_after` successful checks
    a maintainer marks the GitHub Release a prerelease."""

    def __init__(self, channel: str, name: str, *, flip_after: int | None = None) -> None:
        self.selection = td.selected(**{channel: json.dumps(name)})
        self.forge = td.AuthorizeForge(self.selection, td.runs(td.LEDGER_RUN_ID))
        self.main = d.MainPolicy("0" * 40, td.policy(td.approve(td.POLICY_TEXT, "biscuit-hash-cli", **{channel: json.dumps(name)}), "main"),
                                 td.ledger(td.ledger_text([td.bh_entry()])))
        self.channel, self.flip_after, self.passed = channel, flip_after, 0

    def __call__(self) -> None:
        d.authorize_write(self.selection, self.forge, lambda: self.main, channels=(self.channel,))
        self.passed += 1
        if self.passed == self.flip_after:
            self.forge.releases[self.selection.tag] = td.release(self.selection.tag, prerelease=True)


class Harness(unittest.TestCase):
    def setUp(self) -> None:
        self.npm = FakeNpm()
        self.sleeps: list[float] = []
        self.authorized = 0

    def authorize(self) -> None:
        self.authorized += 1

    def publish(self, route: str = "trusted", *, runner: FakeRunner | None = None, env: dict | None = None,
                selection: d.Selection = SELECTION, authorize: Callable[[], None] | None = None,
                sleep: Callable[[float], None] | None = None) -> tuple[int, dict, FakeRunner]:
        runner = runner or FakeRunner(self.npm)
        if env is None:
            env = {**BASE_ENV, **OIDC, **({rp.FIRST_PUBLISH_TOKEN: TOKEN} if route == "first-publish" else {})}
        code, receipt = rp.publish_npm(selection, TGZ, route=route, registry=self.npm.registry(sleep or self.sleeps.append),
                                       authorize=authorize or self.authorize, env=env, run_id=RUN_ID, runner=runner,
                                       sleep=sleep or self.sleeps.append)
        self.assertEqual(set(receipt), RECEIPT_KEYS)
        self.assertEqual(set(receipt["files"]), {TGZ.name})
        self.assertEqual(set(receipt["files"][TGZ.name]), FILE_KEYS)
        self.assertEqual((receipt["files"][TGZ.name]["size"], receipt["files"][TGZ.name]["sha256"]), (len(TGZ_BYTES), TGZ_SHA))
        self.assertEqual((receipt["reason"] is None), receipt["status"] == "complete")
        # Every scenario's receipt, success or failure, is one the rollout
        # candidate's strict reader accepts.
        d.parse_publication_receipt(d.load_json(d.render_json(receipt), source="receipt"), source="receipt")
        return code, receipt, runner

    def file(self, receipt: dict) -> dict:
        return receipt["files"][TGZ.name]


class PublishTests(Harness):
    def test_first_publish_creates_the_project_with_latest_through_the_token_alone(self) -> None:
        code, receipt, runner = self.publish("first-publish")
        self.assertEqual(code, 0)
        self.assertEqual({key: receipt[key] for key in ("kind", "schema_version", "channel", "status", "package", "version",
                                                        "tag", "commit", "name", "run_id", "route", "dist_tag", "reason")},
                         {"kind": "registry_publication", "schema_version": 1, "channel": "npm", "status": "complete",
                          "package": "biscuit-hash-cli", "version": VERSION, "tag": "biscuit-hash-cli-v0.1.0",
                          "commit": SELECTION.commit, "name": NAME, "run_id": RUN_ID, "route": "first-publish",
                          "dist_tag": "latest", "reason": None})
        self.assertEqual(self.file(receipt), {"size": len(TGZ_BYTES), "sha256": TGZ_SHA, "outcome": "uploaded", "remote_sha256": TGZ_SHA})
        [call] = runner.publishes
        self.assertEqual(call["argv"][:2] + call["argv"][3:], ["npm", "publish", "--ignore-scripts", "--access", "public",
                                                              "--tag", "latest", "--registry", "https://registry.npmjs.org/"])
        self.assertEqual(Path(call["argv"][2]).name, TGZ.name)
        self.assertNotEqual(Path(call["argv"][2]), TGZ)
        env = call["env"]
        self.assertEqual(env[rp.FIRST_PUBLISH_TOKEN], TOKEN)
        self.assertEqual(call["userconfig"], "//registry.npmjs.org/:_authToken=${NPM_FIRST_PUBLISH_TOKEN}\n")
        self.assertNotIn(TOKEN, call["userconfig"])
        for name in [*rp.OIDC_VARIABLES, "NODE_AUTH_TOKEN", "NPM_TOKEN"]:
            self.assertNotIn(name, env)
        self.assertEqual(env["npm_config_ignore_scripts"], "true")
        self.assertEqual([key for key in env if key.lower().startswith("npm_config_")],
                         ["NPM_CONFIG_USERCONFIG", "NPM_CONFIG_GLOBALCONFIG", "npm_config_ignore_scripts"])
        self.assertEqual(self.authorized, 2)

    def test_trusted_publish_of_a_new_version_has_oidc_and_no_token(self) -> None:
        self.npm.add("0.0.9", b"old")
        code, receipt, runner = self.publish("trusted", env={**BASE_ENV, **OIDC, rp.FIRST_PUBLISH_TOKEN: TOKEN})
        self.assertEqual((code, receipt["status"], receipt["route"], receipt["dist_tag"]), (0, "complete", "trusted", "latest"))
        self.assertEqual(self.npm.document["dist-tags"]["latest"], VERSION)
        for call in runner.calls:
            env = call["env"]
            for name in rp.TOKEN_VARIABLES:
                self.assertNotIn(name, env)
            self.assertFalse([key for key in env if "token" in key.lower() and key not in rp.OIDC_VARIABLES], env)
            self.assertEqual(call["userconfig"], "")
            self.assertEqual(env["npm_config_ignore_scripts"], "true")
        self.assertEqual({name: runner.publishes[0]["env"][name] for name in rp.OIDC_VARIABLES}, OIDC)
        self.assertIn("--ignore-scripts", runner.publishes[0]["argv"])

    def test_identical_bytes_are_reused_without_any_npm_command(self) -> None:
        self.npm.add(VERSION, TGZ_BYTES)
        code, receipt, runner = self.publish()
        self.assertEqual((code, receipt["status"], receipt["route"], receipt["dist_tag"]), (0, "complete", None, None))
        self.assertEqual(self.file(receipt)["outcome"], "reused")
        self.assertEqual(self.file(receipt)["remote_sha256"], TGZ_SHA)
        self.assertEqual(runner.calls, [])
        self.assertEqual(self.authorized, 1)

    def test_different_bytes_are_a_conflict_and_never_written(self) -> None:
        self.npm.add(VERSION, OTHER_BYTES)
        code, receipt, runner = self.publish()
        self.assertEqual((code, receipt["status"]), (1, "conflict"))
        self.assertEqual(self.file(receipt), {"size": len(TGZ_BYTES), "sha256": TGZ_SHA, "outcome": "conflict",
                                              "remote_sha256": hashlib.sha256(OTHER_BYTES).hexdigest()})
        self.assertIn("never overwritten", receipt["reason"])
        self.assertEqual(runner.calls, [])

    def test_an_older_missing_version_under_a_newer_latest_gets_a_release_tag(self) -> None:
        self.npm.add("0.2.0", b"newer")
        code, receipt, runner = self.publish()
        self.assertEqual((code, receipt["dist_tag"]), (0, "release-0.1.0"))
        self.assertEqual(runner.publishes[0]["argv"][runner.publishes[0]["argv"].index("--tag") + 1], "release-0.1.0")
        self.assertEqual(self.npm.document["dist-tags"]["latest"], "0.2.0")

    def test_revocation_between_prepare_and_upload_stops_the_write(self) -> None:
        self.npm.add("0.0.1", b"old")
        def authorize() -> None:
            self.authorized += 1
            if self.authorized == 2:
                raise d.DistributionError("docs/deployment.yaml@main: packages.biscuit-hash-cli.npm", "is no longer approved")
        code, receipt, runner = self.publish(authorize=authorize)
        self.assertEqual((code, receipt["status"], receipt["route"]), (2, "failed", None))
        self.assertEqual(self.file(receipt)["outcome"], "missing")
        self.assertIn("no longer approved", receipt["reason"])
        self.assertEqual(runner.publishes, [])

    def test_pending_authorization_is_pending(self) -> None:
        def authorize() -> None:
            raise d.PendingSetup("RELEASE_APP_BOT_LOGIN", "configure it")
        code, receipt, runner = self.publish(authorize=authorize)
        self.assertEqual((code, receipt["status"]), (3, "pending"))
        self.assertEqual(runner.calls, [])

    def test_a_concurrent_identical_publish_is_reconciled_as_reused(self) -> None:
        self.npm.add("0.0.1", b"old")
        def race(argv: list[str], env: dict) -> subprocess.CompletedProcess:
            self.npm.add(VERSION, TGZ_BYTES)
            return subprocess.CompletedProcess(argv, 1, "", "npm error code E403\nnpm error 403 403 Forbidden - PUT "
                                               "https://registry.npmjs.org/@yankeeinlondon%2fbiscuit-hash-cli - "
                                               "You cannot publish over the previously published versions: 0.1.0.\n")
        code, receipt, runner = self.publish(runner=FakeRunner(self.npm, on_publish=race))
        self.assertEqual((code, receipt["status"], receipt["route"], receipt["dist_tag"]), (0, "complete", "trusted", None))
        self.assertEqual(self.file(receipt)["outcome"], "reused")
        self.assertEqual(self.sleeps, [])

    def test_a_concurrent_conflicting_publish_is_a_conflict(self) -> None:
        self.npm.add("0.0.1", b"old")
        def race(argv: list[str], env: dict) -> subprocess.CompletedProcess:
            self.npm.add(VERSION, OTHER_BYTES)
            return subprocess.CompletedProcess(argv, 1, "", "npm error code EPUBLISHCONFLICT\n")
        code, receipt, _ = self.publish(runner=FakeRunner(self.npm, on_publish=race))
        self.assertEqual((code, receipt["status"], self.file(receipt)["outcome"]), (1, "conflict", "conflict"))
        self.assertEqual(self.file(receipt)["remote_sha256"], hashlib.sha256(OTHER_BYTES).hexdigest())

    def test_bytes_visible_on_the_third_read_complete_the_publish(self) -> None:
        self.npm.add("0.0.1", b"old")
        def sleep(seconds: float) -> None:
            self.sleeps.append(seconds)
            if len(self.sleeps) == 2:
                self.npm.add(VERSION, TGZ_BYTES)
        accepted = FakeRunner(self.npm, on_publish=lambda argv, env: subprocess.CompletedProcess(argv, 0, "+ ok\n", ""))
        code, receipt, _ = self.publish(runner=accepted, sleep=sleep)
        self.assertEqual((code, receipt["status"], self.file(receipt)["outcome"], receipt["dist_tag"]), (0, "complete", "uploaded", "latest"))
        self.assertEqual(self.sleeps, [1, 2])

    def test_bytes_never_visible_fail_after_five_reads(self) -> None:
        accepted = FakeRunner(self.npm, on_publish=lambda argv, env: subprocess.CompletedProcess(argv, 0, "+ ok\n", ""))
        self.npm.add("0.0.1", b"x")
        before = self.npm.requests.count(PACKUMENT_URL)
        code, receipt, _ = self.publish(runner=accepted)
        self.assertEqual((code, receipt["status"], self.file(receipt)["outcome"], receipt["dist_tag"]), (1, "failed", "missing", None))
        self.assertEqual(self.sleeps, [1, 2, 4, 8])
        # Two plans before the write, then the five reconciliation reads.
        self.assertEqual(self.npm.requests.count(PACKUMENT_URL) - before, 7)
        self.assertIn("never showed identical bytes after 5 reads", receipt["reason"])

    def test_a_write_that_errors_but_landed_is_uploaded(self) -> None:
        self.npm.add("0.0.1", b"old")
        def lost_reply(argv: list[str], env: dict) -> subprocess.CompletedProcess:
            self.npm.add(VERSION, TGZ_BYTES)
            raise subprocess.TimeoutExpired(argv, 600)
        code, receipt, _ = self.publish(runner=FakeRunner(self.npm, on_publish=lost_reply))
        self.assertEqual((code, receipt["status"], self.file(receipt)["outcome"]), (0, "complete", "uploaded"))

    def test_an_ambiguous_write_error_fails(self) -> None:
        self.npm.add("0.0.1", b"x")
        code, receipt, _ = self.publish(runner=FakeRunner(self.npm, on_publish=failed_write("npm error code ECONNRESET\n")))
        self.assertEqual((code, receipt["status"], receipt["route"]), (1, "failed", "trusted"))
        self.assertIn("ECONNRESET", receipt["reason"])
        self.assertEqual(self.sleeps, [1, 2, 4, 8])

    def test_oidc_refusal_is_pending_and_never_falls_back_to_a_token(self) -> None:
        self.npm.add("0.0.1", b"x")
        refusal = failed_write("npm error code E404\nnpm error 404 Not Found - PUT https://registry.npmjs.org/"
                               "@yankeeinlondon%2fbiscuit-hash-cli - Not found\nnpm notice OIDC token exchange failed\n")
        code, receipt, runner = self.publish(env={**BASE_ENV, **OIDC, rp.FIRST_PUBLISH_TOKEN: TOKEN},
                                             runner=FakeRunner(self.npm, on_publish=refusal))
        self.assertEqual((code, receipt["status"], receipt["route"]), (3, "pending", "trusted"))
        self.assertIn("OIDC token exchange failed", receipt["reason"])
        [call] = runner.publishes
        self.assertNotIn(rp.FIRST_PUBLISH_TOKEN, call["env"])
        self.assertEqual(call["userconfig"], "")

    def test_npm_output_never_carries_the_token_into_the_receipt(self) -> None:
        code, receipt, _ = self.publish("first-publish", runner=FakeRunner(self.npm, on_publish=failed_write(f"E401 bad token {TOKEN}\n")))
        self.assertEqual((code, receipt["status"]), (3, "pending"))
        self.assertNotIn(TOKEN, json.dumps(receipt))

    def test_an_existing_project_never_takes_the_first_publish_route(self) -> None:
        self.npm.add("0.0.1", b"x")
        code, receipt, runner = self.publish("first-publish")
        self.assertEqual((code, receipt["status"], receipt["route"]), (2, "failed", None))
        self.assertIn("the project exists; a token is never used", receipt["reason"])
        self.assertEqual(runner.calls, [])

    def test_a_project_that_appears_before_the_write_refuses_the_token(self) -> None:
        def appear() -> None:
            self.authorized += 1
            if self.authorized == 2:
                self.npm.add("0.0.1", b"x")
        code, receipt, runner = self.publish("first-publish", authorize=appear)
        self.assertEqual((code, receipt["status"]), (2, "failed"))
        self.assertEqual(runner.publishes, [])

    def test_a_missing_project_refuses_the_trusted_route(self) -> None:
        code, receipt, runner = self.publish("trusted")
        self.assertEqual((code, receipt["status"]), (2, "failed"))
        self.assertIn("plans 'first-publish'", receipt["reason"])
        self.assertEqual(runner.calls, [])

    def test_first_publish_without_a_token_is_pending(self) -> None:
        code, receipt, runner = self.publish("first-publish", env={**BASE_ENV, **OIDC})
        self.assertEqual((code, receipt["status"]), (3, "pending"))
        self.assertIn(rp.FIRST_PUBLISH_TOKEN, receipt["reason"])
        self.assertEqual(runner.publishes, [])

    def test_trusted_publish_without_oidc_is_pending(self) -> None:
        self.npm.add("0.0.1", b"x")
        code, receipt, runner = self.publish("trusted", env=dict(BASE_ENV))
        self.assertEqual((code, receipt["status"]), (3, "pending"))
        self.assertIn("id-token: write", receipt["reason"])
        self.assertEqual(runner.publishes, [])

    def test_a_different_npm_version_is_refused(self) -> None:
        code, receipt, runner = self.publish("first-publish", runner=FakeRunner(self.npm, version="11.20.0"))
        self.assertEqual((code, receipt["status"]), (2, "failed"))
        self.assertIn("requires exactly 11.21.0", receipt["reason"])
        self.assertEqual(runner.publishes, [])

    def test_a_release_marked_prerelease_before_the_write_is_never_published(self) -> None:
        stable = SharedGuard("npm", NAME)
        self.npm.add("0.0.9", b"old")
        code, receipt, runner = self.publish(authorize=stable)
        self.assertEqual((code, receipt["status"], receipt["reason"], len(runner.publishes), stable.passed), (0, "complete", None, 1, 2))
        self.setUp()
        self.npm.add("0.0.9", b"old")
        late = SharedGuard("npm", NAME, flip_after=1)
        code, receipt, runner = self.publish(authorize=late)
        self.assertEqual((code, receipt["status"], receipt["route"], runner.publishes), (2, "failed", None, []))
        self.assertEqual(self.file(receipt)["outcome"], "missing")
        self.assertIn("release biscuit-hash-cli-v0.1.0: prerelease: is flagged prerelease", receipt["reason"])

    def test_a_prerelease_or_unpublishable_selection_is_refused(self) -> None:
        for record, message in ((release_record(version="0.1.0-rc.1", tag="biscuit-hash-cli-v0.1.0-rc.1"), "only stable versions"),
                                (release_record(prerelease=True), "flagged prerelease"),
                                (release_record(mode="verify", publishable=False), "only a release or recovery")):
            with self.subTest(message=message):
                code, receipt, runner = self.publish("first-publish", selection=d.Selection(record))
                self.assertEqual((code, receipt["status"]), (2, "failed"))
                self.assertIn(message, receipt["reason"])
                self.assertEqual(runner.calls, [])
        with self.assertRaisesRegex(d.DistributionError, "channels.npm: is not enabled"):
            rp.publish_npm(d.Selection(release_record(channels={})), TGZ, route="trusted", registry=self.npm.registry(self.sleeps.append),
                           authorize=self.authorize, env={}, run_id=RUN_ID)


class PlanTests(unittest.TestCase):
    def packument(self, **versions: str) -> rp.Packument:
        """Versions mapped to `latest` (the dist-tag) or `` (untagged)."""
        latest = [key for key, tag in versions.items() if tag == "latest"]
        return rp.Packument(NAME, {key: d.parse_version(key, key) for key in versions}, latest[0] if latest else None, None)

    def test_dist_tag_is_latest_only_above_every_stable_version_and_latest(self) -> None:
        cases = [
            (None, "latest"),
            (self.packument(**{"0.0.9": "latest"}), "latest"),
            (self.packument(**{"0.2.0": "latest"}), "release-0.1.0"),
            (self.packument(**{"0.0.9": "latest", "0.2.0": ""}), "release-0.1.0"),
            (self.packument(**{"0.0.9": "latest", "0.2.0-rc.1": ""}), "latest"),
            (self.packument(**{"0.2.0-rc.1": "latest"}), "release-0.1.0"),
            (self.packument(**{"0.1.0-rc.1": "latest"}), "latest"),
            (rp.Packument(NAME, {}, None, None), "latest"),
        ]
        for packument, tag in cases:
            with self.subTest(packument=packument):
                self.assertEqual(rp.choose_dist_tag(VERSION, packument), tag)

    def test_a_listed_version_without_its_tarball_fails_closed(self) -> None:
        packument = rp.Packument(NAME, {VERSION: d.parse_version(VERSION, "v")}, VERSION, TARBALL_URL)
        with self.assertRaisesRegex(d.DistributionError, "is listed, but its tarball is missing"):
            rp.plan_npm_publish(SELECTION, TGZ, packument, compare=lambda url, path: None)

    def test_receipt_status(self) -> None:
        self.assertEqual(rp.receipt_status(["uploaded", "reused"], "failed"), "complete")
        self.assertEqual(rp.receipt_status(["uploaded", "missing"], "failed"), "partial")
        self.assertEqual(rp.receipt_status(["uploaded", "conflict"], "failed"), "conflict")
        self.assertEqual(rp.receipt_status(["missing"], "pending"), "pending")


def packument_doc(**changes: Any) -> dict:
    document = {"name": NAME, "dist-tags": {"latest": VERSION},
                "versions": {VERSION: {"name": NAME, "version": VERSION, "dist": {"tarball": TARBALL_URL}}}}
    document.update(changes)
    return document


class PackumentTests(unittest.TestCase):
    def parse(self, document: Any) -> rp.Packument:
        return rp.parse_packument(document, name=NAME, version=VERSION, source="packument")

    def test_valid_packuments(self) -> None:
        self.assertEqual(self.parse(packument_doc()).tarball, TARBALL_URL)
        self.assertIsNone(self.parse(packument_doc(**{"dist-tags": {}})).latest)
        without_tags = packument_doc()
        del without_tags["dist-tags"]
        self.assertIsNone(self.parse(without_tags).latest)
        other = self.parse(packument_doc(versions={"0.0.1": {}}, **{"dist-tags": {"latest": "0.0.1"}}))
        self.assertEqual((other.tarball, other.latest), (None, "0.0.1"))
        self.assertEqual(self.parse(packument_doc(versions={}, **{"dist-tags": {}})).versions, {})

    def test_invalid_packuments_are_located(self) -> None:
        def version(**changes: Any) -> dict:
            return {VERSION: {"name": NAME, "version": VERSION, "dist": {"tarball": TARBALL_URL}, **changes}}
        cases = [
            ([], r"packument: must be a mapping, found list"),
            (packument_doc(name="@yankeeinlondon/other"), r"packument: name: is '@yankeeinlondon/other', not"),
            (packument_doc(name=None), r"packument: name: must not be null"),
            ({k: v for k, v in packument_doc().items() if k != "name"}, r"packument: name: is required"),
            ({k: v for k, v in packument_doc().items() if k != "versions"}, r"packument: versions: is required"),
            (packument_doc(versions=None), r"packument: versions: must not be null"),
            (packument_doc(versions=[]), r"packument: versions: must be a mapping, found list"),
            (packument_doc(versions={"latest": {}}, **{"dist-tags": {}}), r"versions\.latest: must be a complete SemVer"),
            (packument_doc(**{"dist-tags": None}), r"packument: dist-tags: must not be null"),
            (packument_doc(**{"dist-tags": []}), r"dist-tags: must be a mapping"),
            (packument_doc(**{"dist-tags": {"latest": None}}), r"dist-tags\.latest: must not be null"),
            (packument_doc(**{"dist-tags": {"latest": ""}}), r"dist-tags\.latest: must not be empty"),
            (packument_doc(**{"dist-tags": {"latest": 1}}), r"dist-tags\.latest: must be a string"),
            (packument_doc(**{"dist-tags": {"latest": "next"}}), r"dist-tags\.latest: must be a complete SemVer"),
            (packument_doc(**{"dist-tags": {"latest": "0.3.0"}}), r"dist-tags\.latest: names '0.3.0', which is not in versions"),
            (packument_doc(versions={VERSION: None}), r"versions\.0\.1\.0: must be a mapping, found null"),
            (packument_doc(versions=version(name="other")), r"versions\.0\.1\.0\.name: is 'other'"),
            (packument_doc(versions=version(version="0.1.1")), r"versions\.0\.1\.0\.version: is '0.1.1'"),
            (packument_doc(versions=version(dist=None)), r"versions\.0\.1\.0\.dist: must be a mapping, found null"),
            (packument_doc(versions=version(dist={})), r"dist\.tarball: is required"),
            (packument_doc(versions=version(dist={"tarball": None})), r"dist\.tarball: must not be null"),
        ]
        for url in ("http://registry.npmjs.org/@yankeeinlondon/biscuit-hash-cli/-/biscuit-hash-cli-0.1.0.tgz",
                    "https://evil.example/@yankeeinlondon/biscuit-hash-cli/-/biscuit-hash-cli-0.1.0.tgz",
                    "https://registry.npmjs.org/@yankeeinlondon/biscuit-hash-cli/-/biscuit-hash-cli-0.1.1.tgz"):
            cases.append((packument_doc(versions=version(dist={"tarball": url})), r"dist\.tarball: is .*not the canonical"))
        for document, message in cases:
            with self.subTest(message=message):
                with self.assertRaisesRegex(d.DistributionError, message):
                    self.parse(document)


class ReaderTests(unittest.TestCase):
    def setUp(self) -> None:
        self.npm = FakeNpm()
        self.sleeps: list[float] = []
        self.reader = rp.RegistryReader(rp.NPM_HOST, transport=self.npm.transport, sleep=self.sleeps.append)

    def test_404_is_missing(self) -> None:
        self.assertIsNone(self.reader.json(PACKUMENT_URL))
        self.assertIsNone(self.npm.registry(self.sleeps.append).packument(NAME, VERSION))
        self.assertEqual(self.sleeps, [])

    def test_auth_and_other_statuses_fail_closed_without_retry(self) -> None:
        for status in (401, 403, 400, 410, 204):
            with self.subTest(status=status):
                self.npm.requests.clear()
                self.npm.queued[PACKUMENT_URL] = [response(status)]
                with self.assertRaisesRegex(d.DistributionError, f"HTTP {status}; only 200 or 404"):
                    self.reader.json(PACKUMENT_URL)
                self.assertEqual(len(self.npm.requests), 1)
        self.assertEqual(self.sleeps, [])

    def test_transport_errors_and_5xx_retry_three_times_then_fail_closed(self) -> None:
        for failure in (OSError("connection reset"), response(503), response(429)):
            with self.subTest(failure=failure):
                self.npm.requests.clear()
                self.sleeps.clear()
                self.npm.queued[PACKUMENT_URL] = [failure] * 3
                with self.assertRaisesRegex(d.DistributionError, "registry read failed after 3 attempts"):
                    self.reader.json(PACKUMENT_URL)
                self.assertEqual((len(self.npm.requests), self.sleeps), (3, [1, 2]))

    def test_a_transient_error_then_success_reads(self) -> None:
        self.npm.add(VERSION, TGZ_BYTES)
        self.npm.queued[PACKUMENT_URL] = [response(502)]
        self.assertEqual(self.reader.json(PACKUMENT_URL)["name"], NAME)
        self.assertEqual(self.sleeps, [1])

    def test_malformed_json_fails_closed(self) -> None:
        for body in (b"{", b'{"name": 1, "name": 2}', b"{} []", b'{"x": NaN}'):
            with self.subTest(body=body):
                self.npm.queued[PACKUMENT_URL] = [response(200, body)]
                with self.assertRaisesRegex(d.DistributionError, "invalid JSON"):
                    self.reader.json(PACKUMENT_URL)

    def test_redirects_stay_on_https_and_the_same_host(self) -> None:
        self.npm.add(VERSION, TGZ_BYTES)
        self.npm.queued[TARBALL_URL] = [response(302, location="/tarballs/real.tgz")]
        self.npm.tarballs["https://registry.npmjs.org/tarballs/real.tgz"] = TGZ_BYTES
        self.assertEqual(self.reader.compare(TARBALL_URL, TGZ), rp.Comparison(True, TGZ_SHA, len(TGZ_BYTES)))
        for location in ("http://registry.npmjs.org/x.tgz", "https://evil.example/x.tgz", "https://registry.npmjs.org:8443/x.tgz",
                         "https://user@registry.npmjs.org/x.tgz"):
            with self.subTest(location=location):
                self.npm.queued[TARBALL_URL] = [response(301, location=location)]
                with self.assertRaisesRegex(d.DistributionError, "redirect: .* is not on https://registry.npmjs.org"):
                    self.reader.compare(TARBALL_URL, TGZ)
        self.npm.queued[TARBALL_URL] = [response(307)]
        with self.assertRaisesRegex(d.DistributionError, "has no Location"):
            self.reader.compare(TARBALL_URL, TGZ)
        self.npm.queued[TARBALL_URL] = [response(302, location=TARBALL_URL)] * 6
        with self.assertRaisesRegex(d.DistributionError, "more than 5 redirects"):
            self.reader.compare(TARBALL_URL, TGZ)
        with self.assertRaisesRegex(d.DistributionError, "is not on https://registry.npmjs.org"):
            self.reader.compare("https://files.pythonhosted.org/x.whl", TGZ)

    def test_byte_comparison_reads_the_whole_body(self) -> None:
        for body in (TGZ_BYTES[:-1], TGZ_BYTES + b"x", b"y" + TGZ_BYTES[1:], b""):
            with self.subTest(size=len(body)):
                self.npm.queued[TARBALL_URL] = [rp.Response(200, {}, [body[:7], body[7:]])]
                self.assertEqual(self.reader.compare(TARBALL_URL, TGZ),
                                 rp.Comparison(False, hashlib.sha256(body).hexdigest(), len(body)))

    def test_stale_metadata_in_a_plan_fails_closed(self) -> None:
        self.npm.document = packument_doc(**{"dist-tags": {"latest": "9.9.9"}})
        with self.assertRaisesRegex(d.DistributionError, "names '9.9.9', which is not in versions"):
            self.npm.registry(self.sleeps.append).packument(NAME, VERSION)


class CliTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)
        self.selection = self.dir / "selection.json"
        self.selection.write_bytes(d.render_json(SELECTION.record))
        self.npm = FakeNpm()
        self.sleeps: list[float] = []

    def run_main(self, *argv: str, env: dict | None = None, runner: FakeRunner | None = None) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = rp.main(list(argv), env={"GITHUB_RUN_ID": str(RUN_ID), **BASE_ENV, **OIDC, **(env or {})},
                           transport=self.npm.transport, runner=runner or FakeRunner(self.npm), sleep=self.sleeps.append)
        return code, out.getvalue(), err.getvalue()

    def plan(self, *extra: str) -> tuple[int, str, str]:
        return self.run_main("npm-plan", "--selection", str(self.selection), "--bundle", str(BUNDLE), *extra)

    def test_npm_plan_names_the_route(self) -> None:
        output = self.dir / "plan.json"
        code, out, _ = self.plan("--output", str(output))
        expected = {"route": "first-publish", "action": "publish", "dist_tag": "latest", "name": NAME,
                    "file": TGZ.name, "sha256": TGZ_SHA}
        self.assertEqual((code, d.load_json(out, source="stdout"), d.load_json(output.read_bytes(), source="out")), (0, expected, expected))
        self.npm.add("0.2.0", b"x")
        code, out, _ = self.plan()
        self.assertEqual((code, d.load_json(out, source="o")), (0, {**expected, "route": "trusted", "dist_tag": "release-0.1.0"}))
        self.npm.add(VERSION, TGZ_BYTES)
        code, out, _ = self.plan()
        self.assertEqual((code, d.load_json(out, source="o")), (0, {**expected, "route": "none", "action": "reuse", "dist_tag": None}))
        self.npm.add(VERSION, OTHER_BYTES)
        code, out, _ = self.plan()
        self.assertEqual((code, d.load_json(out, source="o")["action"]), (1, "conflict"))

    def test_npm_plan_rejects_invalid_input(self) -> None:
        code, _, err = self.run_main("npm-plan", "--selection", str(self.dir / "absent.json"), "--bundle", str(BUNDLE))
        self.assertEqual(code, 2)
        self.assertIn("absent.json: cannot read", err)
        self.selection.write_bytes(d.render_json(release_record(version="0.2.0")))
        code, _, err = self.plan()
        self.assertEqual(code, 2)
        self.assertIn("selection.json: version", err)
        self.selection.write_bytes(d.render_json(SELECTION.record))
        code, _, err = self.run_main("npm-plan", "--selection", str(self.selection), "--bundle", str(BUNDLE), env={"GITHUB_RUN_ID": "5"})
        self.assertEqual(code, 2)
        self.assertIn("needs that run's API documents", err)
        self.npm.queued[PACKUMENT_URL] = [response(403)]
        code, _, err = self.plan()
        self.assertEqual(code, 2)
        self.assertIn("HTTP 403", err)

    def publish(self, *extra: str, env: dict | None = None, runner: FakeRunner | None = None,
                authorizer: Callable[..., Callable[[], None]] | None = None) -> tuple[int, dict | None, mock.MagicMock]:
        receipt = self.dir / "receipt.json"
        factory = mock.MagicMock(side_effect=authorizer or (lambda *args, **kwargs: lambda: None))
        with mock.patch.object(d, "registry_authorizer", factory, create=True):
            code, _, _ = self.run_main("npm", "--selection", str(self.selection), "--bundle", str(BUNDLE),
                                       "--current-root", str(self.dir), "--receipt", str(receipt), *extra, env=env, runner=runner)
        return code, d.load_json(receipt.read_bytes(), source="receipt") if receipt.exists() else None, factory

    def test_npm_publishes_and_writes_the_receipt(self) -> None:
        code, receipt, factory = self.publish("--route", "first-publish", "--evidence-client", "/bin/evidence-client",
                                              env={rp.FIRST_PUBLISH_TOKEN: TOKEN})
        self.assertEqual(code, 0)
        self.assertEqual(set(receipt), RECEIPT_KEYS)
        self.assertEqual((receipt["status"], receipt["route"], receipt["dist_tag"], receipt["run_id"]), ("complete", "first-publish", "latest", RUN_ID))
        [call] = factory.call_args_list
        self.assertEqual(call.args[1], "npm")
        self.assertEqual((call.kwargs["current_root"], call.kwargs["evidence_client"]), (self.dir, "/bin/evidence-client"))

    def test_npm_writes_the_receipt_on_failure(self) -> None:
        def authorizer(*args: Any, **kwargs: Any) -> Callable[[], None]:
            raise d.PendingSetup("GITHUB_TOKEN", "is required")
        code, receipt, _ = self.publish("--route", "first-publish", authorizer=authorizer)
        self.assertEqual((code, receipt["status"], self.file_outcome(receipt)), (3, "pending", "missing"))
        self.npm.add(VERSION, OTHER_BYTES)
        code, receipt, _ = self.publish("--route", "trusted")
        self.assertEqual((code, receipt["status"]), (1, "conflict"))

    def file_outcome(self, receipt: dict) -> str:
        return receipt["files"][TGZ.name]["outcome"]

    def test_npm_refuses_unpublishable_input_before_any_registry_read(self) -> None:
        verify = release_record(mode="verify", publishable=False)
        for record, env in ((verify, {}), (SELECTION.record, {"GITHUB_RUN_ID": ""})):
            with self.subTest(record=record["mode"], env=env):
                self.selection.write_bytes(d.render_json(record))
                code, receipt, factory = self.publish("--route", "trusted", env=env)
                self.assertEqual((code, receipt), (2, None))
                factory.assert_not_called()
                self.assertEqual(self.npm.requests, [])


# ---------------------------------------------------------------------------
# PyPI
# ---------------------------------------------------------------------------

UV_NAME = "biscuit-hash-cli"
UV_SELECTION, UV_BUNDLE = _build_bundle(BUILD / "uv", release_record(channels={"npm": NAME, "uv": UV_NAME}, license="MIT"))
WHEELS = {path.name: path for path in sorted((UV_BUNDLE / "registries/uv").iterdir())}
WHEEL_NAMES = sorted(WHEELS)
PROJECT_URL = "https://pypi.org/pypi/biscuit-hash-cli/json"
VERSION_URL = "https://pypi.org/pypi/biscuit-hash-cli/0.1.0/json"
# Sanitized, trimmed captures of https://pypi.org/pypi/uv/json and
# https://pypi.org/pypi/uv/0.9.5/json; every fake document starts from them.
REAL_PROJECT = json.loads((HERE / "fixtures/pypi/uv.json").read_text())
REAL_VERSION = json.loads((HERE / "fixtures/pypi/uv-0.9.5.json").read_text())
GIB = 1 << 30


def wheel_bytes(name: str) -> bytes:
    return WHEELS[name].read_bytes()


def wheel_sha(name: str) -> str:
    return hashlib.sha256(wheel_bytes(name)).hexdigest()


class FakePypi:
    """pypi.org's JSON API and files.pythonhosted.org. `releases` is `None`
    for a project PyPI does not know; each file entry is a copy of a real
    captured one. `queued[url]` overrides the next responses for that URL."""

    def __init__(self) -> None:
        self.releases: dict[str, list[dict]] | None = None
        self.blobs: dict[str, bytes] = {}
        self.queued: dict[str, list[Any]] = {}
        self.requests: list[str] = []
        self.display_name = UV_NAME

    def add(self, filename: str, data: bytes, *, version: str = VERSION, yanked: bool = False,
            packagetype: str = "bdist_wheel", size: int | None = None) -> dict:
        if self.releases is None:
            self.releases = {}
        digest = hashlib.sha256(data).hexdigest()
        entry = json.loads(json.dumps(REAL_VERSION["urls"][0]))
        entry.update(filename=filename, packagetype=packagetype, size=len(data) if size is None else size, yanked=yanked,
                     url=f"https://files.pythonhosted.org/packages/{digest[:2]}/{digest[2:4]}/{digest[4:]}/{filename}")
        entry["digests"]["sha256"] = digest
        self.releases.setdefault(version, []).append(entry)
        self.blobs[entry["url"]] = data
        return entry

    def upload(self, stage: Path, names: list[str] | None = None) -> None:
        for path in sorted(stage.iterdir()):
            if names is None or path.name in names:
                self.add(path.name, path.read_bytes())

    def info(self, version: str) -> dict:
        return {**REAL_VERSION["info"], "name": self.display_name, "version": version}

    def transport(self, url: str, headers: dict) -> rp.Response:
        self.requests.append(url)
        if self.queued.get(url):
            item = self.queued[url].pop(0)
            if isinstance(item, Exception):
                raise item
            return item
        if url == PROJECT_URL:
            if self.releases is None:
                return response(404, b'{"message": "Not Found"}')
            return response(200, json.dumps({**REAL_PROJECT, "info": self.info(VERSION), "releases": self.releases,
                                             "urls": self.releases.get(VERSION, [])}).encode())
        if url == VERSION_URL:
            if self.releases is None or VERSION not in self.releases:
                return response(404, b'{"message": "Not Found"}')
            return response(200, json.dumps({**REAL_VERSION, "info": self.info(VERSION), "urls": self.releases[VERSION]}).encode())
        if url in self.blobs:
            return response(200, self.blobs[url])
        return response(404)

    def registry(self, sleep: Callable[[float], None]) -> rp.PypiRegistry:
        return rp.PypiRegistry(rp.RegistryReader(rp.PYPI_HOST, transport=self.transport, sleep=sleep),
                               rp.RegistryReader(rp.PYPI_FILES_HOST, transport=self.transport, sleep=sleep))


class PypiHarness(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)
        self.stage = self.dir / "stage"
        self.stage.mkdir()
        self.pypi = FakePypi()
        self.sleeps: list[float] = []
        self.authorized = 0

    def authorize(self) -> None:
        self.authorized += 1

    def check_receipt(self, receipt: dict) -> None:
        self.assertEqual(set(receipt), RECEIPT_KEYS)
        self.assertEqual((receipt["channel"], receipt["name"], receipt["dist_tag"]), ("uv", UV_NAME, None))
        self.assertEqual(sorted(receipt["files"]), WHEEL_NAMES)
        for name, record in receipt["files"].items():
            self.assertEqual((record["size"], record["sha256"]), (len(wheel_bytes(name)), wheel_sha(name)))
        d.parse_publication_receipt(d.load_json(d.render_json(receipt), source="receipt"), source="receipt")

    def plan(self, *, selection: d.Selection = UV_SELECTION, authorize: Callable[[], None] | None = None,
             limits: Any = None) -> tuple[int, rp.PypiPlan, dict]:
        extra = {} if limits is None else {"limits": limits}
        code, plan, receipt = rp.prepare_pypi(selection, WHEELS, registry=self.pypi.registry(self.sleeps.append),
                                              authorize=authorize or self.authorize, stage=self.stage, run_id=RUN_ID, **extra)
        self.check_receipt(receipt)
        self.assertEqual(set(plan.as_json()), {"action", "name", "staged", "files"})
        self.assertEqual(receipt["route"], None)
        self.assertEqual(sorted(path.name for path in self.stage.iterdir()), sorted(plan.staged))
        for name in plan.staged:
            self.assertEqual((self.stage / name).read_bytes(), wheel_bytes(name))
        self.assertEqual(code == 0 and bool(plan.staged), plan.action == "publish")
        return code, plan, receipt

    def reconcile(self, plan: rp.PypiPlan, outcome: str = "success", *,
                  sleep: Callable[[float], None] | None = None) -> tuple[int, dict]:
        planned = rp.parse_pypi_plan(d.load_json(d.render_json(plan.as_json()), source="plan"), selection=UV_SELECTION,
                                     wheels=WHEELS, source="plan")
        code, receipt = rp.reconcile_pypi(UV_SELECTION, WHEELS, planned, outcome=outcome,
                                          registry=self.pypi.registry(sleep or self.sleeps.append), run_id=RUN_ID,
                                          sleep=sleep or self.sleeps.append)
        self.check_receipt(receipt)
        return code, receipt

    def outcomes(self, receipt: dict) -> dict[str, str]:
        return {name: record["outcome"] for name, record in receipt["files"].items()}


class PypiPublishTests(PypiHarness):
    def test_a_new_project_stages_all_four_wheels_and_reconciles_them_as_uploaded(self) -> None:
        code, plan, receipt = self.plan()
        self.assertEqual((code, plan.action, list(plan.staged)), (0, "publish", WHEEL_NAMES))
        self.assertEqual(plan.as_json()["files"][WHEEL_NAMES[0]],
                         {"size": len(wheel_bytes(WHEEL_NAMES[0])), "sha256": wheel_sha(WHEEL_NAMES[0]), "outcome": "missing",
                          "remote_sha256": None})
        self.assertEqual(receipt["status"], "failed")
        self.assertIn("precedes the upload", receipt["reason"])
        self.assertEqual(self.authorized, 2)
        self.pypi.upload(self.stage)
        code, receipt = self.reconcile(plan)
        self.assertEqual((code, receipt["status"], receipt["route"], receipt["reason"]), (0, "complete", "trusted", None))
        self.assertEqual(set(self.outcomes(receipt).values()), {"uploaded"})
        self.assertEqual(self.sleeps, [])

    def test_a_partially_present_release_stages_only_the_missing_wheels(self) -> None:
        for name in WHEEL_NAMES[:2]:
            self.pypi.add(name, wheel_bytes(name))
        code, plan, receipt = self.plan()
        self.assertEqual((code, plan.action, list(plan.staged)), (0, "publish", WHEEL_NAMES[2:]))
        self.assertEqual(receipt["status"], "partial")
        self.assertEqual([self.outcomes(receipt)[name] for name in WHEEL_NAMES], ["reused", "reused", "missing", "missing"])
        # Every existing expected wheel's full bytes were downloaded.
        self.assertEqual(len([url for url in self.pypi.requests if url.startswith("https://files.pythonhosted.org/")]), 2)
        self.pypi.upload(self.stage)
        code, receipt = self.reconcile(plan)
        self.assertEqual((code, receipt["status"]), (0, "complete"))
        self.assertEqual([self.outcomes(receipt)[name] for name in WHEEL_NAMES], ["reused", "reused", "uploaded", "uploaded"])

    def test_an_identical_release_is_complete_without_staging_or_a_second_authorization(self) -> None:
        for name in WHEEL_NAMES:
            self.pypi.add(name, wheel_bytes(name))
        code, plan, receipt = self.plan()
        self.assertEqual((code, plan.action, plan.staged, receipt["status"], receipt["reason"]), (0, "complete", (), "complete", None))
        self.assertEqual(self.authorized, 1)
        code, receipt = self.reconcile(plan, "skipped")
        self.assertEqual((code, receipt["status"], receipt["route"]), (0, "complete", None))
        self.assertEqual(set(self.outcomes(receipt).values()), {"reused"})

    def test_different_bytes_are_a_conflict_and_nothing_is_staged(self) -> None:
        self.pypi.add(WHEEL_NAMES[0], wheel_bytes(WHEEL_NAMES[0]))
        self.pypi.add(WHEEL_NAMES[1], OTHER_BYTES)
        code, plan, receipt = self.plan()
        self.assertEqual((code, plan.action, plan.staged, receipt["status"]), (1, "conflict", (), "conflict"))
        self.assertEqual(receipt["files"][WHEEL_NAMES[1]]["remote_sha256"], hashlib.sha256(OTHER_BYTES).hexdigest())
        self.assertIn("never overwritten", receipt["reason"])

    def test_files_the_release_never_builds_refuse_it(self) -> None:
        cases = [("biscuit_hash_cli-0.1.0-py3-none-win_amd64.whl", "bdist_wheel", "never builds"),
                 ("biscuit_hash_cli-0.1.0.tar.gz", "sdist", "including source distributions"),
                 (WHEEL_NAMES[0], "sdist", "including source distributions")]
        for filename, packagetype, message in cases:
            with self.subTest(filename=filename, packagetype=packagetype):
                self.pypi = FakePypi()
                self.pypi.add(WHEEL_NAMES[1], wheel_bytes(WHEEL_NAMES[1]))
                self.pypi.add(filename, b"x", packagetype=packagetype)
                code, plan, receipt = self.plan()
                self.assertEqual((code, plan.action, plan.staged, receipt["status"]), (1, "failed", (), "failed"))
                self.assertIn(message, receipt["reason"])
                self.assertEqual(set(self.outcomes(receipt).values()), {"missing"})

    def test_a_yanked_expected_wheel_refuses_the_release(self) -> None:
        self.pypi.add(WHEEL_NAMES[0], wheel_bytes(WHEEL_NAMES[0]), yanked=True)
        code, plan, receipt = self.plan()
        self.assertEqual((code, plan.action, plan.staged), (1, "failed", ()))
        self.assertIn("has yanked", receipt["reason"])

    def test_listed_bytes_that_disagree_with_their_metadata_or_are_missing_fail_closed(self) -> None:
        self.pypi.add(WHEEL_NAMES[0], wheel_bytes(WHEEL_NAMES[0]), size=1)
        code, _, receipt = self.plan()
        self.assertEqual(code, 1)
        self.assertIn("but the metadata records 1 bytes", receipt["reason"])
        self.pypi = FakePypi()
        entry = self.pypi.add(WHEEL_NAMES[0], wheel_bytes(WHEEL_NAMES[0]))
        del self.pypi.blobs[entry["url"]]
        code, _, receipt = self.plan()
        self.assertEqual(code, 1)
        self.assertIn("the file is missing (404)", receipt["reason"])

    def test_a_wheel_over_the_file_limit_is_pending_and_publishes_after_an_increase(self) -> None:
        largest = max(len(wheel_bytes(name)) for name in WHEEL_NAMES)
        with mock.patch.object(rp, "PYPI_FILE_LIMIT", largest - 1):
            code, plan, receipt = self.plan()
            self.assertEqual((code, plan.action, plan.staged, receipt["status"]), (3, "pending", (), "pending"))
            self.assertIn(f"over the {largest - 1}-byte per-file limit", receipt["reason"])
            self.assertIn(f"{WHEEL_NAMES[0]} {len(wheel_bytes(WHEEL_NAMES[0]))} bytes", receipt["reason"])
            with mock.patch.dict(rp.PYPI_STORAGE_LIMITS, {UV_NAME: (largest, rp.PYPI_PROJECT_LIMIT)}):
                code, plan, _ = self.plan()
        self.assertEqual((code, plan.action, list(plan.staged)), (0, "publish", WHEEL_NAMES))

    def test_the_project_limit_counts_stored_files_and_only_missing_wheels(self) -> None:
        present = WHEEL_NAMES[:2]
        for name in present:
            self.pypi.add(name, wheel_bytes(name))
        stored_wheels = sum(len(wheel_bytes(name)) for name in present)
        adding = sum(len(wheel_bytes(name)) for name in WHEEL_NAMES[2:])
        old = self.pypi.add("biscuit_hash_cli-0.0.1-py3-none-macosx_15_0_arm64.whl", b"old", version="0.0.1")
        old["size"] = 10 * GIB - stored_wheels - adding
        code, plan, _ = self.plan()
        self.assertEqual((code, plan.action), (0, "publish"))
        for path in self.stage.iterdir():
            path.unlink()
        old["size"] += 1
        code, plan, receipt = self.plan()
        self.assertEqual((code, plan.action, plan.staged, receipt["status"]), (3, "pending", (), "partial"))
        self.assertIn(f"the project would hold {10 * GIB + 1} bytes ({10 * GIB + 1 - adding} stored plus {adding} to upload)",
                      receipt["reason"])
        # The same bundle publishes once the granted increase is recorded.
        code, plan, _ = self.plan(limits={UV_NAME: (rp.PYPI_FILE_LIMIT, 20 * GIB)})
        self.assertEqual((code, list(plan.staged)), (0, WHEEL_NAMES[2:]))

    def test_an_empty_releases_map_is_a_valid_project_with_nothing_stored(self) -> None:
        self.pypi.releases = {}
        code, plan, _ = self.plan()
        self.assertEqual((code, list(plan.staged)), (0, WHEEL_NAMES))

    def test_revocation_before_staging_or_at_the_final_check_leaves_the_stage_empty(self) -> None:
        def revoked() -> None:
            self.authorized += 1
            raise d.DistributionError("docs/deployment.yaml@main: packages.biscuit-hash-cli.uv", "is no longer approved")
        code, plan, receipt = self.plan(authorize=revoked)
        self.assertEqual((code, plan.action, receipt["status"], self.pypi.requests), (2, "failed", "failed", []))
        self.assertIn("no longer approved", receipt["reason"])

        def late() -> None:
            self.authorized += 1
            if self.authorized == 3:
                raise d.DistributionError("docs/deployment.yaml@main: packages.biscuit-hash-cli.uv", "is no longer approved")
        self.pypi.add(WHEEL_NAMES[0], wheel_bytes(WHEEL_NAMES[0]))
        code, plan, receipt = self.plan(authorize=late)
        self.assertEqual((code, plan.action, plan.staged, receipt["status"], self.authorized), (2, "failed", (), "partial", 3))
        self.assertEqual(list(self.stage.iterdir()), [])
        self.assertEqual(self.outcomes(receipt)[WHEEL_NAMES[1]], "missing")

        def pending() -> None:
            raise d.PendingSetup("RELEASE_APP_BOT_LOGIN", "configure it")
        code, plan, receipt = self.plan(authorize=pending)
        self.assertEqual((code, plan.action, receipt["status"]), (3, "pending", "pending"))

    def test_a_release_marked_prerelease_before_staging_leaves_the_stage_empty(self) -> None:
        stable = SharedGuard("uv", UV_NAME)
        code, plan, _ = self.plan(authorize=stable)
        self.assertEqual((code, plan.action, len(plan.staged), stable.passed), (0, "publish", 4, 2))
        for path in self.stage.iterdir():
            path.unlink()
        late = SharedGuard("uv", UV_NAME, flip_after=1)
        code, plan, receipt = self.plan(authorize=late)
        self.assertEqual((code, plan.action, plan.staged, receipt["status"]), (2, "failed", (), "failed"))
        self.assertEqual(list(self.stage.iterdir()), [])
        self.assertIn("release biscuit-hash-cli-v0.1.0: prerelease: is flagged prerelease", receipt["reason"])

    def test_a_prerelease_unpublishable_or_uv_less_selection_is_refused_before_any_read(self) -> None:
        for record, message in ((release_record(channels={"uv": UV_NAME}, license="MIT", version="0.1.0-rc.1",
                                                tag="biscuit-hash-cli-v0.1.0-rc.1"), "only stable versions"),
                                (release_record(channels={"uv": UV_NAME}, license="MIT", prerelease=True), "flagged prerelease"),
                                (release_record(channels={"uv": UV_NAME}, license="MIT", mode="verify", publishable=False),
                                 "only a release or recovery")):
            with self.subTest(message=message):
                code, plan, receipt = self.plan(selection=d.Selection(record))
                self.assertEqual((code, plan.action, receipt["status"], self.authorized, self.pypi.requests), (2, "failed", "failed", 0, []))
                self.assertIn(message, receipt["reason"])
        with self.assertRaisesRegex(d.DistributionError, "channels.uv: is not enabled; nothing publishes to PyPI"):
            rp.prepare_pypi(SELECTION, WHEELS, registry=self.pypi.registry(self.sleeps.append), authorize=self.authorize,
                            stage=self.stage, run_id=RUN_ID)
        self.assertEqual(list(self.stage.iterdir()), [])


class PypiReconcileTests(PypiHarness):
    def test_a_raced_identical_upload_after_a_failed_action_is_complete(self) -> None:
        _, plan, _ = self.plan()
        self.pypi.upload(self.stage)
        code, receipt = self.reconcile(plan, "failure")
        self.assertEqual((code, receipt["status"], receipt["route"]), (0, "complete", "trusted"))
        self.assertEqual(self.sleeps, [])

    def test_a_failure_after_one_wheel_preserves_the_partial_upload(self) -> None:
        _, plan, _ = self.plan()
        self.pypi.upload(self.stage, [WHEEL_NAMES[0]])
        code, receipt = self.reconcile(plan, "failure")
        self.assertEqual((code, receipt["status"]), (1, "partial"))
        self.assertEqual([self.outcomes(receipt)[name] for name in WHEEL_NAMES], ["uploaded", "missing", "missing", "missing"])
        self.assertEqual(receipt["files"][WHEEL_NAMES[0]]["remote_sha256"], wheel_sha(WHEEL_NAMES[0]))
        self.assertEqual(self.sleeps, [1, 2, 4, 8])

    def test_a_wholly_refused_upload_is_pending_setup(self) -> None:
        # PyPI refused every staged wheel (no matching trusted publisher, or
        # a storage limit): pending, recoverable with the same bundle.
        _, plan, _ = self.plan()
        code, receipt = self.reconcile(plan, "failure")
        self.assertEqual((code, receipt["status"], receipt["route"]), (3, "pending", "trusted"))
        self.assertIn("PyPI holds none of", receipt["reason"])
        self.assertIn("a missing trusted publisher or a storage limit", receipt["reason"])
        self.assertEqual(set(self.outcomes(receipt).values()), {"missing"})
        self.assertEqual(self.sleeps, [1, 2, 4, 8])

    def test_a_refused_upload_beside_reused_wheels_is_still_pending(self) -> None:
        self.pypi.add(WHEEL_NAMES[0], wheel_bytes(WHEEL_NAMES[0]))
        _, plan, _ = self.plan()
        self.assertEqual(sorted(plan.staged), sorted(WHEEL_NAMES[1:]))
        code, receipt = self.reconcile(plan, "failure")
        self.assertEqual((code, receipt["status"]), (3, "pending"))
        self.assertEqual(self.outcomes(receipt)[WHEEL_NAMES[0]], "reused")

    def test_a_successful_action_whose_wheels_never_appear_fails(self) -> None:
        _, plan, _ = self.plan()
        code, receipt = self.reconcile(plan, "success")
        self.assertEqual((code, receipt["status"], receipt["route"]), (1, "failed", "trusted"))
        self.assertIn("still missing after 5 reads; the upload action reported success", receipt["reason"])
        self.assertEqual(set(self.outcomes(receipt).values()), {"missing"})

    def test_wheels_that_appear_on_a_later_read_complete_the_upload(self) -> None:
        _, plan, _ = self.plan()

        def sleep(seconds: float) -> None:
            self.sleeps.append(seconds)
            if len(self.sleeps) == 2:
                self.pypi.upload(self.stage)
        code, receipt = self.reconcile(plan, sleep=sleep)
        self.assertEqual((code, receipt["status"]), (0, "complete"))
        self.assertEqual(self.sleeps, [1, 2])

    def test_different_bytes_after_the_upload_are_a_conflict(self) -> None:
        _, plan, _ = self.plan()
        self.pypi.add(WHEEL_NAMES[0], OTHER_BYTES)
        code, receipt = self.reconcile(plan, "failure")
        self.assertEqual((code, receipt["status"], self.outcomes(receipt)[WHEEL_NAMES[0]]), (1, "conflict", "conflict"))
        self.assertEqual(self.sleeps, [])

    def test_a_registry_that_keeps_refusing_fails_with_every_wheel_unproved(self) -> None:
        _, plan, _ = self.plan()
        self.pypi.upload(self.stage)
        self.pypi.add("biscuit_hash_cli-0.1.0.tar.gz", b"sdist", packagetype="sdist")
        code, receipt = self.reconcile(plan)
        self.assertEqual((code, receipt["status"]), (1, "failed"))
        self.assertIn("including source distributions", receipt["reason"])
        self.assertEqual(set(self.outcomes(receipt).values()), {"missing"})

    def test_a_pending_plan_stays_pending(self) -> None:
        with mock.patch.object(rp, "PYPI_FILE_LIMIT", 1):
            _, plan, _ = self.plan()
        code, receipt = self.reconcile(plan, "skipped")
        self.assertEqual((code, receipt["status"], receipt["route"]), (3, "pending", None))
        self.assertIn("did not run (pending plan)", receipt["reason"])
        self.assertEqual(self.sleeps, [])

    def test_the_plan_must_describe_these_wheels(self) -> None:
        _, plan, _ = self.plan()
        good = plan.as_json()
        rp.parse_pypi_plan(good, selection=UV_SELECTION, wheels=WHEELS, source="plan")

        def edit(change: Callable[[dict], None]) -> dict:
            value = json.loads(json.dumps(good))
            change(value)
            return value
        first = WHEEL_NAMES[0]
        cases = [
            (edit(lambda v: v.pop("staged")), r"plan: staged: is required"),
            (edit(lambda v: v.update(extra=1)), r"plan: extra: unknown field"),
            (edit(lambda v: v.update(action="upload")), r"action: must be one of"),
            (edit(lambda v: v.update(name="other")), r"name: is 'other'"),
            (edit(lambda v: v["files"].pop(first)), r"files: must list exactly"),
            (edit(lambda v: v["files"][first].update(sha256="0" * 64)), r"sha256: is '0{64}', not the bundled"),
            (edit(lambda v: v["files"][first].update(size=True)), r"size: must be an integer"),
            (edit(lambda v: v["files"][first].pop("remote_sha256")), r"remote_sha256: is required"),
            (edit(lambda v: v["files"][first].update(outcome="uploaded")), r"outcome: must be reused, missing, or conflict"),
            (edit(lambda v: v.update(staged=list(reversed(v["staged"])))), r"staged: must be sorted"),
            (edit(lambda v: v.update(action="complete")), r"staged: must be nonempty exactly for a publish plan"),
            (edit(lambda v: v.update(staged=[])), r"staged: must be nonempty exactly for a publish plan"),
            (edit(lambda v: v.update(staged=None)), r"staged: must not be null"),
        ]
        for payload, message in cases:
            with self.subTest(message=message):
                with self.assertRaisesRegex(d.DistributionError, message):
                    rp.parse_pypi_plan(payload, selection=UV_SELECTION, wheels=WHEELS, source="plan")


def version_doc(**changes: Any) -> dict:
    document = json.loads(json.dumps(REAL_VERSION))
    document.update(changes)
    return document


class PypiMetadataTests(unittest.TestCase):
    def release(self, document: Any) -> rp.PypiRelease:
        return rp.parse_pypi_release(document, name="uv", version="0.9.5", source="version")

    def test_the_captured_responses_parse(self) -> None:
        release = self.release(REAL_VERSION)
        wheel = release.files["uv-0.9.5-py3-none-macosx_11_0_arm64.whl"]
        self.assertEqual((wheel.packagetype, wheel.size, wheel.yanked, wheel.sha256),
                         ("bdist_wheel", 18309280, False, "8603bb902e578463c50c3ddd4ee376ba4172ccdf4979787f8948747d1bb0e18b"))
        self.assertEqual(release.files["uv-0.9.5.tar.gz"].packagetype, "sdist")
        project = rp.parse_pypi_project(REAL_PROJECT, name="uv", source="project")
        self.assertEqual(project.stored, sum(entry["size"] for files in REAL_PROJECT["releases"].values() for entry in files))
        self.assertEqual(len(project.sizes), 3)
        self.assertEqual(rp.parse_pypi_project({**REAL_PROJECT, "releases": {}}, name="uv", source="p").sizes, ())
        self.assertEqual(rp.parse_pypi_project({**REAL_PROJECT, "releases": {"0.1.0": []}}, name="uv", source="p").stored, 0)
        self.assertEqual(self.release(version_doc(urls=[])).files, {})
        spelled = version_doc(info={**REAL_VERSION["info"], "name": "UV"})
        self.assertEqual(rp.parse_pypi_release(spelled, name="uv", version="0.9.5", source="v").name, "uv")

    def test_malformed_version_metadata_is_located(self) -> None:
        def entry(**changes: Any) -> dict:
            value = json.loads(json.dumps(REAL_VERSION["urls"][0]))
            for key, item in changes.items():
                if item is ABSENT:
                    value.pop(key)
                else:
                    value[key] = item
            return version_doc(urls=[value])
        url = REAL_VERSION["urls"][0]["url"]
        filename = REAL_VERSION["urls"][0]["filename"]
        cases = [
            ([], r"version: must be a mapping, found list"),
            (version_doc(info=None), r"version: info: must be a mapping, found null"),
            (version_doc(info={**REAL_VERSION["info"], "name": "other"}), r"info\.name: is 'other', not the project 'uv'"),
            (version_doc(info={**REAL_VERSION["info"], "name": None}), r"info\.name: must not be null"),
            (version_doc(info={**REAL_VERSION["info"], "version": "0.9.6"}), r"info\.version: is '0.9.6', not '0.9.5'"),
            (version_doc(info={k: v for k, v in REAL_VERSION["info"].items() if k != "version"}), r"info\.version: is required"),
            ({k: v for k, v in REAL_VERSION.items() if k != "urls"}, r"version: urls: is required"),
            (version_doc(urls=None), r"urls: must not be null"),
            (version_doc(urls={}), r"urls: must be a list, found mapping"),
            (version_doc(urls=[None]), r"urls\[0\]: must be a mapping, found null"),
            (version_doc(urls=REAL_VERSION["urls"][:1] * 2), r"urls\[1\]\.filename: lists .* more than once"),
            (entry(filename=ABSENT), r"urls\[0\]\.filename: is required"),
            (entry(filename=None), r"urls\[0\]\.filename: must not be null"),
            (entry(filename="../x.whl"), r"urls\[0\]\.filename: must be a single file name"),
            (entry(packagetype=ABSENT), r"packagetype: is required"),
            (entry(packagetype=1), r"packagetype: must be a string"),
            (entry(size=ABSENT), r"size: is required"),
            (entry(size=None), r"size: must not be null"),
            (entry(size="1"), r"size: must be an integer"),
            (entry(size=-1), r"size: must not be negative"),
            (entry(yanked=ABSENT), r"yanked: is required"),
            (entry(yanked=None), r"yanked: must not be null"),
            (entry(yanked="false"), r"yanked: must be true or false"),
            (entry(digests=None), r"urls\[0\]\.digests: must be a mapping, found null"),
            (entry(digests={}), r"digests\.sha256: is required"),
            (entry(digests={"sha256": None}), r"digests\.sha256: must not be null"),
            (entry(digests={"sha256": "A" * 64}), r"digests\.sha256: must be a lowercase SHA-256"),
            (entry(url=ABSENT), r"urls\[0\]\.url: is required"),
            (entry(url=None), r"urls\[0\]\.url: must not be null"),
        ]
        for bad in (url.replace("https://", "http://"), url.replace("files.pythonhosted.org", "evil.example"),
                    url.replace("files.pythonhosted.org", "files.pythonhosted.org:8443"),
                    url.replace("/packages/", "/other/"), url[:-len(filename)] + "other.whl", url + "?x=1", url + "#x",
                    url.replace("/packages/", "/packages/../"), url.replace("/packages/", "/packages//")):
            cases.append((entry(url=bad), r"url: is .*not a canonical https://files\.pythonhosted\.org/packages/"))
        for document, message in cases:
            with self.subTest(message=message):
                with self.assertRaisesRegex(d.DistributionError, message):
                    self.release(document)

    def test_malformed_project_metadata_is_located(self) -> None:
        def project(**changes: Any) -> dict:
            value = json.loads(json.dumps(REAL_PROJECT))
            value.update(changes)
            return value
        old = REAL_PROJECT["releases"]["0.1.0"][0]
        cases = [
            (project(info={**REAL_PROJECT["info"], "name": "pip"}), r"info\.name: is 'pip', not the project 'uv'"),
            ({k: v for k, v in REAL_PROJECT.items() if k != "info"}, r"project: info: is required"),
            ({k: v for k, v in REAL_PROJECT.items() if k != "releases"}, r"project: releases: is required"),
            (project(releases=None), r"releases: must not be null"),
            (project(releases=[]), r"releases: must be a mapping, found list"),
            (project(releases={"0.1.0": None}), r"releases\.0\.1\.0: must not be null"),
            (project(releases={"0.1.0": [None]}), r"releases\.0\.1\.0\[0\]: must be a mapping, found null"),
            (project(releases={"0.1.0": [{k: v for k, v in old.items() if k != "size"}]}), r"\[0\]\.size: is required"),
            (project(releases={"0.1.0": [{**old, "size": None}]}), r"\[0\]\.size: must not be null"),
            (project(releases={"0.1.0": [{**old, "size": 1.5}]}), r"\[0\]\.size: must be an integer"),
        ]
        for document, message in cases:
            with self.subTest(message=message):
                with self.assertRaisesRegex(d.DistributionError, message):
                    rp.parse_pypi_project(document, name="uv", source="project")

    def test_404s_and_inconsistent_documents(self) -> None:
        pypi = FakePypi()
        registry = pypi.registry(lambda seconds: None)
        self.assertEqual(registry.state(UV_NAME, VERSION), (None, None))
        pypi.releases = {"0.0.1": []}
        project, release = registry.state(UV_NAME, VERSION)
        self.assertEqual((project.sizes, release), ((), None))
        pypi.releases = None
        pypi.queued[VERSION_URL] = [response(200, json.dumps({**REAL_VERSION, "info": pypi.info(VERSION), "urls": []}).encode())]
        with self.assertRaisesRegex(rp.RegistryRefusal, r"biscuit-hash-cli/json: is missing \(404\), but .* lists the version"):
            rp.plan_pypi_publish(UV_SELECTION, WHEELS, *registry.state(UV_NAME, VERSION), compare=registry.compare)
        pypi.queued[PROJECT_URL] = [response(403)]
        with self.assertRaisesRegex(rp.RegistryRefusal, "HTTP 403; only 200 or 404"):
            registry.state(UV_NAME, VERSION)
        pypi.queued[PROJECT_URL] = [response(200, b"{")]
        with self.assertRaisesRegex(rp.RegistryRefusal, "invalid JSON"):
            registry.state(UV_NAME, VERSION)

    def test_metadata_and_files_are_read_from_their_own_hosts(self) -> None:
        pypi = FakePypi()
        registry = pypi.registry(lambda seconds: None)
        with self.assertRaisesRegex(d.DistributionError, "is not on https://files.pythonhosted.org"):
            registry.compare(PROJECT_URL, WHEELS[WHEEL_NAMES[0]])
        entry = pypi.add(WHEEL_NAMES[0], wheel_bytes(WHEEL_NAMES[0]))
        pypi.queued[entry["url"]] = [response(302, location="https://pypi.org/elsewhere.whl")]
        with self.assertRaisesRegex(d.DistributionError, "redirect: .* is not on https://files.pythonhosted.org"):
            registry.compare(entry["url"], WHEELS[WHEEL_NAMES[0]])
        with self.assertRaisesRegex(d.DistributionError, "is not on https://pypi.org"):
            registry.metadata.json(entry["url"])


ABSENT = object()


class PypiCliTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)
        self.selection = self.dir / "selection.json"
        self.selection.write_bytes(d.render_json(UV_SELECTION.record))
        self.stage = self.dir / "stage"
        self.plan_path = self.dir / "plan.json"
        self.receipt = self.dir / "receipt.json"
        self.pypi = FakePypi()
        self.sleeps: list[float] = []

    def run_main(self, *argv: str, env: dict | None = None) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = rp.main(list(argv), env={"GITHUB_RUN_ID": str(RUN_ID), **BASE_ENV, **(env or {})},
                           transport=self.pypi.transport, sleep=self.sleeps.append)
        return code, out.getvalue(), err.getvalue()

    def plan(self, *, bundle: Path = UV_BUNDLE, env: dict | None = None,
             authorizer: Callable[..., Callable[[], None]] | None = None) -> tuple[int, str, mock.MagicMock]:
        factory = mock.MagicMock(side_effect=authorizer or (lambda *args, **kwargs: lambda: None))
        with mock.patch.object(d, "registry_authorizer", factory):
            code, _, err = self.run_main("pypi-plan", "--selection", str(self.selection), "--bundle", str(bundle),
                                         "--current-root", str(self.dir), "--evidence-client", "/bin/evidence-client",
                                         "--stage", str(self.stage), "--plan-out", str(self.plan_path),
                                         "--receipt", str(self.receipt), env=env)
        return code, err, factory

    def reconcile(self, outcome: str = "success") -> tuple[int, str]:
        code, _, err = self.run_main("pypi-reconcile", "--selection", str(self.selection), "--bundle", str(UV_BUNDLE),
                                     "--plan", str(self.plan_path), "--action-outcome", outcome, "--receipt", str(self.receipt))
        return code, err

    def read(self, path: Path) -> dict:
        return d.load_json(path.read_bytes(), source=path.name)

    def test_plan_stages_and_reconcile_completes(self) -> None:
        calls = []

        def authorizer(*args: Any, **kwargs: Any) -> Callable[[], None]:
            return lambda: calls.append(1)
        code, _, factory = self.plan(authorizer=authorizer)
        self.assertEqual(code, 0)
        plan = self.read(self.plan_path)
        self.assertEqual((plan["action"], plan["name"], plan["staged"], sorted(plan["files"])), ("publish", UV_NAME, WHEEL_NAMES, WHEEL_NAMES))
        self.assertEqual(sorted(path.name for path in self.stage.iterdir()), WHEEL_NAMES)
        d.parse_publication_receipt(self.read(self.receipt), source="receipt")
        [call] = factory.call_args_list
        self.assertEqual((call.args[1], call.kwargs["current_root"], call.kwargs["evidence_client"]), ("uv", self.dir, "/bin/evidence-client"))
        self.assertEqual(len(calls), 2)
        self.pypi.upload(self.stage)
        code, _ = self.reconcile("failure")
        receipt = d.parse_publication_receipt(self.read(self.receipt), source="receipt")
        self.assertEqual((code, receipt.status, receipt.route, receipt.run_id), (0, "complete", "trusted", RUN_ID))

    def test_a_refused_plan_writes_its_plan_and_receipt_and_stages_nothing(self) -> None:
        self.pypi.add(WHEEL_NAMES[0], OTHER_BYTES)
        code, err, _ = self.plan()
        self.assertEqual((code, self.read(self.plan_path)["action"], self.read(self.receipt)["status"]), (1, "conflict", "conflict"))
        self.assertEqual(list(self.stage.iterdir()), [])
        self.assertIn("never overwritten", err)

    def test_invalid_input_writes_nothing(self) -> None:
        substituted = self.dir / "substituted"
        shutil.copytree(UV_BUNDLE, substituted)
        (substituted / "registries/uv" / WHEEL_NAMES[0]).write_bytes(wheel_bytes(WHEEL_NAMES[1]))
        code, err, factory = self.plan(bundle=substituted)
        self.assertEqual(code, 2)
        self.assertIn(f"substituted/registries/uv/{WHEEL_NAMES[0]}: WHEEL", err)
        factory.assert_not_called()
        self.assertEqual((self.plan_path.exists(), self.receipt.exists(), list(self.stage.glob("*"))), (False, False, []))

        self.stage.mkdir(exist_ok=True)
        (self.stage / "leftover.whl").write_bytes(b"x")
        code, err, factory = self.plan()
        self.assertEqual(code, 2)
        self.assertIn("must be a fresh, empty directory", err)
        self.assertEqual((self.plan_path.exists(), self.receipt.exists(), [p.name for p in self.stage.iterdir()]), (False, False, ["leftover.whl"]))
        (self.stage / "leftover.whl").unlink()

        for record, env, message in ((release_record(channels={"uv": UV_NAME}, license="MIT", mode="verify", publishable=False), {},
                                      "publishable"),
                                     (SELECTION.record, {}, "channels.uv: is not enabled"),
                                     (UV_SELECTION.record, {"GITHUB_RUN_ID": ""}, "GITHUB_RUN_ID: is required")):
            with self.subTest(message=message):
                self.selection.write_bytes(d.render_json(record))
                code, err, factory = self.plan(env=env)
                self.assertEqual(code, 2)
                self.assertIn(message, err)
                factory.assert_not_called()
                self.assertEqual((self.plan_path.exists(), self.receipt.exists(), list(self.stage.iterdir()), self.pypi.requests),
                                 (False, False, [], []))

    def test_reconcile_refuses_a_malformed_plan(self) -> None:
        self.plan_path.write_bytes(d.render_json({"action": "publish", "name": UV_NAME, "staged": [], "files": {}}))
        code, err = self.reconcile()
        self.assertEqual((code, self.receipt.exists(), self.pypi.requests), (2, False, []))
        self.assertIn("plan.json: files: must list exactly", err)
        code, err = self.run_main("pypi-reconcile", "--selection", str(self.selection), "--bundle", str(UV_BUNDLE),
                                  "--plan", str(self.dir / "absent.json"), "--action-outcome", "success",
                                  "--receipt", str(self.receipt))[::2]
        self.assertEqual(code, 2)
        self.assertIn("absent.json: cannot read", err)


if __name__ == "__main__":
    unittest.main()
