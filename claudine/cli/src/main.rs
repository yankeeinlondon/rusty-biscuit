// Production builds may not construct or clear a child command directly; see
// `child_environment` and `clippy.toml`. Tests keep the plain constructors.
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]

use std::ffi::OsString;

use claudine::provider::Provider;
use color_eyre::eyre::{Report, Result};

mod args;
mod argv;
mod cli_utils;
mod commands;
mod completion;
mod log;
mod output;
mod perf;
mod provider_values;
mod request;
mod shutdown;
mod steering;
mod table_utils;
mod telemetry;
mod terminal_gate;

use args::{Cli, Commands};

fn wrapper_command(
    command: Commands,
) -> std::result::Result<(Provider, commands::wrap::WrapperArgs), Box<Commands>> {
    match command {
        Commands::Claude(args) => Ok((Provider::Claude, args)),
        Commands::Codex(args) => Ok((Provider::Codex, args)),
        Commands::Gemini(args) => Ok((Provider::Gemini, args)),
        Commands::Kimi(args) => Ok((Provider::KimiCode, args)),
        Commands::Qwen(args) => Ok((Provider::QwenCode, args)),
        Commands::Opencode(args) => Ok((Provider::OpenCode, args)),
        Commands::Goose(args) => Ok((Provider::Goose, args)),
        Commands::Kilo(args) => Ok((Provider::Kilo, args)),
        Commands::Pi(args) => Ok((Provider::Pi, args)),
        Commands::Antigravity(args) => Ok((Provider::Antigravity, args)),
        other => Err(Box::new(other)),
    }
}

/// Attach the arguments after the composition file
/// ([`argv::partition_composition_tail`]) to the composition command's shared
/// args, for type-aware ownership once the file is read. A no-op for every
/// other command.
fn inject_caller_arguments(cli: &mut Cli, arguments: claudine::composition::ArgumentsAfterFile) {
    let Some(command) = cli.command.as_mut() else {
        return;
    };
    let shared = match command {
        Commands::Compose(args) => &mut args.shared,
        Commands::InlineCompose(args) => &mut args.shared,
        Commands::Sequence(args) => &mut args.shared,
        _ => return,
    };
    shared.caller_arguments = arguments;
}

/// Check if the Claudine config file exists and is valid. If not (missing or
/// old-format that was backed up), run the initialization process so a
/// config is available for the command about to run.
async fn ensure_config_exists() -> Result<()> {
    if !load_existing_config()? {
        commands::init_wizard::run_initialization().await?;
    }
    Ok(())
}

/// Loads the user's Claudine configuration, reporting its load notices;
/// `false` when there is none to use (missing, or a pre-2026 file the load
/// backed up), so initialization must write one.
pub(crate) fn load_existing_config() -> Result<bool> {
    // A legacy `config.json` counts: the load below converts it.
    if !claudine::dispatch::loader::user_config_exists() {
        return Ok(false);
    }

    // The file exists, but it may be a legacy or pre-2026 file. The load
    // converts a legacy `config.json`, and backs up a pre-2026 one and
    // returns ConfigNotFound.
    match claudine::dispatch::loader::load_claudine_config_with_notices(None, None) {
        Ok(loaded) => {
            for notice in &loaded.notices {
                let text = format!("{} ({})", notice.message, notice.code);
                match notice.level {
                    claudine::config::json_conversion::NoticeLevel::Warning => log::warn(&text),
                    _ => log::message(&text),
                }
            }
            Ok(true)
        }
        // Old-format was detected and backed up; initialization runs again.
        Err(claudine::error::ClaudineError::ConfigNotFound(_)) => Ok(false),
        // Other errors (parse, validation) should propagate.
        Err(e) => Err(e.into()),
    }
}

/// The clap command model shared by normal parsing and composition help.
///
/// Returned unbuilt: [`root_help_request`] adds `ignore_errors`, a global
/// setting clap propagates to subcommands only while building, so a caller
/// that renders from the model calls `Command::build` itself.
fn build_cli_command(is_wrapper: bool) -> clap::Command {
    use clap::CommandFactory;

    let mut cmd = <Cli as CommandFactory>::command();
    inject_subcommand_help_flag(&mut cmd);

    if is_wrapper {
        for name in argv::WRAPPER_SUBCOMMANDS {
            if let Some(sub) = cmd.find_subcommand_mut(*name) {
                let muted = std::mem::replace(sub, clap::Command::new("__placeholder__"));
                let _ = std::mem::replace(sub, muted.ignore_errors(true));
            }
        }
    }
    cmd
}

/// The built clap command for composition subcommand `command_name`.
///
/// The root is built first so the child carries the inherited global options
/// and the parent-qualified usage line (`claudine compose …`).
fn composition_help_command(command_name: &str, plain: bool) -> clap::Command {
    let mut root = build_cli_command(false);
    root.build();
    let child = root
        .find_subcommand_mut(command_name)
        .unwrap_or_else(|| unreachable!("`{command_name}` is a composition subcommand"));
    let child = std::mem::replace(child, clap::Command::new("__placeholder__"));
    if plain {
        child.color(clap::ColorChoice::Never)
    } else {
        child
    }
}

/// Print `command_name`'s compact clap help to stdout. No argument is parsed,
/// so nothing about the user's invocation can fail here.
fn print_composition_help(command_name: &str, plain: bool) -> std::io::Result<()> {
    composition_help_command(command_name, plain).print_help()?;
    println!();
    Ok(())
}

/// Answer a help request [`argv::select_help`] selected, then
/// exit 0 before any composition bootstrap.
///
/// `plain` comes from an exact `--plain` before the first literal `--`, on
/// either side of the command.
fn answer_selected_help(destination: argv::HelpDestination, raw: &[OsString]) -> Result<()> {
    let stop = argv::first_dash_dash_index(raw).unwrap_or(raw.len());
    let plain = raw[..stop].iter().any(|token| token.to_str() == Some("--plain"));
    match destination {
        argv::HelpDestination::Root => {
            log::set_plain(plain);
            commands::help::run()
        }
        argv::HelpDestination::Composition(command) => {
            Ok(print_composition_help(command, plain)?)
        }
        argv::HelpDestination::Wrapper(command) => {
            log::set_plain(plain);
            let provider = wrapper_provider(command)
                .ok_or_else(|| color_eyre::eyre::eyre!("`{command}` is not a wrapper command"))?;
            commands::wrap::flags::print_wrapper_help(provider);
            Ok(())
        }
    }
}

/// The provider a wrapper subcommand name runs, read through the same
/// [`Commands`] mapping dispatch uses.
fn wrapper_provider(command: &str) -> Option<Provider> {
    use clap::FromArgMatches;

    let matches = build_cli_command(true).try_get_matches_from(["claudine", command]).ok()?;
    let cli = Cli::from_arg_matches(&matches).ok()?;
    wrapper_command(cli.command?).ok().map(|(provider, _)| provider)
}

/// CLI parsing over an already-normalized argv.
///
/// Both wrapper and non-wrapper paths go through [`build_cli_command`] so we
/// can:
///
/// - Inject `--help`/`-h` (an `ArgAction::Help`) on every non-wrapper
///   subcommand, nested ones included. The root `Cli` sets
///   `disable_help_flag = true` for custom help routing, and clap propagates
///   that disable through to subcommands, so without injection
///   `claudine <subcmd> --help` errors with `unexpected argument '--help'`.
/// - Mark each wrapper subcommand with `ignore_errors(true)` so unknown
///   flags destined for the wrapped agent CLI flow into the `passthrough`
///   bucket instead of aborting with a clap error.
///
/// Wrapper subcommands deliberately keep their own `help: bool` field plus
/// `print_wrapper_help`; we do not inject `ArgAction::Help` on those, so
/// `claudine codex --help` still routes through the custom wrapper-help
/// renderer.
///
/// On `try_get_matches_from`:
///
/// - `Ok` → build `Cli` from matches.
/// - `Err(_)` with a root help request → the grouped help, via
///   [`root_help_request`]; help never waits on a required argument.
/// - `Err(DisplayHelp | DisplayVersion | DisplayHelpOnMissingArgumentOrSubcommand)`
///   → call `err.exit()` so the injected `ArgAction::Help` prints clap's
///   per-subcommand help screen and exits (matching `Cli::parse_from`'s
///   exit-on-help semantics).
/// - Any other error → fall back to `Cli::parse_from`, which produces the
///   standard clap error message and exits. The fallback is defensive: in
///   practice the manual pass cannot fail for argv we accept here, but a
///   future clap upgrade that tightens `from_arg_matches` cannot silently
///   drop into an `unwrap()` panic.
fn parse_cli_from(argv: &[OsString]) -> Cli {
    use clap::error::ErrorKind;
    use clap::{FromArgMatches, Parser};

    let is_wrapper = argv::find_subcommand(argv, argv::WRAPPER_SUBCOMMANDS).is_some();
    let cmd = build_cli_command(is_wrapper);

    match cmd.clone().try_get_matches_from(argv.iter().cloned()) {
        Ok(matches) => Cli::from_arg_matches(&matches)
            .unwrap_or_else(|_| Cli::parse_from(argv.iter().cloned())),
        Err(err) => {
            if let Some(cli) = root_help_request(cmd, argv) {
                return cli;
            }
            match err.kind() {
                ErrorKind::DisplayHelp
                | ErrorKind::DisplayVersion
                | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => err.exit(),
                _ => Cli::parse_from(argv.iter().cloned()),
            }
        }
    }
}

/// The root help request in `argv`, read without subcommand validation.
///
/// The root `help` is a plain Boolean so the grouped help screen can render
/// it, which means clap only reports it after validating the selected
/// subcommand, so `claudine --help mcp alias` would otherwise fail on the
/// missing required argument before help could display. A root help request
/// outranks every subcommand validation error; the global presentation
/// options are kept so `--plain` and `--debug` still apply to the help screen.
/// Composition help never reaches this point: [`run`] answers it from the
/// original argv first.
fn root_help_request(cmd: clap::Command, argv: &[OsString]) -> Option<Cli> {
    let matches = cmd
        .ignore_errors(true)
        .try_get_matches_from(argv.iter().cloned())
        .ok()?;
    matches.get_flag("help").then(|| Cli {
        verbose: matches.get_count("verbose"),
        debug: matches
            .try_get_one::<args::DebugLevel>("debug")
            .ok()
            .flatten()
            .copied(),
        plain: matches.get_flag("plain"),
        help: true,
        command: None,
    })
}

/// Subcommand names that must NOT receive an `ArgAction::Help` injection.
///
/// Wrapper subcommands manage their own help via a manual `help: bool` field
/// plus `print_wrapper_help`. Hidden subcommands either declare their own help
/// surface or are never invoked interactively by users.
fn skip_help_injection(name: &str) -> bool {
    argv::WRAPPER_SUBCOMMANDS.contains(&name) || name == "__complete"
}

/// Add `--help`/`-h` (an `ArgAction::Help`) to every subcommand for which
/// [`skip_help_injection`] returns `false`, and to every subcommand nested
/// beneath one (`mcp alias`, …).
///
/// This is necessary because the root `Cli` sets `disable_help_flag = true`
/// (so the custom grouped help can fire on `claudine` / `claudine --help`),
/// and clap propagates that setting to subcommands at every depth. Without
/// re-injection, `claudine <subcmd> --help` errors with
/// `unexpected argument '--help'`. Clap acts on an `ArgAction::Help` before
/// it validates required arguments, so `mcp alias --help` needs no server.
fn inject_subcommand_help_flag(cmd: &mut clap::Command) {
    let names: Vec<String> = cmd
        .get_subcommands()
        .filter(|sub| !skip_help_injection(sub.get_name()))
        .map(|sub| sub.get_name().to_string())
        .collect();

    for name in names {
        if let Some(sub) = cmd.find_subcommand_mut(&name) {
            let owned = std::mem::replace(sub, clap::Command::new("__placeholder__"));
            let _ = std::mem::replace(sub, with_help_flag(owned));
        }
    }
}

fn with_help_flag(cmd: clap::Command) -> clap::Command {
    use clap::{Arg, ArgAction};

    cmd.arg(
        Arg::new("help")
            .short('h')
            .long("help")
            .action(ArgAction::Help)
            .help("Print help"),
    )
    .mut_subcommands(with_help_flag)
}

fn main() -> Result<()> {
    if let Some(code) = run_audio_worker_if_requested()? {
        std::process::exit(code);
    }
    #[cfg(feature = "test-fixtures")]
    commands::wrap::exec::completion_fixture::initialize()?;
    #[cfg(feature = "test-fixtures")]
    claudine::composition::source_open_log::install();
    rustls::crypto::ring::default_provider()
        .install_default()
        .ok();
    terminal_gate::install_report_hooks()?;
    claudine::render::console::set_console_writer(terminal_gate::write_library_line);

    // `run` returns only for an error raised before the runtime exists; every
    // other exit goes through `shutdown::finish` inside the runtime.
    let Err(report) = run();
    render_top_level_error(&report);
    shutdown::exit_before_runtime(exit_code_before_runtime(&report))
}

/// The exit status of an error raised before the runtime: a command line
/// Claudine refused to read is a usage error (2), like clap's own and the
/// `--output` refusal; anything else is 1.
fn exit_code_before_runtime(report: &Report) -> i32 {
    if report.downcast_ref::<argv::PartitionError>().is_some()
        || report.downcast_ref::<argv::MissingWrapperOptionValue>().is_some()
    {
        args::EXIT_USAGE
    } else {
        1
    }
}

fn run_audio_worker_if_requested() -> Result<Option<i32>> {
    if let Some(code) = playa::detached::run_if_worker() {
        return Ok(Some(code));
    }

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    Ok(runtime.block_on(biscuit_speaks::run_if_worker()))
}

/// Deliver the selected classified failure, preserving early-report suppression.
/// An error without a typed projector is an internal diagnostic defect.
fn render_top_level_error(report: &Report) {
    #[cfg(feature = "test-fixtures")]
    write_diagnostic_snapshot_for_tests(report);

    // A lifecycle evaluation error already rendered to stderr at its catch
    // point (Decision #2), before any catch events fired, and a document
    // command reported its document failure where it returned. Suppress the
    // duplicate here while still exiting non-zero.
    if output::error_walker::evaluation_error_already_emitted(report)
        || output::error_walker::document_diagnostic_emitted(report)
    {
        return;
    }
    let term = log::stderr_terminal();
    if output::error_walker::find_check_failed(report.as_ref()).is_none()
        && let Some(event) = output::error_walker::selected_occurrence(report.as_ref())
    {
        output::error_walker::emit_user_event(&event, &term);
        return;
    }
    if let Some(rendered) = output::error_walker::try_render_block_report(report, &term) {
        log::message("");
        log::message(&rendered);
        log::message("");
        return;
    }
    // No producer classified this failure, so the classified entry can name
    // only the check that noticed. The error's own account follows as an
    // ordinary entry: it is not a fact, and nothing else says what went wrong.
    // Built twice: a clone would share the occurrence attached below.
    let unclassified = || darkmatter::findings::Diagnostic::projected("internal.bug", darkmatter::findings::Severity::Error,
        report.to_string(), None);
    let native = unclassified();
    let mut record = unclassified();
    darkmatter::user_events::document::attach(&mut record, "internal/bug",
        serde_json::json!({"invariant":"unclassified_error", "operation":"command"}), true);
    if let Some(occurrence) = record.event.occurrence() {
        record.event = claudine::diagnostics::user_events::attributed(occurrence).into();
    }
    output::error_walker::emit_document_entries(&[record, native]);
}

/// Test seam, compiled only with the `test-fixtures` feature (never into a
/// default or installed build): with `CLAUDINE_TEST_DIAGNOSTIC_SNAPSHOT=<path>`
/// set, writes the structured diagnostic selected for rendering to `<path>`.
///
/// Capture failures are deliberately ignored so this seam cannot replace the
/// original error.
#[cfg(feature = "test-fixtures")]
fn write_diagnostic_snapshot_for_tests(report: &Report) {
    use claudine::diagnostics::DiagnosticSnapshotExt;

    if let Some(path) = std::env::var_os("CLAUDINE_TEST_DIAGNOSTIC_SNAPSHOT")
        && let Some(snapshot) =
            claudine::diagnostics::DiagnosticSnapshot::select(report.as_ref())
        && let Ok(encoded) = serde_json::to_vec(&snapshot)
    {
        let _ = std::fs::write(path, encoded);
    }
}

fn run() -> Result<std::convert::Infallible> {
    let process_start = std::time::Instant::now();

    // When invoked as a completion subprocess (COMPLETE=<shell> claudine …),
    // `maybe_complete` writes either a registration snippet or candidate
    // list to stdout and exits before returning. In normal runs it is a
    // no-op and control falls through to argv normalization. Must run
    // *before* `argv::normalize(...)` so the normalizer's COMPLETE guard
    // never has to absorb a completion subprocess on the happy path.
    completion::maybe_complete();

    let raw_argv: Vec<OsString> = std::env::args_os().collect();

    // Help for a composition or wrapper command is selected from the original
    // argv, before normalization moves the token and before the ownership
    // partitions, the `--output` refusal, or configuration loading can reject
    // the invocation. It reads no input and exits 0 here.
    if let Some(destination) =
        argv::select_help(&raw_argv, argv::completion_mode_active())
    {
        answer_selected_help(destination, &raw_argv)?;
        shutdown::exit_before_runtime(0);
    }

    // Claudine has no per-run `--allow host=HOST`, so a refused remote read
    // names the `network` setting alone.
    let _ = darkmatter::config::network::install_network_remedy(darkmatter::config::network::NetworkRemedy::Setting);

    let perf_bootstrap = perf::scan_perf_bootstrap(&raw_argv);

    let arg_parse_start = std::time::Instant::now();
    let normalized: Vec<OsString> = argv::normalize(raw_argv);

    // Ownership partition (replaces the retired Rule 3): split composition argv
    // into the Claudine argv handed to clap and the agent tail forwarded to the
    // provider. Non-composition argv passes through unchanged with an empty tail.
    let (argv, caller_arguments) = argv::partition_composition_tail(normalized)?;
    // A wrapper owns every option it declares wherever it is written before
    // the first `--`; clap reads them only ahead of the first positional.
    let argv = argv::hoist_wrapper_options(argv)?;

    // Pre-scan the normalized argv for --plain so clap's ANSI styling is
    // disabled before parsing. Uses the same token stream the parse will see.
    let is_plain = argv.iter().any(|tok| tok.to_str() == Some("--plain"));
    if is_plain {
        // SAFETY: this runs during single-threaded process bootstrap, before
        // the Tokio runtime is constructed and before any worker threads or
        // background tasks exist. No concurrent environment access is possible
        // yet, so mutating the process environment upholds Rust 2024's
        // `std::env::set_var` safety contract.
        unsafe {
            std::env::set_var("NO_COLOR", "1");
        }
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    Ok(runtime.block_on(async_main(
        argv,
        caller_arguments,
        perf_bootstrap,
        arg_parse_start,
        process_start,
    )))
}

/// Run the command, render any error, and exit through the shutdown path.
///
/// The error block renders before the drain so it precedes any
/// pending-delivery warning.
async fn async_main(
    argv: Vec<OsString>,
    caller_arguments: claudine::composition::ArgumentsAfterFile,
    perf_bootstrap: perf::PerfBootstrap,
    arg_parse_start: std::time::Instant,
    process_start: std::time::Instant,
) -> std::convert::Infallible {
    let code = match dispatch(
        argv,
        caller_arguments,
        perf_bootstrap,
        arg_parse_start,
        process_start,
    )
    .await
    {
        Ok(code) => code,
        Err(report) => {
            render_top_level_error(&report);
            if report.downcast_ref::<claudine::diagnostics::RestoredDiagnostic>()
                .is_some_and(|diagnostic| diagnostic.snapshot().code == "usage.invalid_argument")
            {
                args::EXIT_USAGE
            } else {
                1
            }
        }
    };
    shutdown::finish(code).await
}

/// The exit code of a dry run `cli` asks for whose request could not be
/// captured (`error`), reported as its only finding; `None` when `cli` is
/// not a dry run.
fn unprepared_dry_run(cli: &Cli, error: &(dyn std::error::Error + 'static)) -> Option<i32> {
    if cli.help {
        return None;
    }
    let (mode, shared, _) = cli.command.as_ref().and_then(commands::document_check::dry_run_request)?;
    Some(commands::document_check::run_unprepared(mode, shared, error))
}

/// Parse the CLI and run the selected command, returning its exit code.
async fn dispatch(
    argv: Vec<OsString>,
    caller_arguments: claudine::composition::ArgumentsAfterFile,
    perf_bootstrap: perf::PerfBootstrap,
    arg_parse_start: std::time::Instant,
    process_start: std::time::Instant,
) -> Result<i32> {
    let mut cli = parse_cli_from(&argv);
    // Ahead of everything that prepares a run, even the launch directory and
    // configuration, so a refused `--output` creates and launches nothing.
    if let Some(refusal) = cli.command.as_ref().and_then(args::refuse_output_option) {
        log::message(&refusal);
        return Ok(args::EXIT_USAGE);
    }
    if cli.command.as_ref().is_some_and(commands::document_check::asks_for_dry_run_shell) {
        log::message(commands::document_check::DRY_RUN_SHELL_REMOVED);
        return Ok(args::EXIT_USAGE);
    }
    let launch_mode = if matches!(cli.command, Some(Commands::Handle(_))) {
        claudine::child_environment::LaunchDirectoryMode::ProviderHook
    } else {
        claudine::child_environment::LaunchDirectoryMode::Ordinary
    };
    // A dry run reports even an unreadable launch directory as its one
    // finding, never through the standard error report.
    let launch_dir = match claudine::child_environment::initialize_process_launch_directory(launch_mode) {
        Ok(launch_dir) => launch_dir,
        Err(error) => return unprepared_dry_run(&cli, &error).map_or_else(|| Err(error.into()), Ok),
    };
    if let Err(error) = request::initialize(launch_dir) {
        return unprepared_dry_run(&cli, &error).map_or_else(|| Err(error.into()), Ok);
    }
    // Attach the partitioned agent tail to the composition command. The tail is
    // captured before clap and never reconstructed from clap matches or argv.
    inject_caller_arguments(&mut cli, caller_arguments);
    let perf_arg_parsing = arg_parse_start.elapsed();
    log::set_plain(cli.plain);

    // A document dry run is the passive check, dispatched before tracing,
    // the Darkmatter configuration load (which can create or migrate files),
    // the wrapper, and first-run setup; it reports every failure itself.
    if !cli.help
        && let Some((mode, shared, args)) = cli.command.as_ref().and_then(commands::document_check::dry_run_request)
    {
        return Ok(commands::document_check::run(mode, shared, args));
    }

    let tracing_start = std::time::Instant::now();
    telemetry::init_tracing(cli.debug);
    let root_span = telemetry::root_span(&cli);
    let _root_guard = root_span.enter();
    let perf_tracing_init = tracing_start.elapsed();

    if cli.help || cli.command.is_none() {
        return commands::help::run().map(|()| 0);
    }

    // Ahead of Darkmatter's configuration and first-run setup: listing reads
    // only the embedded inventory, and `publish` writes only the registration
    // tree, so neither needs nor changes any configuration.
    if let Some(Commands::Registrations(args)) = &cli.command {
        return commands::registrations::run(args).map(|()| 0);
    }

    // Also ahead of Darkmatter's configuration and first-run setup: a missing
    // or broken configuration is what `doctor` diagnoses, so reading it here
    // would stop the diagnosis, and setup or conversion would write files an
    // inspection must leave as found.
    if let Some(Commands::Doctor(args)) = &cli.command {
        return commands::doctor::run(args);
    }

    // Also ahead of them: the report reads only the checkout, Git, and the
    // Tree Hugger cache, so a configuration problem must not stop it and
    // setup must not precede it.
    if let Some(Commands::BlastRadius(args)) = &cli.command {
        return commands::blast_radius::run(args);
    }

    // Darkmatter's configuration is read once, before any hook, agent,
    // provider, or composition is dispatched; one that does not load stops
    // the run. Completion stays passive and reads none.
    if !matches!(cli.command, Some(Commands::Completions(_) | Commands::Complete(_))) {
        let config = request::darkmatter_config().map_err(|error| Report::new(error.clone()))?;
        // A provider hook and `steer` answer a machine on their streams, so
        // only a run a person reads hears that the load created the user
        // file, or could not.
        if !matches!(cli.command, Some(Commands::Handle(_) | Commands::Steer(_))) {
            for notice in config.diagnostics() {
                if notice.code == darkmatter::config::load::CONFIG_CREATED_CODE {
                    log::message(&format!("Darkmatter configuration: {}", notice.message));
                } else if notice.code == darkmatter::config::load::CONFIG_MISSING_CODE
                    && config.user_config_missing().is_some()
                {
                    log::warn(&format!("Darkmatter configuration: {}", notice.message));
                }
            }
        }
    }

    let perf_enabled = perf_bootstrap.enabled;

    let pre_dispatch = process_start.elapsed();

    let command = match wrapper_command(cli.command.unwrap()) {
        Ok((provider, args)) => {
            // Wrapper commands also need config — check before launching
            let config_start = std::time::Instant::now();
            ensure_config_exists().await?;
            let perf_config_loading = config_start.elapsed();

            let startup_timings = if perf_enabled {
                Some(perf::StartupTimings {
                    arg_parsing: perf_arg_parsing,
                    tracing_init: perf_tracing_init,
                    config_loading: perf_config_loading,
                    pre_dispatch,
                    prep_phase: std::time::Duration::ZERO,
                    process_start,
                    prep_substages: Vec::new(),
                })
            } else {
                None
            };

            return commands::wrap::run_provider_wrapper(
                provider,
                args,
                cli.verbose,
                startup_timings,
            );
        }
        Err(command) => *command,
    };

    // Commands that must work without config (handle is a hook callback,
    // completions is shell setup, __complete runs under a shell completion
    // pipeline, and steer must never change configuration or prompt a
    // `--json` caller; setup loads or writes its own without prompting).
    // Everything else requires config, and a missing one starts the
    // interactive setup wizard.
    let needs_config = !matches!(
        command,
        Commands::Handle(_)
            | Commands::Completions(_)
            | Commands::Complete(_)
            | Commands::Steer(_)
            | Commands::Setup(_)
    );

    let perf_config_loading = if needs_config {
        let config_start = std::time::Instant::now();
        ensure_config_exists().await?;
        config_start.elapsed()
    } else {
        std::time::Duration::ZERO
    };

    let startup_timings = if perf_enabled {
        Some(perf::StartupTimings {
            arg_parsing: perf_arg_parsing,
            tracing_init: perf_tracing_init,
            config_loading: perf_config_loading,
            pre_dispatch,
            prep_phase: std::time::Duration::ZERO,
            process_start,
            prep_substages: Vec::new(),
        })
    } else {
        None
    };

    let result = match command {
        Commands::Handle(args) => return commands::handle::run(args).await,
        Commands::Completions(args) => commands::completions::run(args),
        Commands::Complete(args) => commands::completions::run_complete(args),
        Commands::Config(args) => commands::config_tui::run(args).await,
        Commands::Sync(args) => commands::sync::run(args).await,
        Commands::Hooks(args) => commands::hooks::run(args, cli.verbose > 0),
        Commands::Actions(args) => commands::actions::run(args, cli.verbose > 0),
        Commands::Skills(args) => commands::skills::run(args, cli.verbose > 0).await,
        Commands::Agents(args) => commands::agents::run(args, cli.verbose > 0).await,
        Commands::SlashCommands(args) => commands::slash_commands::run(args, cli.verbose > 0).await,
        Commands::Providers(args) => commands::providers::run(args),
        Commands::Signals(args) => commands::signals::run(args),
        Commands::Logs(args) => commands::logs::run(args).await,
        Commands::Setup(args) => commands::setup::run(args).await,
        Commands::Uninstall(args) => commands::uninstall::run(args),
        Commands::Mcp(args) => commands::mcp::run(args),
        Commands::Claude(_)
        | Commands::Codex(_)
        | Commands::Gemini(_)
        | Commands::Kimi(_)
        | Commands::Qwen(_)
        | Commands::Opencode(_)
        | Commands::Goose(_)
        | Commands::Kilo(_)
        | Commands::Pi(_)
        | Commands::Antigravity(_) => unreachable!("wrapper commands are handled before this match"),
        // A document command reports its document failure as log entries
        // where it returns; the outer renderer keeps every other failure.
        Commands::Compose(args) => {
            return commands::compose::run_compose(args, cli.verbose, startup_timings)
                .map_err(output::error_walker::emit_document_failure);
        }
        Commands::InlineCompose(args) => {
            return commands::compose::run_inline_compose(args, cli.verbose, startup_timings)
                .map_err(output::error_walker::emit_document_failure);
        }
        Commands::Sequence(args) => {
            return commands::sequence::run_sequence(args, cli.verbose, startup_timings)
                .map_err(output::error_walker::emit_document_failure);
        }
        Commands::Steer(args) => return Ok(commands::steer::run(args).await),
        Commands::Dashboard(args) => commands::dashboard::run(args).await,
        Commands::Context(args) => commands::context::run(args),
        Commands::Errors(args) => commands::errors::run(args),
        Commands::Registrations(_) => unreachable!("`registrations` is handled before configuration loads"),
        Commands::Doctor(_) => unreachable!("`doctor` is handled before configuration loads"),
        Commands::BlastRadius(_) => unreachable!("`blast-radius` is handled before configuration loads"),
    };
    result.map(|()| 0)
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    /// Clap checks a command's definition lazily, only for the subcommand an
    /// argv selects; this walks the whole tree so an injected `-h` that
    /// collides with a nested subcommand's own short flag fails here.
    #[test]
    fn injected_help_flags_are_valid_on_every_subcommand() {
        let mut cmd = <super::Cli as CommandFactory>::command();
        super::inject_subcommand_help_flag(&mut cmd);
        cmd.debug_assert();
    }
}

#[cfg(test)]
mod composition_help {
    use std::collections::BTreeSet;
    use std::ffi::OsString;

    use clap::ArgAction;
    use clap::error::ErrorKind;
    use claudine::provider::PROVIDERS_DISPLAY_ORDER;

    use super::{argv::COMPOSITION_SUBCOMMANDS, build_cli_command, composition_help_command};

    fn rendered(command: &str) -> String {
        composition_help_command(command, true)
            .render_help()
            .to_string()
    }

    #[test]
    fn shared_model_builds_without_definition_failures() {
        // `debug_assert` builds the tree and panics on duplicate arguments,
        // groups naming missing arguments, or conflicting short flags.
        build_cli_command(false).debug_assert();
        build_cli_command(true).debug_assert();
    }

    #[test]
    fn each_command_renders_its_own_parent_qualified_screen() {
        for command in COMPOSITION_SUBCOMMANDS {
            let help = rendered(command);
            assert!(
                help.contains(&format!("Usage: claudine {command} [OPTIONS] <ARG>...")),
                "{command}: {help}"
            );
            for option in ["--help", "--plain", "--verbose", "--debug", "--provider", "--set"] {
                assert!(help.contains(option), "{command} lacks {option}: {help}");
            }
            assert!(
                help.contains(&format!("claudine {command} ")) && help.contains("-- --help"),
                "{command} lacks its forwarding example: {help}"
            );
            assert!(!help.contains("Composition:"), "{command}: {help}");
        }
    }

    fn os_argv(tokens: &[&str]) -> Vec<OsString> {
        tokens.iter().map(OsString::from).collect()
    }

    /// The `--<first alias>` switch of every provider, derived the way
    /// `argv::provider_for_boolean_flag` derives the accepted shortcuts.
    fn catalog_shortcuts() -> BTreeSet<String> {
        PROVIDERS_DISPLAY_ORDER
            .iter()
            .map(|provider| {
                let alias = provider.cli_aliases().first().unwrap_or_else(|| {
                    panic!("{} has no catalog alias", provider.as_slug())
                });
                format!("--{alias}")
            })
            .collect()
    }

    #[test]
    fn every_catalog_shortcut_is_a_visible_option_of_every_command() {
        let expected = catalog_shortcuts();
        assert_eq!(expected.len(), PROVIDERS_DISPLAY_ORDER.len());
        for command in COMPOSITION_SUBCOMMANDS {
            let child = composition_help_command(command, true);
            let group = child
                .get_groups()
                .find(|group| group.get_id() == "compose_provider")
                .unwrap_or_else(|| panic!("{command} lacks the provider group"));
            let declared: BTreeSet<String> = group
                .get_args()
                .filter(|id| *id != "provider")
                .map(|id| {
                    let arg = child
                        .get_arguments()
                        .find(|arg| arg.get_id() == id)
                        .unwrap_or_else(|| panic!("{command}: group names missing `{id}`"));
                    assert!(!arg.is_hide_set(), "{command}: `{id}` is hidden");
                    assert!(
                        matches!(arg.get_action(), ArgAction::SetTrue),
                        "{command}: `{id}` is not a Boolean switch"
                    );
                    format!("--{}", arg.get_long().unwrap_or_default())
                })
                .collect();
            assert_eq!(declared, expected, "{command}: shortcut switches drifted from the catalog");
            let help = rendered(command);
            for shortcut in &expected {
                assert!(help.contains(&format!("{shortcut} ")), "{command} omits {shortcut}: {help}");
            }
        }
    }

    #[test]
    fn every_visible_option_is_described_and_skipped_fields_are_absent() {
        const SKIPPED: [&str; 4] =
            ["handed", "caller_arguments", "provider_tail", "provider_tail_notices"];
        for command in COMPOSITION_SUBCOMMANDS {
            let child = composition_help_command(command, true);
            for arg in child.get_arguments().filter(|arg| !arg.is_hide_set()) {
                let help = arg.get_help().map(ToString::to_string).unwrap_or_default();
                assert!(!help.trim().is_empty(), "{command}: `{}` has no help", arg.get_id());
            }
            let ids: Vec<&str> = child.get_arguments().map(|arg| arg.get_id().as_str()).collect();
            let rendered = rendered(command);
            for skipped in SKIPPED {
                assert!(!ids.contains(&skipped), "{command} declares skipped `{skipped}`");
                let spelled = skipped.replace('_', "-");
                assert!(!rendered.contains(&spelled), "{command} renders `{spelled}`: {rendered}");
            }
            for (id, alias) in [
                ("operation", "op"),
                ("append_system_prompt", "asp"),
                ("replace_system_prompt", "rsp"),
            ] {
                let arg = child
                    .get_arguments()
                    .find(|arg| arg.get_id() == id)
                    .unwrap_or_else(|| panic!("{command} lacks `{id}`"));
                assert_eq!(arg.get_visible_aliases(), Some(vec![alias]), "{command} `{id}`");
                // Clap may wrap `[aliases: --op]` across lines; the alias and
                // its closing bracket stay together.
                assert!(rendered.contains(&format!("--{alias}]")), "{command} hides --{alias}: {rendered}");
            }
        }
    }

    #[test]
    fn enumerated_values_stay_canonical() {
        let canonical: Vec<String> =
            PROVIDERS_DISPLAY_ORDER.iter().map(|provider| provider.as_slug().to_string()).collect();
        for command in COMPOSITION_SUBCOMMANDS {
            let child = composition_help_command(command, true);
            let values_of = |id: &str| -> Vec<String> {
                child
                    .get_arguments()
                    .find(|arg| arg.get_id() == id)
                    .unwrap_or_else(|| panic!("{command} lacks `{id}`"))
                    .get_possible_values()
                    .iter()
                    .filter(|value| !value.is_hide_set())
                    .map(|value| value.get_name().to_string())
                    .collect()
            };
            assert_eq!(values_of("provider"), canonical, "{command} --provider values");
            assert_eq!(values_of("exclude"), canonical, "{command} --exclude values");
            assert_eq!(values_of("on_rate_limit"), ["pause", "abort", "continue"], "{command}");
        }
    }

    #[test]
    fn both_help_spellings_select_the_one_compact_renderer() {
        for command in COMPOSITION_SUBCOMMANDS {
            let child = composition_help_command(command, true);
            let help = child
                .get_arguments()
                .find(|arg| arg.get_id() == "help")
                .unwrap_or_else(|| panic!("{command} lacks its help option"));
            assert_eq!(help.get_short(), Some('h'), "{command}");
            assert_eq!(help.get_long(), Some("help"), "{command}");
            assert!(matches!(help.get_action(), ArgAction::Help), "{command}");

            // Both spellings reach the same destination, so the printer's
            // single `render_help` call answers both; it is stable across
            // builds and is the compact screen, never a long manual.
            let short = super::argv::select_help(&os_argv(&["claudine", command, "-h"]), false);
            let long = super::argv::select_help(&os_argv(&["claudine", command, "--help"]), false);
            assert_eq!(short, long, "{command}");
            assert_eq!(rendered(command), rendered(command), "{command}");
            let compact = rendered(command);
            let long_manual = composition_help_command(command, true).render_long_help().to_string();
            let long_only = "Reports findings on stderr and previews on stdout.";
            assert!(
                long_manual.contains(long_only),
                "{command}: the long-help paragraph this check relies on moved: {long_manual}"
            );
            assert!(compact.contains("--json"), "{command}: {compact}");
            assert!(!compact.contains("--dry-run-shell"), "{command} lists the removed switch: {compact}");
            assert!(
                !compact.contains(long_only),
                "{command} renders the long help paragraph: {compact}"
            );
            let words = compact.split_whitespace().collect::<Vec<_>>().join(" ");
            for outcome in [
                "Exits 0 for a clean or informational report",
                "1 for warnings only",
                "2 for errors or invalid CLI usage",
            ] {
                assert!(words.contains(outcome), "{command} is missing `{outcome}`: {compact}");
            }
        }
    }

    #[test]
    fn user_text_carries_no_history_or_internal_paths() {
        for command in COMPOSITION_SUBCOMMANDS {
            let mut child = composition_help_command(command, true);
            for text in [child.render_help().to_string(), child.render_long_help().to_string()] {
                let lower = text.to_lowercase();
                for word in ["deprecated", "migration", "migrate", "previously", "retired", "legacy"] {
                    assert!(!lower.contains(word), "{command} help mentions `{word}`: {text}");
                }
                for fragment in ["::", "crate::", ".rs"] {
                    assert!(!text.contains(fragment), "{command} help shows `{fragment}`: {text}");
                }
            }
        }
    }

    /// Run the ordinary pre-parse pipeline (normalize, partition) and the
    /// shared clap model on `tokens`, with no help token present.
    fn parse_without_help(tokens: &[&str]) -> Result<clap::ArgMatches, String> {
        let normalized = super::argv::normalize(os_argv(tokens));
        let (claudine_argv, _) =
            super::argv::partition_composition_tail(normalized).map_err(|err| format!("partition: {err}"))?;
        build_cli_command(false)
            .try_get_matches_from(claudine_argv)
            .map_err(|err| format!("clap {:?}: {err}", err.kind()))
    }

    #[test]
    fn invalid_invocations_without_help_still_fail_validation() {
        for command in COMPOSITION_SUBCOMMANDS {
            let cases: [(&[&str], ErrorKind); 5] = [
                (&["claudine", command, "x.md", "--provider", "nope"], ErrorKind::InvalidValue),
                (&["claudine", command, "x.md", "--provider"], ErrorKind::InvalidValue),
                (&["claudine", command, "x.md", "--json"], ErrorKind::MissingRequiredArgument),
                (&["claudine", command, "x.md", "-i", "--no-interactive"], ErrorKind::ArgumentConflict),
                (&["claudine", command, "x.md", "--quiet", "--silent"], ErrorKind::ArgumentConflict),
            ];
            for (tokens, kind) in cases {
                let normalized = super::argv::normalize(os_argv(tokens));
                let (claudine_argv, _) = super::argv::partition_composition_tail(normalized)
                    .unwrap_or_else(|err| panic!("{tokens:?} failed partition: {err}"));
                let err = build_cli_command(false)
                    .try_get_matches_from(claudine_argv)
                    .expect_err(&format!("{tokens:?} parsed"));
                assert_eq!(err.kind(), kind, "{tokens:?}: {err}");
            }
            // The controls are valid once the defect is removed.
            assert!(parse_without_help(&["claudine", command, "x.md", "--provider", "claude"]).is_ok());
            assert!(parse_without_help(&["claudine", command, "x.md", "--dry-run", "--json"]).is_ok());

            // `PartitionError` is private to `argv`; its derived `Debug` names
            // the variant and both fields.
            let switch_first = super::argv::partition_composition_tail(os_argv(&["claudine", command, "--bogus", "x.md"]))
                .expect_err(&format!("{command}: a switch before the file was accepted"));
            assert_eq!(
                format!("{switch_first:?}"),
                format!("SwitchBeforeFile {{ subcommand: {command:?}, switch: \"--bogus\" }}"),
            );
        }
    }

    #[test]
    fn malformed_setter_json_still_fails_without_help() {
        let err = super::commands::compose::merge_set_overrides(
            Some("{broken"),
            Default::default(),
            Vec::new(),
        )
        .expect_err("malformed --set JSON was accepted");
        assert!(!err.to_string().is_empty());
        assert!(
            super::commands::compose::merge_set_overrides(Some(r#"{"a":"--help"}"#), Default::default(), Vec::new())
                .is_ok()
        );
    }

    #[test]
    fn ordinary_version_parsing_is_untouched() {
        for tokens in [&["claudine", "--version"][..], &["claudine", "-V"], &["claudine", "-V", "compose", "-h"]] {
            let err = build_cli_command(false)
                .try_get_matches_from(os_argv(tokens))
                .expect_err(&format!("{tokens:?} parsed"));
            assert_eq!(err.kind(), ErrorKind::DisplayVersion, "{tokens:?}");
        }
    }
}
