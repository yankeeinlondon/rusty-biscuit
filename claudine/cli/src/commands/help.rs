use biscuit_terminal::components::prose::{LineBreaks, Prose};
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::terminal::Terminal;
use color_eyre::eyre::Result;

use crate::log;

struct CommandEntry {
    name: &'static str,
    description: &'static str,
    future: bool,
}

struct CommandGroup {
    name: &'static str,
    commands: Vec<CommandEntry>,
}

fn cmd(name: &'static str, description: &'static str) -> CommandEntry {
    CommandEntry {
        name,
        description,
        future: false,
    }
}

fn groups() -> Vec<CommandGroup> {
    vec![
        CommandGroup {
            name: "Shared Resources",
            commands: vec![
                cmd("skills", "List available skills and their scopes"),
                cmd("commands", "List available slash commands and their scopes"),
                cmd(
                    "agents",
                    "List available agent definitions and their scopes",
                ),
                cmd("mcp", "Manage MCP (Model Context Protocol) servers"),
            ],
        },
        CommandGroup {
            name: "Hook Events and Actions",
            commands: vec![
                cmd("hooks", "Show registered hooks for all detected agents"),
                cmd("actions", "Show configured actions and events"),
            ],
        },
        CommandGroup {
            name: "Wrapped Execution",
            commands: vec![
                cmd(
                    "claude",
                    "Wrap Claude Code with Claudine preflight/env handling",
                ),
                cmd(
                    "codex",
                    "Wrap Codex CLI with Claudine preflight/env handling",
                ),
                cmd(
                    "gemini",
                    "Wrap Gemini CLI with Claudine preflight/env handling",
                ),
                cmd("goose", "Wrap Goose with Claudine preflight/env handling"),
                cmd(
                    "kimi",
                    "Wrap Kimi Code with Claudine preflight/env handling",
                ),
                cmd(
                    "opencode",
                    "Wrap OpenCode with Claudine preflight/env handling",
                ),
                cmd(
                    "qwen",
                    "Wrap Qwen Code with Claudine preflight/env handling",
                ),
                cmd("kilo", "Wrap Kilo Code with Claudine preflight/env handling"),
                cmd("pi", "Wrap Pi with Claudine preflight/env handling"),
                cmd(
                    "antigravity",
                    "Wrap Antigravity (the `agy` CLI) with Claudine preflight/env handling",
                ),
                cmd("steer", "Send a message to one running agent session"),
            ],
        },
        CommandGroup {
            name: "Composition",
            commands: vec![
                cmd("compose", "Compose a Markdown document and send as prompt"),
                cmd(
                    "inline-compose",
                    "Inline composition: generate and replace body",
                ),
                cmd(
                    "sequence",
                    "Run a serial sequence of composition steps from a single document",
                ),
            ],
        },
        CommandGroup {
            name: "Change Analysis",
            commands: vec![cmd(
                "blast-radius",
                "Report what a working-tree change can affect and which tests to run",
            )],
        },
        CommandGroup {
            name: "Administration",
            commands: vec![
                cmd("config", "Manage Claudine configuration with a TUI"),
                cmd("sync", "Re-sync hook registrations with detected agents"),
                cmd("setup", "Set up Claudine with Darkmatter; safe to rerun, keeps settings"),
                cmd("doctor", "Check configuration, registration, speech, and PATH; --fix repairs"),
                cmd("uninstall", "Remove Claudine hooks from all agents"),
                cmd("providers", "Show provider capability matrix"),
                cmd("logs", "Query and sync Claudine JSONL logs"),
                cmd(
                    "dashboard",
                    "Show the mesh NOW view: live sessions across rendezvous hosts",
                ),
                cmd("completions", "Generate shell completions"),
                cmd(
                    "context",
                    "Show Darkmatter runtime context, expression engine, and side effects",
                ),
                cmd(
                    "errors",
                    "Show the diagnostic error-code contract (codes, dispositions, details)",
                ),
            ],
        },
    ]
}

const NAME_COL_WIDTH: usize = 18;

fn render_group(group: &CommandGroup, term: &biscuit_terminal::terminal::Terminal) -> String {
    let mut out = String::new();

    // Bold group heading via Prose
    out.push_str(&Prose::new(format!("<bold>{}:</bold>", group.name)).render(term));
    out.push('\n');

    for entry in &group.commands {
        let padded_name = format!("{:<width$}", entry.name, width = NAME_COL_WIDTH);
        let line = if entry.future {
            Prose::new(format!(
                "<dim>  {}{}  (future)</dim>",
                padded_name, entry.description
            ))
        } else {
            Prose::new(format!(
                "  <green>{}</green><dim>{}</dim>",
                padded_name, entry.description
            ))
        };
        out.push_str(&line.render(term));
        out.push('\n');
    }

    out
}

/// The name row, then the package description on its own row.
fn title(term: &Terminal) -> String {
    Prose::new(format!(
        "<b><yellow>Claudine</yellow></b>\n<dim><i>{}</i></dim>",
        env!("CARGO_PKG_DESCRIPTION")
    ))
    .with_line_breaks(LineBreaks::Hard)
    .render(term)
}

/// Render the grouped help display.
pub fn run() -> Result<()> {
    let term = log::terminal();
    let mut output = String::new();

    output.push_str(&title(&term));
    output.push_str("\n\n");

    // Usage
    output.push_str(
        &Prose::new("<dim>Usage:</dim> <b>claudine</b> \\<command\\> [<i><dim>options</dim></i>]")
            .render(&term),
    );
    output.push('\n');

    // Command groups
    for group in &groups() {
        output.push('\n');
        output.push_str(&render_group(group, &term));
    }

    // Options
    output.push('\n');
    output.push_str(&Prose::new("<bold>Options:</bold>").render(&term));
    output.push('\n');
    for (name, desc) in [
        (
            "-v, --verbose",
            "Increase presentation detail for human-facing output",
        ),
        (
            "--debug <LEVEL>",
            "Set Claudine diagnostic tracing (trace, debug, info, warn, error)",
        ),
        ("--plain", "Strip ANSI escape codes from all output"),
        ("-h, --help", "Print help"),
        ("-V, --version", "Print version"),
    ] {
        let padded = format!("{:<width$}", name, width = NAME_COL_WIDTH)
            .replace('<', "\\<")
            .replace('>', "\\>");
        let line = Prose::new(format!("  <green>{}</green><dim>{}</dim>", padded, desc));
        output.push_str(&line.render(&term));
        output.push('\n');
    }

    log::output(&output);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_puts_the_description_on_its_own_row() {
        let term = Terminal::builder()
            .width(300)
            .color_depth(biscuit_terminal::discovery::detection::ColorDepth::None)
            .build();
        let rendered = biscuit_terminal::utils::escape_codes::strip_escape_codes(title(&term));
        let rows: Vec<&str> = rendered.lines().collect();
        assert_eq!(rows, ["Claudine", env!("CARGO_PKG_DESCRIPTION")], "{rendered:?}");
    }

    fn group_by_name<'a>(groups: &'a [CommandGroup], name: &str) -> &'a CommandGroup {
        groups
            .iter()
            .find(|g| g.name == name)
            .unwrap_or_else(|| panic!("expected group `{name}` in help output"))
    }

    /// Visible subcommands that are deliberately left off the grouped help
    /// screen, each with its reason.
    const UNLISTED: &[(&str, &str)] = &[("signals", "developer/CI tool for the signal-detection tables")];

    /// The grouped screen is hand-written, so it drifts from the parser: it
    /// once omitted the `kilo`, `pi`, and `antigravity` wrappers and listed a
    /// `budget` command that never existed.
    #[test]
    fn grouped_help_lists_exactly_the_visible_subcommands() {
        use clap::CommandFactory;
        let parser: std::collections::BTreeSet<String> = crate::args::Cli::command()
            .get_subcommands()
            .filter(|sub| !sub.is_hide_set())
            .map(|sub| sub.get_name().to_string())
            .filter(|name| !UNLISTED.iter().any(|(unlisted, _)| unlisted == name))
            .collect();
        let listed: std::collections::BTreeSet<String> = groups()
            .iter()
            .flat_map(|group| group.commands.iter().map(|entry| entry.name.to_string()))
            .collect();
        assert_eq!(listed, parser, "grouped help (left) must match the parser's visible subcommands (right)");
    }

    #[test]
    fn composition_group_lists_compose_inline_compose_and_sequence_in_order() {
        // The Composition group must surface every composition subcommand
        // the CLI exposes (`compose`, `inline-compose`, `sequence`) in the
        // same spec-defined order so `claudine help` never hides a
        // command from discovery.
        let groups = groups();
        let composition = group_by_name(&groups, "Composition");
        let names: Vec<&str> = composition.commands.iter().map(|e| e.name).collect();
        assert_eq!(
            names,
            vec!["compose", "inline-compose", "sequence"],
            "Composition group must list compose, inline-compose, sequence in that order",
        );
    }

    #[test]
    fn sequence_entry_description_matches_clap_doc_comment() {
        // The help text and the clap doc comment for `Sequence` must
        // agree; drift between them causes the grouped help display to
        // diverge from `claudine sequence --help`.
        let groups = groups();
        let composition = group_by_name(&groups, "Composition");
        let sequence = composition
            .commands
            .iter()
            .find(|c| c.name == "sequence")
            .expect("sequence entry present");
        assert_eq!(
            sequence.description,
            "Run a serial sequence of composition steps from a single document",
        );
    }
}
