//! What every command module shares: output arguments and rendering, the
//! async runtime, storage and client construction, and the exit mapping of
//! an [`EvidenceError`].

use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use biscuit_terminal::output::{OutputTarget, WidthRequest, render_output, resolve_width};
use biscuit_terminal::terminal::Terminal;
use clap::Args;
use evidence_client::git_inputs::ObjectId;
use evidence_client::migration::{AuthorityReading, github_authority};
use evidence_client::pending::{AppendResult, BundleStatus, PendingBundle, TargetState};
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::storage::r2::R2Store;
use evidence_client::{EvidenceClient, EvidenceError, Forge, RepositoryContext, Services, SystemClock};
use renderable::tree::{Document as Prose, HeadingDepth, RenderNode};
use renderable::{CommandOutput, OutputOptions, TerminalProfile};
use serde_json::Value;

/// Output controls every command accepts.
#[derive(Args, Debug, Clone)]
pub struct OutputArgs {
    /// Output target: terminal, plain, markdown, markdown-plus, html, json,
    /// json5, yaml, or toml.
    #[arg(long, default_value = "terminal")]
    output: OutputTarget,
    /// Width: N, N%, auto, source, or unlimited.
    #[arg(long, value_parser = biscuit_terminal::output::parse_width_request, default_value = "auto")]
    width: WidthRequest,
}


/// One command's result in both output families.
pub(crate) struct Rendered {
    pub(crate) data: Value,
    pub(crate) prose: Vec<RenderNode>,
}

impl CommandOutput for Rendered {
    type Data = Value;

    fn as_prose(&self) -> Prose {
        Prose::new(RenderNode::root(self.prose.clone()))
    }

    fn as_data(&self) -> Value {
        self.data.clone()
    }
}


pub(crate) fn env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// Today's date in UTC, `YYYY-MM-DD`.
pub(crate) fn today() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |elapsed| elapsed.as_secs_f64());
    evidence_client::inspection::format_recorded(seconds)[..10].to_owned()
}

pub(crate) fn read(path: &Path) -> Result<Vec<u8>, EvidenceError> {
    std::fs::read(path).map_err(|error| EvidenceError::InvalidInput(format!("{}: {error}", path.display())))
}


pub(crate) fn store() -> Result<R2Store, EvidenceError> {
    let home = std::env::home_dir();
    let config = evidence_client::config::load(env, home.as_deref())?.ok_or_else(|| {
        EvidenceError::InvalidInput(
            "no evidence store is configured: set EVIDENCE_R2_* or EVIDENCE_R2_READ_*, or write the host config file"
                .to_owned(),
        )
    })?;
    R2Store::new(&config.settings)
}

/// The bucket under this machine's writer key.
pub(crate) fn writer_store() -> Result<R2Store, EvidenceError> {
    R2Store::new(&evidence_client::config::direct_writer(env, std::env::home_dir().as_deref())?.settings)
}

/// Stores a finished run's results directly in the bucket.
pub(crate) async fn store_bundle(repo: &Path, bundle: &PendingBundle) -> Result<AppendResult, EvidenceError> {
    if bundle.manifest().targets.is_empty() {
        return Err(EvidenceError::InvalidInput(format!("bundle {} holds no result of a listed test, so there is nothing to store", bundle.id())));
    }
    let result = client_over(writer_store()?, repo, Arc::new(NoForge))?.append(bundle).await?;
    match result.status {
        BundleStatus::Published => Ok(result),
        BundleStatus::Busy => Err(EvidenceError::Unavailable(format!("another process is storing bundle {}", bundle.id()))),
        BundleStatus::Retained => {
            let failures: Vec<String> = result
                .targets
                .iter()
                .filter_map(|target| match &target.state {
                    TargetState::Failed(error) => {
                        Some(format!("{}/{}/{}: {error}", target.cell.package, target.cell.environment, target.cell.gate))
                    }
                    _ => None,
                })
                .collect();
            Err(EvidenceError::Unavailable(format!("not every result was stored: {}", failures.join("; "))))
        }
    }
}

pub(crate) fn client(repo: &Path, forge: Arc<dyn Forge>) -> Result<EvidenceClient, EvidenceError> {
    client_over(store()?, repo, forge)
}

fn client_over(store: R2Store, repo: &Path, forge: Arc<dyn Forge>) -> Result<EvidenceClient, EvidenceError> {
    let git = evidence_client::git_inputs::GixObjects::open(repo)?;
    let services = Services {
        store: Arc::new(store),
        git: Arc::new(git),
        forge,
        clock: Arc::new(SystemClock),
        local: Arc::new(evidence_client::recording::NativeFiles),
    };
    Ok(EvidenceClient::new(RepositoryContext::rusty_biscuit(), services))
}

/// Runs `work` on a current-thread runtime and prints its result, or the
/// error: on stdout as a data value for a data target, on stderr otherwise.
pub(crate) fn run(
    output: &OutputArgs,
    work: impl Future<Output = Result<(Rendered, u8), EvidenceError>>,
) -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => return fail(output, &EvidenceError::Unavailable(format!("the async runtime: {error}"))),
    };
    match runtime.block_on(work) {
        Ok((rendered, code)) => match print(output, &rendered) {
            Ok(()) => ExitCode::from(code),
            Err(error) => fail(output, &error),
        },
        Err(error) => fail(output, &error),
    }
}

pub(crate) fn print(output: &OutputArgs, rendered: &Rendered) -> Result<(), EvidenceError> {
    use std::io::IsTerminal as _;
    let stdout_terminal = std::io::stdout().is_terminal();
    let terminal = Terminal::new();
    let columns = stdout_terminal.then(|| terminal.detected_columns()).flatten();
    let width = resolve_width(output.width, env("OUTPUT_COLUMNS").as_deref(), columns)
        .map_err(|error| EvidenceError::InvalidInput(error.to_string()))?;
    let profile = if output.output.is_data() || !stdout_terminal { TerminalProfile::plain() } else { terminal.output_profile() };
    let options = OutputOptions::new(width.width, profile);
    let mut text = render_output(rendered, output.output, &options)
        .map_err(|error| EvidenceError::Unavailable(format!("rendering the output: {error}")))?
        .text;
    if !text.ends_with('\n') {
        text.push('\n');
    }
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
        .map_err(|error| EvidenceError::Unavailable(format!("writing the output: {error}")))
}

/// Exit 2 (invalid input) leaves stdout empty; 6 and 7 still give a data
/// target its one value.
pub(crate) fn fail(output: &OutputArgs, error: &EvidenceError) -> ExitCode {
    let code = error.exit_code();
    if output.output.is_data() && !matches!(error, EvidenceError::InvalidInput(_)) {
        let data = Rendered {
            data: serde_json::json!({"error": {"exit_code": code, "message": error.to_string()}}),
            prose: Vec::new(),
        };
        if print(output, &data).is_ok() {
            return ExitCode::from(code as u8);
        }
    }
    let _ = writeln!(std::io::stderr(), "error: {error}");
    ExitCode::from(code as u8)
}


pub(crate) fn parse(text: &str) -> Result<Value, EvidenceError> {
    serde_json::from_str(text).map_err(|error| EvidenceError::Integrity(format!("canonical JSON did not parse: {error}")))
}

pub(crate) fn reasons(reasons: &[String]) -> Vec<RenderNode> {
    if reasons.is_empty() {
        return Vec::new();
    }
    let items = reasons.iter().map(|reason| RenderNode::list_item(None, vec![paragraph(vec![RenderNode::text(reason.clone())])]));
    vec![RenderNode::list(false, None, items.collect())]
}

pub(crate) fn heading(text: String) -> RenderNode {
    RenderNode::heading(HeadingDepth::new(2).expect("2 is a heading depth"), vec![RenderNode::text(text)])
}

pub(crate) fn paragraph(children: Vec<RenderNode>) -> RenderNode {
    RenderNode::paragraph(children)
}

pub(crate) fn strong(text: &str) -> RenderNode {
    RenderNode::strong(vec![RenderNode::text(text)])
}

pub(crate) fn row(cells: &[&str]) -> RenderNode {
    RenderNode::table_row(cells.iter().map(|cell| RenderNode::table_cell(vec![RenderNode::text(*cell)])).collect())
}


/// The forge of a command that reads nothing from GitHub.
pub(crate) struct NoForge;

#[async_trait::async_trait]
impl Forge for NoForge {
    async fn pull_request(&self, _: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Err(EvidenceError::InvalidInput("this command reads nothing from GitHub".to_owned()))
    }
    async fn merged_pull_requests(&self, _: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        Err(EvidenceError::InvalidInput("this command reads nothing from GitHub".to_owned()))
    }
    async fn branch_head(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(EvidenceError::InvalidInput("this command reads nothing from GitHub".to_owned()))
    }
    async fn tag_target(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(EvidenceError::InvalidInput("this command reads nothing from GitHub".to_owned()))
    }
    async fn release(&self, _: &str) -> Result<Option<ReleaseFacts>, EvidenceError> {
        Err(EvidenceError::InvalidInput("this command reads nothing from GitHub".to_owned()))
    }
}

/// The configured store, or `None` when no configuration exists.
pub(crate) fn configured_store() -> Result<Option<R2Store>, EvidenceError> {
    let home = std::env::home_dir();
    match evidence_client::config::load(env, home.as_deref())? {
        Some(config) => R2Store::new(&config.settings).map(Some),
        None => Ok(None),
    }
}

/// The reading from canonical main, independent of optional bucket access.
pub(crate) async fn authority() -> Result<AuthorityReading, EvidenceError> {
    Ok(github_authority(env, std::env::home_dir().as_deref()).await)
}

/// Refuses a staged R2 operation unless the authority is `r2`.
pub(crate) async fn require_r2(operation: &str) -> Result<(), EvidenceError> {
    let reading = authority().await?;
    if reading.authority == evidence_client::migration::Authority::R2 {
        Ok(())
    } else {
        Err(evidence_client::migration::not_authoritative(&reading, operation))
    }
}

/// A protected mutation requires the live canonical main signal.
pub(crate) async fn require_live_r2(operation: &str) -> Result<(), EvidenceError> {
    use evidence_client::migration::{Authority, AuthoritySource, not_authoritative};
    let reading = authority().await?;
    if reading.authority == Authority::R2 && matches!(reading.source, AuthoritySource::CanonicalMain(_)) {
        Ok(())
    } else {
        Err(not_authoritative(&reading, operation))
    }
}

/// Require the protected writer credential before an operation can mutate R2.
pub(crate) fn refuse_read_only(operation: &str) -> Result<(), EvidenceError> {
    evidence_client::config::writer(env).map(|_| ()).map_err(|error| {
        EvidenceError::InvalidInput(format!("{operation}: {error}"))
    })
}
