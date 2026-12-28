"""Compare three formatting detectors on a fixed Git sample and hand-built controls."""

import collections
import hashlib
import os
import itertools
import pathlib
import subprocess
import tempfile
import time

Path = pathlib.Path
REV = "5dccc3d7963460a8c6223d709878c3bdec6f6f51"
ROOT = Path(subprocess.check_output(["git", "rev-parse", "--show-toplevel"], text=True).strip())

PROBE = r"""
use std::{env, fs, time::Instant};
use tree_sitter::{Node, Parser};

fn syntax(node: Node, input: &[u8], out: &mut Vec<u8>) {
    let text = &input[node.byte_range()];
    if matches!(node.kind(), "line_comment" | "block_comment") {
        if !matches!(text.get(2), Some(b'/' | b'!' | b'*')) { return; }
    }
    out.extend_from_slice(&node.kind_id().to_le_bytes());
    if node.child_count() == 0 || node.kind().ends_with("_literal")
        || matches!(node.kind(), "line_comment" | "block_comment") {
        out.extend_from_slice(&(text.len() as u64).to_le_bytes());
        out.extend_from_slice(text);
    } else {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) { syntax(child,input,out); }
        out.extend_from_slice(&u16::MAX.to_le_bytes());
    }
}

fn flatten(group: proc_macro2::TokenStream, out: &mut String) {
    for token in group {
        match token {
            proc_macro2::TokenTree::Group(g) => {
                out.push_str(&format!("{:?}\n", g.delimiter()));
                flatten(g.stream(), out);
                out.push_str("end\n");
            }
            t => out.push_str(&format!("{:?}\n", t.to_string())),
        }
    }
}

fn main() {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_rust::LANGUAGE.into()).unwrap();
    let mut ns = [0u128; 2];
    for name in env::args().skip(1) {
        print!("{name}");
        let mut previous = None;
        for side in ["a", "b"] {
            let s = fs::read_to_string(format!("{side}/{name}.rs")).unwrap();
            let begin = Instant::now();
            let tokens = s.parse::<proc_macro2::TokenStream>().ok().map(|t| t.to_string());
            ns[0] += begin.elapsed().as_nanos();
            if let Ok(tokens) = s.parse() {
                let mut out = String::new();
                flatten(tokens, &mut out);
                fs::write(format!("{side}/{name}.tokens"), out).unwrap();
            }
            let begin = Instant::now();
            let tree = parser.parse(&s,None).unwrap();
            let structure = (!tree.root_node().has_error()).then(|| {
                let mut out = vec![];
                syntax(tree.root_node(), s.as_bytes(), &mut out);
                out
            });
            ns[1] += begin.elapsed().as_nanos();
            if let Some((a,b)) = previous {
                print!(" {} {}", compare(&a,&tokens),compare(&b,&structure));
            }
            previous = Some((tokens,structure));
        }
        println!();
    }
    eprintln!("Token and syntax seconds: {} {}", ns[0] as f64/1e9, ns[1] as f64/1e9);
}

fn compare<T: PartialEq>(a: &Option<T>, b: &Option<T>) -> &'static str {
    if a.is_none() || b.is_none() { "error" } else if a == b { "same" } else { "diff" }
}
"""

SHADOW = 'macro_rules! vec { (1,) => { 1 }; (1) => { 2 }; } fn main(){println!("{}",vec!(%s));}'
CONTROLS = {
    "shadow": (SHADOW % "1,", SHADOW % "1"),
    "layout": ("fn f(){let x=1;}", "fn f() { let x = 1; }"),
    "comment": ("fn f(){/* a */}", "fn f(){/* b */}"),
    "imports": ("use b; use a;", "use a; use b;"),
    "comma": ("fn f(){g(1,2);}", "fn f(){g(1,2,);}"),
    "literal": ('fn f(){let s="x y";}', 'fn f(){let s="x  y";}'),
    "doc": ("/// x\nfn f(){}", "/// y\nfn f(){}"),
    "cfg": ("#[cfg(unix)] fn f(){}", "#[cfg(windows)] fn f(){}"),
    "tuple": ("fn f(){let x=(1,);}", "fn f(){let x=(1);}"),
    "operator": ("fn f(){let x=1+1;}", "fn f(){let x=1-1;}"),
    "line": ('fn main(){println!("{}",line!());}', '\nfn main(){println!("{}",line!());}'),
    "column": ('fn main(){println!("{}",column!());}', 'fn main(){println!("{}",  column!());}'),
    "source": (
        'fn main(){println!("{}",include_str!("main.rs").len());}',
        'fn main(){println!("{}",  include_str!("main.rs").len());}',
    ),
}


EXE = ".exe" if os.name == "nt" else ""


def build(tmp):
    (tmp / "probe.rs").write_text(PROBE)
    for deps in [ROOT / "target" / kind / "deps" for kind in ("release", "debug")]:
        names = ["tree_sitter", "tree_sitter_rust", "proc_macro2"]
        for libs in itertools.product(*(sorted(deps.glob(f"lib{n}-*.rlib")) for n in names)):
            args = ["rustc", "--edition=2024", "-O", "probe.rs", "-L", f"dependency={deps}"]
            for name, lib in zip(names, libs):
                args += ["--extern", f"{name}={lib}"]
            if not subprocess.run(args, cwd=tmp, capture_output=True).returncode:
                print("Using", *libs)
                return
    raise RuntimeError(
        "Need compatible prebuilt workspace rlibs for Tree-sitter, Rust grammar and proc_macro2"
    )


def corpus():
    paths = subprocess.check_output(
        ["git", "ls-tree", "-r", "--name-only", REV], cwd=ROOT, text=True
    )
    pool = [p for p in paths.splitlines() if p.endswith(".rs") and ("/src/" in p or "/tests/" in p)]
    paths = sorted(pool, key=lambda p: hashlib.sha256(p.encode()).digest())[:300]
    print(
        "Pool, sample, first-level directories",
        len(pool),
        len(paths),
        len({p.split("/")[0] for p in paths}),
    )
    batch = "".join(f"{REV}:{p}\n" for p in paths)
    data = subprocess.check_output(["git", "cat-file", "--batch"], input=batch.encode(), cwd=ROOT)
    for i, path in enumerate(paths):
        header, _, data = data.partition(b"\n")
        size = int(header.split()[-1])
        yield str(i), path, data[:size]
        data = data[size + 1 :]


def fmt(folder, names):
    start = time.perf_counter()
    subprocess.run(
        [
            "rustfmt",
            "--edition",
            "2024",
            "--config",
            "skip_children=true",
            *[f"{n}.rs" for n in names],
        ],
        cwd=folder,
        check=True,
    )
    return time.perf_counter() - start


def run(tmp):
    build(tmp)
    (tmp / "rustfmt.toml").write_text("tab_spaces = 4\n")
    a, b = tmp / "a", tmp / "b"
    a.mkdir()
    b.mkdir()
    paths = {}
    for name, path, source in corpus():
        paths[name] = path
        for folder in (a, b):
            (folder / f"{name}.rs").write_bytes(source)
    print("First rustfmt seconds", fmt(b, paths))
    changed = [n for n in paths if (a / f"{n}.rs").read_bytes() != (b / f"{n}.rs").read_bytes()]
    print("Rewritten", len(changed))
    for name, pair in CONTROLS.items():
        for folder, code in zip((a, b), pair):
            (folder / f"{name}.rs").write_text(code + "\n")
    names = [*paths, *CONTROLS]
    output = subprocess.check_output([tmp / ("probe" + EXE), *names], text=True, cwd=tmp)
    print("Canonicalization seconds", fmt(a, names) + fmt(b, names))
    results = collections.Counter()
    edits = collections.Counter()
    for line in output.splitlines():
        n, token, syntax = line.split()
        canonical = (
            "same" if (a / f"{n}.rs").read_bytes() == (b / f"{n}.rs").read_bytes() else "diff"
        )
        if n in changed:
            results[token, syntax, canonical] += 1
            if token == "diff":
                left, right = [
                    (folder / f"{n}.tokens").read_text().splitlines() for folder in (a, b)
                ]
                if sorted(left) == sorted(right):
                    edits["permutation"] += 1
                elif [v for v in left if v != '","'] == [v for v in right if v != '","']:
                    edits["commas only"] += 1
                elif sorted(v for v in left if v != '","') == sorted(
                    v for v in right if v != '","'
                ):
                    edits["permutation + commas"] += 1
                else:
                    edits["other"] += 1
            if syntax == "error":
                print("Unparsed", paths[n])
        if n in CONTROLS:
            print(n, token, syntax, canonical)
    print("Changed file counts by token, syntax, canonical", results)
    print("Lexical differences", edits)
    for n in ("line", "column", "source", "shadow"):
        values = []
        for code in CONTROLS[n]:
            (tmp / "main.rs").write_text(code + "\n")
            subprocess.run(["rustc", "--edition=2024", "main.rs"], cwd=tmp, check=True)
            values.append(
                subprocess.check_output([tmp / ("main" + EXE)], text=True, cwd=tmp).strip()
            )
        print(n, values)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as scratch:
        run(Path(scratch))
