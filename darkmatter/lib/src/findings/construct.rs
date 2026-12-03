//! The construct an author wrote, typed: what a finding's remedy is keyed on.
//!
//! A remedy names the edit the author can make, so it is chosen from the
//! construct that wrote the failing reference or text, never from the error
//! variant alone: a missing target of `prologue:` is fixed in `prologue:`, of
//! `::file` in that directive, of a host's `prompt:` in that field. Every
//! producer records the construct where it meets it and every projection
//! (plain block, JSON record, tolerated warning) reads the same value.

use crate::markdown::reference::ReferenceSyntax;

use super::SectionKey;

/// What the author wrote that a finding is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuthoredConstruct {
    /// A Darkmatter reference form: a body directive (`::file`, `::code`,
    /// `::url`), a section key (`prologue:`, `epilogue:`), or a link.
    Reference(ReferenceSyntax),
    /// The document's body text itself.
    Body,
    /// A host's own field, such as Claudine's `prompt:` of a task.
    Host(HostConstruct),
}

/// A host field a finding is about, named by its host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HostConstruct {
    /// The field as the author writes it, such as `prompt:`.
    pub property: &'static str,
    /// What a person calls its target, such as `prompt file`.
    pub noun: &'static str,
}

impl AuthoredConstruct {
    /// The `prologue:` or `epilogue:` key.
    pub const fn section(key: SectionKey) -> Self {
        match key {
            SectionKey::Prologue => Self::Reference(ReferenceSyntax::FrontmatterPrologue),
            SectionKey::Epilogue => Self::Reference(ReferenceSyntax::FrontmatterEpilogue),
        }
    }

    /// The body directive of `kind`.
    pub const fn directive(kind: crate::markdown::compose::transclusion::DirectiveKind) -> Self {
        use crate::markdown::compose::transclusion::DirectiveKind;
        Self::Reference(match kind {
            DirectiveKind::File => ReferenceSyntax::DirectiveFile,
            DirectiveKind::Code => ReferenceSyntax::DirectiveCode,
            DirectiveKind::Url => ReferenceSyntax::DirectiveUrl,
        })
    }

    /// A host field.
    pub const fn host(property: &'static str, noun: &'static str) -> Self {
        Self::Host(HostConstruct { property, noun })
    }

    /// The construct as a reference report names it: `::file`, `prologue:`,
    /// `hyperlink`, `body`, or the host's property.
    pub fn token(self) -> &'static str {
        match self {
            Self::Reference(syntax) => syntax.construct_phrase().trim_start_matches("in "),
            Self::Body => "body",
            Self::Host(host) => host.property,
        }
    }

    /// The construct as a remedy names it: a directive, key, or host field
    /// as code (`` `::file` ``), any other construct as words (`hyperlink`).
    pub fn edit_token(self) -> String {
        let token = self.token();
        match self {
            Self::Reference(syntax) if !is_written_as_code(syntax) => token.to_string(),
            Self::Body => token.to_string(),
            _ => format!("`{token}`"),
        }
    }

    /// The section key this construct is, if it is one.
    pub fn section_key(self) -> Option<SectionKey> {
        match self {
            Self::Reference(syntax) => syntax.section_key(),
            _ => None,
        }
    }
}

/// Whether a reference form is written as a directive or key the author
/// types (named as code in a remedy) rather than markup named in words.
fn is_written_as_code(syntax: ReferenceSyntax) -> bool {
    matches!(
        syntax,
        ReferenceSyntax::DirectiveFile
            | ReferenceSyntax::DirectiveCode
            | ReferenceSyntax::DirectiveUrl
            | ReferenceSyntax::DirectiveTocLinking
            | ReferenceSyntax::DirectiveFileLinks
            | ReferenceSyntax::FrontmatterPrologue
            | ReferenceSyntax::FrontmatterEpilogue
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_construct_names_its_own_edit_token() {
        assert_eq!(AuthoredConstruct::section(SectionKey::Prologue).edit_token(), "`prologue:`");
        assert_eq!(AuthoredConstruct::directive(crate::markdown::compose::transclusion::DirectiveKind::Code).edit_token(), "`::code`");
        assert_eq!(AuthoredConstruct::Reference(ReferenceSyntax::MarkdownLink).edit_token(), "hyperlink");
        assert_eq!(AuthoredConstruct::host("prompt:", "prompt file").edit_token(), "`prompt:`");
    }
}
