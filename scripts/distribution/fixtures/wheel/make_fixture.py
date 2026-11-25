#!/usr/bin/env python3
"""Package a real executable as a release archive and selection in the
layout `inspect_archive.check_archive` accepts. See README.md here for how
the checked-in fixtures were produced."""

from __future__ import annotations

import argparse
import io
import json
import tarfile
from pathlib import Path

URL = "https://github.com/yankeeinlondon/rusty-biscuit"
COMMIT = "0123456789abcdef0123456789abcdef01234567"
DIRS = {"biscuit-hash-cli": "biscuit-hash/cli", "claudine-cli": "claudine/cli"}


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--package", required=True, choices=sorted(DIRS))
    parser.add_argument("--command", required=True)
    parser.add_argument("--target", required=True)
    parser.add_argument("--version", default="0.1.0")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    tag = f"{args.package}-v{args.version}"
    package_dir = DIRS[args.package]
    source = (f"{args.package} {args.version} ({args.command})\n"
              "License: AGPL-3.0-only, see LICENSE; third-party notices are in THIRD-PARTY-NOTICES.md.\n"
              f"Source: {URL}/tree/{tag}/{package_dir}\nCommit: {URL}/commit/{COMMIT}\n")
    root = f"{args.package}-{args.target}"
    members = [(args.command, args.binary.read_bytes(), 0o755),
               ("LICENSE", b"GNU AFFERO GENERAL PUBLIC LICENSE\nVersion 3, 19 November 2007\n", 0o644),
               ("README.md", f"# {args.command}\n".encode(), 0o644),
               ("SOURCE.txt", source.encode(), 0o644),
               ("THIRD-PARTY-NOTICES.md", b"# Third-party notices\n\nNo third-party code.\n", 0o644)]
    args.out.mkdir(parents=True, exist_ok=True)
    with tarfile.open(args.out / f"{root}.tar.xz", "w:xz", format=tarfile.PAX_FORMAT) as tar:
        directory = tarfile.TarInfo(root)
        directory.type, directory.mode = tarfile.DIRTYPE, 0o755
        tar.addfile(directory)
        for name, data, mode in members:
            info = tarfile.TarInfo(f"{root}/{name}")
            info.size, info.mode = len(data), mode
            tar.addfile(info, io.BytesIO(data))
    selection = {"status": "selected", "package": args.package, "command": args.command,
                 "manifest_path": f"{package_dir}/Cargo.toml", "version": args.version, "tag": tag, "commit": COMMIT,
                 "channels": {"uv": args.package}, "license": "AGPL-3.0-only", "prerelease": False,
                 "formula_update": False, "mode": "release", "publishable": True}
    (args.out / f"selection-{args.package}.json").write_text(json.dumps(selection, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
