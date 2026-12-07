//! tmux panes as parsed from `list-panes`, and the ids that name them.

use std::fmt;

/// A pane id such as `%12`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PaneId(u32);

/// A window id such as `@3`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WindowId(u32);

impl PaneId {
    pub fn parse(s: &str) -> Option<Self> {
        s.strip_prefix('%')?.parse().ok().map(Self)
    }
}

impl WindowId {
    pub fn parse(s: &str) -> Option<Self> {
        s.strip_prefix('@')?.parse().ok().map(Self)
    }
}

impl fmt::Display for PaneId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "%{}", self.0)
    }
}

impl fmt::Display for WindowId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "@{}", self.0)
    }
}

/// One pane of the tmux server.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // mirrors tmux's own flags
pub struct Pane {
    pub id: PaneId,
    pub session: String,
    pub window_index: u32,
    pub window_name: String,
    /// The window name was set by hand: tmux turns `automatic-rename` off for such a window.
    pub window_named: bool,
    pub pane_index: u32,
    /// How many windows the pane's session has.
    pub session_windows: u32,
    pub window_id: WindowId,
    pub sidebar: bool,
    pub active: bool,
    pub last: bool,
    pub window_active: bool,
    /// A client shows the pane's session.
    pub attached: bool,
    /// What runs in the pane (`#{pane_current_command}`).
    pub command: String,
    /// Where it runs (`#{pane_current_path}`).
    pub path: String,
    /// The title the program in the pane set (`#{pane_title}`); empty while none is set.
    pub title: String,
    /// The values of the options [`format`] was asked for, in its order, expanded for this pane.
    pub parts: Vec<String>,
}

/// The `list-panes -F` format that [`parse`] reads. A tab or newline in the command, directory or title
/// would split the fields or the line, so tmux turns them into spaces (`s/[TAB LF]/ /`). A pane nobody
/// titled shows the host name as its title, so a title equal to the host name is left empty.
pub const FORMAT: &str = "#{pane_id}\t#{session_name}\t#{window_index}\t#{pane_index}\t#{window_id}\t\
                          #{@cts_sidebar}\t#{pane_active}\t#{pane_last}\t#{window_active}\t#{session_windows}\t#{session_attached}\t#{s/[\t\n]/ /:pane_current_command}\t#{s/[\t\n]/ /:pane_current_path}\t#{?#{||:#{==:#{pane_title},#{host}},#{==:#{pane_title},#{host_short}}},,#{s/[\t\n]/ /:pane_title}}\t#{automatic-rename}\t#{window_name}";

const WINDOW_NAME: &str = "#{window_name}";
const FIELDS: usize = 16;

/// [`FORMAT`] with a field for each `@` option of `names` (letters, digits, `_`, `-`) before the window's
/// name. Each holds a format expanded for the pane (`E:`); an error in it empties only its own field.
pub fn format(names: &[String]) -> String {
    let head = FORMAT.strip_suffix(WINDOW_NAME).unwrap_or(FORMAT);
    let parts = names.iter().fold(String::new(), |parts, name| {
        parts + "#{s/[\t\n]/ /;E:" + name + "}\t"
    });
    format!("{head}{parts}{WINDOW_NAME}")
}

/// Parses `list-panes -F FORMAT` output, skipping malformed lines.
pub fn parse(output: &str) -> Vec<Pane> {
    parse_with(output, 0)
}

/// Parses `list-panes -F` output of [`format`] with `parts` options, skipping malformed lines.
pub fn parse_with(output: &str, parts: usize) -> Vec<Pane> {
    output
        .lines()
        .filter_map(|line| parse_line(line, parts))
        .collect()
}

fn parse_line(line: &str, parts: usize) -> Option<Pane> {
    // The window name is last and takes the rest of the line, because a name may contain a tab.
    let fields: Vec<&str> = line.splitn(FIELDS + parts, '\t').collect();
    let (window_name, fields) = fields.split_last()?;
    let (fields, values) = fields.split_at_checked(fields.len().checked_sub(parts)?)?;
    let [
        fields @ ..,
        attached,
        command,
        path,
        title,
        automatic_rename,
    ] = fields
    else {
        return None;
    };
    Some(Pane {
        parts: values.iter().map(|&v| v.to_owned()).collect(),
        window_name: (*window_name).to_owned(),
        window_named: *automatic_rename == "0",
        attached: *attached != "0",
        command: (*command).to_owned(),
        path: (*path).to_owned(),
        title: (*title).to_owned(),
        ..parse_fields(fields)?
    })
}

/// The fields before the window's name.
fn parse_fields(fields: &[&str]) -> Option<Pane> {
    let [
        id,
        session,
        window_index,
        pane_index,
        window_id,
        sidebar,
        active,
        last,
        window_active,
        session_windows,
    ] = fields
    else {
        return None;
    };
    Some(Pane {
        id: PaneId::parse(id)?,
        session: (*session).to_owned(),
        window_index: window_index.parse().ok()?,
        pane_index: pane_index.parse().ok()?,
        session_windows: session_windows.parse().ok()?,
        window_id: WindowId::parse(window_id)?,
        sidebar: *sidebar == "1",
        active: *active == "1",
        last: *last == "1",
        window_active: *window_active == "1",
        ..Pane::default()
    })
}

/// The pane the user works in: the active non-sidebar pane, or the previous one while the sidebar has the focus.
pub fn focused(panes: &[Pane], window: WindowId) -> Option<&Pane> {
    let real: Vec<&Pane> = panes
        .iter()
        .filter(|p| p.window_id == window && !p.sidebar)
        .collect();
    real.iter()
        .find(|p| p.active)
        .or_else(|| real.iter().find(|p| p.last))
        .or_else(|| real.first())
        .copied()
}

/// The sidebar pane of a window, if it has one.
pub fn sidebar_of(panes: &[Pane], window: WindowId) -> Option<&Pane> {
    panes.iter().find(|p| p.window_id == window && p.sidebar)
}

#[cfg(test)]
pub mod fixture {
    use super::{Pane, PaneId, WindowId};

    /// A pane of session `s` with pane index equal to its id.
    pub fn pane(id: u32, window: u32) -> Pane {
        Pane {
            id: PaneId(id),
            session: "s".to_owned(),
            window_index: window,
            window_name: "zsh".to_owned(),
            pane_index: id,
            session_windows: 1,
            window_id: WindowId(window),
            window_active: true,
            attached: true,
            ..Pane::default()
        }
    }
}

#[cfg(test)]
mod tests;
