//! The parts a session's lines are made of: the built-in ones, and the `@` options expanded for its pane.

use ratatui::style::{Color, Style};
use ratatui::text::Span;

use super::fit::Piece;
use super::{bold_if, here, icon, look};
use crate::session::Status;
use crate::session::live::Claude;
use crate::sidebar::parts::{Builtin, Part};
use crate::sidebar::preview;
use crate::sidebar::styled;
use crate::sidebar::theme::Theme;
use crate::sidebar::update::Model;
use crate::sidebar::view::cursor::Paint;
use crate::sidebar::view::session_name as name;
use crate::sidebar::view::window::number_first;
use crate::text::{self, age};

/// Context usage from this percent on is a warning, and from the next one on an alarm.
const CONTEXT_WARN: u8 = 50;
const CONTEXT_ALARM: u8 = 80;
/// The pane title Claude Code sets before it has named the task.
const PLACEHOLDER_TITLE: &str = "Claude Code";
/// A branch squeezed below this many cells is dropped rather than cut to a stub.
const MIN_BRANCH_WIDTH: usize = 4;

/// The pieces of one place, left to right.
pub fn pieces(model: &Model, paint: Paint, claude: &Claude, parts: &[Part]) -> Vec<Piece> {
    parts
        .iter()
        .map(|part| match part {
            Part::Builtin(builtin) => piece(model, paint, claude, *builtin),
            Part::Custom(name) => custom(model, claude, name),
            Part::Command(name) => command(model, claude, name),
        })
        .collect()
}

fn piece(model: &Model, paint: Paint, claude: &Claude, builtin: Builtin) -> Piece {
    let theme = paint.theme;
    let state = claude.record.state;
    let (_, color) = look(theme, state);
    match builtin {
        Builtin::Icon => Piece::new(vec![icon(model, theme, state)]).whole(),
        Builtin::Name => Piece::new(name_spans(model, paint, claude)),
        Builtin::Branch => {
            Piece::styled(name::branch(model, claude), theme.muted).at_least(MIN_BRANCH_WIDTH)
        }
        Builtin::Tool => Piece::styled(claude.record.tool(), color),
        Builtin::Age => {
            let record = &claude.record;
            let since = record.since.unwrap_or(record.updated_at);
            Piece::styled(age(model.now.saturating_sub(since)), color)
        }
        Builtin::Corner => Piece::styled("└", theme.dim).whole(),
        Builtin::Detail => {
            let (text, color) = second_line(claude, theme);
            Piece::styled(text, color)
        }
        Builtin::Title => Piece::styled(pane_title(claude).unwrap_or_default(), theme.muted),
        Builtin::Context => {
            let context = claude.context(&model.snapshot.context_windows);
            context.map_or_else(
                || Piece::new(Vec::new()),
                |c| Piece::styled(format!("{c}%"), context_color(theme, c)).whole(),
            )
        }
    }
}

/// What the option `name` expanded to for the session's pane; nothing without a pane.
fn custom(model: &Model, claude: &Claude, name: &str) -> Piece {
    let value = model
        .parts
        .position(name)
        .and_then(|i| claude.pane.as_ref()?.parts.get(i));
    Piece::new(value.map(|v| styled::spans(v)).unwrap_or_default())
}

/// What the command `name` last printed for the session; nothing before its first run.
fn command(model: &Model, claude: &Claude, name: &str) -> Piece {
    let key = (claude.record.session_id.clone(), name.to_owned());
    let value = model.snapshot.outputs.get(&key);
    Piece::new(value.map(|v| styled::spans(v)).unwrap_or_default())
}

/// While waiting, what Claude asks for, which tells what to allow without opening the session. A subagent's
/// call is not in the main transcript, so its tool stands for it rather than an unrelated prompt.
fn waiting_text(claude: &Claude) -> Option<String> {
    let record = &claude.record;
    let subagent_tool =
        Some(record.detail.clone()).filter(|d| !record.agent.is_empty() && !d.is_empty());
    preview::ask(claude)
        .or(subagent_tool)
        .filter(|_| record.state == Status::Waiting)
}

/// What the second line says: what a waiting session asks for, else the pane title, else the last prompt.
fn second_line(claude: &Claude, theme: &Theme) -> (String, Color) {
    if let Some(ask) = waiting_text(claude) {
        return (ask, theme.waiting);
    }
    let text = pane_title(claude).unwrap_or_else(|| claude.record.prompt.clone());
    (text, theme.muted)
}

/// The title Claude Code gives its pane, which says what the session works on better than a short last
/// prompt does. Its state mark (`✳`, a spinner frame; the format is not documented) is the first
/// space-separated word when that has no letter or digit; it is dropped once, so a new mark needs no change
/// here and `[WIP] fix` or `#123 fix` stay whole. `None` when nothing is left, or when only the placeholder
/// Claude Code sets before it has a task title (`Claude Code`) is.
fn pane_title(claude: &Claude) -> Option<String> {
    let title = text::printable(&claude.pane.as_ref()?.title);
    let (first, rest) = title.split_once(' ').unwrap_or((&title, ""));
    let title = if first.chars().any(char::is_alphanumeric) {
        title.as_str()
    } else {
        rest
    };
    (!title.is_empty() && title != PLACEHOLDER_TITLE).then(|| title.to_owned())
}

fn context_color(theme: &Theme, percent: u8) -> Color {
    if percent >= CONTEXT_ALARM {
        theme.critical
    } else if percent >= CONTEXT_WARN {
        theme.warning
    } else {
        theme.muted
    }
}

/// The name, bold in the window you are in. With the cursor there too, the background is the cursor's,
/// so the window number (or the whole name when it shows none) takes the accent color instead.
fn name_spans(model: &Model, paint: Paint, claude: &Claude) -> Vec<Span<'static>> {
    let name = name::label(model, claude);
    let here = here(model, claude);
    let style = Style::new().add_modifier(bold_if(here));
    let pane = claude.pane.as_ref().filter(|_| here && paint.selected);
    match pane {
        Some(pane) => number_first(&name, pane.window_index, style, paint.theme.accent),
        None => vec![Span::styled(name, style)],
    }
}
