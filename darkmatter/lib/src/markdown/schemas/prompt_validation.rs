//! `md schema validate`'s two views of a document a registered host runs as
//! an agent prompt ([`registered_prompt_mode`](crate::lifecycle::prompt_completion::registered_prompt_mode)).
//!
//! - [`PromptView::Run`] judges the stored frontmatter as a launch would,
//!   with no invocation: a missing `required; eager` input is one a caller
//!   can supply, and a deferred property is judged only by the passive
//!   completion analysis ([`validate_passive_prompt`]).
//! - [`PromptView::Composed`] judges the stored frontmatter as the finished
//!   artifact the provider's completion check reads.
//!
//! Both prepare the effective schema once, as
//! [`DarkmatterSchemas::validate_summarized`] does.

use std::collections::BTreeSet;
use std::ops::Range;

use simplified_schema::{SchemaError, SchemaPhase, ValidationProblem, ValidationProblemCode};

use super::ValidationReport;

use super::{DarkmatterSchemas, PreparationSummary, frontmatter_as_json, positions_for};
use crate::lifecycle::LifecycleConfig;
use crate::lifecycle::prompt_completion::{PromptMode, RequiredPropertyFinding, validate_passive_prompt};
use crate::markdown::Markdown;

/// Which state of an agent prompt [`DarkmatterSchemas::validate_prompt_summarized`]
/// judges.
#[derive(Debug, Clone, Copy)]
pub enum PromptView<'a> {
    /// The document as a launch with no invocation would see it.
    Run {
        /// The top-level keys whose winning value the document itself wrote;
        /// a key a caller supplied (an `md schema validate` assignment) is
        /// not one, so its `null` is never a launch placeholder.
        authored: &'a BTreeSet<String>,
        /// The document's lifecycle as the selected host parses it.
        lifecycle: &'a LifecycleConfig,
        #[allow(missing_docs)]
        mode: PromptMode,
    },
    /// The stored values as the completion check reads a finished artifact:
    /// every `required` property must be present and valid.
    Composed,
}

/// A prompt's verdict in one [`PromptView`].
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct PromptValidation {
    /// The verdict. In the run view it never holds a deferred property's
    /// absence, nor a missing caller input (those are [`Self::caller_inputs`]).
    pub report: ValidationReport,
    /// The run view's missing `required; eager` inputs, located: a caller
    /// can supply each, so they are warnings. Empty in the composed view.
    pub caller_inputs: Vec<ValidationProblem>,
    /// The run view's completion findings, every one a warning. Empty in the
    /// composed view.
    pub findings: Vec<LocatedRequiredProperty>,
}

/// A completion finding with where its property is declared.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct LocatedRequiredProperty {
    #[allow(missing_docs)]
    pub finding: RequiredPropertyFinding,
    /// The byte range, as offsets into [`Markdown::loaded_text`], of the
    /// property's [`DeclarationSite`](crate::lifecycle::prompt_completion::DeclarationSite)
    /// in the document: its key in an inline `$schema` mapping (in a root
    /// union, the supporting alternative's), or the `$schema` reference to the
    /// file that declares it. `None` when another layer declares it or the
    /// document's text could not be projected.
    pub declaration: Option<Range<usize>>,
    /// The declaration in the referenced schema file, when the document's
    /// `$schema` reference is the site.
    pub referenced: Option<ReferencedSite>,
}

/// A declaration in a referenced schema file.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ReferencedSite {
    /// The schema file.
    pub file: std::path::PathBuf,
    /// The file's text as read for locating; `None` when it cannot be read.
    pub text: Option<std::sync::Arc<str>>,
    /// The byte range in [`Self::text`] of the property's key; `None` when
    /// the text no longer declares it.
    pub range: Option<Range<usize>>,
}

impl DarkmatterSchemas {
    /// Judges `source`, an agent prompt, in `view`, also returning what
    /// preparing its effective schema found, from the same preparation.
    ///
    /// The run view's verdict is [`validate_passive_prompt`]'s, with the
    /// missing eager inputs moved out of the report. The composed view's is
    /// the stored frontmatter's at [`SchemaPhase::Completion`]
    /// ([`EffectiveSchema::validate_stored`](super::EffectiveSchema::validate_stored)):
    /// defaults and literal tokens follow the normal rules, and no launch
    /// placeholder stands in for a missing value.
    ///
    /// ## Errors
    ///
    /// See [`Self::validate`].
    pub fn validate_prompt_summarized(
        &self,
        source: &Markdown,
        view: PromptView<'_>,
    ) -> Result<(PromptValidation, PreparationSummary), SchemaError> {
        let effective = self.effective_for(source)?;
        let summary = PreparationSummary {
            layers: effective.as_ref().map(|effective| effective.layers.clone()).unwrap_or_default(),
            dependencies: effective.as_ref().map(|effective| effective.dependencies.clone()).unwrap_or_default(),
        };
        let mut validation = match effective {
            None => PromptValidation { report: ValidationReport::vacuous(), caller_inputs: Vec::new(), findings: Vec::new() },
            Some(effective) => {
                let stored = frontmatter_as_json(source);
                let positions = positions_for(source);
                match view {
                    PromptView::Composed => PromptValidation {
                        report: effective.validate_stored(&stored, &positions, Some(SchemaPhase::Completion))?,
                        caller_inputs: Vec::new(),
                        findings: Vec::new(),
                    },
                    PromptView::Run { authored, lifecycle, mode } => {
                        let passive = validate_passive_prompt(&effective, &stored, authored, &positions, lifecycle, mode)?;
                        let mut report = passive.launch.report;
                        let (caller_inputs, problems) = std::mem::take(&mut report.problems).into_iter().partition(|problem| {
                            problem.instance_path.is_empty()
                                && problem.code == ValidationProblemCode::MissingRequired
                                && problem.property.as_ref().is_some_and(|key| passive.caller_inputs.contains(key))
                        });
                        report.problems = problems;
                        report.valid = report.problems.is_empty();
                        let findings = passive
                            .findings
                            .into_iter()
                            .map(|finding| {
                                let site = finding.declaration.as_ref();
                                let declaration = site
                                    .and_then(|site| {
                                        let (path, key) = site.position();
                                        positions.exact_range(&path, key)
                                    })
                                    .filter(|_| source.loaded_text().is_some());
                                let referenced = site.and_then(|site| site.referenced.as_ref()).map(|referenced| {
                                    // The file the effective schema was just
                                    // assembled from.
                                    let text: Option<std::sync::Arc<str>> =
                                        simplified_schema::resolve::buffers::read_to_string(&referenced.file).ok().map(Into::into);
                                    let range = text.as_deref().and_then(|text| referenced.locate(text));
                                    ReferencedSite { file: referenced.file.clone(), text, range }
                                });
                                LocatedRequiredProperty { finding, declaration, referenced }
                            })
                            .collect();
                        PromptValidation { report, caller_inputs, findings }
                    }
                }
            }
        };
        validation.report.trigger_findings = self.discovery_findings().to_vec();
        Ok((validation, summary))
    }
}
