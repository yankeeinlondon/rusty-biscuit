//! `activation`: this binary's attempt-proof activation decision
//! ([`evidence_client::activation::decide`]). The protocol is in
//! `evidence-client/docs/cli.md#the-activation-decision`.

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, ValueEnum};
use evidence_client::activation::{Capabilities, PIN_MAX_BYTES, PinReading, decide, github_activation};
use evidence_client::canonical::canonical;
use evidence_client::migration::Authority;

use crate::support::env;

#[derive(Args, Debug)]
pub struct ActivationArgs {
    /// Decide offline for this authority instead of reading canonical main.
    #[arg(long, value_enum)]
    authority: Option<AuthorityArg>,
    /// The pin to decide with (offline only); omitted means main pins nothing.
    #[arg(long, value_name = "FILE", requires = "authority")]
    pin: Option<PathBuf>,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
enum AuthorityArg {
    Notes,
    Paused,
    R2,
}

pub fn dispatch(args: &ActivationArgs) -> ExitCode {
    let activation = match args.authority {
        Some(authority) => {
            let authority = match authority {
                AuthorityArg::Notes => Authority::Notes,
                AuthorityArg::Paused => Authority::Paused,
                AuthorityArg::R2 => Authority::R2,
            };
            let pin = args.pin.as_deref().map_or(PinReading::Absent, read_pin);
            decide(authority, &pin, &Capabilities::runtime())
        }
        None => {
            let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = writeln!(std::io::stderr(), "error: the async runtime: {error}");
                    return ExitCode::from(7);
                }
            };
            runtime.block_on(github_activation(env, std::env::home_dir().as_deref())).1
        }
    };
    println!("{}", canonical(&activation.to_json()));
    ExitCode::SUCCESS
}

/// The reason names the failure, not the path, which may be a host path.
fn read_pin(path: &Path) -> PinReading {
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path)
        .and_then(|file| file.take(PIN_MAX_BYTES as u64 + 1).read_to_end(&mut bytes));
    match read {
        Ok(_) => match Capabilities::from_pin(&bytes) {
            Ok(pinned) => PinReading::Read(pinned),
            Err(problem) => PinReading::Invalid(format!("the pin file: {problem}")),
        },
        Err(error) => PinReading::Invalid(format!("the pin file could not be read: {}", error.kind())),
    }
}
