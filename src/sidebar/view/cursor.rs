//! The cursor row's text colors.

use ratatui::style::{Color, Style};
use ratatui::text::Line;

use crate::sidebar::theme::Theme;

/// The cursor's background is as grey as the muted text, so on that row muted text takes the default
/// color and dim text takes the muted one, which keeps the order of emphasis.
pub fn recolor(mut line: Line<'static>, theme: &Theme) -> Line<'static> {
    let swap = |style: &mut Style| {
        style.fg = match style.fg {
            Some(c) if c == theme.muted => Some(Color::Reset),
            Some(c) if c == theme.dim => Some(theme.muted),
            other => other,
        };
    };
    swap(&mut line.style);
    line.spans.iter_mut().for_each(|span| swap(&mut span.style));
    line
}
