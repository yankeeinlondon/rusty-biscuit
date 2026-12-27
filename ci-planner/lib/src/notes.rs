//! `ci-planner notes-helper`: gate-input identities and lint decisions for the
//! Git-note scripts.
//!
//! The Python evidence scripts compute no identity of their own and hold no
//! rule about what a command record proves. They start one helper, write it
//! one JSON request per line, and read one answer per line. A question the repository cannot answer is an answer (`unproved`); a
//! question the helper cannot read ends the process, so a caller never takes
//! silence or a guess for an identity. The protocol is documented in
//! `ci-planner/docs/overview.md`.

use std::io::{BufRead, Write};
use std::path::Path;

use evidence_client::canonical::{Problem, child_pointer, index_pointer, load_strict};
use evidence_client::contracts::GATES;
use evidence_client::git_inputs::routes::Refinement;
use evidence_client::git_inputs::{
    CellInputs, GitObjects, GixObjects, InputIdentity, ObjectId, gate_input_identity, path_identity, read_now,
};

use crate::doc::{Json, Object, compact};
use crate::error::{PlanError, Result};
use crate::obj;

pub use command::CommandRequest;

mod command;

/// Largest request line, in bytes. A request carries one package's paths.
pub const REQUEST_LIMIT: usize = 8 * 1024 * 1024;

/// The members of an identity request, every one of them required.
const MEMBERS: &[&str] = &["additions", "commit", "exclusions", "gate", "package", "paths", "plan_digest"];

/// One line of the conversation. A request with a `command` member is a
/// [`CommandRequest`]; any other object is judged as an [`IdentityRequest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Identity(IdentityRequest),
    Command(CommandRequest),
}

impl Request {
    /// Parses one request line.
    ///
    /// # Errors
    ///
    /// One located [`Problem`]: a line that is not exactly one JSON object, a
    /// missing, unknown, or null member, a value of the wrong type, or
    /// members that do not belong together.
    pub fn parse(line: &[u8]) -> std::result::Result<Self, Problem> {
        let document = load_strict(line, REQUEST_LIMIT)?;
        let request = document.as_object().ok_or_else(|| invalid("", "must be an object"))?;
        if request.contains("command") {
            CommandRequest::read(request).map(Self::Command)
        } else {
            IdentityRequest::read(request).map(Self::Identity)
        }
    }

    fn answer(&self, git: &dyn GitObjects) -> Object {
        match self {
            Self::Identity(request) => request.answer(git),
            Self::Command(request) => request.answer(git),
        }
    }
}

/// One question: the identity of some inputs at one commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityRequest {
    commit: ObjectId,
    inputs: Inputs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Inputs {
    Cell { inputs: CellInputs, plan_digest: Option<String> },
    /// Exactly these paths: a maintenance check's declared inputs.
    Paths(Vec<String>),
}

impl IdentityRequest {
    fn read(request: &Object) -> std::result::Result<Self, Problem> {
        for key in request.keys() {
            let name = key.to_string_lossy();
            if !MEMBERS.contains(&name.as_str()) {
                return Err(invalid(&child_pointer("", &name), "is not a member of an identity request"));
            }
        }
        if let Some(missing) = MEMBERS.iter().find(|name| !request.contains(name)) {
            return Err(invalid(&child_pointer("", missing), "is required"));
        }
        let commit = text(request, "commit")?;
        if !is_hex(&commit, 40) {
            return Err(invalid("/commit", "must be a full commit ID, 40 lowercase hex digits"));
        }
        let commit = ObjectId(commit);
        let paths = list(request, "paths")?;
        if paths.is_empty() {
            return Err(invalid("/paths", "must name at least one path"));
        }
        let package = nullable(request, "package", text)?;
        let gate = nullable(request, "gate", text)?;
        let additions = nullable(request, "additions", list)?;
        let exclusions = nullable(request, "exclusions", list)?;
        let plan_digest = nullable(request, "plan_digest", text)?;
        if gate.as_deref().is_some_and(|gate| !GATES.contains(&gate)) {
            return Err(invalid("/gate", &format!("must be one of {}", GATES.join(", "))));
        }
        if plan_digest.as_deref().is_some_and(|digest| !is_hex(digest, 64)) {
            return Err(invalid("/plan_digest", "must be a SHA-256, 64 lowercase hex digits"));
        }
        if package.is_some() != gate.is_some() {
            return Err(invalid("/gate", "must be null exactly when package is"));
        }
        if additions.is_some() != exclusions.is_some() {
            return Err(invalid("/exclusions", "must be null exactly when additions is"));
        }
        if plan_digest.is_some() != exclusions.is_some() {
            return Err(invalid("/plan_digest", "must be null exactly when additions and exclusions are"));
        }
        let inputs = match package.zip(gate) {
            Some((package, gate)) => {
                let planned = exclusions
                    .zip(additions)
                    .map(|(exclusions, additions)| (commit.clone(), Refinement { exclusions, additions }));
                Inputs::Cell { inputs: CellInputs { package, gate, paths, planned, whole_paths: Vec::new() }, plan_digest }
            }
            None if plan_digest.is_some() => {
                return Err(invalid("/plan_digest", "must be null when package is, since only a package is refined"));
            }
            None => Inputs::Paths(paths),
        };
        Ok(Self { commit, inputs })
    }

    /// The identity, or why there is none. A repository that cannot be read
    /// proves nothing either, so it is an answer and not a failure.
    fn answer(&self, git: &dyn GitObjects) -> Object {
        let identity = match &self.inputs {
            Inputs::Cell { inputs, .. } => read_now(gate_input_identity(git, &self.commit, inputs)),
            Inputs::Paths(paths) => read_now(path_identity(git, &self.commit, paths)),
        };
        let reason = match identity {
            Ok(InputIdentity::Proved(identity)) => return obj! { "identity" => identity },
            Ok(InputIdentity::Unproved(why)) => why.to_string(),
            Err(error) => error.to_string(),
        };
        let reason = match &self.inputs {
            Inputs::Cell { plan_digest: Some(digest), .. } => format!("{reason} (plan {digest})"),
            _ => reason,
        };
        obj! { "unproved" => true, "reason" => reason }
    }
}

/// Answers every request on `requests`, in order, until it ends. Each answer
/// is flushed before the next line is read, so a caller may hold a
/// conversation over two pipes.
///
/// # Errors
///
/// A usage error for the first request that cannot be read, naming its line
/// and member; earlier answers have been written. A runtime error when the
/// checkout has no repository or a pipe fails.
pub fn serve(root: &Path, mut requests: impl BufRead, mut answers: impl Write) -> Result<()> {
    let git = GixObjects::open(root).map_err(|error| PlanError::runtime(error.to_string()))?;
    let piped = |error: std::io::Error| PlanError::runtime(format!("the conversation broke: {error}"));
    let mut line = Vec::new();
    for number in 1_u64.. {
        line.clear();
        let limit = REQUEST_LIMIT as u64 + 2;
        if std::io::Read::take(&mut requests, limit).read_until(b'\n', &mut line).map_err(piped)? == 0 {
            break;
        }
        let request = line.strip_suffix(b"\n").unwrap_or(&line);
        let request = Request::parse(request).map_err(|problem| {
            let at = if problem.pointer.is_empty() { "the request" } else { &problem.pointer };
            PlanError::usage(format!("line {number}: {at}: {}", problem.message))
        })?;
        let mut answer = compact(&Json::from(request.answer(&git)));
        answer.push('\n');
        answers.write_all(answer.as_bytes()).and_then(|()| answers.flush()).map_err(piped)?;
    }
    Ok(())
}

fn invalid(pointer: &str, message: &str) -> Problem {
    Problem::new("invalid-request", pointer, message.to_owned())
}

fn is_hex(text: &str, digits: usize) -> bool {
    text.len() == digits && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// `read`'s value, or `None` for a member that is null.
fn nullable<T>(
    request: &Object,
    name: &str,
    read: fn(&Object, &str) -> std::result::Result<T, Problem>,
) -> std::result::Result<Option<T>, Problem> {
    if request.get(name).is_some_and(Json::is_null) { Ok(None) } else { read(request, name).map(Some) }
}

fn text(request: &Object, name: &str) -> std::result::Result<String, Problem> {
    request
        .get(name)
        .and_then(Json::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| invalid(&child_pointer("", name), "must be a non-empty string"))
}

fn list(request: &Object, name: &str) -> std::result::Result<Vec<String>, Problem> {
    let at = child_pointer("", name);
    let items = request.get(name).and_then(Json::as_array).ok_or_else(|| invalid(&at, "must be a list of paths"))?;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            item.as_str()
                .filter(|path| !path.is_empty())
                .map(str::to_owned)
                .ok_or_else(|| invalid(&index_pointer(&at, index), "must be a non-empty string"))
        })
        .collect()
}
