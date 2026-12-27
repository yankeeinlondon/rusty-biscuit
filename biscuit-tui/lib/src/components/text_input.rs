//! Single-line text input component.
//!
//! [`TextInput`] is a zero-sized [`StatefulWidget`] marker. The mutable
//! edit buffer, label, theme, and validation slot all live on
//! [`TextInputState`]. The state wraps `tui_input::Input` as a private
//! edit engine — callers never see `tui_input` types.
//!
//! ## Examples
//!
//! ```
//! use biscuit_tui::prelude::*;
//!
//! let state = TextInputState::new()
//!     .with_label(Label::new("Name", LabelPosition::Above))
//!     .with_max_length(32)
//!     .with_value("Alice");
//! assert_eq!(state.value(), "Alice");
//! ```
//!
//! Passwords use [`run_masked_text_input`], which shows bullets and returns a
//! [`MaskedText`].

use std::fmt;
use std::io;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::StatefulWidget,
};
use tui_input::{Input, InputRequest};
use unicode_width::UnicodeWidthStr;
use zeroize::{Zeroize as _, Zeroizing};

use crate::core::{
    ComponentTheme, EventOutcome, HandleEvent, HeightSpec, KeyBindings, Label, StandaloneState,
    ValidationState, keybindings::is_alt_gr_character, render_with_label, run_standalone,
};

/// What a masked input shows for each character.
const MASK: &str = "•";

/// Text typed into a masked input.
///
/// `Debug` does not reveal it, and dropping it clears the memory it used. That
/// does not reach copies the terminal library or the operating system made of
/// the individual keys.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct MaskedText(Zeroizing<String>);

impl MaskedText {
    /// The text itself.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for MaskedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<masked>")
    }
}

/// The edit buffer of a masked input. `tui_input::Input` cannot serve here: it
/// rebuilds its string on every edit and leaves the old ones in memory.
#[derive(Clone, Default)]
struct MaskedBuffer {
    text: MaskedText,
    /// In characters.
    cursor: usize,
}

impl fmt::Debug for MaskedBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.text.fmt(f)
    }
}

impl MaskedBuffer {
    fn chars(&self) -> usize {
        self.text.0.chars().count()
    }

    fn byte_offset(&self, chars: usize) -> usize {
        let text = &self.text.0;
        text.char_indices().nth(chars).map_or(text.len(), |(offset, _)| offset)
    }

    fn handle(&mut self, request: InputRequest) {
        match request {
            InputRequest::GoToPrevChar => self.cursor = self.cursor.saturating_sub(1),
            InputRequest::GoToNextChar => self.cursor = (self.cursor + 1).min(self.chars()),
            InputRequest::GoToStart => self.cursor = 0,
            InputRequest::GoToEnd => self.cursor = self.chars(),
            InputRequest::InsertChar(c) => {
                self.reserve(c.len_utf8());
                let offset = self.byte_offset(self.cursor);
                self.text.0.insert(offset, c);
                self.cursor += 1;
            }
            InputRequest::DeletePrevChar if self.cursor > 0 => {
                self.cursor -= 1;
                self.remove_at_cursor();
            }
            InputRequest::DeleteNextChar if self.cursor < self.chars() => self.remove_at_cursor(),
            _ => {}
        }
    }

    fn remove_at_cursor(&mut self) {
        let offset = self.byte_offset(self.cursor);
        self.text.0.remove(offset).zeroize();
    }

    /// Grow by moving to a new allocation, because `String` would free the old
    /// one without clearing it.
    fn reserve(&mut self, additional: usize) {
        let text = &self.text.0;
        let needed = text.len() + additional;
        if needed > text.capacity() {
            let mut grown = Zeroizing::new(String::with_capacity(needed.max(64) * 2));
            grown.push_str(text);
            self.text = MaskedText(grown);
        }
    }
}

/// Mutable state for a [`TextInput`] widget.
///
/// Holds the edit buffer, optional label, optional max-length cap,
/// theme, key bindings, and any active validation error.
#[derive(Debug, Clone, Default)]
pub struct TextInputState {
    inner: Input,
    label: Option<Label>,
    max_length: Option<usize>,
    theme: ComponentTheme,
    bindings: KeyBindings,
    validation_error: Option<String>,
    masked: Option<MaskedBuffer>,
}

impl TextInputState {
    /// Creates an empty state with default theme and no label.
    pub fn new() -> Self {
        Self::default()
    }

    /// Attaches a label rendered at the configured position.
    pub fn with_label(mut self, label: Label) -> Self {
        self.label = Some(label);
        self
    }

    /// Caps the buffer length (in characters) that the user can type.
    ///
    /// Keystrokes that would exceed the cap are silently dropped
    /// (keystroke-time rejection — no validation error surfaces).
    pub fn with_max_length(mut self, max: usize) -> Self {
        self.max_length = Some(max);
        self
    }

    /// Initialises the buffer with `value` and places the cursor at
    /// the end.
    ///
    /// Has no effect on a masked input, which always starts empty.
    pub fn with_value(mut self, value: &str) -> Self {
        if self.masked.is_none() {
            self.inner = Input::new(value.to_string());
        }
        self
    }

    /// Shows a bullet for each character, for passwords.
    ///
    /// The input starts empty, whatever value was set before. Its text appears
    /// in neither the display nor `Debug`, and [`value`](Self::value) stays
    /// empty: read it with [`masked_text`](Self::masked_text).
    pub fn with_masked(mut self, masked: bool) -> Self {
        self.inner = Input::default();
        self.masked = masked.then(MaskedBuffer::default);
        self
    }

    /// Replaces the active theme.
    pub fn with_theme(mut self, theme: ComponentTheme) -> Self {
        self.theme = theme;
        self
    }

    /// Replaces the key bindings.
    pub fn with_key_bindings(mut self, bindings: KeyBindings) -> Self {
        self.bindings = bindings;
        self
    }

    /// Returns the current buffer contents. Always empty for a masked input.
    pub fn value(&self) -> &str {
        self.inner.value()
    }

    /// Returns a copy of what was typed into a masked input, or `None` when the
    /// input is not masked.
    pub fn masked_text(&self) -> Option<MaskedText> {
        self.masked.as_ref().map(|buffer| buffer.text.clone())
    }

    /// Returns the cursor position as a character offset.
    pub fn cursor(&self) -> usize {
        self.masked.as_ref().map_or(self.inner.cursor(), |buffer| buffer.cursor)
    }

    fn chars(&self) -> usize {
        match &self.masked {
            Some(buffer) => buffer.chars(),
            None => self.inner.value().chars().count(),
        }
    }

    /// Returns the configured max length, if any.
    pub fn max_length(&self) -> Option<usize> {
        self.max_length
    }

    /// Returns a reference to the component's theme.
    pub fn theme(&self) -> &ComponentTheme {
        &self.theme
    }

    /// Returns a reference to the attached label, if any.
    pub fn label(&self) -> Option<&Label> {
        self.label.as_ref()
    }

    /// Returns a reference to the key bindings.
    pub fn key_bindings(&self) -> &KeyBindings {
        &self.bindings
    }

    /// Sets an inline validation error. The message renders below the
    /// input on the next draw.
    pub fn set_validation_error(&mut self, message: impl Into<String>) {
        self.validation_error = Some(message.into());
    }
}

impl ValidationState for TextInputState {
    fn validation_error(&self) -> Option<&str> {
        self.validation_error.as_deref()
    }

    fn clear_validation_error(&mut self) {
        self.validation_error = None;
    }
}

impl StandaloneState for TextInputState {
    type Value = String;

    fn value(&self) -> Self::Value {
        self.inner.value().to_string()
    }

    fn help_hint(&self) -> &str {
        &self.theme.help_hint
    }

    fn is_sensitive(&self) -> bool {
        self.masked.is_some()
    }
}

/// Asks for one line of secret text in a dedicated terminal.
///
/// `state` supplies the label, theme, key bindings, and length limit. It is
/// masked whether or not it already was. `height` and the errors are those of
/// [`run_standalone`].
pub fn run_masked_text_input(
    state: TextInputState,
    height: Option<HeightSpec>,
) -> io::Result<MaskedText> {
    run_standalone(MaskedInput, MaskedState(state.with_masked(true)), height)
}

/// [`TextInput`] with a submitted value that stays masked.
#[derive(Clone, Copy)]
struct MaskedInput;

struct MaskedState(TextInputState);

impl StatefulWidget for MaskedInput {
    type State = MaskedState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        TextInput.render(area, buf, &mut state.0);
    }
}

impl HandleEvent for MaskedInput {
    fn handle_event(&self, state: &mut Self::State, event: KeyEvent) -> EventOutcome {
        TextInput.handle_event(&mut state.0, event)
    }
}

impl StandaloneState for MaskedState {
    type Value = MaskedText;

    fn value(&self) -> MaskedText {
        self.0.masked_text().unwrap_or_default()
    }

    fn validation_error(&self) -> Option<&str> {
        self.0.validation_error.as_deref()
    }

    fn help_hint(&self) -> &str {
        StandaloneState::help_hint(&self.0)
    }

    fn is_sensitive(&self) -> bool {
        true
    }
}

/// Single-line text input widget.
///
/// Rendered via [`StatefulWidget`] against a [`TextInputState`]. The
/// widget itself is zero-sized — all state lives in the paired
/// [`TextInputState`].
#[derive(Debug, Clone, Copy, Default)]
pub struct TextInput;

impl TextInput {
    /// Convenience constructor.
    pub fn new() -> Self {
        Self
    }
}

impl StatefulWidget for TextInput {
    type State = TextInputState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        let label = state.label.clone();
        let label_style = state.theme.label_style;
        let cursor_style = state.theme.cursor_style;
        let error_style = state.theme.error_style;
        let value = match &state.masked {
            Some(buffer) => MASK.repeat(buffer.chars()),
            None => state.inner.value().to_string(),
        };
        let cursor = state.cursor();
        let error = state.validation_error.clone();

        let inner_area = render_with_label(area, buf, label.as_ref(), label_style, |rect, b| {
            draw_body(rect, b, &value, cursor, cursor_style);
        });

        if let Some(message) = error
            && inner_area.y + 1 < area.y + area.height
        {
            let error_row = inner_area.y + 1;
            let error_line = Line::from(Span::styled(message, error_style));
            buf.set_line(inner_area.x, error_row, &error_line, inner_area.width);
        }
    }
}

fn draw_body(area: Rect, buf: &mut Buffer, value: &str, cursor: usize, cursor_style: Style) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let line = Line::from(value.to_string());
    buf.set_line(area.x, area.y, &line, area.width);

    let cursor_offset = visual_offset_for(value, cursor);
    let cursor_glyph = grapheme_at(value, cursor).unwrap_or(" ");

    if cursor_offset < area.width as usize {
        let x = area.x + cursor_offset as u16;
        buf.set_stringn(x, area.y, cursor_glyph, cursor_glyph.len(), cursor_style);
    }
}

fn visual_offset_for(value: &str, cursor_chars: usize) -> usize {
    let prefix: String = value.chars().take(cursor_chars).collect();
    prefix.width()
}

fn grapheme_at(value: &str, cursor_chars: usize) -> Option<&str> {
    let mut indices = value.char_indices();
    let start = indices.nth(cursor_chars).map(|(i, _)| i)?;
    let end = value[start..]
        .char_indices()
        .nth(1)
        .map(|(i, _)| start + i)
        .unwrap_or(value.len());
    Some(&value[start..end])
}

impl HandleEvent for TextInput {
    fn handle_event(&self, state: &mut Self::State, event: KeyEvent) -> EventOutcome {
        // Check bindings first.
        if KeyBindings::matches(&state.bindings.cancel, &event) {
            return EventOutcome::Cancelled;
        }
        if KeyBindings::matches(&state.bindings.submit, &event) {
            return EventOutcome::Submitted;
        }

        // Navigation and editing keys handled by tui_input.
        match event.code {
            KeyCode::Left => edit(state, InputRequest::GoToPrevChar),
            KeyCode::Right => edit(state, InputRequest::GoToNextChar),
            KeyCode::Home => edit(state, InputRequest::GoToStart),
            KeyCode::End => edit(state, InputRequest::GoToEnd),
            KeyCode::Backspace => edit(state, InputRequest::DeletePrevChar),
            KeyCode::Delete => edit(state, InputRequest::DeleteNextChar),
            KeyCode::Char(c) => {
                if event
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                    && !is_alt_gr_character(&event)
                {
                    return EventOutcome::Ignored;
                }
                if let Some(max) = state.max_length
                    && state.chars() >= max
                {
                    return EventOutcome::Consumed;
                }
                edit(state, InputRequest::InsertChar(c))
            }
            _ => EventOutcome::Ignored,
        }
    }
}

fn edit(state: &mut TextInputState, request: InputRequest) -> EventOutcome {
    state.clear_validation_error();
    match &mut state.masked {
        Some(buffer) => buffer.handle(request),
        None => {
            state.inner.handle(request);
        }
    }
    EventOutcome::Consumed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Label, LabelPosition};
    use ratatui::buffer::Buffer;

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn type_chars(widget: &TextInput, state: &mut TextInputState, chars: &str) {
        for c in chars.chars() {
            widget.handle_event(state, press(KeyCode::Char(c)));
        }
    }

    #[test]
    fn new_has_empty_value() {
        let state = TextInputState::new();
        assert_eq!(state.value(), "");
        assert_eq!(state.cursor(), 0);
        assert!(state.max_length().is_none());
    }

    #[test]
    fn with_value_places_cursor_at_end() {
        let state = TextInputState::new().with_value("hello");
        assert_eq!(state.value(), "hello");
        assert_eq!(state.cursor(), 5);
    }

    #[test]
    fn typing_appends_characters() {
        let mut state = TextInputState::new();
        type_chars(&TextInput, &mut state, "abc");
        assert_eq!(state.value(), "abc");
        assert_eq!(state.cursor(), 3);
    }

    #[test]
    fn backspace_deletes_previous_char() {
        let mut state = TextInputState::new().with_value("abc");
        let outcome = TextInput.handle_event(&mut state, press(KeyCode::Backspace));
        assert_eq!(outcome, EventOutcome::Consumed);
        assert_eq!(state.value(), "ab");
    }

    #[test]
    fn cursor_left_moves_back_one() {
        let mut state = TextInputState::new().with_value("abc");
        TextInput.handle_event(&mut state, press(KeyCode::Left));
        assert_eq!(state.cursor(), 2);
    }

    #[test]
    fn home_and_end_jump_across_the_buffer() {
        let mut state = TextInputState::new().with_value("abcdef");
        TextInput.handle_event(&mut state, press(KeyCode::Home));
        assert_eq!(state.cursor(), 0);
        TextInput.handle_event(&mut state, press(KeyCode::End));
        assert_eq!(state.cursor(), 6);
    }

    #[test]
    fn delete_removes_next_char() {
        let mut state = TextInputState::new().with_value("abc");
        TextInput.handle_event(&mut state, press(KeyCode::Home));
        TextInput.handle_event(&mut state, press(KeyCode::Delete));
        assert_eq!(state.value(), "bc");
    }

    #[test]
    fn max_length_blocks_additional_keystrokes_silently() {
        let mut state = TextInputState::new().with_max_length(3);
        type_chars(&TextInput, &mut state, "abcd");
        assert_eq!(state.value(), "abc");
        let outcome = TextInput.handle_event(&mut state, press(KeyCode::Char('e')));
        assert_eq!(outcome, EventOutcome::Consumed);
        assert_eq!(state.value(), "abc");
    }

    #[test]
    fn enter_submits() {
        let mut state = TextInputState::new().with_value("ok");
        let outcome = TextInput.handle_event(&mut state, press(KeyCode::Enter));
        assert_eq!(outcome, EventOutcome::Submitted);
    }

    #[test]
    fn esc_cancels() {
        let mut state = TextInputState::new();
        let outcome = TextInput.handle_event(&mut state, press(KeyCode::Esc));
        assert_eq!(outcome, EventOutcome::Cancelled);
    }

    #[test]
    fn unhandled_keys_return_ignored() {
        let mut state = TextInputState::new();
        let outcome = TextInput.handle_event(&mut state, press(KeyCode::F(5)));
        assert_eq!(outcome, EventOutcome::Ignored);
    }

    #[test]
    fn modifier_chars_are_ignored() {
        let mut state = TextInputState::new();
        let event = KeyEvent::new(KeyCode::Char('a'), KeyModifiers::CONTROL);
        let outcome = TextInput.handle_event(&mut state, event);
        assert_eq!(outcome, EventOutcome::Ignored);
        assert_eq!(state.value(), "");
    }

    /// Only Windows reports a character typed with AltGr as Ctrl+Alt and that
    /// character.
    #[test]
    fn a_character_typed_with_alt_gr_is_inserted_on_windows() {
        let alt_gr = KeyModifiers::CONTROL | KeyModifiers::ALT;
        let expected = if cfg!(windows) {
            (EventOutcome::Consumed, "@")
        } else {
            (EventOutcome::Ignored, "")
        };
        for is_masked in [false, true] {
            let mut state = TextInputState::new().with_masked(is_masked);
            for alone in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
                let outcome =
                    TextInput.handle_event(&mut state, KeyEvent::new(KeyCode::Char('q'), alone));
                assert_eq!(outcome, EventOutcome::Ignored);
            }
            let outcome =
                TextInput.handle_event(&mut state, KeyEvent::new(KeyCode::Char('@'), alt_gr));
            let typed = if is_masked { text(&state) } else { state.value().to_string() };
            assert_eq!((outcome, typed.as_str()), expected, "masked: {is_masked}");
        }
    }

    #[test]
    fn typing_clears_active_validation_error() {
        let mut state = TextInputState::new();
        state.set_validation_error("required");
        assert_eq!(
            <TextInputState as ValidationState>::validation_error(&state),
            Some("required"),
        );
        TextInput.handle_event(&mut state, press(KeyCode::Char('a')));
        assert!(<TextInputState as ValidationState>::validation_error(&state).is_none());
    }

    fn buffer_row(buf: &Buffer, y: u16) -> String {
        let mut row = String::new();
        for x in buf.area.left()..buf.area.right() {
            row.push_str(buf[(x, y)].symbol());
        }
        row.trim_end().to_string()
    }

    #[test]
    fn render_without_label_draws_value_on_first_row() {
        let area = Rect::new(0, 0, 10, 1);
        let mut buf = Buffer::empty(area);
        let mut state = TextInputState::new().with_value("hi");
        TextInput.render(area, &mut buf, &mut state);
        assert_eq!(buffer_row(&buf, 0), "hi");
    }

    #[test]
    fn render_with_label_above_draws_label_then_body() {
        let area = Rect::new(0, 0, 10, 3);
        let mut buf = Buffer::empty(area);
        let mut state = TextInputState::new()
            .with_value("hi")
            .with_label(Label::new("Name", LabelPosition::Above));
        TextInput.render(area, &mut buf, &mut state);
        assert_eq!(buffer_row(&buf, 0), "Name");
        assert_eq!(buffer_row(&buf, 1), "hi");
    }

    #[test]
    fn render_with_label_left_reserves_left_columns() {
        let area = Rect::new(0, 0, 20, 1);
        let mut buf = Buffer::empty(area);
        let mut state = TextInputState::new()
            .with_value("hi")
            .with_label(Label::new("Name", LabelPosition::Left));
        TextInput.render(area, &mut buf, &mut state);
        let row = buffer_row(&buf, 0);
        assert!(row.starts_with("Name"));
        assert!(row.contains("hi"));
    }

    #[test]
    fn render_draws_validation_error_below_body() {
        let area = Rect::new(0, 0, 20, 3);
        let mut buf = Buffer::empty(area);
        let mut state = TextInputState::new().with_value("hi");
        state.set_validation_error("required");
        TextInput.render(area, &mut buf, &mut state);
        assert_eq!(buffer_row(&buf, 0), "hi");
        assert_eq!(buffer_row(&buf, 1), "required");
    }

    #[test]
    fn custom_submit_binding_overrides_default() {
        let bindings = KeyBindings {
            submit: vec![KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL)],
            ..KeyBindings::default()
        };
        let mut state = TextInputState::new().with_key_bindings(bindings);

        // Ctrl-S should submit.
        let outcome = TextInput.handle_event(
            &mut state,
            KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL),
        );
        assert_eq!(outcome, EventOutcome::Submitted);

        // Enter should be ignored (no longer bound to submit).
        let outcome = TextInput.handle_event(&mut state, press(KeyCode::Enter));
        assert_eq!(outcome, EventOutcome::Ignored);
    }

    #[test]
    fn custom_cancel_binding_works() {
        let bindings = KeyBindings {
            cancel: vec![press(KeyCode::Char('q'))],
            ..KeyBindings::default()
        };
        let mut state = TextInputState::new().with_key_bindings(bindings);

        // q should cancel.
        let outcome = TextInput.handle_event(&mut state, press(KeyCode::Char('q')));
        assert_eq!(outcome, EventOutcome::Cancelled);

        // Esc should be ignored (no longer bound to cancel).
        let outcome = TextInput.handle_event(&mut state, press(KeyCode::Esc));
        assert_eq!(outcome, EventOutcome::Ignored);
    }

    #[test]
    fn default_bindings_submit_with_enter() {
        let mut state = TextInputState::new();
        let outcome = TextInput.handle_event(&mut state, press(KeyCode::Enter));
        assert_eq!(outcome, EventOutcome::Submitted);
    }

    #[test]
    fn default_bindings_cancel_with_esc() {
        let mut state = TextInputState::new();
        let outcome = TextInput.handle_event(&mut state, press(KeyCode::Esc));
        assert_eq!(outcome, EventOutcome::Cancelled);
    }

    const SECRET: &str = "Hé🔑unter2";

    fn masked() -> TextInputState {
        TextInputState::new().with_masked(true)
    }

    fn text(state: &TextInputState) -> String {
        state.masked_text().unwrap().expose().to_string()
    }

    #[test]
    fn a_masked_input_edits_whole_characters() {
        let mut state = masked();
        type_chars(&TextInput, &mut state, SECRET);
        assert_eq!((text(&state).as_str(), state.cursor()), (SECRET, 9));

        for (key, expected, cursor) in [
            (KeyCode::Right, SECRET, 9),
            (KeyCode::Delete, SECRET, 9),
            (KeyCode::Backspace, "Hé🔑unter", 8),
            (KeyCode::Home, "Hé🔑unter", 0),
            (KeyCode::Backspace, "Hé🔑unter", 0),
            (KeyCode::Left, "Hé🔑unter", 0),
            (KeyCode::Right, "Hé🔑unter", 1),
            (KeyCode::Delete, "H🔑unter", 1),
            (KeyCode::Delete, "Hunter", 1),
            (KeyCode::Char('ü'), "Hüunter", 2),
            (KeyCode::End, "Hüunter", 7),
        ] {
            assert_eq!(TextInput.handle_event(&mut state, press(key)), EventOutcome::Consumed);
            assert_eq!((text(&state).as_str(), state.cursor()), (expected, cursor), "{key:?}");
        }
        assert_eq!(TextInput.handle_event(&mut state, press(KeyCode::Enter)), EventOutcome::Submitted);
        assert_eq!(TextInput.handle_event(&mut state, press(KeyCode::Esc)), EventOutcome::Cancelled);
    }

    #[test]
    fn a_masked_input_grows_past_its_first_allocation() {
        let mut state = masked();
        let long = "pä".repeat(300);
        type_chars(&TextInput, &mut state, &long);
        assert_eq!(text(&state), long);
    }

    #[test]
    fn a_masked_input_honors_the_length_limit() {
        let mut state = masked().with_max_length(3);
        type_chars(&TextInput, &mut state, "äbcd");
        assert_eq!(text(&state), "äbc");
    }

    #[test]
    fn a_masked_input_starts_empty() {
        for state in [
            TextInputState::new().with_value(SECRET).with_masked(true),
            masked().with_value(SECRET),
        ] {
            assert_eq!((text(&state).as_str(), state.value(), state.cursor()), ("", "", 0));
        }
        assert!(TextInputState::new().masked_text().is_none());
    }

    #[test]
    fn a_masked_input_draws_one_bullet_per_character_and_its_cursor_on_them() {
        let area = Rect::new(0, 0, 20, 1);
        let mut state = masked();
        type_chars(&TextInput, &mut state, SECRET);
        TextInput.handle_event(&mut state, press(KeyCode::Left));
        state.theme.cursor_style = Style::new().bold();
        let mut buf = Buffer::empty(area);
        TextInput.render(area, &mut buf, &mut state);
        assert_eq!(buffer_row(&buf, 0), "•".repeat(9));
        let styled: Vec<u16> =
            (0..20).filter(|x| buf[(*x, 0)].modifier.contains(ratatui::style::Modifier::BOLD)).collect();
        assert_eq!(styled, [8]);
    }

    #[test]
    fn a_masked_value_is_in_no_frame_and_no_debug_text() {
        use crate::core::{LoopExit, drive_event_loop};
        use crossterm::event::Event;
        use ratatui::{Terminal, backend::TestBackend};

        let label = Label::new("Password", LabelPosition::Above);
        let mut state = MaskedState(masked().with_label(label));
        let mut terminal = Terminal::new(TestBackend::new(30, 3)).unwrap();
        // One loop per key, so that every frame can be looked at.
        for c in SECRET.chars() {
            let mut keys = vec![press(KeyCode::Char(c)), KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)].into_iter();
            let exit = drive_event_loop(&mut terminal, MaskedInput, &mut state, || Ok(Event::Key(keys.next().unwrap())));
            assert!(matches!(exit, Ok(LoopExit::CtrlC)));
            let buffer = terminal.backend().buffer();
            let frame: Vec<String> = (0..3).map(|y| buffer_row(buffer, y)).collect();
            assert_eq!(frame[0], "Password");
            assert!(frame[1].chars().all(|shown| shown == '•') && !frame[2].contains("unter"), "{frame:?}");
        }
        let exit = drive_event_loop(&mut terminal, MaskedInput, &mut state, || {
            Ok(Event::Key(press(KeyCode::Enter)))
        })
        .unwrap();
        let shown = format!("{exit:?} {:?} {:?}", state.0, state.0.masked);
        assert!(!shown.contains("unter") && !shown.contains('🔑'), "{shown}");
        let LoopExit::Submitted(value) = exit else { panic!("not submitted") };
        assert_eq!(value.expose(), SECRET);
    }

    #[test]
    fn only_a_masked_input_is_sensitive() {
        assert!(masked().is_sensitive() && MaskedState(masked()).is_sensitive());
        assert!(!TextInputState::new().is_sensitive());
        assert!(!masked().with_masked(false).is_sensitive());
    }

    /// The trace is an opt-in file in the temp directory, so this looks there.
    #[test]
    fn the_key_trace_leaves_out_what_is_typed_into_a_masked_input() {
        use crate::core::drive_event_loop;
        use crossterm::event::Event;
        use ratatui::{Terminal, backend::TestBackend};
        use test_toolkit::EnvGuard;

        let directory = std::env::temp_dir().join(format!("biscuit-tui-trace-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let _variables = [
            EnvGuard::set_safe("BISCUIT_TUI_TRACE_KEYS", "1"),
            EnvGuard::set_safe("TMPDIR", &directory),
            EnvGuard::set_safe("TMP", &directory),
            EnvGuard::set_safe("TEMP", &directory),
        ];
        let mut terminal = Terminal::new(TestBackend::new(30, 3)).unwrap();
        for (mut state, typed) in [(masked(), 'q'), (TextInputState::new(), 'z')] {
            let mut keys = vec![KeyCode::Char(typed), KeyCode::Enter].into_iter();
            drive_event_loop(&mut terminal, TextInput, &mut state, || Ok(Event::Key(press(keys.next().unwrap()))))
                .unwrap();
        }
        let trace = std::fs::read_to_string(directory.join("biscuit-tui-keys.log")).unwrap();
        std::fs::remove_dir_all(&directory).unwrap();
        assert!(trace.contains("Char('z')"), "the trace is on: {trace}");
        assert!(!trace.contains("Char('q')"), "{trace}");
    }
}
