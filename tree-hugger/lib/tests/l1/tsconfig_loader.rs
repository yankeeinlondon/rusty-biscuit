//! The `tsconfig.json` / `jsconfig.json` loader's input matrix, in process:
//! each document is captured as package configuration and the TypeScript
//! resolver's configuration limits are read from `package_references`.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::path::PathBuf;

use tree_hugger::change::CachePolicy;
use tree_hugger::package::references::{
    ConfigFile, PackageConfig, PackageInventory, PackageScope, ReferenceSeed, ScopeKind,
};
use tree_hugger::{PackageReferenceRequest, ProgrammingLanguage, SymbolKindV2, SymbolScope, package_references};

fn root() -> PathBuf {
    std::env::temp_dir().join("tsconfig-loader-scope")
}

/// The limits the resolver reports for `file` holding `bytes`, as
/// `file pointer line:column reason`; empty for a valid document.
fn limits_of(file: &str, bytes: &[u8]) -> Vec<String> {
    let root = root();
    let mut files = BTreeMap::new();
    files.insert(file.to_string(), ConfigFile { path: root.join(file), bytes: bytes.to_vec() });
    let inventory = PackageInventory {
        scope: PackageScope { kind: ScopeKind::Directory, root: root.clone(), name: None, manifest: None },
        files: Vec::new(),
        inaccessible: Vec::new(),
        config: PackageConfig { files, ..PackageConfig::default() },
    };
    let seeds = [ReferenceSeed {
        file: root.join("src/math.ts"),
        language: ProgrammingLanguage::TypeScript,
        id: None,
        name: "add".into(),
        qualified_name: "add".into(),
        kind: SymbolKindV2::Function,
        scope: SymbolScope::Item,
        container_name: None,
    }];
    let report = package_references(PackageReferenceRequest {
        inventory: &inventory,
        seeds: &seeds,
        cache: CachePolicy::Disabled,
        include_name_only: true,
        depth: NonZeroUsize::MIN,
        base: None,
    })
    .unwrap();
    report
        .config_limits
        .iter()
        .map(|limit| {
            let at = limit.location.map(|at| format!("{}:{}", at.line, at.column)).unwrap_or_else(|| "-".into());
            format!("{} {} {at} {}", limit.path.file_name().unwrap().to_string_lossy(), limit.pointer, limit.reason)
        })
        .collect()
}

/// Asserts each `(document, expected limit)`; `""` expects none.
fn check(cases: &[(&str, &str)]) {
    for (document, expected) in cases {
        let found = limits_of("tsconfig.json", document.as_bytes());
        let expected: Vec<String> = if expected.is_empty() { Vec::new() } else { vec![format!("tsconfig.json {expected}")] };
        assert_eq!(found, expected, "for {document:?}");
    }
}

#[test]
fn tsconfig_document_shapes() {
    check(&[
        ("{ \"compilerOptions\": { \"baseUrl\": \".\", \"paths\": { \"@a/*\": [\"src/*\"] } } }", ""),
        ("{}", ""),
        ("// project\n{\n  /* options */\n  \"compilerOptions\": { \"paths\": { \"@a\": [\"src/a\",], }, },\n}\n", ""),
        ("{ \"compilerOptions\": {}, \"compilerOptions\": {} }", " 1:26 repeats the key `compilerOptions`"),
        (
            "{ \"compilerOptions\": { \"paths\": { \"a\": [\"x\"], \"a\": [\"y\"] } } }",
            "/compilerOptions/paths 1:47 repeats the key `a`",
        ),
        ("{} {}", " 1:4 is not valid JSONC: Text cannot contain more than one JSON value"),
        ("{ 'compilerOptions': {} }", " 1:3 is not valid JSONC: Single-quoted strings are not allowed"),
        ("[]", " 1:1 must be an object"),
        ("null", " 1:1 must be an object"),
        ("", " 1:1 is empty"),
    ]);
    assert_eq!(limits_of("tsconfig.json", b"{\xff}").len(), 1, "non-UTF-8 is refused");
}

#[test]
fn tsconfig_compiler_options_and_base_url() {
    check(&[
        ("{ \"compilerOptions\": null }", "/compilerOptions 1:22 must be an object"),
        ("{ \"compilerOptions\": [] }", "/compilerOptions 1:22 must be an object"),
        ("{ \"compilerOptions\": {} }", ""),
        ("{ \"compilerOptions\": { \"baseUrl\": \"src\" } }", ""),
        ("{ \"compilerOptions\": { \"baseUrl\": null } }", "/compilerOptions/baseUrl 1:35 must be a nonempty string"),
        ("{ \"compilerOptions\": { \"baseUrl\": 1 } }", "/compilerOptions/baseUrl 1:35 must be a nonempty string"),
        ("{ \"compilerOptions\": { \"baseUrl\": \"\" } }", "/compilerOptions/baseUrl 1:35 must be a nonempty string"),
        ("{ \"compilerOptions\": { \"baseUrl\": \"/abs\" } }", "/compilerOptions/baseUrl 1:35 must be a relative path"),
        ("{ \"compilerOptions\": { \"baseUrl\": \"../..\" } }", "/compilerOptions/baseUrl 1:35 must stay inside the package"),
    ]);
}

#[test]
fn tsconfig_paths() {
    check(&[
        ("{ \"compilerOptions\": { \"paths\": {} } }", ""),
        ("{ \"compilerOptions\": { \"paths\": null } }", "/compilerOptions/paths 1:33 must be an object"),
        ("{ \"compilerOptions\": { \"paths\": [] } }", "/compilerOptions/paths 1:33 must be an object"),
        (
            "{ \"compilerOptions\": { \"paths\": { \"a\": [\"x\"], \"b\": \"y\" } } }",
            "/compilerOptions/paths/b 1:52 must be an array of target paths",
        ),
        ("{ \"compilerOptions\": { \"paths\": { \"a\": 1, \"b\": 2 } } }", "/compilerOptions/paths/a 1:40 must be an array of target paths"),
        ("{ \"compilerOptions\": { \"paths\": { \"a\": [] } } }", "/compilerOptions/paths/a 1:40 must list at least one target path"),
        ("{ \"compilerOptions\": { \"paths\": { \"a\": [\"x\", 1] } } }", "/compilerOptions/paths/a/1 1:46 must be a nonempty string"),
        ("{ \"compilerOptions\": { \"paths\": { \"a\": [1, null] } } }", "/compilerOptions/paths/a/0 1:41 must be a nonempty string"),
        ("{ \"compilerOptions\": { \"paths\": { \"a\": [\"\"] } } }", "/compilerOptions/paths/a/0 1:41 must be a nonempty string"),
        (
            "{ \"compilerOptions\": { \"paths\": { \"a/*/*\": [\"x\"] } } }",
            "/compilerOptions/paths/a~1*~1* 1:35 must be a nonempty pattern with at most one `*`",
        ),
        ("{ \"compilerOptions\": { \"paths\": { \"a/*\": [\"x/*/*\"] } } }", "/compilerOptions/paths/a~1*/0 1:43 must contain at most one `*`"),
    ]);
}

#[test]
fn tsconfig_extends_and_references() {
    check(&[
        ("{ \"extends\": \"./base.json\" }", "/extends 1:14 extends another configuration, which is not supported"),
        ("{ \"extends\": [\"./a.json\", \"./b.json\"] }", "/extends 1:14 extends another configuration, which is not supported"),
        ("{ \"extends\": [] }", ""),
        ("{ \"extends\": null }", "/extends 1:14 must be a string or an array of strings"),
        ("{ \"extends\": 1 }", "/extends 1:14 must be a string or an array of strings"),
        ("{ \"extends\": \"\" }", "/extends 1:14 must be a nonempty string"),
        ("{ \"extends\": [\"./a.json\", 1] }", "/extends/1 1:27 must be a nonempty string"),
        ("{ \"extends\": [1, 2] }", "/extends/0 1:15 must be a nonempty string"),
        ("{ \"references\": [] }", ""),
        ("{ \"references\": [{ \"path\": \"./lib\" }] }", "/references 1:17 project references are not supported"),
        ("{ \"references\": null }", "/references 1:17 must be an array of project references"),
        ("{ \"references\": {} }", "/references 1:17 must be an array of project references"),
        ("{ \"references\": [{ \"path\": \"./a\" }, 1] }", "/references/1 1:37 must be an object with a path"),
        ("{ \"references\": [1, 2] }", "/references/0 1:18 must be an object with a path"),
        ("{ \"references\": [{}] }", "/references/0 1:18 needs a path"),
        ("{ \"references\": [{ \"path\": \"\" }] }", "/references/0/path 1:28 must be a nonempty string"),
        // A shape error outranks the unsupported field.
        ("{ \"extends\": \"./base.json\", \"compilerOptions\": [] }", "/compilerOptions 1:48 must be an object"),
    ]);
}

#[test]
fn tsconfig_jsconfig_is_loaded_the_same_way() {
    assert_eq!(limits_of("jsconfig.json", b"{ \"compilerOptions\": { \"paths\": [] } }"), [
        "jsconfig.json /compilerOptions/paths 1:33 must be an object"
    ]);
    assert_eq!(limits_of("jsconfig.json", b"{}"), Vec::<String>::new());
}
