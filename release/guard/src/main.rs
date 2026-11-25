use std::{collections::BTreeMap, ffi::OsString, path::Path, process::ExitCode};

use release::Outcome;
use serde_json::{Map, Value, json};

const USAGE: &str = "expected check --repo DIR --base H --head SHA or changelog-section --repo DIR --commit SHA --path PATH --version VERSION";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    let fields = arguments(args);
    let (status, result) = match fields.as_ref().map_err(Clone::clone).and_then(|fields| run(command, fields)) {
        Ok(value) => value,
        Err((path, code, detail)) => (2, error_document(fields.as_ref().ok(), path, code, detail)),
    };
    println!("{result}");
    ExitCode::from(status)
}

type Failure = (String, &'static str, String);
type Fields = BTreeMap<String, OsString>;

fn invalid(detail: &str) -> Failure {
    (String::new(), "invalid-input", detail.to_owned())
}

fn arguments(mut args: impl Iterator<Item = OsString>) -> Result<Fields, Failure> {
    let mut fields = BTreeMap::new();
    while let Some(key) = args.next() {
        let key = key.into_string().map_err(|_| invalid("argument name must be UTF-8"))?;
        let value = args.next().ok_or_else(|| invalid(&format!("missing value for {key}")))?;
        if fields.insert(key, value).is_some() {
            return Err(invalid("duplicate argument"));
        }
    }
    Ok(fields)
}

/// An error still names the commits it was asked about, so a caller can bind
/// the refusal to its comparison.
fn error_document(fields: Option<&Fields>, path: String, code: &str, detail: String) -> Value {
    let mut document = Map::new();
    document.insert("schema_version".into(), json!(1));
    document.insert("outcome".into(), json!("error"));
    for (flag, name) in [("--base", "base"), ("--head", "head"), ("--commit", "commit")] {
        if let Some(id) = fields.and_then(|fields| fields.get(flag)).and_then(|value| value.to_str()) {
            document.insert(name.into(), json!(id));
        }
    }
    document.insert("violations".into(), json!([{ "path": path, "code": code, "detail": detail }]));
    Value::Object(document)
}

fn run(command: Option<OsString>, fields: &Fields) -> Result<(u8, Value), Failure> {
    let command = command.ok_or_else(|| invalid("expected check or changelog-section"))?;
    let field = |key| fields.get(key).ok_or_else(|| invalid(&format!("missing {key}")));
    let text = |key| field(key)?.to_str().ok_or_else(|| invalid(&format!("{key} must be UTF-8")));
    let violation = |err: release::GuardError| (err.path, err.code, err.detail);
    if command == "check" && fields.len() == 3 {
        let repo = Path::new(field("--repo")?);
        let verdict = release::check(repo, text("--base")?, text("--head")?).map_err(violation)?;
        Ok((u8::from(verdict.outcome != Outcome::Conforming), json!(verdict)))
    } else if command == "changelog-section" && fields.len() == 4 {
        let repo = Path::new(field("--repo")?);
        let section = release::committed_section(repo, text("--commit")?, text("--path")?, text("--version")?).map_err(violation)?;
        Ok((0, json!({
            "schema_version": 1,
            "heading_start": section.heading_start, "heading_end": section.heading_end,
            "body_start": section.body_start, "body_end": section.body_end,
        })))
    } else {
        Err(invalid(USAGE))
    }
}
