use super::*;

#[test]
fn the_title_and_status_use_the_configured_colors() {
    let theme = Theme {
        accent: Color::Rgb(0xd9, 0x77, 0x57),
        done: Color::Indexed(82),
        ..Theme::default()
    };
    let model = Model {
        theme,
        ..model(Status::Done, "", false)
    };
    let lines = lines(&model, &EN, WIDTH, model.height);
    let colors = |i: usize| {
        lines
            .get(i)
            .map(|l| l.spans.iter().map(|s| s.style.fg).collect())
    };
    let title: Option<Vec<_>> = colors(0);
    assert!(title.is_some_and(|c| c.contains(&Some(theme.accent))));
    let row: Option<Vec<_>> = colors(3);
    assert!(row.is_some_and(|c| c.contains(&Some(theme.done))));
}

fn cursor_screen(selected: bool) -> Vec<Line<'static>> {
    let model = model_of(busy_claude(1, Some(84_000)), selected);
    lines(&model, &EN, WIDTH, model.height)
}

fn fgs_of(line: Option<&Line<'static>>, text: &str) -> Vec<Option<Color>> {
    line.map(|l| {
        l.spans
            .iter()
            .filter(|s| s.content.contains(text))
            .map(|s| s.style.fg)
            .collect()
    })
    .unwrap_or_default()
}

// issue-131/repro
#[test]
fn issue_131_repro_muted_text_on_the_cursor_row_is_not_the_muted_color() {
    let lines = cursor_screen(true);
    assert_eq!(
        fgs_of(lines.get(3), "feat/rows"),
        vec![Some(Color::Reset)],
        "the branch keeps the muted color on the cursor row"
    );
}

// issue-131/AC-1
#[test]
fn issue_131_cursor_row_muted_text_uses_the_default_color() {
    let lines = cursor_screen(true);
    let muted = Some(Theme::DEFAULT.muted);
    for row in [3, 4] {
        let line = lines.get(row).cloned().unwrap_or_default();
        assert!(
            line.spans
                .iter()
                .filter(|s| s.content.trim() != "└")
                .all(|s| s.style.fg != muted),
            "row {row} still has muted text"
        );
    }
    assert_eq!(
        fgs_of(lines.get(4), "fix the failing"),
        vec![Some(Color::Reset)]
    );
}

// issue-131/AC-2
#[test]
fn issue_131_cursor_row_dim_text_uses_the_muted_color() {
    let lines = cursor_screen(true);
    assert_eq!(fgs_of(lines.get(4), "└"), vec![Some(Theme::DEFAULT.muted)]);
}

fn cursor_screen_with(theme: Theme) -> Vec<Line<'static>> {
    let model = Model {
        theme,
        ..model_of(busy_claude(1, Some(84_000)), true)
    };
    lines(&model, &EN, WIDTH, model.height)
}

// issue-131/AC-2
#[test]
fn issue_131_cursor_row_dim_text_is_muted_even_when_muted_equals_dim() {
    let same = Color::Indexed(240);
    let lines = cursor_screen_with(Theme {
        muted: same,
        dim: same,
        ..Theme::default()
    });
    assert_eq!(fgs_of(lines.get(4), "└"), vec![Some(same)]);
    assert_eq!(
        fgs_of(lines.get(4), "fix the failing"),
        vec![Some(Color::Reset)]
    );
}

// issue-131/AC-3
#[test]
fn issue_131_cursor_row_keeps_other_roles_that_share_the_muted_color() {
    let muted = Theme::DEFAULT.muted;
    let lines = cursor_screen_with(Theme {
        done: muted,
        ..Theme::default()
    });
    assert_eq!(fgs_of(lines.get(3), "2s"), vec![Some(muted)]);
}

// issue-131/AC-3
#[test]
fn issue_131_rows_other_than_the_cursor_keep_their_colors() {
    let lines = cursor_screen(false);
    assert_eq!(
        fgs_of(lines.get(3), "feat/rows"),
        vec![Some(Theme::DEFAULT.muted)]
    );
    assert_eq!(fgs_of(lines.get(4), "└"), vec![Some(Theme::DEFAULT.dim)]);
    assert_eq!(
        fgs_of(lines.get(4), "fix the failing"),
        vec![Some(Theme::DEFAULT.muted)]
    );
}
