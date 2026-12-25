use crate::canonical::{Json, Object};
use crate::error::EvidenceError;

use super::REQUIRED_RULES;

const ADMIN_ROLE: u64 = 5;

/// IDs observed by the repository-admin setup reader. A runtime inbox
/// reader needs only the branch rule types, which omit bypass identities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetupPolicy {
    pub inbox_ruleset_id: u64,
    pub main_ruleset_id: u64,
}

/// Check the full repository ruleset documents supplied by an admin read.
/// GitHub omits `bypass_actors` when the credential cannot inspect them,
/// which cannot establish the setup policy.
pub fn check_setup_policy(repository: &str, inbox: &Json, main: &Json) -> Result<SetupPolicy, EvidenceError> {
    let inbox = SetupRules::new(inbox, repository, "inbox")?;
    let main = SetupRules::new(main, repository, "main")?;
    let inbox_id = inbox.id()?;
    let main_id = main.id()?;
    let bypass = inbox.array("bypass_actors")?;
    let inbox_rules = inbox.rules()?;
    if inbox.text("name")? != "evidence-inbox"
        || !inbox.targets(&["refs/heads/evidence/inbox/**"])?
        || !REQUIRED_RULES.iter().all(|kind| inbox_rules.contains(kind))
        || bypass.len() != 1 || !admin_bypass(&bypass[0], &["always"])
    {
        return Err(inbox.unavailable("expected the active evidence-inbox ruleset and sole repository-admin bypass"));
    }
    if inbox_id == main_id || !main.targets(&["refs/heads/main", "~DEFAULT_BRANCH"])?
        || !main.rules()?.iter().any(|kind| matches!(*kind, "pull_request" | "required_status_checks" | "merge_queue" | "workflows"))
        || !main.array("bypass_actors")?.iter().any(|actor| admin_bypass(actor, &["always", "pull_request"]))
    {
        return Err(main.unavailable("expected matching repository-admin access to merge into main"));
    }
    Ok(SetupPolicy { inbox_ruleset_id: inbox_id, main_ruleset_id: main_id })
}

struct SetupRules<'a> {
    object: &'a Object,
    label: &'static str,
}

impl<'a> SetupRules<'a> {
    fn new(value: &'a Json, repository: &str, label: &'static str) -> Result<Self, EvidenceError> {
        let object = value.as_object().ok_or_else(|| {
            EvidenceError::Unavailable(format!("GitHub {label} ruleset: expected a ruleset object"))
        })?;
        let rules = Self { object, label };
        if !rules.text("source")?.eq_ignore_ascii_case(repository)
            || rules.text("source_type")? != "Repository"
            || rules.text("enforcement")? != "active" || rules.text("target")? != "branch"
        {
            return Err(rules.unavailable("expected an active branch ruleset on the canonical repository"));
        }
        Ok(rules)
    }

    fn unavailable(&self, reason: &str) -> EvidenceError {
        EvidenceError::Unavailable(format!("GitHub {} ruleset: {reason}", self.label))
    }

    fn id(&self) -> Result<u64, EvidenceError> {
        self.object.get("id").and_then(Json::as_u64).filter(|id| *id > 0)
            .ok_or_else(|| self.unavailable("id is absent or invalid"))
    }

    fn text(&self, field: &str) -> Result<&'a str, EvidenceError> {
        self.object.get(field).and_then(Json::as_str).ok_or_else(|| self.unavailable(&format!("{field} is absent or invalid")))
    }

    fn array(&self, field: &str) -> Result<&'a [Json], EvidenceError> {
        self.object.get(field).and_then(Json::as_array).ok_or_else(|| self.unavailable(&format!("{field} is absent or invalid")))
    }

    fn targets(&self, allowed: &[&str]) -> Result<bool, EvidenceError> {
        let condition = self.object.get("conditions").and_then(Json::as_object)
            .and_then(|conditions| conditions.get("ref_name")).and_then(Json::as_object)
            .ok_or_else(|| self.unavailable("conditions.ref_name is absent or invalid"))?;
        let include = condition.get("include").and_then(Json::as_array)
            .ok_or_else(|| self.unavailable("conditions.ref_name.include is absent or invalid"))?;
        let exclude = condition.get("exclude").and_then(Json::as_array)
            .ok_or_else(|| self.unavailable("conditions.ref_name.exclude is absent or invalid"))?;
        Ok(exclude.is_empty() && matches!(include, [value] if value.as_str().is_some_and(|value| allowed.contains(&value))))
    }

    fn rules(&self) -> Result<Vec<&'a str>, EvidenceError> {
        self.array("rules")?.iter().map(|rule| {
            rule.as_object().and_then(|rule| rule.get("type")).and_then(Json::as_str)
                .ok_or_else(|| self.unavailable("rule type is absent or invalid"))
        }).collect()
    }
}

fn admin_bypass(actor: &Json, modes: &[&str]) -> bool {
    actor.as_object().is_some_and(|actor| {
        actor.get("actor_type").and_then(Json::as_str) == Some("RepositoryRole")
            && actor.get("actor_id").and_then(Json::as_u64) == Some(ADMIN_ROLE)
            && actor.get("bypass_mode").and_then(Json::as_str).is_some_and(|mode| modes.contains(&mode))
    })
}
