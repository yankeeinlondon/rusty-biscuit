//! Grammar tiers: each grammar is its own `lang-<name>` feature, `core` and
//! `extended` are lists of them, recognition never depends on a grammar, and
//! an omitted grammar is a typed error at the grammar boundary.
//! User contract: `tree-hugger/docs/grammar-tiers.md`.

use std::path::Path;

use serde_json::Value;
use tempfile::TempDir;
use tree_hugger::{GrammarUnavailable, ProgrammingLanguage, SourceFile, TreeHuggerError};

const CORE: [ProgrammingLanguage; 7] = [
    ProgrammingLanguage::Rust,
    ProgrammingLanguage::Python,
    ProgrammingLanguage::Bash,
    ProgrammingLanguage::JavaScript,
    ProgrammingLanguage::TypeScript,
    ProgrammingLanguage::Lua,
    ProgrammingLanguage::Go,
];

const EXTENDED_ONLY: [ProgrammingLanguage; 9] = [
    ProgrammingLanguage::Zsh,
    ProgrammingLanguage::Php,
    ProgrammingLanguage::C,
    ProgrammingLanguage::Cpp,
    ProgrammingLanguage::CSharp,
    ProgrammingLanguage::Java,
    ProgrammingLanguage::Scala,
    ProgrammingLanguage::Swift,
    ProgrammingLanguage::Perl,
];

/// Whether this test build enabled `language`'s feature, as Cargo passed it.
fn feature_enabled(language: ProgrammingLanguage) -> bool {
    match language {
        ProgrammingLanguage::Rust => cfg!(feature = "lang-rust"),
        ProgrammingLanguage::JavaScript => cfg!(feature = "lang-javascript"),
        ProgrammingLanguage::TypeScript => cfg!(feature = "lang-typescript"),
        ProgrammingLanguage::Go => cfg!(feature = "lang-go"),
        ProgrammingLanguage::Python => cfg!(feature = "lang-python"),
        ProgrammingLanguage::Java => cfg!(feature = "lang-java"),
        ProgrammingLanguage::Php => cfg!(feature = "lang-php"),
        ProgrammingLanguage::Perl => cfg!(feature = "lang-perl"),
        ProgrammingLanguage::Bash => cfg!(feature = "lang-bash"),
        ProgrammingLanguage::Zsh => cfg!(feature = "lang-zsh"),
        ProgrammingLanguage::C => cfg!(feature = "lang-c"),
        ProgrammingLanguage::Cpp => cfg!(feature = "lang-cpp"),
        ProgrammingLanguage::CSharp => cfg!(feature = "lang-csharp"),
        ProgrammingLanguage::Swift => cfg!(feature = "lang-swift"),
        ProgrammingLanguage::Scala => cfg!(feature = "lang-scala"),
        ProgrammingLanguage::Lua => cfg!(feature = "lang-lua"),
    }
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("expected an array, got {value}"))
        .iter()
        .map(|item| item.as_str().expect("string element").to_owned())
        .collect()
}

#[test]
fn tier_features_list_the_ruled_languages() {
    let manifest = biscuit_file::Toml::from_str(include_str!("../../Cargo.toml")).expect("manifest parses");
    let manifest: Value = serde_json::from_str(&manifest.as_json().expect("as JSON")).expect("JSON");
    let features = &manifest["features"];

    assert_eq!(strings(&features["default"]), ["extended"]);
    let core: Vec<String> = CORE.iter().map(|language| language.cargo_feature().to_owned()).collect();
    assert_eq!(strings(&features["core"]), core);
    let extended: Vec<String> = std::iter::once("core".to_owned())
        .chain(EXTENDED_ONLY.iter().map(|language| language.cargo_feature().to_owned()))
        .collect();
    assert_eq!(strings(&features["extended"]), extended);

    // Every language has exactly one feature, and it enables only its own
    // optional grammar crate.
    assert_eq!(CORE.len() + EXTENDED_ONLY.len(), ProgrammingLanguage::all().len());
    for language in ProgrammingLanguage::all() {
        let feature = language.cargo_feature();
        assert_eq!(feature, format!("lang-{}", feature.trim_start_matches("lang-")));
        let enables = strings(&features[feature]);
        assert_eq!(enables.len(), 1, "{feature} enables {enables:?}");
        let crate_name = enables[0].strip_prefix("dep:").unwrap_or_else(|| panic!("{feature}: {enables:?}"));
        assert!(crate_name.starts_with("tree-sitter-"), "{feature} enables {crate_name}");
        assert_eq!(
            manifest["dependencies"][crate_name]["optional"],
            Value::Bool(true),
            "{crate_name} must be optional"
        );
    }
}

#[test]
fn rule_spells_the_multiword_features() {
    assert_eq!(ProgrammingLanguage::JavaScript.cargo_feature(), "lang-javascript");
    assert_eq!(ProgrammingLanguage::TypeScript.cargo_feature(), "lang-typescript");
    assert_eq!(ProgrammingLanguage::Cpp.cargo_feature(), "lang-cpp");
    assert_eq!(ProgrammingLanguage::CSharp.cargo_feature(), "lang-csharp");
}

#[test]
fn availability_follows_the_build_features() {
    for language in ProgrammingLanguage::all() {
        assert_eq!(language.grammar_available(), feature_enabled(language), "{language}");
    }
    // The library default is `extended`, which this test build uses.
    assert!(ProgrammingLanguage::all().iter().all(ProgrammingLanguage::grammar_available));
}

/// Every extension is recognized whatever the build carries, and the
/// grammar-dependent lookups agree with availability.
#[test]
fn recognition_is_independent_of_the_grammar() {
    for language in ProgrammingLanguage::all() {
        for extension in language.extensions() {
            let path = Path::new("src").join(format!("file.{extension}"));
            assert_eq!(ProgrammingLanguage::from_path(&path), Some(language), "{}", path.display());
            assert_eq!(ProgrammingLanguage::detect(&path).is_some(), language.grammar_available());
            assert_eq!(
                ProgrammingLanguage::tree_sitter_language_for_extension(extension).is_some(),
                language.grammar_available()
            );
        }
    }
}

#[test]
fn tsx_keeps_its_own_grammar_identity() {
    let (_, id) = ProgrammingLanguage::TypeScript.grammar_for_path(Path::new("view.tsx")).expect("TypeScript grammar");
    assert_eq!(id, "tsx");
    let (_, id) = ProgrammingLanguage::TypeScript.grammar_for_path(Path::new("view.ts")).expect("TypeScript grammar");
    assert_eq!(id, "typescript");
}

/// A file parses exactly when its grammar is compiled in; otherwise the
/// typed error names the file, the language and the feature.
#[test]
fn parsing_reports_an_omitted_grammar() {
    let dir = TempDir::new().expect("temp dir");
    for language in ProgrammingLanguage::all() {
        let path = dir.path().join(format!("empty.{}", language.extensions()[0]));
        std::fs::write(&path, "\n").expect("write source");
        let outcome = SourceFile::read(&path).expect("read source").parse();
        match outcome {
            Ok(_) => assert!(language.grammar_available(), "{language} parsed without its grammar"),
            Err(TreeHuggerError::GrammarUnavailable { path: failed, source }) => {
                assert!(!language.grammar_available(), "{language}");
                assert_eq!(failed, path);
                assert_eq!(source, GrammarUnavailable { language });
            }
            Err(other) => panic!("{language}: {other}"),
        }
    }
}

#[test]
fn grammar_unavailable_names_the_language_and_feature() {
    let error = GrammarUnavailable { language: ProgrammingLanguage::CSharp };
    assert_eq!(
        error.to_string(),
        "the C# grammar is not compiled into this build (tree-hugger feature `lang-csharp`)"
    );
    let wrapped = TreeHuggerError::GrammarUnavailable { path: "src/Program.cs".into(), source: error };
    assert_eq!(
        wrapped.to_string(),
        "Cannot parse `src/Program.cs`: the C# grammar is not compiled into this build (tree-hugger feature `lang-csharp`)"
    );
}
