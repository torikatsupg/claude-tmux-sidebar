//! The list the sidebar shows: one row per group heading, Claude session, its detail line, window
//! without Claude, placeholder or gap.

use itertools::Itertools;

use crate::listing::{self, Group, GroupName};
use crate::session::live::Claude;
use crate::tmux::pane::{Pane, WindowId};

/// The first screen row of the list (below the title and the rule).
pub const FIRST_ROW: u16 = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Gap,
    Heading(GroupName),
    Session(Claude),
    /// The line under a Claude session: its pane title (or last prompt) and context usage.
    Detail(Claude),
    /// The placeholder under a tmux session without Claude; it stands for that session.
    Empty(String),
    /// A window without Claude (`@cts_all_windows`), as the pane the user works in there.
    Window(Pane),
    /// A group heading that also names the session's only window.
    NamedSession {
        session: String,
        window: String,
    },
    /// The heading of a window named by hand, above its Claude sessions.
    WindowHeading(Pane),
}

/// A selectable row: a tmux session without Claude (its placeholder), a Claude session by id, or a
/// window without Claude.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RowKey {
    Session(String),
    Claude(String),
    Window(WindowId),
}

pub fn rows(groups: &[Group]) -> Vec<Row> {
    with_windows(groups, &[])
}

/// The rows of `groups` with the `windows` without Claude among them, in tmux's window order.
pub fn with_windows(groups: &[Group], windows: &[Pane]) -> Vec<Row> {
    groups
        .iter()
        .enumerate()
        .flat_map(|(i, g)| {
            let gap = (i > 0).then_some(Row::Gap);
            let body = group_body(g, windows);
            let empty = match &g.name {
                GroupName::Session(name) if body.is_empty() => Some(Row::Empty(name.clone())),
                _ => None,
            };
            gap.into_iter()
                .chain([Row::Heading(g.name.clone())])
                .chain(body)
                .chain(empty)
        })
        .collect()
}

fn group_body(group: &Group, windows: &[Pane]) -> Vec<Row> {
    let claudes = group
        .claudes
        .iter()
        .map(|c| (listing::position(c), session_rows(c)));
    let plain = windows
        .iter()
        .filter(|w| GroupName::Session(w.session.clone()) == group.name)
        .map(|w| ((w.window_index, 0), vec![Row::Window(w.clone())]));
    claudes
        .chain(plain)
        .sorted_by_key(|(position, _)| *position)
        .flat_map(|(_, rows)| rows)
        .collect()
}

/// A Claude session and its detail line, so that every session takes two lines.
fn session_rows(claude: &Claude) -> Vec<Row> {
    vec![Row::Session(claude.clone()), Row::Detail(claude.clone())]
}

/// `rows` without the detail lines, so that every session takes one line.
pub fn one_line(rows: Vec<Row>) -> Vec<Row> {
    rows.into_iter()
        .filter(|row| !matches!(row, Row::Detail(_)))
        .collect()
}

/// The key of a selectable row: the cursor stops on Claude sessions, windows without Claude, and the
/// placeholder of a tmux session without one, never on a heading.
pub fn key(row: &Row) -> Option<RowKey> {
    match row {
        Row::Empty(name) => Some(RowKey::Session(name.clone())),
        Row::Session(c) => Some(RowKey::Claude(c.record.session_id.clone())),
        Row::Window(p) => Some(RowKey::Window(p.window_id)),
        Row::Heading(_)
        | Row::NamedSession { .. }
        | Row::WindowHeading(_)
        | Row::Detail(_)
        | Row::Gap => None,
    }
}

/// The selectable row a line belongs to: a detail line belongs to its session.
pub fn owner(row: &Row) -> Option<RowKey> {
    match row {
        Row::Detail(c) => Some(RowKey::Claude(c.record.session_id.clone())),
        _ => key(row),
    }
}

/// The pane a row goes to: a Claude session's, or the one the user works in in a window.
pub fn pane(row: &Row) -> Option<&Pane> {
    match row {
        Row::Session(c) => c.pane.as_ref(),
        Row::Window(p) => Some(p),
        _ => None,
    }
}

/// Selectable rows in display order.
pub fn keys(rows: &[Row]) -> Vec<RowKey> {
    rows.iter().filter_map(key).collect()
}

/// The row that stands for a pane: its Claude session or its window, or else its tmux session.
pub fn key_for_pane(rows: &[Row], pane: &Pane) -> RowKey {
    rows.iter()
        .find_map(|r| match r {
            Row::Session(c) if c.record.pane_id() == Some(pane.id) => {
                Some(RowKey::Claude(c.record.session_id.clone()))
            }
            Row::Window(p) if p.window_id == pane.window_id => Some(RowKey::Window(p.window_id)),
            _ => None,
        })
        .unwrap_or_else(|| RowKey::Session(pane.session.clone()))
}

/// How many rows scroll off the top to keep `selected` above screen line `end`, with its detail line
/// when there is room. Derived on every use, so drawing and clicks always agree.
pub fn offset(rows: &[Row], selected: Option<&RowKey>, end: u16) -> usize {
    let capacity = usize::from(end.saturating_sub(FIRST_ROW));
    let lines = || {
        rows.iter()
            .positions(|row| selected.is_some() && owner(row).as_ref() == selected)
    };
    match (lines().next(), lines().next_back()) {
        (Some(first), Some(last)) => (last + 1).saturating_sub(capacity).min(first),
        _ => 0,
    }
}

/// The rows that fit, with the screen line they are drawn on, above screen line `end`.
pub fn placed<'a>(
    rows: &'a [Row],
    selected: Option<&RowKey>,
    end: u16,
) -> impl Iterator<Item = (u16, &'a Row)> {
    (FIRST_ROW..end).zip(rows.iter().skip(offset(rows, selected, end)))
}

/// The selectable row drawn on screen line `y`.
pub fn at(rows: &[Row], selected: Option<&RowKey>, end: u16, y: u16) -> Option<RowKey> {
    placed(rows, selected, end)
        .find(|&(line, _)| line == y)
        .and_then(|(_, row)| owner(row))
}

#[cfg(test)]
mod tests;
