//! `hug cache`: where the Tree Hugger database is, clearing it, and dumping
//! what it stores for one file. None of these discovers or scans sources.

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand, ValueHint};
use tree_hugger::cache::database::{self, Cleared};
use tree_hugger::{ProgrammingLanguage, SourceFile};

use crate::render::neutralized;

#[derive(Args, Debug, Clone)]
pub(crate) struct CacheArgs {
    #[command(subcommand)]
    pub(crate) action: CacheAction,
}

#[derive(Subcommand, Debug, Clone)]
pub(crate) enum CacheAction {
    /// Print the database path (`TREE_HUGGER_DB`, else `~/.tree-hugger.db`)
    /// without opening it
    Path,
    /// Delete every stored analysis, keeping the database file
    ///
    /// Succeeds when no database exists. A locked, corrupt or foreign
    /// database, or one of another layout, is an error and left as it is;
    /// set `TREE_HUGGER_DB` to a new path to start over.
    Clear,
    /// Print the stored analysis of a file's current bytes as JSON
    ///
    /// Reads only: nothing is parsed, scanned or written. Exits 1 when no
    /// analysis is stored for these bytes or the stored one is damaged.
    Dump {
        /// The source file
        #[arg(value_hint = ValueHint::FilePath)]
        file: PathBuf,
        /// Read the file as this language instead of detecting it
        #[arg(long, value_enum)]
        language: Option<crate::LanguageArg>,
    },
}

/// Runs `args`, writing results to `out` and a located error to `err`.
/// Returns the exit status.
pub(crate) fn run(args: &CacheArgs, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let path = match database::configured_db_path() {
        Ok(path) => path,
        Err(error) => return fail(err, "cache", &error.to_string()),
    };
    match &args.action {
        CacheAction::Path => print(out, err, &format!("{}\n", path.display())),
        CacheAction::Clear => match database::clear(&path) {
            Ok(Cleared::Absent | Cleared::Cleared) => 0,
            Err(error) => fail(err, &located("cache clear", &path), &error.to_string()),
        },
        CacheAction::Dump { file, language } => dump(&path, file, language.map(ProgrammingLanguage::from), out, err),
    }
}

fn dump(
    database: &Path,
    file: &Path,
    language: Option<ProgrammingLanguage>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let source = match SourceFile::read_with_language(file, language) {
        Ok(source) => source,
        Err(error) => return fail(err, &located("cache dump", file), &error.to_string()),
    };
    match database::dump(database, &source) {
        Ok(dump) => match serde_json::to_string_pretty(&dump) {
            Ok(json) => print(out, err, &format!("{json}\n")),
            Err(error) => fail(err, &located("cache dump", file), &error.to_string()),
        },
        Err(error) => fail(err, &located("cache dump", file), &error.to_string()),
    }
}

fn located(command: &str, path: &Path) -> String {
    format!("{command}: {}", path.display())
}

fn print(out: &mut dyn Write, err: &mut dyn Write, text: &str) -> i32 {
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => 0,
        Err(error) => fail(err, "cache", &error.to_string()),
    }
}

fn fail(err: &mut dyn Write, location: &str, message: &str) -> i32 {
    let _ = writeln!(err, "error: {}", neutralized(&format!("{location}: {message}")));
    1
}
