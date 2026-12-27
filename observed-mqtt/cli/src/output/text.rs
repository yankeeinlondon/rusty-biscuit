//! Text from brokers, made safe to show.
//!
//! Anyone who can publish chooses topics and payloads. Shown as they are, they
//! could move the cursor, rewrite earlier lines, or hide part of themselves.

use std::fmt::Write as _;

use biscuit_terminal::output::{OutputError, OutputTarget, serialize_data};
use biscuit_terminal::utils::block_constraint::{unbreakable, visible_width};
use renderable::tree::{NodeKind, RenderNode};
use serde::Serialize;
use serde_json::Value;

/// Characters that control a display instead of appearing on it: control
/// characters, and invisible ones that reorder or hide text. Joiners stay,
/// because scripts and emoji need them.
fn is_hidden(character: char) -> bool {
    character.is_control()
        || matches!(character,
            '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
            | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// `text` on one line, with hidden characters spelled out, such as `\u{1b}`.
pub fn visible(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for character in text.chars() {
        if is_hidden(character) {
            shown.extend(character.escape_default());
        } else {
            shown.push(character);
        }
    }
    shown
}

/// Like [`visible`], but line breaks and tabs keep their effect.
pub fn visible_lines(text: &str) -> String {
    let lines: Vec<String> = text
        .split('\n')
        .map(|line| {
            let line = line.strip_suffix('\r').unwrap_or(line);
            line.split('\t').map(visible).collect::<Vec<_>>().join("    ")
        })
        .collect();
    lines.join("\n")
}

/// Prepare text for lines of at most `columns`, so that what a person copies
/// from the terminal is what was meant.
///
/// The renderer hyphenates a word that is too long for a line, and cuts such a
/// line of code without a mark. Here the word or line runs over the edge, where
/// the terminal continues it on the next row without changing it. Commands stay
/// in one piece as well. The marks are zero-width characters that the terminal
/// renderer removes, so this must not be used for any other output. [`visible`]
/// spells them out where they are part of the data.
pub fn keep_whole(node: &mut RenderNode, columns: u32) {
    match &mut node.kind {
        NodeKind::Text { value } => {
            let words = value.split(' ').map(|word| {
                if word.is_empty() { String::new() } else { unbreakable(word) }
            });
            *value = words.collect::<Vec<_>>().join(" ");
        }
        NodeKind::InlineCode { value } => *value = unbreakable(value),
        NodeKind::Code { value, .. } if value.lines().any(|line| visible_width(line) > columns) => {
            let mut lines = Vec::new();
            for line in value.lines() {
                if !lines.is_empty() {
                    lines.push(RenderNode::hard_break());
                }
                lines.push(RenderNode::text(if line.is_empty() { String::new() } else { unbreakable(line) }));
            }
            *node = RenderNode::paragraph(lines);
        }
        _ => {
            for child in node.children_mut().into_iter().flatten() {
                keep_whole(child, columns);
            }
        }
    }
}

/// `data` in a data format, with every control character written as an escape,
/// so that printing it cannot control a terminal. It decodes to the same value.
///
/// All formats escape the C0 characters, but only YAML escapes the C1 ones, and
/// TOML can put them in a literal string, where no escape is possible. Each one
/// is therefore serialized behind a C0 character, which forces an escaped
/// string, and a mark that occurs nowhere in the data. The two are then
/// replaced by the escape of the original.
pub fn serialize(data: &impl Serialize, target: OutputTarget) -> Result<String, OutputError> {
    let text = serialize_data(data, target)?;
    let is_raw = |character: char| ('\u{7f}'..='\u{9f}').contains(&character);
    let mark = ('\u{e000}'..='\u{f8ff}').find(|mark| !text.contains(*mark));
    let (true, Some(mark)) = (text.contains(is_raw), mark) else {
        return Ok(text);
    };
    let Ok(mut value) = serde_json::to_value(data) else {
        return Ok(text);
    };
    each_string(&mut value, &mut |string| {
        let mut marked = String::with_capacity(string.len());
        for character in string.chars() {
            if is_raw(character) {
                let _ = write!(marked, "\u{1}{mark}{:02x}", u32::from(character));
            } else {
                marked.push(character);
            }
        }
        *string = marked;
    });
    Ok(serialize_data(&value, target)?.replace(&format!("\\u0001{mark}"), "\\u00"))
}

fn each_string(value: &mut Value, change: &mut impl FnMut(&mut String)) {
    match value {
        Value::String(string) => change(string),
        Value::Array(items) => items.iter_mut().for_each(|item| each_string(item, change)),
        Value::Object(fields) => fields.values_mut().for_each(|field| each_string(field, change)),
        _ => {}
    }
}
