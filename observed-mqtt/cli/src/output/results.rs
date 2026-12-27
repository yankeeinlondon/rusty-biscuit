//! What each result looks like to a person.

use biscuit_terminal::utils::block_constraint::{split_at_visible_width, visible_width};
use observed_mqtt::{ErrorCode, WarningCode};
use observed_mqtt::model::{
    Connection, ConnectionPage, ConnectionState, ControlOutcome, ControlReceipt, Coverage, Cursor, Encoding, Gap, Grant, Message,
    MessageDetail, Page, PayloadView, Receipt, ReloadOutcome, ReloadReceipt, Silence, SilentTopic, Stats, Status, StopReason, TopicPage,
    WatchBatch,
};
use observed_mqtt::profile::ProfileId;
use observed_mqtt::time::Timestamp;
use renderable::tree::{ColumnAlign, RenderNode};
use serde::Serialize;
use unicode_width::UnicodeWidthStr as _;

use super::text::{visible, visible_lines};
use super::{Present, View};
use crate::export::{ExportReceipt, SaveReceipt};

/// The most columns a payload gets in a list of messages without `-v`.
const EXCERPT: u32 = 80;

/// The fewest columns worth giving a payload in a table.
const USEFUL_EXCERPT: u32 = 24;

const LEFT: ColumnAlign = ColumnAlign::Left;
const RIGHT: ColumnAlign = ColumnAlign::Right;

fn text(value: impl Into<String>) -> RenderNode {
    RenderNode::text(value)
}

pub fn paragraph(value: impl Into<String>) -> RenderNode {
    RenderNode::paragraph(vec![text(value)])
}

/// Whether terminals disagree about the width of `text`: some draw joined emoji
/// as one character, and others as their parts.
fn is_ambiguous(text: &str) -> bool {
    u32::try_from(text.width()) != Ok(visible_width(text))
}

/// Rows as a table, or as a list of records where a table would be too wide or
/// its borders could not be aligned.
fn table(view: &View<'_>, columns: &[(&str, ColumnAlign)], rows: impl IntoIterator<Item = Vec<String>>) -> RenderNode {
    let rows: Vec<Vec<String>> = rows.into_iter().collect();
    let is_unfit = |available| {
        table_width(columns, &rows) > available || rows.iter().flatten().any(|cell| is_ambiguous(cell))
    };
    if view.columns.is_some_and(is_unfit) {
        let records = rows.into_iter().map(|cells| {
            let named = columns.iter().map(|(name, _)| *name).zip(cells).filter(|(_, cell)| !cell.is_empty());
            let mut named = named.collect::<Vec<_>>().into_iter();
            let title = named.next().map(|(name, value)| RenderNode::paragraph(fact(name, &value)));
            RenderNode::list_item(None, title.into_iter().chain([facts(named.collect())]).collect())
        });
        return RenderNode::list(false, None, records.collect());
    }
    let row = |cells: Vec<RenderNode>| {
        RenderNode::table_row(cells.into_iter().map(|cell| RenderNode::table_cell(vec![cell])).collect())
    };
    let mut lines = vec![row(columns.iter().map(|(name, _)| text(*name)).collect())];
    lines.extend(rows.into_iter().map(|cells| row(cells.into_iter().map(text).collect())));
    RenderNode::table(columns.iter().map(|(_, align)| *align).collect(), lines)
}

/// The width of a table whose cells do not wrap. Each column adds a border and
/// a space on both sides, and the table one more border.
fn table_width(columns: &[(&str, ColumnAlign)], rows: &[Vec<String>]) -> u32 {
    let widest = |(index, (name, _)): (usize, &(&str, ColumnAlign))| {
        let cells = rows.iter().map(|row| visible_width(&row[index]));
        cells.max().unwrap_or(0).max(visible_width(name)) + 3
    };
    columns.iter().enumerate().map(widest).sum::<u32>() + 1
}

/// One `name: value` line.
pub fn facts_line(name: &str, value: &str) -> RenderNode {
    RenderNode::paragraph(fact(name, value))
}

fn fact(name: &str, value: &str) -> Vec<RenderNode> {
    vec![RenderNode::strong(vec![text(name)]), text(format!(": {value}"))]
}

/// Facts as a list of `name: value` lines.
fn facts(entries: Vec<(&str, String)>) -> RenderNode {
    let items = entries.into_iter().map(|(name, value)| {
        RenderNode::list_item(None, vec![RenderNode::paragraph(fact(name, &value))])
    });
    RenderNode::list(false, None, items.collect())
}

/// The name a value has in data output, as words.
fn words(value: &impl Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(name)) => name.replace('_', " "),
        _ => String::new(),
    }
}

fn plural(count: u64, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn yes_no(value: bool) -> String {
    if value { "yes" } else { "no" }.to_string()
}

fn size(bytes: u64) -> String {
    let mut value = bytes as f64;
    let mut unit = "B";
    for larger in ["KiB", "MiB", "GiB", "TiB"] {
        if value < 1024.0 {
            break;
        }
        value /= 1024.0;
        unit = larger;
    }
    if unit == "B" { format!("{bytes} B") } else { format!("{value:.1} {unit}") }
}

fn duration(seconds: u64) -> String {
    let parts = [(seconds / 86_400, "d"), (seconds / 3_600 % 24, "h"), (seconds / 60 % 60, "m"), (seconds % 60, "s")];
    // Two units say enough; the first is the largest that is not zero.
    let first = parts.iter().position(|(count, _)| *count > 0).unwrap_or(3);
    let shown = parts[first..].iter().take(2).filter(|(count, _)| *count > 0);
    let shown: Vec<String> = shown.map(|(count, unit)| format!("{count}{unit}")).collect();
    if shown.is_empty() { "under 1s".to_string() } else { shown.join(" ") }
}

fn time(instant: Option<Timestamp>, absent: &str) -> String {
    instant.map_or_else(|| absent.to_string(), |instant| instant.to_string())
}

/// What a missing message means in this result, said every time.
fn coverage(profile: &ProfileId, coverage: Coverage, view: &View<'_>) -> Vec<RenderNode> {
    let meaning = match coverage {
        Coverage::Complete => "complete. mqttd was subscribed the whole time.",
        Coverage::Partial => {
            "partial. mqttd was not subscribed to all of this the whole time, so messages may be missing."
        }
        Coverage::Unknown => {
            "unknown. mqttd was not subscribed to this, so finding nothing says nothing about the device."
        }
    };
    let mut nodes = vec![RenderNode::paragraph(fact("Coverage", meaning))];
    if view.warnings.contains(&WarningCode::HistoryPruned) {
        nodes.push(paragraph("Older messages have expired and are not included."));
    }
    if view.warnings.contains(&WarningCode::CoverageGap) {
        nodes.push(RenderNode::paragraph(vec![
            text("To see when messages may have been missed, run "),
            RenderNode::inline_code(format!("mqtt gaps --profile {profile}")),
            text("."),
        ]));
    }
    nodes
}

/// How to get the next page. The cursor has a block of its own, which is easy to
/// copy.
fn more(cursor: Option<&Cursor>) -> Vec<RenderNode> {
    let Some(cursor) = cursor else { return Vec::new() };
    vec![
        paragraph("There is more. Repeat the command with the same options and add:"),
        RenderNode::code(Some("text".to_string()), None, format!("--cursor {cursor}")),
    ]
}

/// Say that a list is empty, or only this page of it.
fn nothing(what: &str, cursor: Option<&Cursor>) -> RenderNode {
    paragraph(match cursor {
        Some(_) => format!("No {what} on this page yet."),
        None => format!("No {what}."),
    })
}

/// The start of a payload on one line of at most `limit` columns, and whether
/// something is missing from it.
fn excerpt(payload: &PayloadView, limit: Option<u32>) -> (String, bool) {
    if payload.bytes == 0 {
        return ("(empty)".to_string(), false);
    }
    let shown = visible(&payload.payload);
    let shown = match payload.encoding {
        Encoding::Utf8 => shown,
        Encoding::Base64 => format!("base64: {shown}"),
    };
    let fits = limit.is_none_or(|limit| visible_width(&shown) <= limit);
    if fits && !payload.truncated {
        return (shown, false);
    }
    let start = match limit {
        Some(limit) => split_at_visible_width(&shown, limit.saturating_sub(2)).0,
        None => shown,
    };
    (format!("{start} …"), true)
}

fn flags(message: &Message) -> String {
    let mut flags = vec![format!("qos {}", i64::from(message.qos))];
    if message.retained {
        flags.push("retained".to_string());
    }
    if message.dup {
        flags.push("dup".to_string());
    }
    flags.join(", ")
}

fn messages(profile: &ProfileId, items: &[Message], view: &View<'_>) -> Vec<RenderNode> {
    let mut columns = vec![("ID", RIGHT), ("Received", LEFT), ("Topic", LEFT), ("Flags", LEFT), ("Size", RIGHT)];
    if view.verbose {
        columns.push(("Connection", RIGHT));
    }
    let mut rows: Vec<Vec<String>> = items
        .iter()
        .map(|message| {
            let mut cells = vec![
                message.seq.to_string(),
                message.received_at.to_string(),
                visible(message.topic.as_str()),
                flags(message),
                size(message.payload.bytes),
            ];
            if view.verbose {
                cells.push(message.generation.map(|generation| generation.to_string()).unwrap_or_default());
            }
            cells
        })
        .collect();

    // A payload takes what the other columns leave, unless that is too little
    // to be useful. Then the rows become records.
    let left = view.columns.map(|available| available.saturating_sub(table_width(&columns, &rows) + 3));
    let limit = left.filter(|left| *left >= USEFUL_EXCERPT).unwrap_or(EXCERPT).min(EXCERPT);
    let limit = (!view.verbose).then_some(limit);
    let mut cut = None;
    for (row, message) in rows.iter_mut().zip(items) {
        let (shown, is_cut) = excerpt(&message.payload, limit);
        row.push(shown);
        if is_cut && cut.is_none() {
            cut = Some(message.seq);
        }
    }
    columns.push(("Payload", LEFT));

    let mut nodes = vec![table(view, &columns, rows)];
    if let Some(seq) = cut {
        nodes.push(RenderNode::paragraph(vec![
            text("… marks a payload that is only partly shown. To see more, run "),
            RenderNode::inline_code(format!("mqtt message --profile {profile} {seq}")),
            text("."),
        ]));
    }
    nodes
}

impl Present for Page<Message> {
    fn present(&self, view: &View<'_>) -> Vec<RenderNode> {
        let mut nodes = Vec::new();
        if self.items.is_empty() {
            nodes.push(nothing("messages", self.next_cursor.as_ref()));
        } else {
            nodes.extend(messages(&self.profile, &self.items, view));
        }
        nodes.extend(coverage(&self.profile, self.coverage, view));
        nodes.extend(more(self.next_cursor.as_ref()));
        nodes
    }
}

impl Present for WatchBatch {
    fn present(&self, view: &View<'_>) -> Vec<RenderNode> {
        let mut nodes = Vec::new();
        if !self.items.is_empty() {
            nodes.extend(messages(&self.profile, &self.items, view));
        }
        let received = plural(self.items.len() as u64, "message", "messages");
        nodes.push(paragraph(match self.stop {
            StopReason::Count => format!("{received}, as many as asked for."),
            StopReason::Deadline => format!("{received} before the time ran out."),
            StopReason::PageLimit => format!("{received}. The next one does not fit in this answer."),
            StopReason::Gap => format!("{received}. Then came a gap: messages have expired unseen."),
        }));
        nodes.extend(coverage(&self.profile, self.coverage, view));
        nodes.push(RenderNode::paragraph(vec![
            text("To continue without missing any, add "),
            RenderNode::inline_code(format!("--after-seq {}", self.resume_seq)),
            text("."),
        ]));
        nodes
    }
}

impl Present for MessageDetail {
    fn present(&self, _: &View<'_>) -> Vec<RenderNode> {
        let message = &self.message;
        let payload = &message.payload;
        let mut entries = vec![
            ("ID", message.seq.to_string()),
            ("Profile", self.profile.to_string()),
            ("Topic", visible(message.topic.as_str())),
            ("Received", message.received_at.to_string()),
            ("Flags", flags(message)),
            ("Size", plural(payload.bytes, "byte", "bytes")),
        ];
        if let Some(generation) = message.generation {
            entries.push(("Connection", generation.to_string()));
        }
        if let Some(properties) = &message.properties {
            let mut property = |name, value: Option<String>| {
                entries.extend(value.map(|value| (name, visible(&value))));
            };
            property("Content type", properties.content_type.clone());
            property("Marked as text", properties.payload_is_utf8.map(yes_no));
            property("Expires after", properties.expiry_seconds.map(|seconds| format!("{seconds} s")));
            property("Response topic", properties.response_topic.clone());
            property("Correlation data (base64)", properties.correlation_data_b64.clone());
            let ids: Vec<String> = properties.subscription_ids.iter().map(u32::to_string).collect();
            property("Subscription IDs", (!ids.is_empty()).then(|| ids.join(", ")));
            for pair in &properties.user_properties {
                property("User property", Some(format!("{} = {}", pair.name, pair.value)));
            }
        }
        let mut nodes = vec![facts(entries)];

        let block = |value: String| RenderNode::code(Some("text".to_string()), None, value);
        if let Some(range) = &self.range {
            let end = range.next_offset.unwrap_or(payload.bytes);
            nodes.push(paragraph(format!("Payload bytes {} to {end}, as base64:", range.offset)));
            nodes.push(block(range.payload_b64.clone()));
            if let Some(next) = range.next_offset {
                nodes.push(RenderNode::paragraph(vec![
                    text("For the next bytes, use "),
                    RenderNode::inline_code(format!("--offset {next}")),
                    text("."),
                ]));
            }
            return nodes;
        }
        if payload.bytes == 0 {
            nodes.push(paragraph("The payload is empty."));
            return nodes;
        }
        nodes.push(paragraph(match (payload.encoding, payload.truncated) {
            (Encoding::Utf8, false) => "Payload:",
            (Encoding::Utf8, true) => "Start of the payload:",
            (Encoding::Base64, false) => "Payload, as base64:",
            (Encoding::Base64, true) => "Start of the payload, as base64:",
        }));
        nodes.push(block(visible_lines(&payload.payload)));
        if payload.truncated {
            nodes.push(RenderNode::paragraph(vec![
                text("To get the rest, add "),
                RenderNode::inline_code("--save-to FILE"),
                text("."),
            ]));
        }
        nodes
    }
}

impl Present for TopicPage {
    fn present(&self, view: &View<'_>) -> Vec<RenderNode> {
        let page = &self.page;
        let mut nodes = Vec::new();
        if page.items.is_empty() {
            nodes.push(nothing("topics", page.next_cursor.as_ref()));
        } else {
            let columns =
                [("Topic", LEFT), ("Messages", RIGHT), ("Last ID", RIGHT), ("Last seen", LEFT), ("Last live", LEFT)];
            nodes.push(table(view, &columns, page.items.iter().map(|topic| {
                vec![
                    visible(topic.topic.as_str()),
                    topic.count.to_string(),
                    topic.last_seq.to_string(),
                    topic.last_seen.to_string(),
                    time(topic.last_live, "never"),
                ]
            })));
        }
        if !self.branches.is_empty() {
            nodes.push(paragraph("Totals of the topics above:"));
            let columns = [("Branch", LEFT), ("Topics", RIGHT), ("Messages", RIGHT)];
            nodes.push(table(view, &columns, self.branches.iter().map(|branch| {
                vec![visible(branch.prefix.as_str()), branch.topics.to_string(), branch.messages.to_string()]
            })));
        }
        nodes.extend(coverage(&page.profile, page.coverage, view));
        nodes.extend(more(page.next_cursor.as_ref()));
        nodes
    }
}

impl Present for Page<SilentTopic> {
    fn present(&self, view: &View<'_>) -> Vec<RenderNode> {
        let mut nodes = Vec::new();
        if self.items.is_empty() {
            nodes.push(nothing("silent topics", self.next_cursor.as_ref()));
        } else {
            let columns = [("Topic", LEFT), ("Finding", LEFT), ("Last live", LEFT)];
            nodes.push(table(view, &columns, self.items.iter().map(|topic| {
                let finding = match topic.status {
                    Silence::Silent => "silent",
                    Silence::RetainedOnly => "only ever replayed by the broker",
                    Silence::Uncertain => "uncertain: a message may have been missed",
                };
                vec![visible(topic.topic.as_str()), finding.to_string(), time(topic.last_live, "never")]
            })));
        }
        nodes.extend(coverage(&self.profile, self.coverage, view));
        nodes.extend(more(self.next_cursor.as_ref()));
        nodes
    }
}

impl Present for Page<Gap> {
    fn present(&self, view: &View<'_>) -> Vec<RenderNode> {
        let mut nodes = Vec::new();
        if self.items.is_empty() {
            nodes.push(nothing("gaps", self.next_cursor.as_ref()));
        } else {
            let columns = [
                ("Reason", LEFT), ("Filter", LEFT), ("Start", LEFT), ("End", LEFT),
                ("Lasted", RIGHT), ("Lost", RIGHT),
            ];
            nodes.push(table(view, &columns, self.items.iter().map(|gap| {
                let about = if gap.uncertain { "about " } else { "" };
                let lasted = gap.end.map(|end| (end.as_micros() - gap.start.as_micros()).max(0) / 1_000_000);
                let lasted = lasted.map(|seconds| format!("{about}{}", duration(seconds.unsigned_abs())));
                vec![
                    words(&gap.reason),
                    gap.filter.as_ref().map_or_else(|| "all".to_string(), |filter| visible(filter.as_str())),
                    gap.start.to_string(),
                    time(gap.end, "still open"),
                    lasted.unwrap_or_default(),
                    gap.lost_count.map_or_else(|| "unknown".to_string(), |count| count.to_string()),
                ]
            })));
        }
        nodes.extend(more(self.next_cursor.as_ref()));
        nodes
    }
}

impl Present for Stats {
    fn present(&self, view: &View<'_>) -> Vec<RenderNode> {
        let mut nodes = vec![facts(vec![
            ("From", self.window.since.to_string()),
            ("Until", self.window.until.to_string()),
            ("Messages", self.messages.to_string()),
            ("Payload", size(self.payload_bytes)),
            ("Retained", self.retained.to_string()),
            ("Marked as duplicate", self.duplicates.to_string()),
            ("First received", time(self.first_received, "none")),
            ("Last received", time(self.last_received, "none")),
        ])];
        if self.next_cursor.is_some() {
            nodes.push(paragraph("These totals cover only part of the time range so far."));
        }
        nodes.extend(coverage(&self.profile, self.coverage, view));
        nodes.extend(more(self.next_cursor.as_ref()));
        nodes
    }
}

impl Present for ConnectionPage {
    fn present(&self, view: &View<'_>) -> Vec<RenderNode> {
        let mut nodes = Vec::new();
        if self.items.is_empty() {
            nodes.push(nothing("connections", self.next_cursor.as_ref()));
        }
        for connection in &self.items {
            nodes.extend(connection_nodes(connection, view));
        }
        nodes.extend(more(self.next_cursor.as_ref()));
        nodes
    }
}

fn connection_nodes(connection: &Connection, view: &View<'_>) -> Vec<RenderNode> {
    let state = match connection.state {
        ConnectionState::Degraded => "degraded: connected, but not every subscription was accepted".to_string(),
        ConnectionState::Backoff => "waiting to try again".to_string(),
        state => words(&state),
    };
    let mut entries = vec![
        ("Profile", connection.profile.to_string()),
        ("State", state),
        ("Broker", format!("MQTT {} over {}", words(&connection.protocol), connection.transport.as_str())),
        ("Reconnects", connection.reconnects.to_string()),
    ];
    if let Some(error) = &connection.last_error {
        entries.push(("Last error", visible(&error.to_string())));
    }
    let columns = [("Filter", LEFT), ("Asked for", LEFT), ("Broker's answer", LEFT)];
    let filters = connection.filters.iter().map(|filter| {
        let grant = match filter.grant {
            Grant::Pending => "none yet".to_string(),
            Grant::Granted { qos } => format!("accepted with qos {}", i64::from(qos)),
            Grant::Refused { reason_code } => format!("refused with code {reason_code}"),
        };
        vec![visible(filter.filter.as_str()), format!("qos {}", i64::from(filter.requested_qos)), grant]
    });
    let mut nodes = vec![facts(entries), table(view, &columns, filters)];
    let is_refused = connection.last_error.as_ref().is_some_and(|error| error.code() == ErrorCode::BrokerRejected);
    if is_refused && !matches!(connection.state, ConnectionState::Ready | ConnectionState::Disabled) {
        nodes.push(RenderNode::paragraph(vec![
            text("If the login is wrong or lacks a permission, change it with "),
            RenderNode::inline_code(format!("mqtt connect --edit {}", connection.profile)),
            text("."),
        ]));
    }
    nodes
}

impl Present for Status {
    fn present(&self, view: &View<'_>) -> Vec<RenderNode> {
        let storage = &self.storage;
        let entries = vec![
            ("Ready", yes_no(self.ready)),
            ("Brokers ready", self.profiles_ready.to_string()),
            ("Version", visible(&self.version)),
            ("Running for", duration(self.uptime_seconds)),
            ("Archive can be written", yes_no(storage.writable)),
            ("Payloads stored", format!("{} of at most {}", size(storage.payload_bytes), size(storage.payload_budget_bytes))),
            ("Archive files", size(storage.file_bytes)),
            ("Free disk space", size(storage.free_bytes)),
            ("Waiting to be stored", format!("{}, {}", plural(self.queue.messages, "message", "messages"), size(self.queue.bytes))),
            ("Open gaps", self.active_gaps.to_string()),
            ("Last stored", time(self.last_commit, "nothing yet")),
        ];
        let mut nodes = vec![facts(entries)];
        if self.idle {
            nodes.push(paragraph("No broker is enabled, so there is nothing to collect."));
        } else if !self.ready {
            nodes.push(RenderNode::paragraph(vec![
                text("To see which broker is not ready, run "),
                RenderNode::inline_code("mqtt connections"),
                text(". A broker that refuses the login needs "),
                RenderNode::inline_code("mqtt connect --edit NAME"),
                text("."),
            ]));
        }
        if let Some(receipt) = &self.receipt {
            nodes.extend(receipt.present(view));
        }
        nodes
    }
}

/// What an outcome shows, and what it does not.
fn meaning(outcome: ControlOutcome) -> &'static str {
    match outcome {
        ControlOutcome::Pending => "pending. mqttd is still working on it.",
        ControlOutcome::SessionRequested => "requested. The connection may take a moment.",
        ControlOutcome::Disconnected => "disconnected. mqttd collects nothing from this broker until you connect it again.",
        ControlOutcome::Sent => "sent. Nothing confirms that the broker has it, or that a device acted on it.",
        ControlOutcome::Acknowledged => "acknowledged. The broker has it. This does not show that a device acted on it.",
        ControlOutcome::AcknowledgedNoSubscribers => "acknowledged. The broker has it, but nobody is subscribed to this topic.",
        ControlOutcome::Rejected => "rejected. Nothing was changed.",
        ControlOutcome::Unknown => "unknown. It may or may not have happened. Check the device before you repeat it.",
    }
}

impl Present for ControlReceipt {
    fn present(&self, _: &View<'_>) -> Vec<RenderNode> {
        let mut entries = vec![
            ("Outcome", meaning(self.outcome).to_string()),
            ("Action", self.action.wire_name().replace('_', "-")),
            ("Profile", self.profile.to_string()),
        ];
        if let Some(topic) = &self.topic {
            entries.push(("Topic", visible(topic.as_str())));
        }
        entries.push(("Started", self.started_at.to_string()));
        entries.push(("Finished", time(self.finished_at, "not yet")));
        entries.push(("Request ID", self.request_id.to_string()));
        vec![facts(entries)]
    }
}

impl Present for ReloadReceipt {
    fn present(&self, _: &View<'_>) -> Vec<RenderNode> {
        let outcome = match self.outcome {
            ReloadOutcome::Pending => "pending. mqttd is still working on it.",
            ReloadOutcome::Applied => "applied. The configuration is in use.",
            ReloadOutcome::RestartRequired => "restart required. Nothing was applied.",
            ReloadOutcome::Failed => "failed. The previous settings stayed in use.",
            ReloadOutcome::Unknown => "unknown. mqttd stopped before it was done, and has read the configuration again since.",
        };
        let mut entries = vec![("Outcome", outcome.to_string()), ("Action", "reload".to_string())];
        if let Some(result) = &self.result {
            let restart = result.restart.iter().map(ToString::to_string).collect();
            let names = |profiles: &[ProfileId]| profiles.iter().map(ToString::to_string).collect();
            let lists: [(_, Vec<String>); 5] = [
                ("Added", names(&result.added)),
                ("Changed", names(&result.changed)),
                ("Removed", names(&result.removed)),
                ("Unchanged", names(&result.unchanged)),
                ("Needs a restart", restart),
            ];
            let lists = lists.into_iter().filter(|(_, names)| !names.is_empty());
            entries.extend(lists.map(|(title, names)| (title, names.join(", "))));
        }
        if let Some(code) = self.error {
            entries.push(("Error", code.to_string()));
        }
        entries.push(("Started", self.started_at.to_string()));
        entries.push(("Finished", time(self.finished_at, "not yet")));
        entries.push(("Request ID", self.request_id.to_string()));
        vec![facts(entries)]
    }
}

impl Present for Receipt {
    fn present(&self, view: &View<'_>) -> Vec<RenderNode> {
        match self {
            Receipt::Profile(receipt) => receipt.present(view),
            Receipt::Reload(receipt) => receipt.present(view),
        }
    }
}

impl Present for ExportReceipt {
    fn present(&self, view: &View<'_>) -> Vec<RenderNode> {
        let mut nodes = vec![facts(vec![
            ("Saved", plural(self.rows, "message", "messages")),
            ("Topic", visible(self.topic.as_str())),
            ("Payload", size(self.payload_bytes)),
            ("File", visible(&self.destination)),
            ("File size", size(self.file_bytes)),
        ])];
        nodes.extend(coverage(&self.profile, self.coverage, view));
        nodes
    }
}

impl Present for SaveReceipt {
    fn present(&self, _: &View<'_>) -> Vec<RenderNode> {
        vec![facts(vec![
            ("Saved", format!("the payload of message {}", self.id)),
            ("File", visible(&self.destination)),
            ("File size", size(self.file_bytes)),
        ])]
    }
}
