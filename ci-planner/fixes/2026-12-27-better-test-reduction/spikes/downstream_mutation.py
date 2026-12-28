import pathlib
import sysconfig
import re
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[4]
REV = "1c537b5e7f1a734e3512ce8abbf735319b2ed371"


def source(path):
    return subprocess.check_output(
        ["git", "show", f"{REV}:{path}"], cwd=ROOT, text=True
    )


def fixture(path, test):
    return (
        source(path)
        .split(f"fn {test}() {{", 1)[1]
        .split("\n    }", 1)[0]
        .split("\n}", 1)[0]
        .splitlines()
    )


yaml_dir = "biscuit-file/lib/src/yaml/analyze/"
repair = (
    source(yaml_dir + "diagnostic.rs")
    .split("pub struct YamlRepair {", 1)[1]
    .split("\n}", 1)[0]
)
provider = (
    "#[derive(Debug, Clone, PartialEq, Eq)]\npub struct YamlRepair {" + repair + "\n}\n"
)
provider = provider.replace("SourceSpan", "std::ops::Range<usize>")
provider += source(yaml_dir + "edit_set.rs").split(
    "use super::diagnostic::YamlRepair;", 1
)[1]
provider = re.sub(r"(?m)^ *#\[serde.*$", "", provider).replace(
    ", Serialize, Deserialize", ""
)
provider += "\npub mod yaml { pub use crate::{YamlRepair, apply_edit_set}; }\n"

dm = fixture(
    "darkmatter/lib/src/markdown/schemas/tests/clean_quoting.rs",
    "test_trailing_comment_is_preserved_outside_repair",
)
policy = fixture(
    "content-policy/lib/src/reader.rs", "tab_indentation_is_repaired_in_memory"
)
consumers = {
    "darkmatter": "use biscuit_file::{YamlRepair, apply_edit_set};\nfn main() {\n"
    + dm[1]
    + r"""
    let start = yaml.find("1.20").unwrap();
    let repair = &YamlRepair { span: start..start+4, replacement: "\"1.20\"".into(), explanation: String::new() };
"""
    + "\n".join(dm[-3:])
    + "\n}",
    "content_policy": "use biscuit_file::yaml::{YamlRepair, apply_edit_set};\nfn main() {\n"
    + policy[1]
    + r"""
    let repairs: Vec<_> = source.match_indices('\t').map(|(i,_)| YamlRepair {
        span: i..i+1, replacement: "  ".into(), explanation: String::new()
    }).collect();
"""
    + "\n".join(policy[-3:-1]).replace("frontmatter.tab_repair()", "&repairs")
    + "\n}",
}

variants = {
    "control": provider,
    "body": provider.replace("source: patched,", "source: source.to_string(),"),
    "signature": provider.replace(
        "repairs: &[YamlRepair])", "repairs: &[YamlRepair], _strict: bool)"
    ),
}

with tempfile.TemporaryDirectory() as folder:
    root = pathlib.Path(folder)
    for variant, code in variants.items():
        (root / "provider.rs").write_text(code)
        subprocess.run(
            [
                "rustc",
                "--edition=2024",
                "--crate-type=rlib",
                "--crate-name=biscuit_file",
                "provider.rs",
            ],
            cwd=root,
            check=True,
        )
        for name, check in consumers.items():
            (root / f"{name}.rs").write_text(check)
            binary = root / (name + (sysconfig.get_config_var("EXE") or ""))
            build = subprocess.run(
                [
                    "rustc",
                    "--edition=2024",
                    "--extern",
                    "biscuit_file=libbiscuit_file.rlib",
                    f"{name}.rs",
                    "-o",
                    binary,
                ],
                cwd=root,
                capture_output=True,
                text=True,
            )
            if variant == "signature":
                assert build.returncode and "E0061" in build.stderr, build.stderr
                result = "wrong argument count (E0061)"
            else:
                build.check_returncode()
                run = subprocess.run([binary], capture_output=True, text=True)
                if variant == "control":
                    run.check_returncode()
                    result = "passed"
                else:
                    assert (
                        run.returncode and "assertion failed" in run.stderr
                    ), run.stderr
                    result = "assertion failed"
            print(variant, name, result)
