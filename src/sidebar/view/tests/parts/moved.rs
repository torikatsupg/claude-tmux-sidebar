//! Built-in parts moved to another place keep what they show for each state.

use super::*;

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

// issue-130/AC-13
#[test]
fn issue_130_moved_parts_keep_their_spinner_and_colors() {
    let mut claude = busy_claude(1, Some(180_000));
    claude.record.state = Status::Running;
    let model = Model {
        frame: 1,
        ..configured(
            model_of(claude, false),
            &[
                ("@cts_line1_left", "name context"),
                ("@cts_line2_left", "icon detail"),
            ],
        )
    };
    let lines = lines(&model, &EN, WIDTH, model.height);
    let fg = |row: usize, text: &str| fgs_of(lines.get(row), text);
    assert_eq!(fg(3, "90%"), vec![Some(Theme::DEFAULT.critical)]);
    assert_eq!(fg(4, "⠙"), vec![Some(Theme::DEFAULT.running)]);
}

// issue-130/AC-13
#[test]
fn issue_130_a_moved_detail_still_shows_what_a_waiting_session_asks() {
    let mut claude = waiting(&[]);
    claude.record.agent = "reviewer".to_owned();
    let model = configured(
        model_of(claude, false),
        &[
            ("@cts_line1_left", "icon detail"),
            ("@cts_line1_right", "age"),
        ],
    );
    let lines = lines(&model, &EN, WIDTH, model.height);
    assert_eq!(
        lines.get(3).map(text).as_deref(),
        Some("◆ Edit                         2s ")
    );
    assert_eq!(
        fgs_of(lines.get(3), "Edit"),
        vec![Some(Theme::DEFAULT.waiting)]
    );
}
