//! Questions in the terminal.
//!
//! A question vanishes once it is answered, and its answer is printed in its
//! place.

use std::io::{self, Write as _};
use std::sync::atomic::{AtomicBool, Ordering};

use biscuit_tui::{
    ABORTED_KIND, CANCELLED_KIND, ChoiceInput, ChoiceOption, ChooseMany, ChooseManyState, ComponentTheme, HeightSpec, Label, LabelPosition,
    MaskedText, TextInput, TextInputState, run_masked_text_input, run_standalone,
};
use observed_mqtt::{Error, ErrorCode};

use super::Stop;
use crate::output::{Printer, facts_line, paragraph, visible};

/// A margin, the input, a line for what is wrong with it, and the keys.
const LINE: HeightSpec = HeightSpec::Cells(4);

/// Whether the terminal is set up for a question now.
static ASKING: AtomicBool = AtomicBool::new(false);

/// Give the terminal back when a signal ends the program during a question.
pub fn restore() {
    use crossterm::{cursor::Show, event::PopKeyboardEnhancementFlags, execute, terminal};
    if ASKING.load(Ordering::SeqCst) {
        let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags, Show);
        let _ = terminal::disable_raw_mode();
        // `println!` would panic when the terminal is gone.
        let _ = writeln!(io::stdout());
    }
}

async fn ask<T: Send + 'static>(question: impl FnOnce() -> io::Result<T> + Send + 'static) -> Result<T, Stop> {
    let asked = tokio::task::spawn_blocking(move || {
        ASKING.store(true, Ordering::SeqCst);
        let answer = question();
        ASKING.store(false, Ordering::SeqCst);
        answer
    });
    match asked.await {
        Ok(Ok(answer)) => Ok(answer),
        Ok(Err(error)) if error.kind() == ABORTED_KIND || error.kind() == CANCELLED_KIND => Err(Stop::Canceled),
        Ok(Err(error)) => {
            let message = format!("the terminal cannot be used for questions: {}; nothing was saved", error.kind());
            Err(Error::new(ErrorCode::RequestCanceled, message).into())
        }
        Err(panic) => std::panic::resume_unwind(panic.into_panic()),
    }
}

fn labeled(name: &str) -> TextInputState {
    TextInputState::new().with_label(Label::new(format!("{name}:"), LabelPosition::Left))
}

/// Ask for a line until `check` accepts it. What `check` returns is the answer.
///
/// `check` gets the text exactly as it was typed, because spaces at the ends can
/// belong to a filter, a username, or a file name.
pub async fn line<T, E: ToString>(
    printer: &Printer,
    name: &str,
    before: &str,
    check: impl Fn(&str) -> Result<T, E>,
) -> Result<T, Stop> {
    let (mut value, mut problem) = (before.to_string(), None::<String>);
    loop {
        let mut state = labeled(name).with_value(&value);
        if let Some(problem) = problem {
            state.set_validation_error(problem);
        }
        value = ask(move || run_standalone(TextInput::new(), state, Some(LINE))).await?;
        match check(&value) {
            Ok(answer) => {
                if !value.is_empty() {
                    printer.say(vec![facts_line(name, &visible(&value))]);
                }
                return Ok(answer);
            }
            Err(error) => problem = Some(error.to_string()),
        }
    }
}

/// Ask for a password, or `None` when nothing was typed.
pub async fn password(printer: &Printer) -> Result<Option<MaskedText>, Stop> {
    let typed = ask(|| run_masked_text_input(labeled("Password"), Some(LINE))).await?;
    let is_empty = typed.expose().is_empty();
    // Not one mark for each character, which would tell the length for good.
    printer.say(vec![facts_line("Password", if is_empty { "(none typed)" } else { "••••••••" })]);
    Ok((!is_empty).then_some(typed))
}

/// Ask a question that Enter alone answers with `default`.
pub async fn confirm(printer: &Printer, question: &str, default: bool) -> Result<bool, Stop> {
    let choices = if default { "[Y/n]" } else { "[y/N]" };
    let columns = crossterm::terminal::size().map_or(80, |(columns, _)| usize::from(columns));
    // The line does not wrap, and part of a question is worse than none.
    let whole = format!("{question} {choices}");
    let label = if whole.len() + 5 < columns {
        whole.clone()
    } else {
        printer.say(vec![paragraph(question)]);
        choices.to_string()
    };
    let mut problem = None;
    loop {
        let mut state = TextInputState::new().with_label(Label::new(label.clone(), LabelPosition::Left));
        if let Some(problem) = problem {
            state.set_validation_error(problem);
        }
        let typed = ask(move || run_standalone(TextInput::new(), state, Some(LINE))).await?;
        let answer = match typed.trim().to_ascii_lowercase().as_str() {
            "" => default,
            "y" | "yes" => true,
            "n" | "no" => false,
            _ => {
                problem = Some("answer y or n");
                continue;
            }
        };
        printer.say(vec![paragraph(format!("{label} {}", if answer { "yes" } else { "no" }))]);
        return Ok(answer);
    }
}

/// Ask which of `rows`, an ID and a text each, to choose. `None` when the user
/// left without an answer.
pub async fn choose(rows: Vec<(String, String)>, chosen: &[&str]) -> Result<Option<Vec<String>>, Stop> {
    // The list, its title, and the keys.
    let height = u16::try_from(rows.len()).unwrap_or(16) + 4;
    let options = rows.into_iter().map(|(id, text)| ChoiceOption::new(id.clone(), text, id)).collect();
    let input = ChoiceInput::new("brokers", "Collect from these brokers").with_options(options);
    let theme = ComponentTheme { help_hint: "Space=On/Off  Enter=Save  Esc=Cancel".into(), ..ComponentTheme::default() };
    let state = ChooseManyState::new(input)
        .with_label(Label::new("Collect from these brokers", LabelPosition::Above))
        .with_theme(theme)
        .with_initial_selection(chosen);
    ask(move || {
        run_standalone(ChooseMany::new(), state, Some(HeightSpec::Cells(height))).map(Some).or_else(|error| {
            if error.kind() == ABORTED_KIND { Ok(None) } else { Err(error) }
        })
    })
    .await
}
