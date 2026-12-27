//! Writing payloads to files on the caller's side.
//!
//! Every file is written under a temporary name beside its destination and
//! renamed only when it is complete, so a destination either holds everything
//! or does not exist. Dropping a [`NewFile`] removes the temporary one, which is
//! also how an interruption cleans up.
//!
//! Payloads pass through in pieces. Memory use depends on neither the size of a
//! payload nor the number of messages.

use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use base64::write::EncoderWriter;
use observed_mqtt::model::{Coverage, Encoding, Message, Seq};
use observed_mqtt::profile::ProfileId;
use observed_mqtt::topic::TopicName;
use observed_mqtt::wire::{Answer, ExportQuery, MessageQuery};
use observed_mqtt::{Error, ErrorCode, OutputProblem, WarningCode};
use serde::Serialize;
use tempfile::NamedTempFile;

use crate::args::{ExportFormat, ExportPath};
use crate::execute::Caller;

/// What an export wrote.
#[derive(Debug, Serialize)]
pub struct ExportReceipt {
    pub profile: ProfileId,
    pub topic: TopicName,
    pub coverage: Coverage,
    pub rows: u64,
    /// The exported payloads' original size, before encoding.
    pub payload_bytes: u64,
    pub file_bytes: u64,
    pub destination: String,
}

/// What `message --save-to` wrote.
#[derive(Debug, Serialize)]
pub struct SaveReceipt {
    pub profile: ProfileId,
    pub id: Seq,
    pub file_bytes: u64,
    pub destination: String,
}

/// Write every message of the query's topic and window to a new file.
pub async fn export(
    caller: &Caller,
    mut query: ExportQuery,
    to: &ExportPath,
) -> Result<Answer<ExportReceipt>, Error> {
    let mut file = NewFile::create(&to.path)?;
    let mut warnings: Vec<WarningCode> = Vec::new();
    let (mut rows, mut payload_bytes) = (0, 0);
    if to.format == ExportFormat::Csv {
        file.put(CSV_HEADER.as_bytes())?;
    }
    let coverage = loop {
        let page = caller.answer(query.clone()).await?;
        for warning in page.warnings {
            if !warnings.contains(&warning) {
                warnings.push(warning);
            }
        }
        for message in &page.data.items {
            let (before, after) = match to.format {
                ExportFormat::Jsonl => json_line(&query.profile, message),
                ExportFormat::Csv => csv_row(&query.profile, message),
            };
            file.put(before.as_bytes())?;
            let copied = {
                let mut encoder = EncoderWriter::new(&mut file.writer, &STANDARD);
                let copied = copy_payload(caller, &query.profile, message, &mut encoder).await;
                copied.and_then(|()| encoder.finish().map(drop).map_err(Failure::Write))
            };
            copied.map_err(|failure| failure.at(&file.target))?;
            file.put(after.as_bytes())?;
            rows += 1;
            payload_bytes += message.payload.bytes;
        }
        query.cursor = page.data.next_cursor;
        if query.cursor.is_none() {
            break page.data.coverage;
        }
    };
    let destination = file.target.to_string_lossy().into_owned();
    let file_bytes = file.finish()?;
    let ExportQuery { profile, topic, .. } = query;
    let data =
        ExportReceipt { profile, topic, coverage, rows, payload_bytes, file_bytes, destination };
    Ok(Answer { data, warnings })
}

/// Write one message's original bytes to a new file.
pub async fn save(
    caller: &Caller,
    query: MessageQuery,
    path: &Path,
) -> Result<Answer<SaveReceipt>, Error> {
    let mut file = NewFile::create(path)?;
    let found = caller.answer(query.clone()).await?;
    copy_payload(caller, &query.profile, &found.data.message, &mut file.writer)
        .await
        .map_err(|failure| failure.at(&file.target))?;
    let destination = file.target.to_string_lossy().into_owned();
    let file_bytes = file.finish()?;
    let data = SaveReceipt { profile: query.profile, id: query.id, file_bytes, destination };
    Ok(Answer { data, warnings: found.warnings })
}

enum Failure {
    Read(Error),
    Write(io::Error),
}

impl Failure {
    fn at(self, target: &Path) -> Error {
        match self {
            Failure::Read(error) => error,
            Failure::Write(error) => Error::output(target, OutputProblem::from(&error)),
        }
    }
}

/// Copy a message's original bytes, asking for them only when its preview does
/// not already hold them all.
async fn copy_payload(
    caller: &Caller,
    profile: &ProfileId,
    message: &Message,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let view = &message.payload;
    if !view.truncated {
        let decoded;
        let bytes = match view.encoding {
            Encoding::Utf8 => view.payload.as_bytes(),
            Encoding::Base64 => {
                decoded = decode(&view.payload)?;
                &decoded
            }
        };
        if bytes.len() as u64 != view.bytes {
            return Err(incomplete());
        }
        return out.write_all(bytes).map_err(Failure::Write);
    }
    let mut offset = 0;
    while offset < view.bytes {
        let query = MessageQuery {
            profile: profile.clone(),
            id: message.seq,
            offset: Some(offset),
            length: None,
        };
        let range = caller.answer(query).await.map_err(Failure::Read)?.data.range;
        let range = range.filter(|range| range.offset == offset).ok_or_else(incomplete)?;
        let bytes = decode(&range.payload_b64)?;
        offset += bytes.len() as u64;
        // Anything else would skip bytes, repeat them, or never end.
        let next = (offset < view.bytes).then_some(offset);
        if bytes.is_empty() || offset > view.bytes || range.next_offset != next {
            return Err(incomplete());
        }
        out.write_all(&bytes).map_err(Failure::Write)?;
    }
    Ok(())
}

fn decode(payload: &str) -> Result<Vec<u8>, Failure> {
    STANDARD.decode(payload).map_err(|_| incomplete())
}

fn incomplete() -> Failure {
    let message = "the daemon did not send the payload it announced";
    Failure::Read(Error::new(ErrorCode::DaemonIncompatible, message))
}

/// A file that does not have its name yet.
struct NewFile {
    writer: BufWriter<NamedTempFile>,
    target: PathBuf,
}

impl NewFile {
    fn create(target: &Path) -> Result<Self, Error> {
        // Only an early answer. `finish` is what protects an existing file.
        if target.symlink_metadata().is_ok() {
            return Err(Error::output(target, OutputProblem::Exists));
        }
        let directory = match target.parent() {
            Some(parent) if parent != Path::new("") => parent,
            _ => Path::new("."),
        };
        let file = tempfile::Builder::new()
            .prefix(".mqtt-")
            .suffix(".partial")
            .tempfile_in(directory)
            .map_err(|error| Error::output(target, OutputProblem::from(&error)))?;
        Ok(Self { writer: BufWriter::new(file), target: target.to_path_buf() })
    }

    fn put(&mut self, bytes: &[u8]) -> Result<(), Error> {
        self.writer.write_all(bytes).map_err(|error| Failure::Write(error).at(&self.target))
    }

    /// Give the file its name, unless something has taken it meanwhile. Returns
    /// the file's size.
    fn finish(self) -> Result<u64, Error> {
        let Self { writer, target } = self;
        let finish = || {
            let file = writer.into_inner().map_err(io::IntoInnerError::into_error)?;
            file.as_file().sync_all()?;
            let size = file.as_file().metadata()?.len();
            file.persist_noclobber(&target).map_err(|error| error.error)?;
            Ok(size)
        };
        finish().map_err(|error: io::Error| Error::output(&target, OutputProblem::from(&error)))
    }
}

/// The columns of a JSONL record that come before its payload.
#[derive(Serialize)]
struct Columns<'a> {
    profile: &'a ProfileId,
    seq: Seq,
    topic: &'a TopicName,
    received_at: String,
    qos: i64,
    retained: bool,
    dup: bool,
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("plain data serializes")
}

/// A record in two halves, to write around its payload.
fn json_line(profile: &ProfileId, message: &Message) -> (String, String) {
    let mut before = json(&Columns {
        profile,
        seq: message.seq,
        topic: &message.topic,
        received_at: message.received_at.to_string(),
        qos: message.qos.into(),
        retained: message.retained,
        dup: message.dup,
    });
    before.pop();
    before.push_str(",\"payload_b64\":\"");
    let properties = message.properties.as_ref().map(json);
    (before, format!("\",\"props_json\":{}}}\n", json(&properties)))
}

const CSV_HEADER: &str =
    "profile,seq,topic,topic_b64,received_at,qos,retained,dup,payload_b64,props_json\r\n";

/// A row in two halves, to write around its payload.
fn csv_row(profile: &ProfileId, message: &Message) -> (String, String) {
    let topic = message.topic.as_str();
    let before = format!(
        "{profile},{},{},{},{},{},{},{},",
        message.seq,
        csv_cell(&display_cell(topic)),
        STANDARD.encode(topic),
        message.received_at,
        i64::from(message.qos),
        message.retained,
        message.dup,
    );
    let properties = message.properties.as_ref().map(json).unwrap_or_default();
    (before, format!(",{}\r\n", csv_cell(&properties)))
}

/// Text that a spreadsheet shows instead of running it as a formula. This
/// changes the text, so the exact topic has a column of its own.
fn display_cell(text: &str) -> String {
    let runs = ['=', '+', '-', '@', '\t', '\r', '\n', '＝', '＋', '－', '＠'];
    if text.starts_with(runs) { format!("'{text}") } else { text.to_string() }
}

/// RFC 4180 quoting.
fn csv_cell(text: &str) -> String {
    if text.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}
