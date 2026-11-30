//! Reading planned candidates: bounded, non-blocking, and never quoting text.
//!
//! A file is checked before it is opened, so a directory, FIFO, or socket is
//! refused without blocking, and one over [`MAX_CONFIG_FILE_BYTES`] without
//! reading it. On Unix the file is opened non-blocking and checked again
//! through its handle, since it can change between the two checks. A missing
//! file (or a missing directory on its path) is simply absent.
//!
//! Every reason recorded for a skipped candidate is built here from a
//! position or an error kind; parser messages are never passed on, because
//! some quote the text they failed on.

use std::io::Read;
use std::path::Path;

use serde_json::Value;

use crate::json_duplicates::DuplicateScan;
use crate::provider::Provider;

use super::plan::{Candidate, Extract, Format, Planned};
use super::{
    DefaultModelLookup, DefaultModelOutcome, DefaultModelSource, DefaultModelSpec, MAX_CONFIG_FILE_BYTES,
    UnreadableConfig, UnreadableConfigKind,
};

/// Why one candidate could not be used.
type Skip = (UnreadableConfigKind, String);

pub(super) fn resolve(provider: Provider, spec: &DefaultModelSpec, planned: Planned<'_>) -> DefaultModelLookup {
    let mut unreadable: Vec<UnreadableConfig> = planned
        .issues
        .into_iter()
        .map(|(source, kind, reason)| UnreadableConfig { provider, source, kind, reason })
        .collect();
    let mut skip = |source: &DefaultModelSource, (kind, reason): Skip| {
        unreadable.push(UnreadableConfig { provider, source: source.clone(), kind, reason });
    };

    let found = match spec.extract {
        Extract::Paths(paths) => planned.candidates.iter().find_map(|candidate| {
            match load(candidate).and_then(|root| root.map(|root| model_at(&root, paths)).transpose()) {
                Ok(Some(Some(model))) => Some((model, candidate.source.clone())),
                Ok(_) => None,
                Err(problem) => {
                    skip(&candidate.source, problem);
                    None
                }
            }
        }),
        Extract::PiMerge => pi_merge(&planned.candidates, &mut skip),
    };

    let outcome = match found {
        Some((model, source)) => DefaultModelOutcome::Found { model, source },
        None => match unreadable.first() {
            Some(first) => DefaultModelOutcome::Unreadable {
                source: first.source.clone(),
                kind: first.kind,
                reason: first.reason.clone(),
            },
            None => DefaultModelOutcome::NotConfigured,
        },
    };
    DefaultModelLookup { outcome, unreadable }
}

/// Pi's two settings merged across its files, each from the first file that
/// sets it. The second file is read only while one is still missing. A model
/// without its provider's prefix gets it, which `pi --model` accepts.
fn pi_merge(
    candidates: &[Candidate<'_>],
    skip: &mut impl FnMut(&DefaultModelSource, Skip),
) -> Option<(String, DefaultModelSource)> {
    let mut model: Option<(String, DefaultModelSource)> = None;
    let mut provider: Option<String> = None;
    for candidate in candidates {
        if model.is_some() && provider.is_some() {
            break;
        }
        let fields = load(candidate).and_then(|root| {
            root.map(|root| Ok((model_at(&root, &[&["defaultModel"]])?, model_at(&root, &[&["defaultProvider"]])?)))
                .transpose()
        });
        match fields {
            Ok(Some((found_model, found_provider))) => {
                if model.is_none() {
                    model = found_model.map(|found| (found, candidate.source.clone()));
                }
                provider = provider.or(found_provider);
            }
            Ok(None) => {}
            Err(problem) => skip(&candidate.source, problem),
        }
    }
    let (model, source) = model?;
    match provider {
        Some(provider) if !model.starts_with(&format!("{provider}/")) => Some((format!("{provider}/{model}"), source)),
        _ => Some((model, source)),
    }
}

/// The first key path holding text names the model. An absent or `null`
/// key, or blank text, passes to the next path; any other type is the
/// candidate's error.
fn model_at(root: &Value, paths: &[&[&str]]) -> Result<Option<String>, Skip> {
    match root {
        Value::Object(_) => {}
        // An empty YAML file, or a literal `null`, sets nothing.
        Value::Null => return Ok(None),
        _ => return Err(invalid_type("the document is not an object")),
    }
    'paths: for path in paths {
        let mut value = root;
        for (depth, key) in path.iter().enumerate() {
            match value.get(key) {
                None | Some(Value::Null) => continue 'paths,
                Some(next) => {
                    let last = depth + 1 == path.len();
                    if !last && !next.is_object() {
                        return Err(invalid_type(&format!("`{}` is not an object", path[..=depth].join("."))));
                    }
                    value = next;
                }
            }
        }
        match value {
            Value::String(text) if !text.trim().is_empty() => return Ok(Some(text.trim().to_string())),
            Value::String(_) => {}
            _ => return Err(invalid_type(&format!("`{}` is not text", path.join(".")))),
        }
    }
    Ok(None)
}

fn invalid_type(reason: &str) -> Skip {
    (UnreadableConfigKind::InvalidType, reason.to_string())
}

/// A candidate's parsed document; `None` when it does not exist.
fn load(candidate: &Candidate<'_>) -> Result<Option<Value>, Skip> {
    let text = match (candidate.inline, &candidate.source) {
        (Some(text), _) => {
            if text.len() as u64 > MAX_CONFIG_FILE_BYTES {
                return Err(too_large());
            }
            std::borrow::Cow::Borrowed(text)
        }
        (None, DefaultModelSource::File(path)) => match read_bounded(path)? {
            Some(text) => std::borrow::Cow::Owned(text),
            None => return Ok(None),
        },
        (None, DefaultModelSource::Env(_)) => return Ok(None),
    };
    parse(text.trim_start_matches('\u{feff}'), candidate.format).map(Some)
}

fn too_large() -> Skip {
    (UnreadableConfigKind::TooLarge, "larger than 1 MiB".to_string())
}

/// The file's text, `None` when it does not exist.
fn read_bounded(path: &Path) -> Result<Option<String>, Skip> {
    let io = |error: std::io::Error| (UnreadableConfigKind::Io, format!("could not be read: {}", error.kind()));
    let metadata = match std::fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if is_absent(&error) => return Ok(None),
        Err(error) => return Err(io(error)),
    };
    check_regular(&metadata)?;
    let file = match open_nonblocking(path) {
        Ok(file) => file,
        Err(error) if is_absent(&error) => return Ok(None),
        Err(error) => return Err(io(error)),
    };
    // The path may have been replaced between the check and the open.
    check_regular(&file.metadata().map_err(io)?)?;
    let mut bytes = Vec::new();
    file.take(MAX_CONFIG_FILE_BYTES + 1).read_to_end(&mut bytes).map_err(io)?;
    if bytes.len() as u64 > MAX_CONFIG_FILE_BYTES {
        return Err(too_large());
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| (UnreadableConfigKind::Parse, "not UTF-8 text".to_string()))
}

fn check_regular(metadata: &std::fs::Metadata) -> Result<(), Skip> {
    if !metadata.is_file() {
        return Err((UnreadableConfigKind::NotAFile, "not a regular file".to_string()));
    }
    if metadata.len() > MAX_CONFIG_FILE_BYTES {
        return Err(too_large());
    }
    Ok(())
}

fn is_absent(error: &std::io::Error) -> bool {
    matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory)
}

#[cfg(unix)]
fn open_nonblocking(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path)
}

#[cfg(not(unix))]
fn open_nonblocking(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::File::open(path)
}

fn parse(text: &str, format: Format) -> Result<Value, Skip> {
    let at = |what: &str, offset: Option<usize>| {
        let reason = match offset {
            Some(offset) => {
                let (line, column) = line_column(text, offset);
                format!("{what} (line {line}, column {column})")
            }
            None => what.to_string(),
        };
        (UnreadableConfigKind::Parse, reason)
    };
    match format {
        Format::Json => {
            let syntax = |error: serde_json::Error| {
                (UnreadableConfigKind::Parse, format!("not valid JSON (line {}, column {})", error.line(), error.column()))
            };
            if let DuplicateScan(Some(duplicate)) = serde_json::from_str::<DuplicateScan>(text).map_err(syntax)? {
                return Err(at("a key is repeated", biscuit_file::locate_json(text, &duplicate.pointer)));
            }
            serde_json::from_str(text).map_err(syntax)
        }
        Format::Jsonc => {
            let parsed = biscuit_file::Json5::from_str(text)
                .map_err(|_| at("not valid JSON with comments", biscuit_file::json5_parse_error_offset(text)))?;
            if let Ok(DuplicateScan(Some(duplicate))) = parsed.deserialize_raw::<DuplicateScan>() {
                return Err(at("a key is repeated", biscuit_file::locate_json5(text, &duplicate.pointer)));
            }
            Ok(parsed.as_json_value().clone())
        }
        Format::Toml => toml::from_str::<Value>(text)
            .map_err(|error| at("not valid TOML", error.span().map(|span| span.start))),
        Format::Yaml => {
            // `serde_yaml_ng::Value` refuses a repeated key and a second document.
            let yaml: serde_yaml_ng::Value = serde_yaml_ng::from_str(text)
                .map_err(|error| at("not valid YAML", error.location().map(|location| location.index())))?;
            serde_json::to_value(yaml)
                .map_err(|_| (UnreadableConfigKind::InvalidType, "a key is not text".to_string()))
        }
    }
}

/// 1-based line and column (in characters) of byte `offset` in `text`.
fn line_column(text: &str, offset: usize) -> (usize, usize) {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &text[..offset];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |last| last.chars().count()) + 1;
    (line, column)
}
