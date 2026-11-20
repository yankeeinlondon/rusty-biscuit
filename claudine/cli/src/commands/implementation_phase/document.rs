use std::{fs, io, path::Path};

use color_eyre::eyre::{Report, Result, WrapErr, bail, eyre};
use darkmatter::markdown::{
    FrontmatterMap, Markdown, extract_frontmatter_block,
    hash::{PathEdit, edit_frontmatter_paths},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use simplified_schema::completion::PathStep;

use super::{Attempt, Phase, atomic_write, diagnostic};

pub(super) struct Document {
    pub text: String,
    pub fields: FrontmatterMap,
}

impl Document {
    pub fn read(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)
            .wrap_err_with(|| format!("{}: cannot read Markdown", path.display()))?;
        Self::parse(path, text)
    }

    pub fn read_log(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) if text.trim().is_empty() => Self::new_log(path, &text),
            Ok(text) => Self::parse(path, text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Self::new_log(path, ""),
            Err(e) => Err(Report::new(e).wrap_err(format!("{}: cannot read Markdown", path.display()))),
        }
    }

    fn new_log(path: &Path, legacy: &str) -> Result<Self> {
        Self::parse(path, format!("---\n---\n{legacy}"))
    }

    pub fn parse(path: &Path, text: String) -> Result<Self> {
        let envelope = extract_frontmatter_block(&text)
            .wrap_err_with(|| format!("{}: invalid frontmatter fence at line 1", path.display()))?
            .ok_or_else(|| eyre!("{}: expected closed frontmatter at line 1", path.display()))?;
        // Runner records use ordinary YAML. Darkmatter's template-repair fallback
        // would admit values that cannot be edited losslessly during recovery.
        if !envelope.yaml.trim().is_empty() {
            simplified_schema::numeric::load_admitted_yaml(envelope.yaml).map_err(|e| {
                let line = e.location().map_or(2, |loc| loc.line() + 1);
                Report::new(e).wrap_err(format!("{}: invalid YAML frontmatter at line {line}", path.display()))
            })?;
        }
        let parsed = Markdown::try_from_content(&text)
            .wrap_err_with(|| format!("{}: invalid frontmatter mapping at line 2", path.display()))?;
        Ok(Self {
            text,
            fields: parsed.frontmatter().as_map().clone(),
        })
    }

    pub fn edit(&self, path: &Path, fields: &[(&str, Field)]) -> Result<String> {
        let mut expected = self.fields.clone();
        let mut edits = Vec::new();
        for (key, field) in fields {
            match field {
                Field::Present { value } if expected.get(*key) != Some(value) => {
                    expected.insert((*key).into(), value.clone());
                    edits.push(PathEdit::Set(vec![PathStep::Key(key)]));
                }
                Field::Absent if expected.shift_remove(*key).is_some() => {
                    edits.push(PathEdit::Remove(vec![PathStep::Key(key)]));
                }
                _ => {}
            }
        }
        if edits.is_empty() {
            return Ok(self.text.clone());
        }
        edit_frontmatter_paths(&self.text, &expected, &edits).wrap_err_with(|| {
            let keys = fields.iter().map(|(key, _)| *key).collect::<Vec<_>>().join(", ");
            format!("{}: cannot safely edit frontmatter fields {keys}", path.display())
        })
    }

    pub fn write(&self, path: &Path, fields: &[(&str, Field)]) -> Result<()> {
        let updated = self.edit(path, fields)?;
        if self.text != updated {
            atomic_write(path, updated.as_bytes())?;
        }
        Ok(())
    }
}

/// An explicit null is a prior value. Only an absent key may be removed on rollback.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "presence", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Field {
    Absent,
    Present { value: Value },
}

impl Field {
    pub fn read(doc: &Document, key: &str) -> Self {
        match doc.fields.get(key) {
            Some(value) => Self::set(value.clone()),
            None => Self::Absent,
        }
    }

    pub fn set(value: Value) -> Self {
        Self::Present { value }
    }
}

pub(super) struct Plan {
    pub current: Phase,
    pub total: Phase,
}

impl Plan {
    pub fn read(doc: &Document, path: &Path) -> Result<Self> {
        let current = match (doc.fields.get("phase"), doc.fields.get("start_phase")) {
            (Some(value), _) => positive(path, "phase", value)?,
            (None, Some(value)) => positive(path, "start_phase", value)?,
            (None, None) => 1,
        };
        let (key, value) = match doc.fields.get("total_phases") {
            Some(value) => ("total_phases", value),
            None => ("phases", doc.fields.get("phases").ok_or_else(|| {
                eyre!("{}: missing total_phases (or legacy phases)", path.display())
            })?),
        };
        let total = positive(path, key, value)?;
        if total == Phase::MAX || current > total + 1 {
            bail!("{}: phase must be within 1 through total_phases + 1", path.display());
        }
        Ok(Self { current, total })
    }
}

fn positive(path: &Path, field: &str, value: &Value) -> Result<Phase> {
    value.as_u64()
        .and_then(|n| Phase::try_from(n).ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| eyre!("{}: {field} must be a positive integer", path.display()))
}

pub(super) fn check_active(log: &Document, path: &Path, attempt: &Attempt) -> Result<()> {
    if log.fields.get("phase_attempt") != Some(&attempt.value()) {
        bail!("{}: phase_attempt does not match the active journal attempt", path.display());
    }
    Ok(())
}

pub(super) fn verify_result(log: &Document, path: &Path, attempt: &Attempt) -> Result<()> {
    let Some(result) = log.fields.get("phase_result") else {
        bail!("{}: phase_result is missing for phase {} attempt {}", path.display(), attempt.phase, attempt.id);
    };
    let fields = Fields::object(path, "phase_result", result)?;
    let phase = positive(path, "phase_result.phase", fields.required("phase")?)?;
    let id = super::AttemptId::from_value(fields.required("id")?)
        .ok_or_else(|| eyre!("{}: phase_result.id must be a canonical lowercase UUIDv4", path.display()))?;
    if phase != attempt.phase || id != attempt.id {
        bail!("{}: phase_result.phase or phase_result.id is stale", path.display());
    }
    match fields.string("status")? {
        "complete" => {
            fields.only(&["phase", "id", "status", "checks"])?;
            let checks = fields.array("checks")?;
            if checks.is_empty() {
                bail!("{}: phase_result.checks must contain at least one check", path.display());
            }
            for (index, check) in checks.iter().enumerate() {
                let prefix = format!("phase_result.checks[{index}]");
                let check = Fields::object(path, &prefix, check)?;
                check.string("command")?;
                check.string("evidence")?;
                match check.string("outcome")? {
                    "passed" => check.only(&["command", "evidence", "outcome"])?,
                    "scope-exempt" => {
                        check.only(&["command", "evidence", "outcome", "scope"])?;
                        let scope_prefix = format!("{prefix}.scope");
                        let scope = Fields::object(path, &scope_prefix, check.required("scope")?)?;
                        scope.only(&["packages", "change_class"])?;
                        if !scope.array("packages")?.is_empty() {
                            bail!("{}: {scope_prefix}.packages must be empty", path.display());
                        }
                        scope.string("change_class")?;
                    }
                    _ => bail!("{}: {prefix}.outcome must be passed or scope-exempt", path.display()),
                }
            }
            Ok(())
        }
        "blocked" => {
            fields.only(&["phase", "id", "status", "reason", "prerequisite", "completed_work"])?;
            let reason = fields.string("reason")?;
            let prerequisite = fields.string("prerequisite")?;
            for (index, item) in fields.array("completed_work")?.iter().enumerate() {
                nonblank(path, &format!("phase_result.completed_work[{index}]"), item)?;
            }
            bail!(
                "{}: phase_result is blocked for phase {}. {}. Prerequisite: {}",
                path.display(), phase, diagnostic(reason), diagnostic(prerequisite)
            );
        }
        _ => bail!("{}: phase_result.status must be complete or blocked", path.display()),
    }
}

struct Fields<'a> {
    path: &'a Path,
    prefix: &'a str,
    values: &'a serde_json::Map<String, Value>,
}

impl<'a> Fields<'a> {
    fn object(path: &'a Path, prefix: &'a str, value: &'a Value) -> Result<Self> {
        let values = value.as_object()
            .ok_or_else(|| eyre!("{}: {prefix} must be a mapping", path.display()))?;
        Ok(Self { path, prefix, values })
    }

    fn required(&self, key: &str) -> Result<&'a Value> {
        self.values.get(key).ok_or_else(|| {
            eyre!("{}: missing {}.{key}", self.path.display(), self.prefix)
        })
    }

    fn string(&self, key: &str) -> Result<&'a str> {
        nonblank(self.path, &format!("{}.{key}", self.prefix), self.required(key)?)
    }

    fn array(&self, key: &str) -> Result<&'a [Value]> {
        self.required(key)?.as_array().map(Vec::as_slice).ok_or_else(|| {
            eyre!("{}: {}.{key} must be an array", self.path.display(), self.prefix)
        })
    }

    fn only(&self, allowed: &[&str]) -> Result<()> {
        if let Some(key) = self.values.keys().find(|key| !allowed.contains(&key.as_str())) {
            bail!("{}: unexpected field {}.{}", self.path.display(), self.prefix, diagnostic(key));
        }
        Ok(())
    }
}

fn nonblank<'a>(path: &Path, field: &str, value: &'a Value) -> Result<&'a str> {
    value.as_str().filter(|s| !s.trim().is_empty())
        .ok_or_else(|| eyre!("{}: {field} must be a nonblank string", path.display()))
}

pub(super) fn open_attempt(
    log: &Document,
    path: &Path,
    attempt: &Attempt,
    outcome: &str,
) -> Result<()> {
    let mut next = log.edit(path, &[
        ("phase_attempt", Field::set(attempt.value())),
        ("phase_result", Field::Absent),
    ])?;
    let previous = log.fields.get("phase_attempt");
    let result = log.fields.get("phase_result");
    if previous.is_some() || result.is_some() {
        let mut data = json!({ "outcome": outcome });
        if let Some(previous) = previous {
            data["phase_attempt"] = previous.clone();
        }
        if let Some(result) = result {
            data["phase_result"] = result.clone();
        }
        next.push_str(&format!("\n\n### Previous implementation attempt\n\n```json\n{}\n```\n", serde_json::to_string(&data)?));
    }
    next.push_str(&format!("\n\n### Phase {} attempt {}\n", attempt.phase, attempt.id));
    atomic_write(path, next.as_bytes())
}
