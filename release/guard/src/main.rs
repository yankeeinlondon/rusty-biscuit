use std::{collections::BTreeMap, path::Path, process::ExitCode};

use release::Outcome;
use serde_json::{Value, json};

fn main() -> ExitCode {
    let (status, result) = match run() {
        Ok(value) => value,
        Err((path, code, detail)) => (2, json!({
            "schema_version": 1, "outcome": "error",
            "violations": [{ "path": path, "code": code, "detail": detail }]
        })),
    };
    println!("{result}");
    ExitCode::from(status)
}

type Failure = (String, &'static str, String);

fn run() -> Result<(u8, Value), Failure> {
    let mut args = std::env::args_os().skip(1);
    let invalid = |detail: &str| (String::new(), "invalid-input", detail.to_owned());
    let command = args.next().ok_or_else(|| invalid("expected check or changelog-section"))?;
    let mut fields = BTreeMap::new();
    while let Some(key) = args.next() {
        let key = key.into_string().map_err(|_| invalid("argument name must be UTF-8"))?;
        let value = args.next().ok_or_else(|| invalid(&format!("missing value for {key}")))?;
        if fields.insert(key, value).is_some() {
            return Err(invalid("duplicate argument"));
        }
    }
    let field = |key| fields.get(key).ok_or_else(|| invalid(&format!("missing {key}")));
    let text = |key| field(key)?.to_str().ok_or_else(|| invalid(&format!("{key} must be UTF-8")));
    let repo = Path::new(field("--repo")?);
    let violation = |err: release::GuardError| (err.path, err.code, err.detail);
    if command == "check" && fields.len() == 3 {
        let verdict = release::check(repo, text("--base")?, text("--head")?).map_err(violation)?;
        Ok((u8::from(verdict.outcome != Outcome::Conforming), json!(verdict)))
    } else if command == "changelog-section" && fields.len() == 4 {
        let section = release::committed_section(repo, text("--commit")?, text("--path")?, text("--version")?).map_err(violation)?;
        Ok((0, json!({
            "schema_version": 1,
            "heading_start": section.heading_start, "heading_end": section.heading_end,
            "body_start": section.body_start, "body_end": section.body_end,
        })))
    } else {
        Err(invalid("expected check --repo DIR --base H --head SHA or changelog-section --repo DIR --commit SHA --path PATH --version VERSION"))
    }
}
