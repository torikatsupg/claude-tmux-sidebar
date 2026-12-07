//! The cursor row's colors.

use ratatui::style::Color;

use crate::sidebar::theme::Theme;

/// The colors a row is drawn with, and whether the cursor is on it.
#[derive(Clone, Copy)]
pub struct Paint<'a> {
    pub theme: &'a Theme,
    pub selected: bool,
}

/// The cursor's background is as grey as the muted text, so on that row muted text is drawn in the default
/// color and dim text in the muted one, which keeps the order of emphasis. The other roles stay as they are.
pub fn theme(theme: &Theme) -> Theme {
    Theme {
        muted: Color::Reset,
        dim: theme.muted,
        ..*theme
    }
}
