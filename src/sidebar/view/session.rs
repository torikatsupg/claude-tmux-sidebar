//! One Claude session: status icon, directory and branch (or the tmux window), and the tool and age on
//! the right; below it the last prompt and context usage.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use super::cursor::Paint;
use super::session_name as name;
use super::window::number_first;
use crate::session::Status;
use crate::session::live::Claude;
use crate::sidebar::preview;
use crate::sidebar::theme::Theme;
use crate::sidebar::update::Model;
use crate::text::{self, age, truncate};

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
/// The name column keeps at least this many cells when the status text is long.
const MIN_NAME_WIDTH: usize = 12;
/// Context usage from this percent on is a warning, and from the next one on an alarm.
const CONTEXT_WARN: u8 = 50;
const CONTEXT_ALARM: u8 = 80;

/// The pane title Claude Code sets before it has named the task.
const PLACEHOLDER_TITLE: &str = "Claude Code";

pub fn look(theme: &Theme, status: Status) -> (&'static str, Color) {
    match status {
        Status::Waiting => ("◆", theme.waiting),
        Status::Running => ("●", theme.running),
        Status::Done => ("✓", theme.done),
        Status::Idle => ("○", theme.dim),
    }
}

/// `● 2:api main                         Bash 3s `.
pub fn line(model: &Model, paint: Paint, claude: &Claude, width: usize) -> Line<'static> {
    let theme = paint.theme;
    let indent = indent(model, claude);
    let width = width.saturating_sub(indent.len());
    let (_, color) = look(theme, claude.record.state);
    let right = truncate(
        &status_text(model, claude),
        width.saturating_sub(MIN_NAME_WIDTH),
    );
    let room = width.saturating_sub(4 + text::width(&right));
    let (name, branch) = name::label(model, claude, room);
    let used = text::width(&name) + text::width(&branch) + text::width(&right);
    let start = vec![
        Span::raw(indent),
        icon(model, theme, claude.record.state),
        Span::raw(" "),
    ];
    let end = vec![
        Span::styled(branch, theme.muted),
        Span::raw(" ".repeat(width.saturating_sub(3 + used))),
        Span::styled(right, color),
        Span::raw(" "),
    ];
    Line::from([start, name_spans(model, paint, claude, &name), end].concat())
}

/// `└ fix the failing test…                42% `: the pane title lines up with the name above it.
pub fn detail(model: &Model, theme: &Theme, claude: &Claude, width: usize) -> Line<'static> {
    let indent = indent(model, claude);
    let width = width.saturating_sub(indent.len());
    let windows = &model.snapshot.context_windows;
    let (context, color) = claude
        .context(windows)
        .map_or((String::new(), theme.muted), |c| {
            (format!("{c}%"), context_color(theme, c))
        });
    let reserved = if context.is_empty() {
        0
    } else {
        text::width(&context) + 1
    };
    let (text, style) = second_line(claude, theme);
    let prompt = truncate(&text, width.saturating_sub(3 + reserved));
    let gap = width.saturating_sub(3 + text::width(&prompt) + text::width(&context));
    Line::from(vec![
        Span::raw(indent),
        Span::styled("└ ", theme.dim),
        Span::styled(prompt, style),
        Span::raw(" ".repeat(gap)),
        Span::styled(context, color),
        Span::raw(" "),
    ])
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

/// In a tree, a row sits one level under its window heading, or under its session.
fn indent(model: &Model, claude: &Claude) -> String {
    let depth = if name::under_heading(model, claude) {
        2
    } else {
        usize::from(model.label.tree())
    };
    model.indent.at(depth)
}

/// The name, bold in the window you are in. With the cursor there too, the background is the cursor's,
/// so the window number (or the whole name when it shows none) takes the accent color instead.
fn name_spans(model: &Model, paint: Paint, claude: &Claude, name: &str) -> Vec<Span<'static>> {
    let here = here(model, claude);
    let style = Style::new().add_modifier(bold_if(here));
    let pane = claude.pane.as_ref().filter(|_| here && paint.selected);
    match pane {
        Some(pane) => number_first(name, pane.window_index, style, paint.theme.accent),
        None => vec![Span::styled(name.to_owned(), style)],
    }
}

/// The session runs in the window the sidebar belongs to.
fn here(model: &Model, claude: &Claude) -> bool {
    claude
        .pane
        .as_ref()
        .is_some_and(|p| Some(p.window_id) == model.snapshot.window)
}

/// The status icon; a running session spins.
pub(super) fn icon(model: &Model, theme: &Theme, status: Status) -> Span<'static> {
    let (icon, color) = look(theme, status);
    let spinner = SPINNER
        .get(model.frame % SPINNER.len())
        .filter(|_| status == Status::Running);
    let style = Style::new()
        .fg(color)
        .add_modifier(bold_if(status == Status::Waiting));
    Span::styled(*spinner.unwrap_or(&icon), style)
}

fn bold_if(on: bool) -> Modifier {
    if on {
        Modifier::BOLD
    } else {
        Modifier::empty()
    }
}

/// `[detail ]age`; the icon already shows the status, and the detail (tool name) is shown only while
/// running or waiting.
fn status_text(model: &Model, claude: &Claude) -> String {
    let record = &claude.record;
    let since = record.since.unwrap_or(record.updated_at);
    let base = age(model.now.saturating_sub(since));
    let busy =
        matches!(record.state, Status::Running | Status::Waiting) && !record.detail.is_empty();
    if busy {
        format!("{} {base}", record.detail)
    } else {
        base
    }
}
