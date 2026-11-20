use std::{fs, io, path::Path};

use color_eyre::eyre::{Report, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{
    Attempt, Mode, Phase, atomic_write, provider_model, required_option,
    document::{Document, Field, Plan},
    git::{Head, Snapshot, Staged},
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Files {
    pub plan: String,
    pub log: String,
    #[serde(deserialize_with = "required_option")]
    pub spec: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Journal {
    pub version: u32,
    pub files: Files,
    pub head: Head,
    pub mode: Mode,
    pub attempt: Attempt,
    pub total: Phase,
    pub state: State,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", deny_unknown_fields)]
pub(super) enum State {
    Opening {
        previous: Field,
        outcome: Outcome,
    },
    Open {
        #[serde(deserialize_with = "required_option")]
        baseline: Option<Snapshot>,
    },
    Prepared {
        advance: Box<Advance>,
        signing: Signing,
    },
    RolledBack {
        #[serde(deserialize_with = "required_option")]
        retained: Option<Snapshot>,
        outcome: Outcome,
    },
    Advanced {
        head: Head,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Outcome {
    Replaced,
    SigningFailed,
    Interrupted,
    Advanced,
}

impl Outcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Replaced => "attempt replaced before advance",
            Self::SigningFailed => "signed commit failed. Prerequisite: restore the configured signer and retry",
            Self::Interrupted => "interrupted advance rolled back. Prerequisite: restart the phase",
            Self::Advanced => "advance verified",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", deny_unknown_fields)]
pub(super) enum Signing {
    Worktree,
    Pending { index: String },
    Staged { index: String, staged: Staged },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Advance {
    pub next: Phase,
    pub author: String,
    pub phase: Field,
    pub last_completed_attempt: Field,
    pub completed_phase: Field,
    pub plan_implemented: Field,
    pub plan_completed_phase: Field,
    pub log_implemented: Field,
    #[serde(deserialize_with = "required_option")]
    pub spec: Option<SpecFields>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SpecFields {
    implemented: Field,
    implemented_by: Field,
}

impl Journal {
    pub fn load(path: &Path, files: &Files) -> Result<Option<Self>> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(Report::new(e).wrap_err(format!("{}: cannot read journal", path.display()))),
        };
        // The visitor for YAML values refuses duplicate mappings even inside
        // an authored prior value. The deserializer here still reads JSON.
        serde_json::from_slice::<biscuit_file::serde_yaml_ng::Value>(&bytes)
            .map_err(|e| json_error(path, e))?;
        let journal: Self = serde_json::from_slice(&bytes).map_err(|e| json_error(path, e))?;
        journal.validate(path, files)?;
        Ok(Some(journal))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate(path, &self.files)?;
        atomic_write(path, &serde_json::to_vec_pretty(self)?)
    }

    fn validate(&self, path: &Path, files: &Files) -> Result<()> {
        if self.version != 1 {
            bail!("{}: unsupported journal version", path.display());
        }
        if &self.files != files {
            bail!("{}: journal plan, log or spec path does not match this invocation", path.display());
        }
        if self.attempt.phase == 0 || self.total == Phase::MAX || self.attempt.phase > self.total {
            bail!("{}: inconsistent journal attempt.phase and total", path.display());
        }
        if !object_id(&self.head.id)
            || self.head.branch.as_ref().is_some_and(|name| name.is_empty())
            || (self.mode == Mode::Commit && self.head.branch.is_none())
        {
            bail!("{}: invalid journal head.id or head.branch", path.display());
        }
        let valid = match &self.state {
            State::Opening { .. } => true,
            State::Open { baseline } => (self.mode == Mode::Commit) == baseline.is_some(),
            State::RolledBack { retained, outcome } => {
                (self.mode == Mode::Commit) == retained.is_some()
                    && matches!(outcome, Outcome::SigningFailed | Outcome::Interrupted)
            }
            State::Prepared { advance, signing } => {
                let signing_valid = match (self.mode, signing) {
                    (Mode::Worktree, Signing::Worktree) => true,
                    (Mode::Commit, Signing::Pending { index }) => digest(index),
                    (Mode::Commit, Signing::Staged { index, staged }) => {
                        digest(index) && digest(&staged.index) && object_id(&staged.tree)
                    }
                    _ => false,
                };
                (advance.phase == Field::Absent || advance.phase == Field::set(json!(self.attempt.phase)))
                    && advance.next == self.attempt.phase + 1
                    && provider_model(&advance.author)
                    && advance.spec.is_some() == (self.attempt.phase == self.total && files.spec.is_some())
                    && signing_valid
            }
            State::Advanced { head } => object_id(&head.id) && head.branch == self.head.branch
                && ((head.id == self.head.id) == (self.mode == Mode::Worktree)),
        };
        if !valid {
            bail!("{}: journal state is incompatible with the mode, phase or intended advance", path.display());
        }
        Ok(())
    }
}

impl Advance {
    pub fn new(plan: &Document, log: &Document, spec: Option<&Document>, next: Phase, author: String) -> Self {
        Self {
            next,
            author,
            phase: Field::read(plan, "phase"),
            last_completed_attempt: Field::read(plan, "last_completed_attempt"),
            completed_phase: Field::read(log, "completed_phase"),
            plan_implemented: Field::read(plan, "implemented"),
            plan_completed_phase: Field::read(plan, "completed_phase"),
            log_implemented: Field::read(log, "implemented"),
            spec: spec.map(|doc| SpecFields {
                implemented: Field::read(doc, "implemented"),
                implemented_by: Field::read(doc, "implemented_by"),
            }),
        }
    }

    pub fn plan_fields(&self, journal: &Journal, forward: bool) -> Vec<(&'static str, Field)> {
        let mut fields = vec![
            ("phase", pick(forward, &self.phase, json!(self.next))),
            ("last_completed_attempt", pick(forward, &self.last_completed_attempt, journal.attempt.value())),
        ];
        if self.next > journal.total {
            fields.push(("implemented", pick(forward, &self.plan_implemented, json!(true))));
            fields.push(("completed_phase", pick(forward, &self.plan_completed_phase, json!(journal.attempt.phase))));
        }
        fields
    }

    pub fn log_fields(&self, journal: &Journal, forward: bool) -> Vec<(&'static str, Field)> {
        let mut fields = vec![("completed_phase", pick(forward, &self.completed_phase, json!(journal.attempt.phase)))];
        if self.next > journal.total {
            fields.push(("implemented", pick(forward, &self.log_implemented, json!(true))));
        }
        fields
    }

    pub fn spec_fields(&self, forward: bool) -> Option<[(&'static str, Field); 2]> {
        let prior = self.spec.as_ref()?;
        Some([
            ("implemented", pick(forward, &prior.implemented, json!(true))),
            ("implemented_by", pick(forward, &prior.implemented_by, json!(self.author))),
        ])
    }

    pub fn prior_phase_matches(&self, doc: &Document, path: &Path, journal: &Journal) -> Result<bool> {
        let plan = Plan::read(doc, path)?;
        Ok(plan.total == journal.total && plan.current == journal.attempt.phase
            && matches_fields(doc, &self.plan_fields(journal, false)))
    }
}

pub(super) fn matches_fields(doc: &Document, fields: &[(&str, Field)]) -> bool {
    fields.iter().all(|(name, expected)| Field::read(doc, name) == *expected)
}

pub(super) fn admit_partial(
    path: &Path,
    doc: &Document,
    before: &[(&str, Field)],
    after: &[(&str, Field)],
) -> Result<()> {
    for ((key, prior), (_, intended)) in before.iter().zip(after) {
        let current = Field::read(doc, key);
        if &current != prior && &current != intended {
            bail!(
                "{}: {key} changed independently. Prerequisite: restore a recorded value before retrying",
                path.display()
            );
        }
    }
    Ok(())
}

fn pick(forward: bool, prior: &Field, intended: serde_json::Value) -> Field {
    if forward { Field::set(intended) } else { prior.clone() }
}

fn json_error(path: &Path, error: serde_json::Error) -> Report {
    let location = format!("{}: invalid journal JSON or field at line {}, column {}", path.display(), error.line(), error.column());
    Report::new(error).wrap_err(location)
}

fn object_id(id: &str) -> bool {
    matches!(id.len(), 40 | 64) && id.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn digest(id: &str) -> bool {
    id.len() == 64 && object_id(id)
}
