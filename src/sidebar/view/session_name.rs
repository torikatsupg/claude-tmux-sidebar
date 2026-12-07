//! What the first line of a Claude session calls it: the directory and branch, or the tmux window.

use crate::session::live::Claude;
use crate::sidebar::label::Label;
use crate::sidebar::update::Model;

/// A branch squeezed below this many cells is dropped rather than cut to a stub.
pub(super) const MIN_BRANCH_WIDTH: usize = 4;

pub(super) fn under_heading(model: &Model, claude: &Claude) -> bool {
    let pane = claude.pane.as_ref();
    pane.is_some_and(|p| model.label.window_heading(p))
}

/// The directory, or the tmux window with `@cts_label window`.
pub(super) fn label(model: &Model, claude: &Claude) -> String {
    match model.label {
        Label::Window => window(claude),
        Label::Dir | Label::Auto(_) => name(claude, !model.label.tree()),
    }
}

/// The git branch, shown with the directory but not with the window.
pub(super) fn branch<'a>(model: &Model, claude: &'a Claude) -> &'a str {
    match model.label {
        Label::Window => "",
        Label::Dir | Label::Auto(_) => claude.branch(),
    }
}

/// `window:directory` when the tmux session has several windows and `numbered`, otherwise just the
/// directory.
pub(super) fn name(claude: &Claude, numbered: bool) -> String {
    let dir = std::path::Path::new(&claude.record.cwd)
        .file_name()
        .map_or_else(|| "?".to_owned(), |d| d.to_string_lossy().into_owned());
    claude
        .pane
        .as_ref()
        .filter(|p| numbered && p.session_windows > 1)
        .map_or_else(|| dir.clone(), |p| format!("{}:{dir}", p.window_index))
}

/// `#I:#W` of the session's window; the directory outside tmux.
fn window(claude: &Claude) -> String {
    claude
        .pane
        .as_ref()
        .map_or_else(|| name(claude, true), crate::sidebar::view::window::label)
}
