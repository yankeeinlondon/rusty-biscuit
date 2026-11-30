//! The Zsh rules of the `shell` family resolver: the script-anchored
//! `source` operand, and the function loaders the resolver does not model.
//!
//! `${${(%):-%N}:A:h}` is the absolute directory of the script being read
//! (`%N` is its name, `:A` makes it absolute, `:h` keeps the directory), so
//! a literal suffix after it names one file whatever the working directory.

use super::shell::AnchorProof;

const ANCHOR: &str = "${${(%):-%N}:A:h}/";

/// The literal suffix of `${${(%):-%N}:A:h}/suffix`, written bare or inside
/// double quotes.
pub(crate) fn anchored_suffix(operand: &str) -> Option<(&str, AnchorProof)> {
    let (inner, quoted) = match operand.strip_prefix('"') {
        Some(rest) => (rest.strip_suffix('"')?, true),
        None => (operand, false),
    };
    let suffix = inner.strip_prefix(ANCHOR)?;
    super::shell::literal_suffix(suffix, quoted).then_some((suffix, AnchorProof::Absolute))
}

/// Whether a command loads functions by a route the resolver does not
/// follow: `autoload` reads them from `fpath` on first use.
pub(crate) fn is_function_loader(command: &str) -> bool {
    command == "autoload"
}

/// Whether a parameter is the function search path `autoload` reads.
pub(crate) fn is_function_path(variable: &str) -> bool {
    matches!(variable, "fpath" | "FPATH")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_directory_anchor_takes_a_literal_suffix() {
        assert_eq!(anchored_suffix("\"${${(%):-%N}:A:h}/lib.zsh\""), Some(("lib.zsh", AnchorProof::Absolute)));
        assert_eq!(anchored_suffix("${${(%):-%N}:A:h}/lib/a.zsh"), Some(("lib/a.zsh", AnchorProof::Absolute)));
        assert_eq!(anchored_suffix("${${(%):-%N}:h}/a.zsh"), None);
        assert_eq!(anchored_suffix("${0:A:h}/a.zsh"), None);
        assert_eq!(anchored_suffix("${${(%):-%N}:A:h}/*.zsh"), None);
    }
}
