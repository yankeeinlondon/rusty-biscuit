//! The files a lifecycle stack writes, found without running it.
//!
//! A dry run never runs an event, yet a real run's `initialize` can create a
//! file that a later read needs (`ensure_file: generated/notes.md` before a
//! `::file generated/notes.md`), append to one that exists, or rewrite its
//! frontmatter. [`created_files`] lists the files a parsed stack's
//! file-writing side effects name (every verb whose
//! [`EffectDescriptor::file_change`](crate::effects::EffectDescriptor::file_change)
//! is set), literal
//! or templated, and [`CreatedFile::target`] resolves each literal one exactly
//! as the effect resolves it when it runs ([`CreatedFile::target_as`] does
//! the same for a template a host resolved, [`CreatedFile::pattern`] bounds
//! one it could not), so a host can declare them to its dry run
//! ([`PassiveSession::declare_initializer_write`](crate::markdown::compose::passive::PassiveSession::declare_initializer_write))
//! and leave a read whose verdict the write changes unchecked.

use std::path::{Path, PathBuf};

use biscuit_file::{FileReference, FileResolutionContext};

use super::actions::{LifecycleActionKind, LifecycleNode, LifecyclePath};
use super::executor::is_template_operand;
use crate::markdown::compose::expression::{Expr, ExpressionFinder, ObjectEntry};
use crate::markdown::compose::passive::{InitializerChange, WritePattern};

/// What the side effect `verb` does to the file its first operand names, as
/// the effect catalog classifies it; `None` for a verb that writes no file
/// or is not an effect.
#[must_use]
pub fn file_change(verb: &str) -> Option<InitializerChange> {
    crate::effects::EFFECT_DESCRIPTORS
        .iter()
        .find(|descriptor| descriptor.signature.split('(').next() == Some(verb))
        .and_then(|descriptor| descriptor.file_change)
}

/// A file a lifecycle stack writes, as authored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedFile {
    /// The side effect (`ensure_file`, `append_line`, `set_frontmatter`, …).
    pub verb: String,
    /// What the effect does to its file.
    change: InitializerChange,
    /// The file operand as written (`generated/notes.md`, `{{ target }}`).
    /// A computed call operand is written as the equivalent whole-value
    /// span (`ensure_file(target)` → `{{ target }}`), a call literal as its
    /// text (`ensure_file('./generated.md')` → `./generated.md`).
    pub reference: String,
    /// Whether the operand is a template or a computed call operand,
    /// resolved only when the event runs: [`Self::target`] is `None` for
    /// one.
    pub template: bool,
    /// The frontmatter keys the write changes in its file: the key a
    /// single-key frontmatter verb names as literal text
    /// (`set_frontmatter: [doc.md, ready, true]` → `[ready]`), or the
    /// fields of a `merge_frontmatter` object literal
    /// (`merge_frontmatter: [doc.md, "{{ {ready: true} }}"]`); empty for an
    /// effect that writes no frontmatter. `None` when they are known only
    /// when the event runs: a templated key, or a merged object that is not
    /// a literal of plain fields.
    pub properties: Option<Vec<String>>,
    /// Whether the action sits under a `when:` branch, so the run may skip it.
    pub conditional: bool,
    /// The action's authored path (`initialize[0].ensure_file`).
    pub path: LifecyclePath,
}

impl CreatedFile {
    /// The file the effect creates when the document at `source_path` runs
    /// it in `context` under an engine whose mutation root is
    /// `mutation_root`: the file the reference resolves to, else its first
    /// candidate, as the effect selects its target. `None` where the effect
    /// creates nothing: a reference with no local target (a URL, an
    /// unmatched recursive search, a reference that does not parse or
    /// resolve) or a target the effect refuses as outside `mutation_root`.
    /// A template operand names no file before it runs, so it is `None`
    /// here; see [`Self::target_as`].
    #[must_use]
    pub fn target(&self, source_path: &Path, context: &FileResolutionContext, mutation_root: &Path) -> Option<PathBuf> {
        if self.template {
            return None;
        }
        self.target_as(&self.reference, source_path, context, mutation_root)
    }

    /// [`Self::target`] for the operand's text `resolved`: a template's
    /// value, as the event would interpolate it.
    #[must_use]
    pub fn target_as(&self, resolved: &str, source_path: &Path, context: &FileResolutionContext, mutation_root: &Path) -> Option<PathBuf> {
        if resolved.trim().is_empty() {
            return None;
        }
        let reference = FileReference::new(resolved).ok()?;
        if reference.class().kind == biscuit_file::FileReferenceKind::Url {
            return None;
        }
        let target = super::executor::select_mutation_target(&reference, &context.for_source(source_path)).ok()?;
        crate::effects::fs_write::ensure_within(mutation_root, &target).ok()
    }

    /// What the effect does to its file.
    #[must_use]
    pub fn change(&self) -> InitializerChange {
        self.change
    }

    /// The locations a template operand may name, for a host that cannot
    /// resolve it before the event runs: the operand's literal text, placed
    /// as the effect would place it, with anything where a `{{ … }}` span
    /// stands. An operand that starts with a span may name any location
    /// below `mutation_root`, the only place the effect writes. `None` for
    /// a literal operand, and where the literal text already places the
    /// file outside `mutation_root`.
    #[must_use]
    pub fn pattern(&self, source_path: &Path, context: &FileResolutionContext, mutation_root: &Path) -> Option<WritePattern> {
        if !self.template {
            return None;
        }
        // Each span is replaced by a name no author writes, the result is
        // placed as the effect places a file, and the names are cut out
        // again: the pieces between them are the fixed text of every
        // location the operand can name.
        const HOLE: &str = "dm-initializer-hole-7c1f";
        let spans = ExpressionFinder::find_all_plain(&self.reference);
        let starts_with_span = spans.first().is_some_and(|span| self.reference[..span.start].trim().is_empty());
        let mut filled = String::new();
        let mut at = 0;
        for span in &spans {
            filled.push_str(&self.reference[at..span.start]);
            filled.push_str(HOLE);
            at = span.end;
        }
        filled.push_str(&self.reference[at..]);
        let placed = self.target_as(&filled, source_path, context, mutation_root)?;
        let placed = placed.to_string_lossy();
        let mut pieces: Vec<String> = placed.split(HOLE).map(str::to_string).collect();
        if starts_with_span || pieces.len() == 1 {
            let mut root = mutation_root.to_string_lossy().to_string();
            if !root.ends_with(std::path::MAIN_SEPARATOR) {
                root.push(std::path::MAIN_SEPARATOR);
            }
            pieces[0] = root;
            if pieces.len() == 1 {
                pieces.push(String::new());
            }
        }
        WritePattern::new(pieces)
    }
}

/// Every file-writing side effect in `nodes` ([`file_change`]), in authored
/// order, through both branches of every conditional. A mapping operand
/// holding a `{{ … }}` span, a whole-value expression, and a computed call
/// operand (`ensure_file(target)`) are each listed as a
/// [`CreatedFile::template`]; a call's string literal
/// (`ensure_file('./generated.md')`) is data, so it is listed as a literal
/// like the plain mapping text it equals.
///
/// The walk is structural: no guard is evaluated, so an action under a
/// `when:` is listed, marked [`CreatedFile::conditional`].
#[must_use]
pub fn created_files(nodes: &[LifecycleNode]) -> Vec<CreatedFile> {
    let mut found = Vec::new();
    collect(nodes, false, &mut found);
    found
}

/// Whether `nodes` hold an action whose writes [`created_files`] cannot
/// list: a shell command (a `shell` action, or a `set` holding a
/// whole-value `$( … )`, [`runs_a_shell`](super::runs_a_shell)), an `edit`
/// (the user changes any file), or a `prep` or `proxy` (the target runs
/// its own events). A host that summarizes what a stack writes before a
/// later read must treat such a stack as writing anything. Structural, like
/// [`created_files`]: an action under a `when:` counts.
#[must_use]
pub fn writes_unknown_files(nodes: &[LifecycleNode]) -> bool {
    let mut found = false;
    super::actions::for_each_action(nodes, &mut |action| {
        found |= super::runs_a_shell(action)
            || matches!(
                &action.kind,
                LifecycleActionKind::Edit(_)
                    | LifecycleActionKind::LifecycleControl(
                        super::actions::LifecycleControlAction::Prep { .. } | super::actions::LifecycleControlAction::Proxy { .. }
                    )
            );
    });
    found
}

/// The keys a frontmatter verb whose key (or, for `merge_frontmatter`,
/// object) operand is `operand` writes, when the operand names them without
/// running ([`CreatedFile::properties`]). A `call` operand's string literal
/// is never a template.
fn written_properties(verb: &str, operand: Option<&Expr>, call: bool) -> Option<Vec<String>> {
    match operand? {
        Expr::ObjectLiteral(entries) if verb == "merge_frontmatter" => entries
            .iter()
            .map(|entry| match entry {
                ObjectEntry::Field { key, .. } => Some(key.clone()),
                ObjectEntry::Spread { .. } => None,
            })
            .collect(),
        key @ Expr::StringLiteral(text) if verb != "merge_frontmatter" && (call || !is_template_operand(key)) => {
            Some(vec![text.clone()])
        }
        _ => None,
    }
}

fn collect(nodes: &[LifecycleNode], conditional: bool, found: &mut Vec<CreatedFile>) {
    for node in nodes {
        match node {
            LifecycleNode::Action(action) => {
                let (verb, args) = match &action.kind {
                    LifecycleActionKind::SideEffect(effect) => (effect.verb.as_str(), &effect.args),
                    LifecycleActionKind::ExpressionFunction(function) => (function.function.as_str(), &function.args),
                    _ => continue,
                };
                let Some(change) = file_change(verb) else { continue };
                let call = action.call.is_some();
                let (reference, template) = match args.first() {
                    Some(Expr::StringLiteral(reference)) => (reference.clone(), !call && is_template_operand(&args[0])),
                    // A whole-value `{{ … }}` operand reaches the stack
                    // parsed, as every computed call operand does; its text
                    // is that one span again.
                    Some(expr) => (format!("{{{{ {expr} }}}}"), true),
                    None => continue,
                };
                if reference.trim().is_empty() {
                    continue;
                }
                let properties = if change != InitializerChange::ChangesExisting {
                    Some(Vec::new())
                } else {
                    written_properties(verb, args.get(1), call)
                };
                found.push(CreatedFile {
                    verb: verb.to_string(),
                    change,
                    properties,
                    reference,
                    template,
                    conditional,
                    path: action.path.clone(),
                });
            }
            LifecycleNode::Conditional(branch) => {
                collect(&branch.then, true, found);
                collect(&branch.otherwise, true, found);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lifecycle::actions::{LifecycleAction, LifecycleCall, SideEffectAction};

    fn effect(verb: &str, args: &[&str], call: bool) -> LifecycleNode {
        LifecycleNode::Action(LifecycleAction {
            kind: LifecycleActionKind::SideEffect(SideEffectAction {
                verb: verb.to_string(),
                args: args.iter().map(|text| Expr::StringLiteral((*text).to_string())).collect(),
            }),
            no_error: false,
            path: LifecyclePath::root("initialize"),
            call: call.then(|| {
                Box::new(LifecycleCall { verb: verb.to_string(), authored: String::new(), span: 0..0, name_span: 0..0, close: 0, operands: Vec::new() })
            }),
        })
    }

    /// The parser refuses a `{{` span inside a call literal, so this pins
    /// the contract below it: a call's string literal is data, whatever its
    /// text, while the same mapping text is a template.
    #[test]
    fn lifecycle_call_form_a_call_literal_is_never_a_template() {
        let mapping = created_files(&[effect("set_frontmatter", &["{{ name }}.md", "{{ key }}", "v"], false)]);
        let call = created_files(&[effect("set_frontmatter", &["{{ name }}.md", "{{ key }}", "v"], true)]);

        assert!(mapping[0].template);
        assert_eq!(mapping[0].properties, None);
        assert!(!call[0].template);
        assert_eq!(call[0].reference, "{{ name }}.md");
        assert_eq!(call[0].properties, Some(vec!["{{ key }}".to_string()]));
    }
}
