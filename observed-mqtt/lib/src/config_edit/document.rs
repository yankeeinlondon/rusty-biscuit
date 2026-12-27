//! Changes to the text of a configuration that leave the rest as it was.

use toml_edit::{
    Array, ArrayOfTables, DocumentMut, InlineTable, Item, RawString, Table, TableLike, Value, value,
};

use super::{Change, LoginEdit, NewLogin, NewProfile, ProfileEdit};
use crate::error::{Error, ErrorCode, ErrorDetail};
use crate::profile::{BrokerUrl, ProfileId, Qos, Subscription};
use crate::secret::Password;
use crate::secrets;

const PROFILES: &str = "profiles";

/// A password that needs a file of this name.
pub(super) struct NewSecret {
    pub name: String,
    pub password: Password,
}

pub(super) struct Document {
    root: DocumentMut,
    /// The parser turns every line ending into a line feed.
    crlf: bool,
    pub secrets: Vec<NewSecret>,
}

impl Document {
    /// `text` must be a valid configuration.
    pub fn parse(text: &str) -> Option<Self> {
        let crlf = text.contains("\r\n") && text.matches('\n').count() == text.matches("\r\n").count();
        Some(Self { root: text.parse().ok()?, crlf, secrets: Vec::new() })
    }

    pub fn text(&self) -> String {
        let text = self.root.to_string();
        if self.crlf { text.replace('\n', "\r\n") } else { text }
    }

    pub fn apply(&mut self, change: &Change) -> Result<(), Error> {
        match change {
            Change::Add(profile) => {
                self.add(profile);
                Ok(())
            }
            Change::Edit(id, edit) => self.edit(id, edit),
            Change::SetEnabled(id, enabled) => {
                let table = self.profile(id)?;
                let was_enabled = table.get("enabled").and_then(Item::as_bool).unwrap_or(true);
                if was_enabled != *enabled {
                    set(table, "enabled", *enabled);
                }
                Ok(())
            }
            Change::Remove(id) => self.remove(id),
        }
    }

    fn profile(&mut self, id: &ProfileId) -> Result<&mut dyn TableLike, Error> {
        let found = match self.root.get_mut(PROFILES) {
            Some(Item::ArrayOfTables(tables)) => tables
                .iter_mut()
                .find(|table| has_id(*table, id))
                .map(|table| table as &mut dyn TableLike),
            Some(Item::Value(Value::Array(array))) => array
                .iter_mut()
                .filter_map(Value::as_inline_table_mut)
                .find(|table| has_id(*table, id))
                .map(|table| table as &mut dyn TableLike),
            _ => None,
        };
        found.ok_or_else(|| unknown(id))
    }

    fn add(&mut self, profile: &NewProfile) {
        let mut table = Table::new();
        set(&mut table, "id", profile.id.as_str());
        set(&mut table, "url", profile.url.to_string());
        set(&mut table, "protocol", <&str>::from(profile.protocol));
        set(&mut table, "client_id", profile.client_id.as_str());
        if let Some(login) = &profile.login {
            self.set_login(&mut table, login);
        }
        if profile.allow_plaintext {
            consent(&mut table, &profile.url);
        }
        if let Some(file) = &profile.ca_file {
            set(&mut table, "ca_file", file.as_str());
        }
        subscribe(&mut table, &profile.subscriptions);

        match self.root.get_mut(PROFILES) {
            Some(Item::ArrayOfTables(tables)) => {
                table.decor_mut().set_prefix("\n");
                tables.push(table);
            }
            Some(Item::Value(Value::Array(array))) if !array.is_empty() => {
                push_like_last(array, Value::InlineTable(table.into_inline_table()));
            }
            _ => {
                table.decor_mut().set_prefix(self.comments_of_empty_list());
                // Before every other table, as the list was.
                table.set_position(Some(0));
                let mut tables = ArrayOfTables::new();
                tables.push(table);
                self.root.insert(PROFILES, Item::ArrayOfTables(tables));
            }
        }
    }

    /// What was written around `profiles = []`, to go above the first profile.
    /// Removes the key, so that the table replacing it has no comments of its
    /// own.
    fn comments_of_empty_list(&mut self) -> String {
        let Some((key, item)) = self.root.remove_entry(PROFILES) else { return "\n".into() };
        let above = text_of(key.leaf_decor().prefix());
        let beside = text_of(item.as_value().and_then(|list| list.decor().suffix())).trim();
        let mut kept = String::new();
        if !above.starts_with('\n') {
            kept.push('\n');
        }
        kept.push_str(above);
        if !beside.is_empty() {
            kept.push_str(beside);
            kept.push('\n');
        }
        kept
    }

    fn edit(&mut self, id: &ProfileId, edit: &ProfileEdit) -> Result<(), Error> {
        let mut secret = None;
        let table = self.profile(id)?;
        let text = |table: &dyn TableLike, key| table.get(key).and_then(Item::as_str).map(str::to_string);
        let mut url: Option<BrokerUrl> = text(table, "url").and_then(|url| url.parse().ok());

        // Consent holds for one login at one address.
        let moved = edit.url.is_some() && edit.url != url;
        if moved || matches!(edit.login, LoginEdit::Clear) {
            withdraw_consent(table);
        }
        if let Some(new) = &edit.url
            && moved
        {
            set(table, "url", new.to_string());
            url = Some(new.clone());
        }
        if let Some(protocol) = edit.protocol {
            set(table, "protocol", <&str>::from(protocol));
        }
        match &edit.login {
            LoginEdit::Keep => {}
            LoginEdit::Clear => {
                table.remove("username");
                table.remove("password_file");
            }
            LoginEdit::Set(login) => secret = set_login(table, login),
        }
        match (edit.allow_plaintext, &url) {
            (Some(true), Some(url)) => consent(table, url),
            (Some(false), _) => withdraw_consent(table),
            _ => {}
        }
        if let Some(file) = &edit.ca_file {
            set(table, "ca_file", file.as_str());
        }
        if let Some(subscriptions) = &edit.subscriptions {
            subscribe(table, subscriptions);
        }
        self.secrets.extend(secret);
        Ok(())
    }

    fn set_login(&mut self, table: &mut dyn TableLike, login: &NewLogin) {
        self.secrets.extend(set_login(table, login));
    }

    fn remove(&mut self, id: &ProfileId) -> Result<(), Error> {
        let mut orphaned = String::new();
        let remaining = match self.root.get_mut(PROFILES) {
            Some(Item::ArrayOfTables(tables)) => {
                let index = tables.iter().position(|table| has_id(table, id));
                let index = index.ok_or_else(|| unknown(id))?;
                orphaned = unrelated_comments(tables.get(index).map(Table::decor));
                tables.remove(index);
                if let Some(next) = tables.get_mut(index) {
                    let prefix = std::mem::take(&mut orphaned) + text_of(next.decor().prefix());
                    next.decor_mut().set_prefix(prefix);
                }
                tables.len()
            }
            Some(Item::Value(Value::Array(array))) => {
                let has_id = |entry: &Value| entry.as_inline_table().is_some_and(|table| has_id(table, id));
                let index = array.iter().position(has_id).ok_or_else(|| unknown(id))?;
                array.remove(index);
                array.len()
            }
            _ => return Err(unknown(id)),
        };
        if !orphaned.is_empty() {
            let trailing = orphaned + self.root.trailing().as_str().unwrap_or_default();
            self.root.set_trailing(trailing);
        }
        if remaining == 0 && self.root.contains_array_of_tables(PROFILES) {
            self.root.insert(PROFILES, value(Array::new()));
        }
        Ok(())
    }
}

fn unknown(id: &ProfileId) -> Error {
    Error::new(ErrorCode::ProfileUnknown, format!("no profile is named {id}"))
        .with_detail(ErrorDetail::Profile { profile: id.clone() })
}

fn has_id(table: &dyn TableLike, id: &ProfileId) -> bool {
    table.get("id").and_then(Item::as_str) == Some(id.as_str())
}

fn text_of(text: Option<&RawString>) -> &str {
    text.and_then(RawString::as_str).unwrap_or_default()
}

/// The comments above a table that a blank line sets apart from it. They are
/// about more than this one table.
fn unrelated_comments(decor: Option<&toml_edit::Decor>) -> String {
    let above = text_of(decor.and_then(toml_edit::Decor::prefix));
    match above.rfind("\n\n") {
        Some(blank) if above[..blank].contains('#') => above[..=blank].to_string(),
        _ => String::new(),
    }
}

/// Set a value, keeping the comments of the one it replaces.
fn set(table: &mut dyn TableLike, key: &str, new: impl Into<Value>) {
    let mut new = new.into();
    if let Some(text) = new.as_str().filter(|text| text.contains('\n')) {
        new = on_one_line(text);
    }
    if let Some(Item::Value(old)) = table.get_mut(key) {
        *new.decor_mut() = old.decor().clone();
        *old = new;
    } else {
        table.insert(key, Item::Value(new));
    }
}

/// `text` with its line feeds escaped. The default is a string of several
/// lines, whose value changes with the line endings of the file.
fn on_one_line(text: &str) -> Value {
    let mut literal = String::from("\"");
    for character in text.chars() {
        match character {
            '\n' => literal.push_str("\\n"),
            '"' | '\\' => literal.extend(['\\', character]),
            _ if character.is_control() => literal.push_str(&format!("\\u{:04X}", u32::from(character))),
            _ => literal.push(character),
        }
    }
    literal.push('"');
    literal.parse().expect("a TOML string")
}

fn consent(table: &mut dyn TableLike, url: &BrokerUrl) {
    if !url.scheme().is_encrypted() {
        set(table, "allow_plaintext", true);
        set(table, "plaintext_url", url.to_string());
    }
}

fn withdraw_consent(table: &mut dyn TableLike) {
    table.remove("allow_plaintext");
    table.remove("plaintext_url");
}

/// Without a password, the same user keeps theirs, and another gets none.
fn set_login(table: &mut dyn TableLike, login: &NewLogin) -> Option<NewSecret> {
    let same_user = table.get("username").and_then(Item::as_str) == Some(login.username.as_str());
    if !same_user {
        set(table, "username", login.username.as_str());
    }
    match &login.password {
        Some(password) => {
            let name = secrets::new_name();
            set(table, "password_file", secrets::reference(&name));
            Some(NewSecret { name, password: password.clone() })
        }
        None => {
            if !same_user {
                table.remove("password_file");
            }
            None
        }
    }
}

/// Make the list of subscriptions equal to `wanted`, touching only entries
/// that differ. Their order has no meaning and is not changed.
fn subscribe(table: &mut dyn TableLike, wanted: &[Subscription]) {
    let find = |entry: &dyn TableLike| {
        let filter = entry.get("filter").and_then(Item::as_str)?;
        wanted.iter().find(|wanted| wanted.filter.as_str() == filter)
    };
    let update = |entry: &mut dyn TableLike| {
        if let Some(wanted) = find(entry)
            && entry.get("qos").and_then(Item::as_integer) != Some(wanted.qos.into())
        {
            set(entry, "qos", i64::from(wanted.qos));
        }
    };
    let missing = |present: Vec<String>| {
        wanted.iter().filter(move |wanted| !present.iter().any(|filter| filter == wanted.filter.as_str()))
    };
    let filter_of = |entry: &dyn TableLike| entry.get("filter").and_then(Item::as_str).map(str::to_string);

    match table.get_mut("subscriptions") {
        Some(Item::ArrayOfTables(entries)) => {
            entries.retain(|entry| find(entry).is_some());
            entries.iter_mut().for_each(|entry| update(entry));
            let present = entries.iter().filter_map(|entry| filter_of(entry)).collect();
            for subscription in missing(present) {
                let mut entry = Table::new();
                describe(&mut entry, subscription);
                entries.push(entry);
            }
        }
        Some(Item::Value(Value::Array(entries))) => {
            entries.retain(|entry| entry.as_inline_table().is_some_and(|entry| find(entry).is_some()));
            entries.iter_mut().filter_map(Value::as_inline_table_mut).for_each(|entry| update(entry));
            let present =
                entries.iter().filter_map(Value::as_inline_table).filter_map(|entry| filter_of(entry)).collect();
            for subscription in missing(present) {
                push_like_last(entries, inline(subscription));
            }
        }
        _ => {
            let mut entries = Array::new();
            for subscription in wanted {
                let mut entry = inline(subscription);
                entry.decor_mut().set_prefix("\n    ");
                entries.push_formatted(entry);
            }
            entries.set_trailing_comma(true);
            entries.set_trailing("\n");
            table.insert("subscriptions", value(entries));
        }
    }
}

fn inline(subscription: &Subscription) -> Value {
    let mut entry = InlineTable::new();
    describe(&mut entry, subscription);
    Value::InlineTable(entry)
}

fn describe(entry: &mut dyn TableLike, subscription: &Subscription) {
    set(entry, "filter", subscription.filter.as_str());
    let qos: Qos = subscription.qos;
    set(entry, "qos", i64::from(qos));
}

/// Append to an array on a line of its own when the last entry has one.
fn push_like_last(array: &mut Array, mut entry: Value) {
    let last = array.iter().last().map(|last| text_of(last.decor().prefix()));
    let prefix = match last.and_then(|prefix| prefix.rsplit_once('\n')) {
        Some((_, indentation)) => format!("\n{indentation}"),
        None if array.is_empty() => String::new(),
        None => " ".to_string(),
    };
    entry.decor_mut().set_prefix(prefix);
    array.push_formatted(entry);
}
