//! The trial's control fixtures: small packages whose declarations, links,
//! public spellings and coverage are written down before any timing, so the
//! measured index and file-only upkeep are judged against fixed answers.
//!
//! Each Rust variant is the control with exactly one edit. Fixtures are
//! generated into a caller-supplied directory and never into the checkout.

use std::io;
use std::path::Path;

use serde::Serialize;


/// One generated file: a package-relative path and its bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FixtureFile {
    pub path: &'static str,
    pub text: String,
}

/// A package written as one directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fixture {
    pub name: &'static str,
    pub files: Vec<FixtureFile>,
}

impl Fixture {
    /// Writes every file under `dir`, creating parents.
    ///
    /// ## Errors
    ///
    /// Any directory creation or write failure.
    pub fn write(&self, dir: &Path) -> io::Result<()> {
        for file in &self.files {
            let path = dir.join(file.path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(path, &file.text)?;
        }
        Ok(())
    }

    /// The text of `path`.
    ///
    /// ## Panics
    ///
    /// When the fixture holds no such file: a fixture definition error.
    pub fn text(&self, path: &str) -> &str {
        &self.files.iter().find(|file| file.path == path).unwrap_or_else(|| panic!("{} has no {path}", self.name)).text
    }

    fn edit(mut self, name: &'static str, path: &str, from: &str, to: &str) -> Self {
        let file = self.files.iter_mut().find(|file| file.path == path).unwrap_or_else(|| panic!("no {path}"));
        assert_eq!(file.text.matches(from).count(), 1, "{path}: `{from}` must occur once");
        file.text = file.text.replacen(from, to, 1);
        self.name = name;
        self
    }
}

fn file(path: &'static str, text: &str) -> FixtureFile {
    FixtureFile { path, text: text.to_string() }
}

const RUST_MANIFEST: &str = "[package]\nname = \"trial-fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

/// Two private modules each declare `parse`; the first is re-exported under
/// an alias (`parse_text`) and again through a private forwarding module
/// (`reparse`). `caller` calls it directly and through the alias; `shapes`
/// holds a documented enum, an undocumented struct and a trait impl; the
/// public `generated` module declares its function through an item macro.
pub fn rust_control() -> Fixture {
    Fixture {
        name: "rust-control",
        files: vec![
            file("Cargo.toml", RUST_MANIFEST),
            file(
                "src/lib.rs",
                "mod alpha;\nmod beta;\nmod forward;\npub mod caller;\npub mod generated;\npub mod shapes;\n\npub use alpha::parse as parse_text;\npub use forward::reparse;\n",
            ),
            file("src/alpha.rs", "/// Counts the input, plus one.\npub fn parse(input: &str) -> usize {\n    input.len() + 1\n}\n"),
            file("src/beta.rs", "pub fn parse(input: &str) -> usize {\n    input.len() + 2\n}\n"),
            file("src/forward.rs", "pub use crate::alpha::parse as reparse;\n"),
            file(
                "src/caller.rs",
                "use crate::alpha::parse;\n\npub fn run(input: &str) -> usize {\n    let total = parse(input);\n    total + 1\n}\n\npub fn run_text(input: &str) -> usize {\n    crate::parse_text(input)\n}\n",
            ),
            file(
                "src/shapes.rs",
                "/// The kinds of shape.\npub enum Kind {\n    Round,\n    Square,\n}\n\npub struct Plain {\n    pub size: usize,\n}\n\npub trait Measure {\n    fn size(&self) -> usize;\n}\n\npub trait Weigh {\n    fn size(&self) -> usize;\n}\n\nimpl Measure for Plain {\n    fn size(&self) -> usize {\n        self.size\n    }\n}\n",
            ),
            file(
                "src/generated.rs",
                "macro_rules! make_parser {\n    ($name:ident) => {\n        pub fn $name(input: &str) -> usize {\n            crate::alpha::parse(input)\n        }\n    };\n}\n\nmake_parser!(parse_generated);\n",
            ),
        ],
    }
}

/// The one-edit Rust variants, each derived from [`rust_control`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RustVariant {
    /// The unedited control.
    Control,
    /// A blank line inserted above `alpha::parse`: its span moves, its ID stays.
    SpanShift,
    /// `run`'s body literal `1` becomes `2`: bindings outside the body stay.
    BodyEdit,
    /// The `parse_text` alias now re-exports `beta::parse`.
    AliasRetarget,
    /// `Plain` implements `Weigh` instead of `Measure`; the method is still `size`.
    TraitChange,
    /// The item macro's input names a different function.
    MacroInput,
    /// The manifest's edition changes; every source byte stays.
    EditionChange,
    /// The unedited control written at a second checkout path.
    SecondWorktree,
}

impl RustVariant {
    pub const ALL: [Self; 8] = [
        Self::Control,
        Self::SpanShift,
        Self::BodyEdit,
        Self::AliasRetarget,
        Self::TraitChange,
        Self::MacroInput,
        Self::EditionChange,
        Self::SecondWorktree,
    ];

    /// The fixture for this variant.
    pub fn fixture(self) -> Fixture {
        let control = rust_control();
        match self {
            Self::Control => control,
            Self::SpanShift => control.edit("rust-span-shift", "src/alpha.rs", "/// Counts", "\n/// Counts"),
            Self::BodyEdit => control.edit("rust-body-edit", "src/caller.rs", "total + 1", "total + 2"),
            Self::AliasRetarget => control.edit("rust-alias-retarget", "src/lib.rs", "use alpha::parse as", "use beta::parse as"),
            Self::TraitChange => control.edit("rust-trait-change", "src/shapes.rs", "impl Measure for", "impl Weigh for"),
            Self::MacroInput => control.edit("rust-macro-input", "src/generated.rs", "make_parser!(parse_generated)", "make_parser!(parse_made)"),
            Self::EditionChange => control.edit("rust-edition-change", "Cargo.toml", "edition = \"2021\"", "edition = \"2024\""),
            Self::SecondWorktree => Fixture { name: "rust-second-worktree", ..control },
        }
    }

    /// What the edit is, in one line.
    pub fn edit(self) -> &'static str {
        match self {
            Self::Control => "none",
            Self::SpanShift => "src/alpha.rs: a blank line inserted above `parse`",
            Self::BodyEdit => "src/caller.rs: `total + 1` becomes `total + 2` in `run`",
            Self::AliasRetarget => "src/lib.rs: `pub use alpha::parse as parse_text` becomes `pub use beta::parse as parse_text`",
            Self::TraitChange => "src/shapes.rs: `impl Measure for Plain` becomes `impl Weigh for Plain`",
            Self::MacroInput => "src/generated.rs: `make_parser!(parse_generated)` becomes `make_parser!(parse_made)`",
            Self::EditionChange => "Cargo.toml: `edition = \"2021\"` becomes `edition = \"2024\"`",
            Self::SecondWorktree => "none: the control's bytes at another checkout root",
        }
    }
}

/// The proven ownerless control, as
/// `resolution_rust_self_types.rs::r6_f1_rust_cross_file_impl_type_hidden_by_inner_glob_leaves_site_ownerless`
/// builds it: an `impl` clause inside a block whose glob import hides the
/// self type's name has no owner, but its trait binding is proven.
pub fn rust_ownerless_control() -> Fixture {
    Fixture {
        name: "rust-ownerless",
        files: vec![
            file("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
            file("src/lib.rs", "pub mod inner; pub mod user;\n"),
            file(
                "src/inner.rs",
                "pub struct Kid { pub x: u16 }\nimpl Kid {\n    pub fn make() -> Self { Self { x: 0 } }\n    pub fn area(&self) -> u16 { 2 }\n}\n/// Marker.\npub trait Shape {}\npub struct Pick;\n",
            ),
            file(
                "src/user.rs",
                "use crate::inner::Shape;\npub struct Local;\npub fn run() {\n    use self::Local as Pick;\n    {\n        use crate::inner::*;\n        impl Shape for Pick {}\n    }\n}\n",
            ),
        ],
    }
}

/// A docstring, an adjacent leading comment, a comment detached by a blank
/// line, a trailing same-line comment, and a body comment directly above
/// the next definition.
pub fn python_control() -> Fixture {
    Fixture {
        name: "python-control",
        files: vec![file(
            "comments.py",
            "def documented():\n    \"\"\"Has a docstring.\"\"\"\n    return 1\n\n\n# Adjacent leading comment.\ndef adjacent():\n    return 2\n\n\n# Detached comment.\n\ndef detached():\n    return 3\n\n\ndef trailing():  # trailing comment\n    return 4\n    # body comment\ndef after_body():\n    return 5\n",
        )],
    }
}

