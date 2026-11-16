//! `operator`: the evidence authority and, later, bucket setup, lifecycle,
//! metrics, and retirement. The protocol is in `evidence-client/docs/cli.md`.

use std::process::ExitCode;

use clap::Subcommand;
use renderable::tree::RenderNode;

use crate::support::{OutputArgs, Rendered, authority, heading, paragraph, parse, run, strong};

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Print the evidence authority (`notes`, `paused`, or `r2`) every
    /// producer and reader must follow. Read-only; exit 0 whatever it is.
    Cutover {
        #[command(flatten)]
        output: OutputArgs,
    },
}

pub fn dispatch(command: &Command) -> ExitCode {
    let Command::Cutover { output } = command;
    run(output, async {
        let reading = authority().await?;
        let data = parse(&evidence_client::canonical::canonical(&reading.to_json()))?;
        let prose = vec![
            heading(format!("Evidence authority: {}", reading.authority.as_str())),
            paragraph(vec![strong("Source "), RenderNode::text(reading.source_name())]),
        ];
        Ok((Rendered { data, prose }, 0))
    })
}
