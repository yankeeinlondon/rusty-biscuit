//! `operator`: the evidence authority, bucket provisioning, account usage,
//! capacity inventory, and legacy Worker retirement. The protocol is in `evidence-client/docs/cli.md`; the tasks are in
//! `evidence-client/docs/operations.md`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::{Args, Subcommand};
use evidence_client::EvidenceError;
use evidence_client::canonical::{Json, Object, canonical};
use evidence_client::operator::cloudflare::{ApiOptions, Cloudflare, Management, api_base};
use evidence_client::operator::journal::{Entry, Journal, journal_path};
use evidence_client::operator::retirement;
use evidence_client::operator::provision::{Mode, ProvisionReport, ProvisionRequest, State, preflight, provision};
use evidence_client::operator::usage::{UsageReport, UsageState, usage};
use evidence_client::operator::{BUCKET, inventory};
use evidence_client::storage::r2::ClassCounts;
use renderable::tree::{ColumnAlign, RenderNode};

use crate::support::{OutputArgs, Rendered, authority, env, heading, paragraph, parse, row, run, store, strong};

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Print the evidence authority (`notes`, `paused`, or `r2`) every
    /// producer and reader must follow. Read-only; exit 0 whatever it is.
    Cutover {
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Inspect or create the private bucket, its grace lifecycle rule, and
    /// its tokens. Reads CLOUDFLARE_API_TOKEN and CLOUDFLARE_ACCOUNT_ID.
    #[command(subcommand)]
    Provision(ProvisionCommand),
    /// Month-to-date R2 usage of the whole account against the Free
    /// allowances: exit 0 ok, 1 alert (70% or more), 7 unavailable.
    Usage {
        #[command(flatten)]
        journal: JournalArgs,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Objects and bytes per class of the bucket's layout, read with the
    /// object credentials (EVIDENCE_R2_* or the host file). Read-only.
    Inventory {
        #[command(flatten)]
        journal: JournalArgs,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Inventory, verify, or retire the exact legacy Worker store.
    #[command(subcommand)]
    RetireWorkerStore(RetirementCommand),
}

#[derive(Subcommand, Debug)]
pub enum RetirementCommand {
    /// Inventory the legacy targets and resources that must survive.
    Inventory {
        #[command(flatten)]
        args: RetirementArgs,
    },
    /// Check the current resources against a protected inventory.
    Verify {
        #[command(flatten)]
        args: RetirementArgs,
        #[arg(long)]
        inventory: PathBuf,
    },
    /// Apply the protected inventory and journal each deletion.
    Apply {
        #[command(flatten)]
        args: RetirementArgs,
        #[arg(long)]
        inventory: PathBuf,
        /// Append-only journal uploaded with the protected workflow's receipt.
        #[arg(long)]
        journal: PathBuf,
    },
}

#[derive(Args, Debug)]
pub struct RetirementArgs {
    /// Full SHA admitted by the protected retirement workflow.
    #[arg(long)]
    expected_main: String,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Subcommand, Debug)]
pub enum ProvisionCommand {
    /// Verify the account-owned management token and redacted account identity.
    Preflight {
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Report what exists, what is missing, and what drifted. Read-only.
    Inspect {
        #[command(flatten)]
        args: ProvisionArgs,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Create what is missing; refuse, changing nothing, if anything
    /// drifted. Exit 0 converged, 1 refused.
    Apply {
        #[command(flatten)]
        args: ProvisionArgs,
        #[command(flatten)]
        journal: JournalArgs,
        #[command(flatten)]
        output: OutputArgs,
    },
}

#[derive(Args, Debug, Clone)]
pub struct ProvisionArgs {
    /// A developer host or test rig whose token must exist (repeatable).
    #[arg(long = "host", value_name = "NAME")]
    hosts: Vec<String>,
    /// Where created secrets are written (default
    /// ~/.rusty-biscuit/evidence-client/operations/secrets).
    #[arg(long, value_name = "DIR")]
    secrets_dir: Option<PathBuf>,
}

#[derive(Args, Debug, Clone)]
pub struct JournalArgs {
    /// The operations journal (default
    /// ~/.rusty-biscuit/evidence-client/operations/journal.jsonl).
    #[arg(long, value_name = "PATH")]
    journal: Option<PathBuf>,
}

pub fn dispatch(command: &Command) -> ExitCode {
    match command {
        Command::Cutover { output } => run(output, async {
            let reading = authority().await?;
            let data = parse(&canonical(&reading.to_json()))?;
            let prose = vec![
                heading(format!("Evidence authority: {}", reading.authority.as_str())),
                paragraph(vec![strong("Source "), RenderNode::text(reading.source_name())]),
                paragraph(vec![RenderNode::text(reading.reason())]),
            ];
            Ok((Rendered { data, prose }, 0))
        }),
        Command::Provision(ProvisionCommand::Preflight { output }) => run(output, async {
            let (api, _) = cloudflare()?;
            let account = preflight(&api, now()?).await?;
            let data = serde_json::json!({
                "kind": "evidence_management_preflight",
                "schema_version": 1,
                "account_fingerprint": account,
                "capabilities": {"storage_management": "proven", "account_tokens_read": "proven",
                                 "account_tokens_write": "proven", "analytics": "proven"},
            });
            let prose = vec![heading("Management capabilities verified".to_owned())];
            Ok((Rendered { data, prose }, 0))
        }),
        Command::Provision(ProvisionCommand::Inspect { args, output }) => {
            run(output, provision_command(args, None, Mode::Inspect))
        }
        Command::Provision(ProvisionCommand::Apply { args, journal, output }) => {
            run(output, provision_command(args, Some(journal), Mode::Apply))
        }
        Command::Usage { journal, output } => run(output, usage_command(journal)),
        Command::Inventory { journal, output } => run(output, inventory_command(journal)),
        Command::RetireWorkerStore(command) => match command {
            RetirementCommand::Inventory { args } => run(&args.output, retire(args, None, None)),
            RetirementCommand::Verify { args, inventory } => run(&args.output, retire(args, Some(inventory), None)),
            RetirementCommand::Apply { args, inventory, journal } => run(&args.output, retire(args, Some(inventory), Some(journal))),
        },
    }
}

async fn retire(
    args: &RetirementArgs,
    inventory: Option<&PathBuf>,
    journal: Option<&PathBuf>,
) -> Result<(Rendered, u8), EvidenceError> {
    let expected = inventory.map(|path| {
        let bytes = crate::support::read(path)?;
        retirement::Inventory::parse(&bytes)
            .map_err(|error| EvidenceError::InvalidInput(format!("{}: {error}", path.display())))
    }).transpose()?;
    let token = env("CLOUDFLARE_RETIREMENT_API_TOKEN").filter(|token| !token.is_empty())
        .ok_or_else(|| EvidenceError::InvalidInput("CLOUDFLARE_RETIREMENT_API_TOKEN is required".to_owned()))?;
    let credentials = Management::from_env(|name| {
        if name == "CLOUDFLARE_API_TOKEN" { Some(token.clone()) } else { env(name) }
    })?;
    let options = ApiOptions { base: api_base(env)?, ..ApiOptions::default() };
    let api = Cloudflare::new(credentials, options)?;
    let head = &args.expected_main;
    let result = match (expected.as_ref(), journal) {
        (Some(expected), Some(path)) => retirement::apply(&api, head, expected, path, now()?).await?,
        (Some(expected), None) => retirement::verify_inventory(&api, head, expected).await?,
        (None, _) => retirement::inventory(&api, head).await?,
    };
    let data = parse(&canonical(&result.to_json()))?;
    Ok((Rendered { data, prose: vec![heading("Legacy Worker store retirement".to_owned())] }, 0))
}

fn home() -> Result<PathBuf, EvidenceError> {
    std::env::home_dir().ok_or_else(|| EvidenceError::InvalidInput("no home directory; pass the path explicitly".to_owned()))
}

fn open_journal(args: &JournalArgs) -> Result<Journal, EvidenceError> {
    let path = match &args.journal {
        Some(path) => path.clone(),
        None => journal_path(&home()?),
    };
    Journal::open(&path)
}

fn now() -> Result<u64, EvidenceError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .map_err(|_| EvidenceError::InvalidInput("the clock reads before the Unix epoch".to_owned()))
}

/// The management client, refusing missing or invalid credentials before
/// anything is sent.
fn cloudflare() -> Result<(Cloudflare, Management), EvidenceError> {
    let credentials = Management::from_env(env)?;
    let options = ApiOptions { base: api_base(env)?, ..ApiOptions::default() };
    Ok((Cloudflare::new(credentials.clone(), options)?, credentials))
}

/// The values a journal line must never carry.
fn forbidden() -> Vec<String> {
    ["CLOUDFLARE_API_TOKEN", "CLOUDFLARE_ACCOUNT_ID"].iter().filter_map(|name| env(name)).collect()
}

fn journal(journal: &mut Journal, command: &str, outcome: &str, resources: Vec<String>, result: Json) -> Result<(), EvidenceError> {
    let forbidden = forbidden();
    let forbidden: Vec<&str> = forbidden.iter().map(String::as_str).collect();
    let entry = Entry { time: now()?, command: command.to_owned(), outcome: outcome.to_owned(), resources, result };
    journal.append(&entry, &forbidden)
}

fn error_document(error: &EvidenceError) -> Json {
    let mut object = Object::new();
    object.insert("error", Json::string(&error.to_string()));
    Json::Object(object)
}

async fn provision_command(args: &ProvisionArgs, journal_args: Option<&JournalArgs>, mode: Mode) -> Result<(Rendered, u8), EvidenceError> {
    let (api, _) = cloudflare()?;
    if mode == Mode::Apply {
        preflight(&api, now()?).await?;
    }
    let secrets = match &args.secrets_dir {
        Some(path) => path.clone(),
        None => journal_path(&home()?).with_file_name("secrets"),
    };
    let mut journal_file = journal_args.map(open_journal).transpose()?;
    let request = ProvisionRequest { bucket: BUCKET.to_owned(), hosts: args.hosts.clone(), secrets };
    let command = format!("operator provision {}", mode.as_str());
    let report = match provision(&api, &request, mode).await {
        Ok(report) => report,
        Err(error) => {
            if let Some(file) = &mut journal_file {
                journal(file, &command, "error", vec![format!("bucket:{BUCKET}")], error_document(&error))?;
            }
            return Err(error);
        }
    };
    if let Some(file) = &mut journal_file {
        journal(file, &command, report.state.as_str(), report.resource_ids(), report.to_json())?;
    }
    let code = if mode == Mode::Apply && report.state == State::Drift { 1 } else { 0 };
    Ok((provision_output(&report)?, code))
}

fn provision_output(report: &ProvisionReport) -> Result<Rendered, EvidenceError> {
    let data = parse(&canonical(&report.to_json()))?;
    let mut rows = vec![row(&["Resource", "Name", "Status", "Detail"])];
    for finding in &report.findings {
        rows.push(row(&[finding.resource, &finding.name, finding.status.as_str(), &finding.detail]));
    }
    let summary = match (report.mode, report.state) {
        (_, State::Converged) => "Everything is in place.".to_owned(),
        (_, State::Missing) => "Some resources are missing; `operator provision apply` creates them.".to_owned(),
        (Mode::Inspect, State::Drift) => "Some resources drifted; apply refuses until they are fixed by hand.".to_owned(),
        (Mode::Apply, State::Drift) => "Refused: some resources drifted, and nothing drifted was changed.".to_owned(),
    };
    let prose = vec![
        heading(format!("Bucket {} ({})", report.bucket, report.mode.as_str())),
        paragraph(vec![strong(&format!("{}. ", report.state.as_str())), RenderNode::text(summary)]),
        RenderNode::table(vec![ColumnAlign::Left; 4], rows),
        paragraph(vec![RenderNode::text(format!("{} write request(s) sent.", report.writes))]),
    ];
    Ok(Rendered { data, prose })
}

async fn usage_command(journal_args: &JournalArgs) -> Result<(Rendered, u8), EvidenceError> {
    let (api, _) = cloudflare()?;
    let mut journal_file = open_journal(journal_args)?;
    let report = usage(&api, now()?).await;
    journal(&mut journal_file, "operator usage", report.state.as_str(), report.buckets.keys().map(|name| format!("bucket:{name}")).collect(), report.to_json())?;
    let code = match report.state {
        UsageState::Ok => 0,
        UsageState::Alert => 1,
        UsageState::Unavailable => evidence_client::error::EXIT_UNAVAILABLE as u8,
    };
    Ok((usage_output(&report)?, code))
}

fn usage_output(report: &UsageReport) -> Result<Rendered, EvidenceError> {
    let data = parse(&canonical(&report.to_json()))?;
    let mut prose = vec![
        heading(format!("R2 usage {} to {}", report.period_start, report.period_end)),
        paragraph(vec![strong(&format!("{}. ", report.state.as_str())), RenderNode::text(report.reason.clone())]),
    ];
    if let Some(meters) = &report.meters {
        let mut rows = vec![row(&["Meter", "Used", "Free allowance", "Share"])];
        for (name, meter) in ["Storage (bytes)", "Class A", "Class B"].iter().zip(meters) {
            let share = format!("{}.{}%", meter.per_mille() / 10, meter.per_mille() % 10);
            rows.push(row(&[name, &meter.used.to_string(), &meter.allowance.to_string(), &share]));
        }
        prose.push(RenderNode::table(vec![ColumnAlign::Left; 4], rows));
    }
    Ok(Rendered { data, prose })
}

fn counts(counts: &ClassCounts) -> Json {
    let mut object = Object::new();
    object
        .insert("get", Json::uint(counts.get))
        .insert("head", Json::uint(counts.head))
        .insert("put", Json::uint(counts.put))
        .insert("list", Json::uint(counts.list))
        .insert("delete", Json::uint(counts.delete))
        .insert("other", Json::uint(counts.other));
    Json::Object(object)
}

async fn inventory_command(journal_args: &JournalArgs) -> Result<(Rendered, u8), EvidenceError> {
    let store = store()?;
    let mut journal_file = open_journal(journal_args)?;
    let context = evidence_client::RepositoryContext::rusty_biscuit();
    let report = match inventory::inventory(&store, &context).await {
        Ok(report) => report,
        Err(error) => {
            journal(&mut journal_file, "operator inventory", "error", Vec::new(), error_document(&error))?;
            return Err(error);
        }
    };
    let mut document = report.to_json();
    if let Json::Object(object) = &mut document {
        let requests = store.requests();
        let mut transport = Object::new();
        transport.insert("calls", counts(&requests.calls)).insert("attempts", counts(&requests.attempts));
        object.insert("transport", Json::Object(transport));
    }
    journal(&mut journal_file, "operator inventory", "completed", Vec::new(), document.clone())?;
    let data = parse(&canonical(&document))?;
    let mut rows = vec![row(&["Class", "Objects", "Bytes"])];
    for (name, tally) in &report.classes {
        rows.push(row(&[name, &tally.objects.to_string(), &tally.bytes.to_string()]));
    }
    let prose = vec![
        heading("Evidence bucket inventory".to_owned()),
        paragraph(vec![RenderNode::text(format!(
            "{} objects, {} bytes: {}.{}% of the Free storage allowance. {} records, {} holding both a pass and a failure.",
            report.total.objects,
            report.total.bytes,
            report.storage_per_mille / 10,
            report.storage_per_mille % 10,
            report.records,
            report.mixed_outcome_records
        ))]),
        RenderNode::table(vec![ColumnAlign::Left; 3], rows),
    ];
    Ok((Rendered { data, prose }, 0))
}
