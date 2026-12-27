//! Which environments a run plans: the event split and the producers a
//! scheduled guest needs.
//!
//! Ported from the retired Python planner's `environment_events`,
//! `schedule_environments`, and `producing_environments`.

use std::collections::BTreeSet;

use crate::doc::{Json, Object, ObjectExt, strings};
use crate::error::{PlanError, Result};
use crate::projection::str_field;
use crate::selection::readers::repr_str;
use crate::tables::EVENT_NAMES;

/// The table split for one run (`schedule_environments`' triple).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Schedule {
    /// The environment records this run plans cells for, in table order.
    pub scheduled: Vec<Object>,
    /// `{name, events}` for each environment the event does not schedule.
    pub deferred: Vec<Object>,
    /// `{name, event}` for each environment a `proven_event` run validated.
    pub proven: Vec<Object>,
}

/// The events that schedule `environment`, every event when it declares
/// none or an empty list (`environment_events`).
pub fn environment_events(environment: &Object) -> Vec<String> {
    match environment.strings_of("events") {
        Some(events) if !events.is_empty() => events,
        _ => EVENT_NAMES.iter().map(|event| (*event).to_owned()).collect(),
    }
}

fn python_list(items: &[impl AsRef<str>]) -> String {
    let rendered: Vec<String> = items.iter().map(|item| repr_str(item.as_ref())).collect();
    format!("[{}]", rendered.join(", "))
}

fn deferred_entry(environment: &Object, name: &str) -> Object {
    crate::obj! { "name" => name, "events" => strings(environment_events(environment)) }
}

/// Splits the table into the environments this run plans and those it does
/// not (`schedule_environments`).
///
/// With `selected` (`--environment`), exactly the named environments are
/// scheduled and the rest deferred, whatever their events. Otherwise an
/// environment whose events include `proven_event` is proven; else it is
/// scheduled when there is no `event`, `all_environments` is set, or its
/// events include `event`; else deferred.
///
/// # Errors
///
/// The reference's runtime errors for `selected` beside an event input, a
/// selected name the table does not declare or repeats, an empty selection,
/// and an unknown event or proven event.
pub fn schedule_environments(
    environments: &[Object],
    event: Option<&str>,
    all_environments: bool,
    proven_event: Option<&str>,
    selected: Option<&[String]>,
) -> Result<Schedule> {
    if let Some(selected) = selected {
        if event.is_some() || all_environments || proven_event.is_some() {
            return Err(PlanError::runtime(
                "an explicit environment selection takes no event, all-environments, or proven-event input",
            ));
        }
        let names: Vec<&str> = environments.iter().map(|environment| str_field(environment, "name")).collect::<Result<_>>()?;
        for name in selected {
            if !names.contains(&name.as_str()) {
                return Err(PlanError::runtime(format!(
                    "--environment {} is not in the environment table; expected one of {}",
                    repr_str(name),
                    python_list(&names)
                )));
            }
        }
        let repeated: BTreeSet<&str> = selected
            .iter()
            .filter(|name| selected.iter().filter(|other| other == name).count() > 1)
            .map(String::as_str)
            .collect();
        if !repeated.is_empty() {
            let repeated: Vec<&str> = repeated.into_iter().collect();
            return Err(PlanError::runtime(format!("--environment repeats {}", python_list(&repeated))));
        }
        if selected.is_empty() {
            return Err(PlanError::runtime("an explicit environment selection names no environment"));
        }
        let mut schedule = Schedule::default();
        for (environment, name) in environments.iter().zip(&names) {
            if selected.iter().any(|wanted| wanted == name) {
                schedule.scheduled.push(environment.clone());
            } else {
                schedule.deferred.push(deferred_entry(environment, name));
            }
        }
        return Ok(schedule);
    }
    if let Some(event) = event
        && !EVENT_NAMES.contains(&event)
    {
        return Err(PlanError::runtime(format!(
            "unknown event {}; expected one of {}",
            repr_str(event),
            python_list(EVENT_NAMES)
        )));
    }
    if let Some(proven) = proven_event
        && !EVENT_NAMES.contains(&proven)
    {
        return Err(PlanError::runtime(format!(
            "unknown proven event {}; expected one of {}",
            repr_str(proven),
            python_list(EVENT_NAMES)
        )));
    }
    let mut schedule = Schedule::default();
    for environment in environments {
        let events = environment_events(environment);
        let name = str_field(environment, "name")?;
        let has = |wanted: &str| events.iter().any(|event| event == wanted);
        match proven_event {
            Some(proven) if has(proven) => schedule.proven.push(crate::obj! { "name" => name, "event" => proven }),
            _ if event.is_none_or(|event| all_environments || has(event)) => schedule.scheduled.push(environment.clone()),
            _ => schedule.deferred.push(crate::obj! { "name" => name, "events" => strings(&events) }),
        }
    }
    Ok(schedule)
}

/// Schedules `environment` although a proven event validated it, keeping the
/// table's order.
///
/// # Errors
///
/// A runtime error when no proven event validated it, or a `KeyError` when an
/// environment lacks `name`.
pub fn restore_environment(schedule: &mut Schedule, table: &[Object], environment: &str) -> Result<()> {
    let proven = schedule.proven.len();
    schedule.proven.retain(|entry| entry.str_of("name") != Some(environment));
    if schedule.proven.len() == proven {
        return Err(PlanError::Runtime(format!("{environment} is restored, but no proven event excused it")));
    }
    let scheduled: BTreeSet<String> = schedule
        .scheduled
        .iter()
        .map(|entry| str_field(entry, "name").map(str::to_owned))
        .chain([Ok(environment.to_owned())])
        .collect::<Result<_>>()?;
    schedule.scheduled =
        table.iter().filter(|entry| entry.str_of("name").is_some_and(|name| scheduled.contains(name))).cloned().collect();
    Ok(())
}

/// The unscheduled environments a scheduled archive-only guest's archive is
/// compiled on (`producing_environments`): `(producer record, sorted guest
/// names)` in table order, for each unscheduled environment whose
/// `build.executes` names a scheduled environment other than itself.
///
/// # Errors
///
/// A `KeyError` when an environment lacks `name`.
pub fn producing_environments<'a>(table: &'a [Object], scheduled: &[Object]) -> Result<Vec<(&'a Object, Vec<String>)>> {
    let scheduled_names: BTreeSet<&str> = scheduled.iter().map(|environment| str_field(environment, "name")).collect::<Result<_>>()?;
    let mut producing = Vec::new();
    for environment in table {
        let name = str_field(environment, "name")?;
        if scheduled_names.contains(name) {
            continue;
        }
        let executes = environment
            .object_of("build")
            .and_then(|build| build.array_of("executes"))
            .unwrap_or_default();
        let mut guests: Vec<String> = executes
            .iter()
            .filter_map(Json::as_str)
            .filter(|guest| scheduled_names.contains(guest) && *guest != name)
            .map(str::to_owned)
            .collect();
        guests.sort();
        if !guests.is_empty() {
            producing.push((environment, guests));
        }
    }
    Ok(producing)
}
