//! What the first line of a Claude session calls it: the directory and branch, or the tmux window.

use crate::session::live::Claude;
use crate::sidebar::label::Label;
use crate::sidebar::update::Model;

pub(super) fn under_heading(model: &Model, claude: &Claude) -> bool {
    let pane = claude.pane.as_ref();
    pane.is_some_and(|p| model.label.window_heading(p))
}

/// Whether the directory and branch name the session, and if so whether the directory carries its window
/// number; `None` when the tmux window does (`@cts_label window`).
fn directory(model: &Model) -> Option<bool> {
    match model.label {
        Label::Window => None,
        Label::Dir | Label::Auto(_) => Some(!model.label.tree()),
    }
}

/// The directory, or the tmux window with `@cts_label window`.
pub(super) fn label(model: &Model, claude: &Claude) -> String {
    directory(model).map_or_else(|| window(claude), |numbered| name(claude, numbered))
}

/// The git branch, shown with the directory but not with the window.
pub(super) fn branch<'a>(model: &Model, claude: &'a Claude) -> &'a str {
    directory(model).map_or("", |_| claude.branch())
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
