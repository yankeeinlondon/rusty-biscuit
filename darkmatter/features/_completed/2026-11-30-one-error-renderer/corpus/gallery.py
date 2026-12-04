"""Run each corpus case through every route and write `gallery.md`.

Usage:
    python3 -I gallery.py --md PATH --claudine PATH --fake-goose PATH [--out FILE]

Each case runs in a fresh temporary copy with an isolated HOME and a PATH
whose only provider is the fake `goose`, so a real Claudine run never reaches
a real agent. Temporary paths are replaced with `<case>` and `<home>` so the
page diffs cleanly between builds.

Both CLIs write plain stderr 80 columns wide: Claudine through `TERM_WIDTH`,
`md` through `MD_TEST_STDERR_COLUMNS`, which only a `test-fixtures` build of
`md` reads (enabled by Darkmatter's `just test`). The
page records the shared renderer baseline used by the later event migration.
The thirteenth case adds the inline-compose warning route to the twelve
original document problems.
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
TIMEOUT = 60

DOC_ROUTES = [
    ("md compose", ["{md}", "compose", "doc.md"]),
    ("md compose --output json", ["{md}", "compose", "doc.md", "--output", "json"]),
    ("claudine compose", ["{claudine}", "compose", "doc.md"]),
    ("claudine compose --dry-run", ["{claudine}", "compose", "doc.md", "--dry-run"]),
    ("claudine compose --dry-run --json", ["{claudine}", "compose", "doc.md", "--dry-run", "--json"]),
]
SEQ_ROUTES = [
    ("claudine sequence", ["{claudine}", "sequence", "seq.yaml"]),
    ("claudine sequence --dry-run", ["{claudine}", "sequence", "seq.yaml", "--dry-run"]),
    ("claudine sequence --dry-run --json", ["{claudine}", "sequence", "seq.yaml", "--dry-run", "--json"]),
]
INLINE_ROUTES = [
    ("claudine inline-compose", ["{claudine}", "inline-compose", "doc.md"]),
    ("claudine inline-compose --dry-run", ["{claudine}", "inline-compose", "doc.md", "--dry-run"]),
    ("claudine inline-compose --dry-run --json", ["{claudine}", "inline-compose", "doc.md", "--dry-run", "--json"]),
]


def style(stdout: str, stderr: str, json_route: bool) -> str:
    """A coarse label for what the author sees on this route."""
    if json_route:
        try:
            doc = json.loads(stdout)
        except ValueError:
            return "not JSON"
        records = doc.get("diagnostics") or doc.get("findings") or []
        if not records and isinstance(doc.get("tasks"), list):
            records = [f for task in doc["tasks"] for f in task.get("findings", [])]
        codes = sorted({r.get("code", "?") for r in records if isinstance(r, dict)})
        return "json: " + (", ".join(codes) if codes else "no records")
    text = stderr + stdout
    labels = []
    if re.search(r"^\s*■ (Error|Warning|Info) \(", text, re.M):
        labels.append("entry")
    if re.search(r"^\s*⤫ \w*Error:", text, re.M):
        labels.append("box")
    if re.search(r"^\s{2,}[✗⚠ℹ] ", text, re.M):
        labels.append("rows")
    if re.search(r"^[⚠✗] ", text, re.M):
        labels.append("one-line")
    if re.search(r"^warning: ", text, re.M):
        labels.append("warning-line")
    if "Broken references in" in text:
        labels.append("reference-report")
    return " + ".join(labels) if labels else ("silent" if not stderr.strip() else "other")


def run_route(argv, case_dir: Path, env) -> dict:
    try:
        done = subprocess.run(argv, cwd=case_dir, env=env, capture_output=True, timeout=TIMEOUT)
        decode = lambda raw: raw.decode("utf-8", errors="replace").replace("\r\n", "\n")
        return {"exit": done.returncode, "stdout": decode(done.stdout), "stderr": decode(done.stderr)}
    except subprocess.TimeoutExpired:
        return {"exit": "timeout", "stdout": "", "stderr": f"timed out after {TIMEOUT}s"}


ESCAPES = re.compile(r"\x1b\[[0-9;]*[A-Za-z]|\x1b\]8;[^\x1b\x07]*(?:\x1b\\|\x07)")


def scrub(text: str, case_dir: Path, home: Path) -> str:
    text = ESCAPES.sub("", text)
    for real, label in ((case_dir, "<case>"), (home, "<home>")):
        for form in {str(real), str(real.resolve())}:
            escaped = re.sub(r"([<>{*_\[\]()`\\])", r"\\\1", form)
            forms = {form, escaped}
            forms.update(json.dumps(value, ensure_ascii=False)[1:-1] for value in list(forms))
            for spelling in sorted(forms, key=len, reverse=True):
                wrap = r"(?:\n *(?:┃ *(?:▐ *)?)?)?"
                pattern = wrap.join(re.escape(char) for char in spelling)
                text = re.sub(pattern, lambda _: label, text)
    return "\n".join(line.rstrip() for line in text.split("\n")).rstrip()


def run_case(case: Path, tools: dict) -> dict:
    is_sequence = (case / "seq.yaml").exists()
    routes = INLINE_ROUTES if case.name.startswith("13-") else SEQ_ROUTES if is_sequence else DOC_ROUTES
    results = []
    with tempfile.TemporaryDirectory(prefix="corpus-") as tmp:
        tmp = Path(tmp)
        home, bin_dir = tmp / "home", tmp / "bin"
        (home / ".claudine").mkdir(parents=True)
        (home / ".claudine" / "config.yaml").write_text("{}")
        (home / ".darkmatter.yaml").write_text("{}\n")
        bin_dir.mkdir()
        suffix = ".exe" if os.name == "nt" else ""
        shutil.copy2(tools["fake_goose"], bin_dir / f"goose{suffix}")
        system_path = [os.environ.get("SystemRoot", r"C:\Windows") + r"\System32"] if os.name == "nt" else ["/usr/bin", "/bin"]
        env = {
            "HOME": str(home),
            "USERPROFILE": str(home),
            "XDG_CONFIG_HOME": str(home / ".config"),
            "PATH": os.pathsep.join([str(bin_dir), *system_path]),
            "NO_COLOR": "1",
            "TERM": "dumb",
            "TERM_WIDTH": "80",
            "MD_TEST_STDERR_COLUMNS": "80",
            "FAKE_DIR": str(tmp / "launches"),
        }
        # A Windows process needs these to start at all.
        for name in ("SystemRoot", "SYSTEMDRIVE", "TEMP", "TMP", "PATHEXT", "COMSPEC"):
            if name in os.environ and os.name == "nt":
                env[name] = os.environ[name]
        for label, template in routes:
            case_dir = tmp / f"run-{len(results)}" / case.name
            shutil.copytree(case, case_dir)
            argv = [part.format(**tools) for part in template]
            outcome = run_route(argv, case_dir, env)
            json_route = "json" in label
            colored = "\x1b[" in outcome["stdout"] + outcome["stderr"]
            results.append({
                "route": label,
                "exit": outcome["exit"],
                "style": style(outcome["stdout"], outcome["stderr"], json_route),
                "stdout": scrub(outcome["stdout"], case_dir, home),
                "stderr": scrub(outcome["stderr"], case_dir, home),
                "launched": (tmp / "launches").exists(),
                "colored": colored,
            })
            shutil.rmtree(tmp / "launches", ignore_errors=True)
    return {"name": case.name, "sequence": is_sequence, "routes": results}


def fence(text: str, lang: str = "text") -> str:
    ticks = "````" if "```" in text else "```"
    return f"{ticks}{lang}\n{text}\n{ticks}"


def render(cases, tools) -> str:
    out = [
        "# Error corpus gallery",
        "",
        "Generated by `gallery.py`; do not edit by hand. Each cell is the style an",
        "author sees on that route and the exit status. `entry` is a `■` log",
        "entry, `box` is a `⤫` status",
        "block, `rows` is the finding-row report, `one-line` is a single `⚠`/`✗`",
        "line, `warning-line` is a `warning:` line, `reference-report` is `md`'s",
        "broken-reference table, `launched` means a provider was started, and",
        "`color` means escape codes were written although `NO_COLOR=1` was set.",
        "",
    ]
    route_names = [r for r, _ in DOC_ROUTES + SEQ_ROUTES + INLINE_ROUTES]
    out.append("| case | " + " | ".join(f"`{r}`" for r in route_names) + " |")
    out.append("|---" * (len(route_names) + 1) + "|")
    for case in cases:
        by_route = {r["route"]: r for r in case["routes"]}
        cells = []
        for name in route_names:
            r = by_route.get(name)
            if r is None:
                cells.append("")
                continue
            cell = f"{r['style']} (exit {r['exit']})"
            if r["launched"]:
                cell += ", launched"
            if r["colored"]:
                cell += ", color"
            cells.append(cell)
        out.append(f"| [{case['name']}](#{case['name']}) | " + " | ".join(cells) + " |")
    for case in cases:
        out += ["", f"## {case['name']}", ""]
        for path in sorted((HERE / case["name"]).iterdir()):
            lang = "yaml" if path.suffix == ".yaml" else "markdown"
            out += [f"`{path.name}`", "", fence(path.read_text(encoding="utf-8").rstrip(), lang), ""]
        for r in case["routes"]:
            launched = ", provider launched" if r["launched"] else ""
            out += [f"### `{r['route']}` — exit {r['exit']}{launched}", ""]
            if r["stderr"]:
                out += ["stderr:", "", fence(r["stderr"]), ""]
            if r["stdout"]:
                lang = "json" if "json" in r["route"] else "text"
                out += ["stdout:", "", fence(r["stdout"], lang), ""]
            if not r["stderr"] and not r["stdout"]:
                out += ["_no output_", ""]
    return "\n".join(out).rstrip() + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--md", required=True)
    parser.add_argument("--claudine", required=True)
    parser.add_argument("--fake-goose", required=True)
    parser.add_argument("--out", default=str(HERE / "gallery.md"))
    args = parser.parse_args()
    tools = {
        "md": str(Path(args.md).resolve()),
        "claudine": str(Path(args.claudine).resolve()),
        "fake_goose": str(Path(args.fake_goose).resolve()),
    }
    cases = [run_case(case, tools) for case in sorted(p for p in HERE.iterdir() if p.is_dir() and p.name[:2].isdigit())]
    Path(args.out).write_text(render(cases, tools), encoding="utf-8", newline="\n")
    print(f"wrote {args.out} ({len(cases)} cases)")
    if any(route["exit"] == "timeout" or route["style"] == "not JSON" for case in cases for route in case["routes"]):
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
