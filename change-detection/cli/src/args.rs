//! The `change` command line.
//!
//! The invocations, their compared content, and the exit codes are the
//! contract in `change-detection/docs/report.md`. Every argument error is a
//! Clap error (exit 2, nothing on stdout).

use change_detection::Comparison;
use clap::{Args, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "change",
    // Clap otherwise takes the name from argv[0], which is `change.exe` on
    // native Windows.
    bin_name = "change",
    version,
    about = "Describe what a Git change touched and what it may affect",
    long_about = "Describe what a Git change touched and what it may affect.\n\n\
        Bare `change` compares HEAD with the working tree. The report is advisory: \
        it selects no CI work and proves nothing passed. Read its limits before \
        concluding that nothing else is affected.",
    disable_help_subcommand = true
)]
pub struct Cli {
    #[command(flatten)]
    pub output: OutputArgs,

    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Output options, accepted before or after `repo`.
#[derive(Debug, Args)]
pub struct OutputArgs {
    /// Write exactly one JSON report (schema version 1) to stdout.
    #[arg(long, global = true, conflicts_with = "plain")]
    pub json: bool,

    /// Write the text report with no ANSI or OSC escape sequences.
    #[arg(long, global = true)]
    pub plain: bool,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Compare HEAD with the working tree, the index, or two commits.
    Repo(RepoArgs),
}

#[derive(Debug, Args)]
pub struct RepoArgs {
    /// Compare HEAD with the index instead of the working tree.
    #[arg(long, conflicts_with_all = ["base", "head"])]
    pub staged: bool,

    /// The old-side commit of a direct tree-to-tree comparison.
    #[arg(long, value_name = "REV", requires = "head")]
    pub base: Option<String>,

    /// The new-side commit of a direct tree-to-tree comparison.
    #[arg(long, value_name = "REV", requires = "base")]
    pub head: Option<String>,
}

/// Where and how the report is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Json,
    Plain,
    /// Styled text, degraded to plain when the stream is not a color terminal.
    Terminal,
}

impl Cli {
    /// Parse `argv`, rejecting `--json` with `--plain` wherever each is
    /// written. Clap's own conflict check does not see a global flag given
    /// on the other side of the `repo` subcommand.
    pub fn try_parse_checked<I, T>(argv: I) -> Result<Self, clap::Error>
    where
        I: IntoIterator<Item = T>,
        T: Into<std::ffi::OsString> + Clone,
    {
        let cli = Self::try_parse_from(argv)?;
        if cli.output.json && cli.output.plain {
            return Err(<Self as clap::CommandFactory>::command().error(
                clap::error::ErrorKind::ArgumentConflict,
                "the argument '--json' cannot be used with '--plain'",
            ));
        }
        Ok(cli)
    }

    pub fn output(&self) -> Output {
        if self.output.json {
            Output::Json
        } else if self.output.plain {
            Output::Plain
        } else {
            Output::Terminal
        }
    }

    pub fn comparison(&self) -> Comparison {
        match &self.command {
            None => Comparison::Worktree,
            Some(Command::Repo(repo)) => match (&repo.base, &repo.head) {
                (Some(base), Some(head)) => Comparison::Commits {
                    base: base.clone(),
                    head: head.clone(),
                },
                // Clap's `requires` makes a lone revision unreachable.
                _ if repo.staged => Comparison::Staged,
                _ => Comparison::Worktree,
            },
        }
    }

    /// Bare `change`: no `repo` and no output option. Only this invocation
    /// answers "not a repository" with help and exit 0.
    pub fn is_bare(&self) -> bool {
        self.command.is_none() && !self.output.json && !self.output.plain
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn command_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn invocations_map_to_comparisons_and_outputs() {
        let cases: &[(&[&str], Comparison, Output, bool)] = &[
            (&["change"], Comparison::Worktree, Output::Terminal, true),
            (&["change", "--json"], Comparison::Worktree, Output::Json, false),
            (&["change", "--plain"], Comparison::Worktree, Output::Plain, false),
            (&["change", "repo"], Comparison::Worktree, Output::Terminal, false),
            (&["change", "repo", "--json"], Comparison::Worktree, Output::Json, false),
            (&["change", "--plain", "repo", "--staged"], Comparison::Staged, Output::Plain, false),
            (
                &["change", "repo", "--base", "v1", "--head", "v2"],
                Comparison::Commits {
                    base: "v1".into(),
                    head: "v2".into(),
                },
                Output::Terminal,
                false,
            ),
        ];
        for (argv, comparison, output, bare) in cases {
            let cli = Cli::try_parse_checked(*argv).unwrap_or_else(|e| panic!("{argv:?}: {e}"));
            assert_eq!(&cli.comparison(), comparison, "{argv:?}");
            assert_eq!(cli.output(), *output, "{argv:?}");
            assert_eq!(cli.is_bare(), *bare, "{argv:?}");
        }
    }

    #[test]
    fn conflicting_and_incomplete_arguments_are_usage_errors() {
        for argv in [
            &["change", "--plain", "--json"][..],
            &["change", "repo", "--json", "--plain"],
            &["change", "--json", "repo", "--plain"],
            &["change", "repo", "--staged", "--base", "x", "--head", "y"],
            &["change", "repo", "--staged", "--base", "x"],
            &["change", "repo", "--base", "x"],
            &["change", "repo", "--head", "y"],
            &["change", "--staged"],
            &["change", "help"],
        ] {
            let error = Cli::try_parse_checked(argv).expect_err(&format!("{argv:?} should be rejected"));
            assert_eq!(error.exit_code(), 2, "{argv:?}: {error}");
        }
    }
}
