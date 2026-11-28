//! The Bash rules of the `shell` family resolver: which `source` operands
//! anchor on the script's own directory.
//!
//! `${BASH_SOURCE[0]}` is the path the script was sourced through, so
//! `"${BASH_SOURCE[0]%/*}/lib.sh"` names a file beside the script only when
//! that path has a directory component. The resolver proves that only for a
//! script another in-scope script sources through a literal absolute path
//! ([`AnchorProof::AbsoluteEntry`]).

use super::shell::AnchorProof;

const ANCHOR: &str = "\"${BASH_SOURCE[0]%/*}/";

/// The literal suffix of the exact `"${BASH_SOURCE[0]%/*}/suffix"` operand
/// (quoted, as written), with how the anchor's directory is proven.
pub(crate) fn anchored_suffix(operand: &str) -> Option<(&str, AnchorProof)> {
    let suffix = operand.strip_prefix(ANCHOR)?.strip_suffix('"')?;
    super::shell::literal_suffix(suffix, true).then_some((suffix, AnchorProof::AbsoluteEntry))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_quoted_exact_form_anchors() {
        assert_eq!(anchored_suffix("\"${BASH_SOURCE[0]%/*}/lib/a.sh\""), Some(("lib/a.sh", AnchorProof::AbsoluteEntry)));
        assert_eq!(anchored_suffix("${BASH_SOURCE[0]%/*}/a.sh"), None);
        assert_eq!(anchored_suffix("\"${BASH_SOURCE%/*}/a.sh\""), None);
        assert_eq!(anchored_suffix("\"${BASH_SOURCE[0]%/*}/$x.sh\""), None);
        assert_eq!(anchored_suffix("\"$(dirname \"$0\")/a.sh\""), None);
    }
}
