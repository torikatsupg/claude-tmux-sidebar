//! The default places in rows too narrow for them draw as the fixed layout before the options did.

use super::*;

/// The first `width` cells of row `row`, as the terminal shows them.
fn shown(model: &Model, width: u16, row: usize) -> String {
    let lines = lines(model, &EN, width, model.height);
    let text = lines.get(row).map(text).unwrap_or_default();
    text::prefix(&text, usize::from(width)).to_owned()
}

// issue-130/AC-1
#[test]
fn issue_130_narrow_rows_draw_as_before() {
    let done = model_of(busy_claude(1, Some(84_000)), false);
    let running = model(Status::Running, "Bash", false);
    assert_eq!(shown(&done, 12, 3), "✓ api fea…  ");
    assert_eq!(shown(&running, 2, 3), "⠋ ");
    assert_eq!(shown(&done, 7, 4), "└  42% ");
    assert_eq!(shown(&done, 6, 4), "└ 42% ");
    assert_eq!(shown(&done, 4, 4), "└ 42");
    let lines = lines(&running, &EN, 17, running.height);
    let row = lines.get(3).cloned().unwrap_or_default();
    assert_eq!(text(&row), "⠋ api      Bash… ");
    let ellipsis = row.spans.iter().filter(|s| s.content.ends_with('…'));
    let colors: Vec<_> = ellipsis.map(|s| s.style.fg).collect();
    assert_eq!(colors, [Some(Theme::DEFAULT.running)]);
}
