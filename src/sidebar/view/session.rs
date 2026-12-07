//! One Claude session on two lines, each a left and a right place of parts (`@cts_line*`). By default the
//! status icon, directory and branch (or the tmux window), and the tool and age on the right; below it the
//! pane title or last prompt, and context usage.

mod fit;
mod parts;

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use super::cursor::Paint;
use super::session_name as name;
use crate::session::Status;
use crate::session::live::Claude;
use crate::sidebar::parts::Part;
use crate::sidebar::theme::Theme;
use crate::sidebar::update::Model;

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
/// The first line's left place keeps at least this many cells when its right place is long.
const LINE1_LEFT_MIN: usize = 12;
/// The second line's left place keeps at least this many cells: its right place may take all but the last.
const LINE2_LEFT_MIN: usize = 1;

pub fn look(theme: &Theme, status: Status) -> (&'static str, Color) {
    match status {
        Status::Waiting => ("◆", theme.waiting),
        Status::Running => ("●", theme.running),
        Status::Done => ("✓", theme.done),
        Status::Idle => ("○", theme.dim),
    }
}

/// The two places of one line, in a row `width` cells wide.
struct Places<'a> {
    left: &'a [Part],
    right: &'a [Part],
    /// Cells of the width after the indent that the right place leaves.
    keep: usize,
    width: usize,
}

/// `● 2:api main                         Bash 3s `.
pub fn line(model: &Model, paint: Paint, claude: &Claude, width: usize) -> Line<'static> {
    let parts = &model.parts;
    let places = Places {
        left: &parts.line1_left,
        right: &parts.line1_right,
        keep: LINE1_LEFT_MIN,
        width,
    };
    draw(model, paint, claude, &places)
}

/// `└ fix the failing test…                42% `: the pane title lines up with the name above it. The
/// right place may take the whole line but its last cell.
pub fn detail(model: &Model, paint: Paint, claude: &Claude, width: usize) -> Line<'static> {
    let parts = &model.parts;
    let places = Places {
        left: &parts.line2_left,
        right: &parts.line2_right,
        keep: LINE2_LEFT_MIN,
        width,
    };
    draw(model, paint, claude, &places)
}

fn draw(model: &Model, paint: Paint, claude: &Claude, places: &Places<'_>) -> Line<'static> {
    let indent = indent(model, claude);
    let width = places.width.saturating_sub(indent.len());
    let pieces = |parts| parts::pieces(model, paint, claude, parts);
    let right_max = width.saturating_sub(places.keep);
    let spans = fit::row(pieces(places.left), pieces(places.right), width, right_max);
    Line::from([vec![Span::raw(indent)], spans].concat())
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
