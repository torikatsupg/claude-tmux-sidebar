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
