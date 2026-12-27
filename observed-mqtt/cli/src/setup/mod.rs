//! `mqtt connect`: setting up brokers.
//!
//! A broker is tried before it is saved. The rules for that are in [`trial`],
//! the questions in [`console`], and saving and applying in [`apply`]. This
//! module decides what to ask, and what an outcome means for the settings.

mod address;
mod apply;
mod console;
mod trial;

use std::collections::HashSet;
use std::io::{self, IsTerminal as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use observed_mqtt::config::{MAX_PROFILES, Storage};
use observed_mqtt::config_edit::{
    Change, EditSnapshot, LoginEdit, NewLogin, NewProfile, ProfileEdit, binding_of,
};
use observed_mqtt::helper::Helper;
use observed_mqtt::model::{ConnectionState, SetupApplication, SetupResult};
use observed_mqtt::probe::{ProbeLogin, ProbeReason};
use observed_mqtt::profile::{BrokerUrl, ClientId, Profile, ProfileId, Protocol, Qos, Subscription, TlsFiles};
use observed_mqtt::secret::Password;
use observed_mqtt::service::{ServiceAction, ServiceState};
use observed_mqtt::topic::TopicFilter;
use observed_mqtt::wire::{ConnectionsQuery, Envelope};
use observed_mqtt::{Error, ErrorCode, ErrorDetail, RefusedFilter, Violation, WarningCode, locations};
use renderable::tree::RenderNode;
use serde::Serialize;
use uuid::Uuid;

use crate::args::{self, BrokerArgs, Cli, ConnectArgs};
use crate::output::{Present, Printer, View, not_running, paragraph, shell, visible};
use address::Address;
use apply::{Local, Site, unapplied};
use trial::{Candidate, Finding, Refusal, Tried};

const PUBLISH_NOTICE: &str = "Any program running as you can publish if this broker login allows it.";
const MAX_FILTERS: usize = 128;

/// How long to wait after a start for the first broker to be ready.
const FIRST_CONNECTION: Duration = Duration::from_secs(5);

/// Why there is no result.
pub enum Stop {
    /// The command line leaves something open or contradicts itself.
    Usage(String),
    /// The user left a question without an answer.
    Canceled,
    Failed(Error),
}

impl From<Error> for Stop {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

/// What the command line says about a broker.
#[derive(Default)]
struct Settings {
    name: Option<ProfileId>,
    address: Option<Address>,
    filters: Vec<TopicFilter>,
    username: Option<String>,
    password: Option<Password>,
    no_login: bool,
    allow_plaintext: bool,
    ca_file: Option<String>,
    protocol: Option<Protocol>,
    save_anyway: bool,
}

enum Action {
    Choose,
    Add(Settings),
    Edit(ProfileId, Settings),
    Remove(ProfileId, bool),
}

/// Something that was done to brokers.
#[derive(Clone, Copy)]
enum Verb {
    Saved,
    Removed,
}

/// The result of a setup. Only the first field is data.
#[derive(Serialize)]
struct Done {
    #[serde(flatten)]
    result: SetupResult,
    #[serde(skip)]
    verb: Verb,
    #[serde(skip)]
    config: PathBuf,
    /// Whether the dialogue has said all of it.
    #[serde(skip)]
    is_explained: bool,
}

impl Present for Done {
    fn present(&self, _: &View<'_>) -> Vec<RenderNode> {
        if self.is_explained {
            return Vec::new();
        }
        let names: Vec<&str> = self.result.affected.iter().map(ProfileId::as_str).collect();
        let names = names.join(", ");
        let mut nodes = vec![paragraph(match self.verb {
            _ if !self.result.file_changed => "Nothing had to be changed.".to_string(),
            Verb::Saved => format!("Saved {names}."),
            Verb::Removed => format!("Removed {names}. Its history stays until it expires."),
        })];
        match self.result.application {
            SetupApplication::Stopped => {
                nodes.push(paragraph("mqttd is not running, so no messages are being collected. To start it, run:"));
                for command in ["mqttd run", "mqttd service install"] {
                    let command = shell::with_config(command, Some(&self.config));
                    nodes.push(RenderNode::code(Some("text".to_string()), None, command));
                }
                nodes.push(paragraph("The second one runs it in the background, now and whenever you log in."));
            }
            SetupApplication::Applied if self.result.file_changed => {
                nodes.push(RenderNode::paragraph(vec![
                    RenderNode::text("mqttd uses the change. To see whether it is collecting, run "),
                    RenderNode::inline_code(shell::with_config("mqtt connections", Some(&self.config))),
                    RenderNode::text("."),
                ]));
            }
            _ => {}
        }
        nodes
    }
}

pub async fn run(
    cli: &Cli,
    connect: &ConnectArgs,
    id: Uuid,
    printer: &Printer,
    interrupted: impl Future<Output = ()>,
) -> ExitCode {
    let mut interrupted = std::pin::pin!(interrupted);
    let print = |outcome: Result<Done, Error>, warnings| printer.print(&Envelope { request_id: id, outcome, warnings });
    let is_interactive = printer.is_terminal()
        && io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && !connect.settings.password_stdin;
    let action = tokio::select! {
        biased;
        () = &mut interrupted => {
            return print(Err(Error::new(ErrorCode::RequestCanceled, "interrupted; nothing was saved")), Vec::new());
        }
        action = plan(connect, is_interactive) => match action {
            Ok(action) => action,
            Err(problem) => args::usage_error(problem),
        },
    };
    let opened = open(cli, id);
    let (site, snapshot) = match opened {
        Ok(opened) => opened,
        Err(error) => return print(Err(error), Vec::new()),
    };
    let mut setup = Setup { site: &site, printer, is_interactive, warnings: Vec::new() };
    let outcome = tokio::select! {
        biased;
        () = &mut interrupted => {
            console::restore();
            Err(Stop::Failed(site.interruption()))
        }
        outcome = setup.perform(action, snapshot) => outcome,
    };
    let warnings = setup.warnings;
    match outcome {
        Ok(done) => print(Ok(done), warnings),
        Err(Stop::Usage(problem)) => args::usage_error(problem),
        Err(Stop::Canceled) => print(Err(Error::new(ErrorCode::RequestCanceled, "canceled; nothing was saved")), Vec::new()),
        Err(Stop::Failed(error)) => print(Err(error), Vec::new()),
    }
}

/// Read the selected configuration, and find where its daemon would be.
fn open(cli: &Cli, id: Uuid) -> Result<(Site, EditSnapshot), Error> {
    let path = cli.config.clone().or_else(locations::config_file).ok_or_else(|| {
        Error::new(ErrorCode::ConfigInvalid, "this system names no home directory; name a file with --config")
    })?;
    let path = std::path::absolute(&path).unwrap_or(path);
    let snapshot = EditSnapshot::open(&path)?;
    // Without the option, clap takes the variable, and with it the variable
    // still says what the user's other commands will ask.
    let variable = std::env::var_os("MQTT_RUNTIME_DIR").map(PathBuf::from);
    let named: Vec<PathBuf> = cli.runtime_dir.clone().into_iter().chain(variable).collect();
    let site = Site::new(path, &snapshot, &named, id)?;
    Ok((site, snapshot))
}

/// Check the command line as far as that is possible without the configuration.
async fn plan(connect: &ConnectArgs, is_interactive: bool) -> Result<Action, String> {
    let ConnectArgs { action, settings, yes } = connect;
    let has_password = settings.password_file.is_some() || settings.password_stdin;
    let changes_something = settings.address.is_some()
        || !settings.filters.is_empty()
        || settings.username.is_some()
        || has_password
        || settings.no_login
        || settings.allow_plaintext
        || settings.ca_file.is_some()
        || settings.protocol.is_some();
    if !action.add && action.edit.is_none() {
        if changes_something || settings.save_anyway {
            return Err("the settings of a broker need --add or --edit NAME".into());
        }
        return match &action.remove {
            Some(_) if !yes && !is_interactive => Err("--remove needs --yes here, because nothing can be asked".into()),
            Some(id) => Ok(Action::Remove(id.clone(), *yes)),
            None if !is_interactive => {
                Err("choosing brokers needs a terminal; use --add, --edit, --remove, or --profile".into())
            }
            None => Ok(Action::Choose),
        };
    }
    if let Some(id) = &action.edit {
        if !is_interactive && !changes_something {
            return Err("--edit needs a setting to change here, because nothing can be asked".into());
        }
        return Ok(Action::Edit(id.clone(), read(settings).await?));
    }
    if has_password && settings.username.is_none() {
        return Err("a password for a new broker needs --username".into());
    }
    if !is_interactive {
        let missing = [
            (settings.name.is_none(), "--name"),
            (settings.address.is_none(), "--address"),
            (settings.filters.is_empty(), "--filter"),
        ];
        let missing: Vec<&str> = missing.into_iter().filter(|(missing, _)| *missing).map(|(_, name)| name).collect();
        if !missing.is_empty() {
            return Err(format!("--add also needs {} here, because nothing can be asked", missing.join(", ")));
        }
    }
    Ok(Action::Add(read(settings).await?))
}

/// Read what the options name. No message repeats a value, because one that is
/// in the wrong place can be a password.
async fn read(settings: &BrokerArgs) -> Result<Settings, String> {
    let address = settings.address.as_deref().map(parse_address).transpose();
    let address = address.map_err(|violation| format!("--address {violation}"))?;
    check_filters(&settings.filters).map_err(|problem| format!("--filter {problem}"))?;
    if settings.username.as_deref().is_some_and(str::is_empty) {
        return Err(format!("--username {}", Violation::Empty));
    }
    let ca_file = settings.ca_file.as_deref().map(absolute_text).transpose();
    let ca_file = ca_file.map_err(|violation| format!("--ca-file {violation}"))?;
    if ca_file.is_some() && matches!(&address, Some(Address::Exact(url)) if !url.scheme().is_encrypted()) {
        return Err(format!("--ca-file {}", Violation::NeedsTls));
    }
    let password = match &settings.password_file {
        Some(file) => Some(Password::from_file(file).map_err(|violation| format!("--password-file {violation}"))?),
        None if settings.password_stdin => {
            // This can take any time, and the caller waits for signals too.
            let read = tokio::task::spawn_blocking(|| Password::from_reader(io::stdin()));
            let read = read.await.unwrap_or(Err(Violation::Unreadable));
            Some(read.map_err(|violation| format!("--password-stdin {violation}"))?)
        }
        None => None,
    };
    Ok(Settings {
        name: settings.name.clone(),
        address,
        filters: settings.filters.clone(),
        username: settings.username.clone(),
        password,
        no_login: settings.no_login,
        allow_plaintext: settings.allow_plaintext,
        ca_file,
        protocol: settings.protocol,
        save_anyway: settings.save_anyway,
    })
}

/// No address has spaces around it, so they are padding.
fn parse_address(text: &str) -> Result<Address, Violation> {
    let text = text.trim();
    if text.is_empty() { Err(Violation::Empty) } else { text.parse() }
}

fn check_filters(filters: &[TopicFilter]) -> Result<(), String> {
    if filters.len() > MAX_FILTERS {
        return Err(format!("can be given at most {MAX_FILTERS} times"));
    }
    let mut seen = HashSet::new();
    if filters.iter().all(|filter| seen.insert(filter)) { Ok(()) } else { Err(Violation::DuplicateValue.to_string()) }
}

/// A path that a user typed, for the configuration.
fn absolute_text(path: &Path) -> Result<String, Violation> {
    let path = std::path::absolute(path).map_err(|_| Violation::NotFound)?;
    path.into_os_string().into_string().map_err(|_| Violation::NotUtf8)
}

/// Whether the login may go to an address without encryption.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Consent {
    None,
    /// The configuration has it.
    Kept,
    Given,
}

struct DraftLogin {
    username: String,
    /// `None` keeps the password that this user has, if any.
    password: Option<Password>,
}

/// The settings of one broker while they are being worked out.
struct Draft {
    id: ProfileId,
    /// `None` for a new broker.
    before: Option<Profile>,
    client_id: ClientId,
    address: Address,
    /// An address and version at which the broker answered.
    found: Option<(BrokerUrl, Protocol)>,
    protocol: Option<Protocol>,
    subscriptions: Vec<Subscription>,
    ca_file: Option<String>,
    login: Option<DraftLogin>,
    consent: Consent,
    save_anyway: bool,
    /// Whether the user ruled out a login.
    no_login: bool,
}

impl Draft {
    fn move_to(&mut self, address: Address) {
        if address != self.address {
            let old = self.before.as_ref().filter(|old| Address::Exact(old.url.clone()) == address);
            let is_kept = old.is_some_and(|old| old.allow_plaintext);
            self.consent = if is_kept { Consent::Kept } else { Consent::None };
            self.address = address;
        }
        self.found = None;
    }

    /// Where the next attempt goes.
    fn target(&self) -> Address {
        self.found.as_ref().map_or_else(|| self.address.clone(), |(url, _)| Address::Exact(url.clone()))
    }

    fn tls(&self) -> TlsFiles {
        let mut tls = self.before.as_ref().map(|before| before.tls.clone()).unwrap_or_default();
        if let Some(file) = &self.ca_file {
            tls.ca = Some(file.into());
        }
        tls
    }

    fn needs_consent(&self) -> bool {
        let is_plain = matches!(self.target(), Address::Exact(url) if !url.scheme().is_encrypted());
        is_plain && self.login.is_some() && self.consent == Consent::None
    }

    fn probe_login(&self) -> Result<Option<ProbeLogin>, Error> {
        let Some(login) = &self.login else { return Ok(None) };
        let password = match (&login.password, self.before.as_ref().and_then(|before| before.login.as_ref())) {
            (Some(password), _) => Some(password.decoded()),
            (None, Some(old)) if old.username == login.username => old.read_password().map_err(|violation| {
                let message = format!("the stored password of {}: {violation}", self.id);
                Error::new(ErrorCode::ConfigInvalid, message)
                    .with_detail(config_detail("password_file", violation))
            })?,
            (None, _) => None,
        };
        Ok(Some(ProbeLogin { username: login.username.clone(), password }))
    }

    /// The change that saves these settings with `url` and `protocol`.
    fn change(&self, url: &BrokerUrl, protocol: Protocol) -> Change {
        let is_plain = !url.scheme().is_encrypted();
        let new_login = |login: &DraftLogin| NewLogin { username: login.username.clone(), password: login.password.clone() };
        let Some(before) = &self.before else {
            return Change::Add(NewProfile {
                id: self.id.clone(),
                url: url.clone(),
                protocol,
                client_id: self.client_id.clone(),
                login: self.login.as_ref().map(new_login),
                allow_plaintext: is_plain && self.login.is_some() && self.consent != Consent::None,
                ca_file: self.ca_file.clone(),
                subscriptions: self.subscriptions.clone(),
            });
        };
        let old_username = before.login.as_ref().map(|login| &login.username);
        let login = match &self.login {
            None if old_username.is_some() || self.no_login => LoginEdit::Clear,
            None => LoginEdit::Keep,
            Some(login) if login.password.is_none() && old_username == Some(&login.username) => LoginEdit::Keep,
            Some(login) => LoginEdit::Set(new_login(login)),
        };
        let given = is_plain && self.login.is_some() && self.consent == Consent::Given;
        Change::Edit(
            self.id.clone(),
            ProfileEdit {
                url: Some(url.clone()),
                protocol: Some(protocol),
                login,
                allow_plaintext: given.then_some(true),
                ca_file: self.ca_file.clone(),
                subscriptions: Some(self.subscriptions.clone()),
            },
        )
    }
}

fn config_detail(field: &str, violation: Violation) -> ErrorDetail {
    ErrorDetail::Config { field: Some(field.to_string()), line: None, column: None, violation }
}

/// New filters get QoS 1, and those that were there keep theirs.
fn subscriptions(filters: Vec<TopicFilter>, before: &[Subscription]) -> Vec<Subscription> {
    let qos = |filter: &TopicFilter| {
        before.iter().find(|old| old.filter == *filter).map_or(Qos::AtLeastOnce, |old| old.qos)
    };
    filters.into_iter().map(|filter| Subscription { qos: qos(&filter), filter }).collect()
}

fn new_client_id(id: &ProfileId, profiles: &[Profile]) -> ClientId {
    loop {
        let random = Uuid::new_v4().simple().to_string();
        let candidate = format!("observed-mqtt-{id}-{}", &random[..8]);
        if profiles.iter().all(|profile| profile.client_id.as_str() != candidate) {
            return candidate.parse().expect("a valid client ID");
        }
    }
}

struct Setup<'a> {
    site: &'a Site,
    printer: &'a Printer,
    is_interactive: bool,
    warnings: Vec<WarningCode>,
}

impl Setup<'_> {
    async fn perform(&mut self, action: Action, snapshot: EditSnapshot) -> Result<Done, Stop> {
        // Before any question, whose answers could not be saved otherwise.
        let local = self.site.local(&snapshot).await?;
        match action {
            Action::Choose if snapshot.config().is_none_or(|config| config.profiles.is_empty()) => {
                self.add(Settings::default(), snapshot).await
            }
            Action::Choose => self.choose(snapshot, local).await,
            Action::Add(settings) => self.add(settings, snapshot).await,
            Action::Edit(id, settings) => self.edit(id, settings, snapshot).await,
            Action::Remove(id, is_confirmed) => self.remove(id, is_confirmed, snapshot, local).await,
        }
    }

    fn say(&self, text: impl Into<String>) {
        if self.is_interactive {
            self.printer.say(vec![paragraph(text)]);
        }
    }

    fn done(&self, result: SetupResult, verb: Verb) -> Done {
        Done { result, verb, config: self.site.path.clone(), is_explained: false }
    }

    fn unchanged(&self, local: &Local) -> Done {
        let result = SetupResult { affected: Vec::new(), file_changed: false, application: local.application() };
        self.done(result, Verb::Saved)
    }

    async fn choose(&mut self, snapshot: EditSnapshot, local: Local) -> Result<Done, Stop> {
        let profiles = snapshot.config().map(|config| config.profiles.clone()).unwrap_or_default();
        let live = match &local {
            Local::Running(_) => {
                let query = ConnectionsQuery { limit: None, cursor: None };
                Some(self.site.client.connections(&query).await.map(|page| page.data.items).unwrap_or_default())
            }
            Local::Stopped => None,
        };
        let state = |profile: &Profile| match &live {
            None => "stopped".to_string(),
            Some(live) => live
                .iter()
                .find(|connection| connection.profile == profile.id)
                .map_or("unknown".to_string(), |connection| describe(connection.state).to_string()),
        };
        let width = profiles.iter().map(|profile| profile.id.as_str().len()).max().unwrap_or(0);
        let address_width = profiles.iter().map(|profile| profile.url.to_string().len()).max().unwrap_or(0).min(48);
        let rows = profiles.iter().map(|profile| {
            let (id, url) = (profile.id.as_str(), visible(&profile.url.to_string()));
            (id.to_string(), format!("{id:width$}  {url:address_width$}  {}", state(profile)))
        });
        let enabled = profiles.iter().filter(|profile| profile.enabled).map(|profile| profile.id.as_str());
        let enabled: Vec<&str> = enabled.collect();
        let Some(chosen) = console::choose(rows.collect(), &enabled).await? else {
            return Ok(self.unchanged(&local));
        };
        let differs = |profile: &&Profile| chosen.iter().any(|id| id == profile.id.as_str()) != profile.enabled;
        let different: Vec<&Profile> = profiles.iter().filter(differs).collect();
        if different.is_empty() {
            return Ok(self.unchanged(&local));
        }
        for (enabled, name) in [(false, "Turned on"), (true, "Turned off")] {
            let names: Vec<&str> =
                different.iter().filter(|old| old.enabled == enabled).map(|old| old.id.as_str()).collect();
            if !names.is_empty() {
                self.say(format!("{name}: {}", names.join(", ")));
            }
        }
        let changes: Vec<Change> =
            different.iter().map(|profile| Change::SetEnabled(profile.id.clone(), !profile.enabled)).collect();
        let affected = different.iter().map(|profile| profile.id.clone()).collect();
        let result = self.site.save(snapshot, &changes, affected).await?;
        Ok(self.done(result, Verb::Saved))
    }

    async fn remove(
        &mut self,
        id: ProfileId,
        is_confirmed: bool,
        snapshot: EditSnapshot,
        local: Local,
    ) -> Result<Done, Stop> {
        if snapshot.config().and_then(|config| config.profile(&id)).is_none() {
            return Err(unknown(&id).into());
        }
        if !is_confirmed {
            self.say(format!(
                "mqttd then stops collecting from {id} and forgets its settings. The stored history stays until it expires."
            ));
            if !console::confirm(self.printer, &format!("Remove {id}?"), false).await? {
                return Ok(self.unchanged(&local));
            }
        }
        let result = self.site.save(snapshot, &[Change::Remove(id.clone())], vec![id]).await?;
        Ok(self.done(result, Verb::Removed))
    }

    async fn add(&mut self, settings: Settings, snapshot: EditSnapshot) -> Result<Done, Stop> {
        let profiles = snapshot.config().map(|config| config.profiles.clone()).unwrap_or_default();
        if profiles.len() >= MAX_PROFILES {
            let violation = Violation::OutOfRange { min: 0, max: MAX_PROFILES as i64 };
            let message = format!("there are {MAX_PROFILES} brokers already, which is the most that are possible");
            let error = Error::new(ErrorCode::ConfigInvalid, message);
            return Err(error.with_detail(config_detail("profiles", violation)).into());
        }
        let taken = |id: &ProfileId| profiles.iter().any(|profile| profile.id == *id);
        let id = match settings.name.clone() {
            Some(id) if taken(&id) => {
                let message = format!("a broker is named {id} already; to change it, use `mqtt connect --edit {id}`");
                let detail = config_detail("id", Violation::DuplicateValue);
                return Err(Error::new(ErrorCode::ConfigInvalid, message).with_detail(detail).into());
            }
            Some(id) => id,
            None => {
                let check = |text: &str| match text.trim().parse::<ProfileId>() {
                    Ok(id) if taken(&id) => Err("a broker has this name already".to_string()),
                    Ok(id) => Ok(id),
                    Err(violation) => Err(violation.to_string()),
                };
                console::line(self.printer, "Name", "", check).await?
            }
        };
        let address = match settings.address.clone() {
            Some(address) => address,
            None => self.ask_address("").await?,
        };
        let filters = if settings.filters.is_empty() {
            self.ask_filters(&[], snapshot.config().map(|config| config.storage).unwrap_or_default()).await?
        } else {
            settings.filters.clone()
        };
        let draft = Draft {
            client_id: new_client_id(&id, &profiles),
            id,
            before: None,
            address,
            found: None,
            protocol: settings.protocol,
            subscriptions: subscriptions(filters, &[]),
            ca_file: settings.ca_file,
            login: settings.username.map(|username| DraftLogin { username, password: settings.password }),
            consent: if settings.allow_plaintext { Consent::Given } else { Consent::None },
            save_anyway: settings.save_anyway,
            no_login: settings.no_login,
        };
        let is_first = profiles.is_empty();
        self.settle(draft, snapshot, is_first).await
    }

    async fn edit(&mut self, id: ProfileId, settings: Settings, snapshot: EditSnapshot) -> Result<Done, Stop> {
        let Some(config) = snapshot.config() else { return Err(unknown(&id).into()) };
        let Some(before) = config.profile(&id).cloned() else { return Err(unknown(&id).into()) };
        let asks_everything = settings.address.is_none()
            && settings.filters.is_empty()
            && settings.username.is_none()
            && settings.password.is_none()
            && !settings.no_login
            && !settings.allow_plaintext
            && settings.ca_file.is_none()
            && settings.protocol.is_none();
        let old_username = before.login.as_ref().map(|login| login.username.clone());
        if settings.password.is_some() && settings.username.is_none() && old_username.is_none() {
            return Err(Stop::Usage(format!("{id} has no username yet, so a password needs --username")));
        }
        let username = settings.username.or(old_username).filter(|_| !settings.no_login);
        let consent = match (settings.allow_plaintext, before.allow_plaintext && !settings.no_login) {
            (true, _) => Consent::Given,
            (false, true) => Consent::Kept,
            (false, false) => Consent::None,
        };
        let filters = settings.filters;
        let mut draft = Draft {
            id,
            client_id: before.client_id.clone(),
            address: Address::Exact(before.url.clone()),
            found: None,
            protocol: Some(settings.protocol.unwrap_or(before.protocol)),
            subscriptions: if filters.is_empty() {
                before.subscriptions.clone()
            } else {
                subscriptions(filters, &before.subscriptions)
            },
            ca_file: settings.ca_file,
            login: username.map(|username| DraftLogin { username, password: settings.password }),
            consent,
            save_anyway: settings.save_anyway,
            no_login: settings.no_login,
            before: Some(before.clone()),
        };
        let storage = config.storage;
        if let Some(address) = settings.address {
            draft.move_to(address);
        } else if asks_everything {
            draft.move_to(self.ask_address(&before.url.to_string()).await?);
        }
        if settings.allow_plaintext {
            draft.consent = Consent::Given;
        }
        if draft.address != Address::Exact(before.url.clone()) {
            let advice = format!(
                "The history of {} goes on under the same name. If this is a different broker, add it under a new name \
                 instead, so that their messages do not mix.",
                draft.id
            );
            if self.is_interactive { self.say(advice) } else { self.printer.remark(&advice) }
        }
        if asks_everything {
            let filters: Vec<TopicFilter> = before.subscriptions.iter().map(|old| old.filter.clone()).collect();
            draft.subscriptions = subscriptions(self.ask_filters(&filters, storage).await?, &before.subscriptions);
            if draft.login.is_some() {
                self.ask_login(&mut draft).await?;
            }
        }
        self.settle(draft, snapshot, false).await
    }

    /// Try the settings, correct them as long as the user wants to, and save them.
    async fn settle(&mut self, mut draft: Draft, snapshot: EditSnapshot, is_first: bool) -> Result<Done, Stop> {
        let mut helper = None;
        let (url, protocol) = loop {
            if draft.needs_consent() && !self.ask_consent(&mut draft).await? {
                self.correct_address(&mut draft).await?;
                continue;
            }
            let target = draft.target();
            let version = draft.found.as_ref().map(|(_, protocol)| *protocol).or(draft.protocol);
            // Nobody gets to see settings that could not be saved.
            snapshot.check(&[draft.change(target.first(), version.unwrap_or(Protocol::V5))])?;
            let login = draft.probe_login()?;
            let helper = match &helper {
                Some(helper) => helper,
                None => helper.insert(Helper::find().await?),
            };
            let tls = draft.tls();
            let candidate = Candidate {
                address: &target,
                protocol: version,
                subscriptions: &draft.subscriptions,
                tls: &tls,
                login: login.as_ref(),
            };
            let tried = trial::run(helper, &candidate, |url| {
                self.say(format!("Connecting to {} …", visible(&url.to_string())));
            })
            .await?;
            if self.accept(&mut draft, &tried).await? {
                break (tried.url, tried.protocol);
            }
        };

        if is_first {
            if self.is_interactive { self.say(PUBLISH_NOTICE) } else { self.printer.remark(PUBLISH_NOTICE) }
            self.warnings.push(WarningCode::CanPublish);
        }
        let has_new_password = draft.login.as_ref().is_some_and(|login| login.password.is_some());
        let secrets = snapshot.base().join("secrets");
        let result = self.site.save(snapshot, &[draft.change(&url, protocol)], vec![draft.id.clone()]).await?;
        if has_new_password {
            let place = visible(&secrets.display().to_string());
            self.say(format!("The password is in a file in {place} that only you can read."));
        }
        let is_stopped = result.application == SetupApplication::Stopped;
        let mut done = self.done(result, Verb::Saved);
        if is_first && is_stopped && self.is_interactive {
            self.say(format!("Saved {}.", draft.id));
            if let Some(helper) = &helper {
                self.offer_service(helper, &draft.id, &mut done).await?;
            }
        }
        Ok(done)
    }

    /// Whether to save `draft` after this outcome. If not, it was corrected, and
    /// deserves another attempt.
    async fn accept(&self, draft: &mut Draft, tried: &Tried) -> Result<bool, Stop> {
        if tried.withheld_login && !matches!(tried.finding, Finding::Silent { .. } | Finding::Unusable(_)) {
            // The broker is there, but has not seen the login.
            draft.found = Some((tried.url.clone(), tried.protocol));
            if draft.consent != Consent::None || self.ask_consent(draft).await? {
                return Ok(false);
            }
            if tried.finding == Finding::Accepted {
                self.say("Connected without the login, so it is not saved.");
                draft.login = None;
                return Ok(true);
            }
            self.correct_address(draft).await?;
            return Ok(false);
        }
        let filters = draft.subscriptions.len();
        let failure = || Stop::Failed(tried.error(&draft.id, filters));
        if !self.is_interactive {
            return if tried.finding == Finding::Accepted || (draft.save_anyway && self.may_save(draft, tried)) {
                Ok(true)
            } else {
                Err(failure())
            };
        }
        match &tried.finding {
            Finding::Accepted => {
                self.say(match filters {
                    1 => "Connected. The subscription was accepted.".to_string(),
                    2 => "Connected. Both subscriptions were accepted.".to_string(),
                    many => format!("Connected. All {many} subscriptions were accepted."),
                });
                return Ok(true);
            }
            Finding::WantsLogin(refusal) => {
                if let Refusal::Filters(refused) = refusal {
                    self.show_refused(draft, refused);
                }
                if !draft.no_login {
                    self.say(match refusal {
                        Refusal::Connection { .. } => "The broker asks for a login.",
                        Refusal::Filters(_) => {
                            "The broker may want a login. Even with one, permission may be missing. Press Enter to go on \
                             without."
                        }
                    });
                    draft.found = Some((tried.url.clone(), tried.protocol));
                    self.ask_login(draft).await?;
                    if draft.login.is_some() {
                        return Ok(false);
                    }
                }
                match refusal {
                    Refusal::Connection { .. } => {
                        self.say("Without a login this broker accepts nobody, so it cannot be saved.");
                        self.correct_address(draft).await?;
                    }
                    Refusal::Filters(_) => return self.review(draft).await,
                }
            }
            Finding::LoginRejected { .. } => {
                self.say("The broker refused this login. Correct it, or press Enter to go on without one.");
                draft.found = Some((tried.url.clone(), tried.protocol));
                self.ask_login(draft).await?;
            }
            Finding::FiltersRefused(refused) => {
                draft.found = Some((tried.url.clone(), tried.protocol));
                self.show_refused(draft, refused);
                return self.review(draft).await;
            }
            Finding::Silent { problem, .. } => {
                self.say(format!("No connection: {problem}."));
                if self.may_save(draft, tried) {
                    if draft.save_anyway
                        || console::confirm(self.printer, "Save it anyway, without having tried it?", false).await?
                    {
                        return Ok(true);
                    }
                } else {
                    self.say(
                        "To save a broker that is offline, give its whole URL, such as mqtts://host:8883, and --protocol.",
                    );
                }
                self.correct_address(draft).await?;
            }
            Finding::Unusable(reason) => {
                let is_about_trust = matches!(
                    reason,
                    ProbeReason::Connection {
                        problem: observed_mqtt::ConnectionProblem::CertificateUntrusted
                            | observed_mqtt::ConnectionProblem::CertificateName
                            | observed_mqtt::ConnectionProblem::Tls,
                        ..
                    }
                );
                self.say(format!("This cannot be saved: {}.", tried.error(&draft.id, filters).message()));
                self.correct_address(draft).await?;
                if is_about_trust {
                    self.ask_ca_file(draft).await?;
                }
            }
        }
        Ok(false)
    }

    /// Whether the user may decide to save settings that were not accepted.
    fn may_save(&self, draft: &Draft, tried: &Tried) -> bool {
        let is_exact = matches!(draft.address, Address::Exact(_)) && draft.protocol.is_some();
        match tried.finding {
            Finding::Silent { .. } => tried.has_connected() || is_exact,
            _ => tried.has_connected(),
        }
    }

    /// Decide about refused subscriptions, or change them.
    async fn review(&self, draft: &mut Draft) -> Result<bool, Stop> {
        if draft.save_anyway || console::confirm(self.printer, "Save it anyway?", false).await? {
            return Ok(true);
        }
        let old: Vec<TopicFilter> = draft.subscriptions.iter().map(|old| old.filter.clone()).collect();
        let filters = self.ask_filters(&old, Storage::default()).await?;
        draft.subscriptions = subscriptions(filters, &draft.subscriptions);
        Ok(false)
    }

    fn show_refused(&self, draft: &Draft, refused: &[RefusedFilter]) {
        self.say("Connected, but the broker refused:");
        let items = refused.iter().filter_map(|refused| {
            let filter = draft.subscriptions.get(refused.position.checked_sub(1)?)?.filter.as_str();
            Some(RenderNode::list_item(None, vec![paragraph(visible(filter))]))
        });
        self.printer.say(vec![RenderNode::list(false, None, items.collect())]);
    }

    async fn ask_consent(&self, draft: &mut Draft) -> Result<bool, Stop> {
        if !self.is_interactive {
            let message = format!(
                "the login for {} would be sent without encryption, which needs --allow-plaintext; nothing was saved",
                draft.id
            );
            return Err(if draft.found.is_none() {
                Stop::Usage(message)
            } else {
                let detail = config_detail("allow_plaintext", Violation::NeedsPlaintextConsent);
                Stop::Failed(Error::new(ErrorCode::ConfigInvalid, message).with_detail(detail))
            });
        }
        self.say("This connection is not encrypted. Anyone on the network between here and the broker can read the login.");
        let is_given = console::confirm(self.printer, "Send the login all the same?", false).await?;
        if is_given {
            draft.consent = Consent::Given;
        }
        Ok(is_given)
    }

    async fn correct_address(&self, draft: &mut Draft) -> Result<(), Stop> {
        let shown = match &draft.address {
            Address::Exact(url) => url.to_string(),
            Address::Open { encrypted, plain } if encrypted.port() == plain.port() => {
                encrypted.to_string().trim_start_matches("mqtts://").to_string()
            }
            Address::Open { encrypted, .. } => encrypted.host().to_string(),
        };
        self.say("Correct the address, or press Esc to cancel.");
        draft.move_to(self.ask_address(&shown).await?);
        Ok(())
    }

    async fn ask_address(&self, before: &str) -> Result<Address, Stop> {
        console::line(self.printer, "Broker address", before, parse_address).await
    }

    async fn ask_ca_file(&self, draft: &mut Draft) -> Result<(), Stop> {
        self.say("If the broker has a certificate of its own, name the PEM file of the authority that issued it.");
        let current = draft.tls().ca;
        let before = current.as_ref().map(|file| file.display().to_string()).unwrap_or_default();
        let check = |text: &str| match text {
            "" => Ok(None),
            // The configuration may spell it as a relative path.
            text if text == before => match &current {
                Some(file) if file.is_file() => Ok(draft.ca_file.clone()),
                _ => Err(Violation::NotFound),
            },
            text => absolute_text(Path::new(text)).and_then(|text| {
                if Path::new(&text).is_file() { Ok(Some(text)) } else { Err(Violation::NotFound) }
            }),
        };
        let file = console::line(self.printer, "CA file", &before, check).await?;
        draft.ca_file = file;
        Ok(())
    }

    /// Ask for the filters one by one, with `before` as the suggestions.
    async fn ask_filters(&self, before: &[TopicFilter], storage: Storage) -> Result<Vec<TopicFilter>, Stop> {
        self.say(format!(
            "Name the topics to collect, one filter at a time, and press Enter alone when done. Without any it is #: every \
             topic except those that start with $. Messages are kept for {} days and up to {} GiB for all brokers together.",
            storage.retention_days,
            storage.max_payload_bytes / (1024 * 1024 * 1024)
        ));
        let mut filters: Vec<TopicFilter> = Vec::new();
        let mut suggestions = before.iter();
        while filters.len() < MAX_FILTERS {
            let suggestion = suggestions.next();
            let name = if filters.is_empty() { "Topic filter" } else { "Another filter" };
            let check = |text: &str| match text.parse::<TopicFilter>() {
                Ok(filter) if filters.contains(&filter) => Err(Violation::DuplicateValue),
                Ok(filter) => Ok(Some(filter)),
                Err(Violation::FilterEmpty) => Ok(None),
                Err(violation) => Err(violation),
            };
            let typed = console::line(self.printer, name, suggestion.map_or("", TopicFilter::as_str), check).await?;
            match typed {
                Some(filter) => filters.push(filter),
                // It was cleared, and there are more to go through.
                None if suggestion.is_some() => {}
                None => break,
            }
        }
        if filters.is_empty() {
            filters.push("#".parse().expect("a valid filter"));
            self.say("Subscribing to #.");
        }
        Ok(filters)
    }

    /// Ask for a login. An empty name means that there is none.
    async fn ask_login(&self, draft: &mut Draft) -> Result<(), Stop> {
        let old = draft.login.as_ref().map(|login| login.username.clone()).unwrap_or_default();
        let username: String =
            console::line(self.printer, "Username", &old, |text| Ok::<_, Violation>(text.to_string())).await?;
        if username.is_empty() {
            draft.login = None;
            return Ok(());
        }
        let saved = draft.before.as_ref().and_then(|before| before.login.as_ref());
        let has_password = saved.is_some_and(|login| login.username == username && login.password_file.is_some());
        self.say(if has_password {
            "Press Enter to keep the password."
        } else {
            "Press Enter if this user has no password."
        });
        let password = loop {
            let Some(typed) = console::password(self.printer).await? else { break None };
            match Password::from_text(typed.expose()) {
                Ok(password) => break Some(password),
                Err(violation) => self.say(format!("The password {violation}.")),
            }
        };
        draft.login = Some(DraftLogin { username, password });
        Ok(())
    }

    /// Have `mqttd` run in the background, if the user wants that. The broker is
    /// saved whatever happens here.
    async fn offer_service(&self, helper: &Helper, id: &ProfileId, done: &mut Done) -> Result<(), Stop> {
        let advise = || self.printer.say(vec![RenderNode::code(None, None, not_running::start(Some(&self.site.path)))]);
        done.is_explained = true;
        let Ok(found) = helper.service(ServiceAction::Status, None).await else {
            advise();
            return Ok(());
        };
        let is_ours = found.config.as_deref().is_some_and(|config| {
            matches!((binding_of(config), binding_of(&self.site.path)), (Ok(theirs), Ok(ours)) if theirs == ours)
        });
        let (question, action) = match found.state {
            ServiceState::Absent => ("Collect in the background, and start again at login?", ServiceAction::Install),
            ServiceState::Stopped if is_ours => ("The mqttd service is installed. Start it?", ServiceAction::Start),
            ServiceState::Unavailable => {
                self.say("This system runs no background services for you. mqttd can run in a terminal instead:");
                let command = shell::with_config("mqttd run", Some(&self.site.path));
                self.printer.say(vec![RenderNode::code(None, None, command)]);
                return Ok(());
            }
            ServiceState::Stopped | ServiceState::Running => {
                self.say("The mqttd service is installed for another configuration, so it is left alone.");
                advise();
                return Ok(());
            }
        };
        // The broker is saved, so leaving this question only declines.
        match console::confirm(self.printer, question, true).await {
            Ok(true) => {}
            Ok(false) | Err(Stop::Canceled) => {
                advise();
                return Ok(());
            }
            Err(stop) => return Err(stop),
        }
        self.say("Starting mqttd …");
        let config = (action == ServiceAction::Install).then_some(self.site.path.as_path());
        if let Err(error) = helper.service(action, config).await {
            let result = SetupResult { application: SetupApplication::Failed, ..done.result.clone() };
            return Err(unapplied(result, None, &error).into());
        }
        done.result.application = SetupApplication::Applied;
        let status = shell::with_config("mqtt status", Some(&self.site.path));
        self.say(if self.becomes_ready(id).await {
            format!("Service started. Collecting from {id}.")
        } else {
            format!("Service started. It is not connected to {id} yet. `{status}` shows when it is.")
        });
        Ok(())
    }

    async fn becomes_ready(&self, id: &ProfileId) -> bool {
        let query = ConnectionsQuery { limit: None, cursor: None };
        let ready = async {
            loop {
                if let Ok(page) = self.site.client.connections(&query).await
                    && page.data.items.iter().any(|item| item.profile == *id && item.state == ConnectionState::Ready)
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        };
        tokio::time::timeout(FIRST_CONNECTION, ready).await.is_ok()
    }
}

fn describe(state: ConnectionState) -> &'static str {
    match state {
        ConnectionState::Starting => "starting",
        ConnectionState::Connecting => "connecting",
        ConnectionState::Subscribing => "subscribing",
        ConnectionState::Ready => "ready",
        ConnectionState::Degraded => "degraded",
        ConnectionState::Backoff => "waiting to reconnect",
        ConnectionState::Stopping => "stopping",
        ConnectionState::Stopped => "not connected",
        ConnectionState::Disabled => "off",
    }
}

fn unknown(id: &ProfileId) -> Error {
    Error::new(ErrorCode::ProfileUnknown, format!("no broker is named {id}"))
        .with_detail(ErrorDetail::Profile { profile: id.clone() })
}
