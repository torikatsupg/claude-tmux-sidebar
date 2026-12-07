//! `#[...]` styles and hidden characters in the value of an `@` part.

use super::*;
use ratatui::style::Style;

/// The first line of a done session whose `@tag` part, before the name, has `value`.
fn tagged(value: &str, selected: bool) -> Model {
    configured(
        model_of(valued(busy_claude(1, None), &[value]), selected),
        &[("@cts_line1_left", "icon @tag name")],
    )
}

fn first_line(model: &Model) -> Line<'static> {
    lines(model, &EN, WIDTH, model.height)
        .get(3)
        .cloned()
        .unwrap_or_default()
}

/// The style of the span that reads exactly `content`.
fn style_of(line: &Line<'_>, content: &str) -> Option<Style> {
    let span = line.spans.iter().find(|s| s.content == content);
    span.map(|s| s.style)
}

fn bold(style: Option<Style>) -> bool {
    style.is_some_and(|s| s.add_modifier.contains(Modifier::BOLD))
}

// issue-130/AC-7
#[test]
fn issue_130_styles_in_a_value_color_its_spans_until_the_part_ends() {
    for value in [
        "#[fg=black,bg=cyan,bold] api #[nobold]x",
        "#[fg=black bg=cyan bold] api #[nobold]x",
    ] {
        let line = first_line(&tagged(value, false));
        let badge = style_of(&line, " api ");
        assert_eq!(badge.and_then(|s| s.fg), Some(Color::Black), "{value}");
        assert_eq!(badge.and_then(|s| s.bg), Some(Color::Cyan), "{value}");
        assert!(bold(badge), "{value}");
        let after = style_of(&line, "x");
        assert!(after.is_some_and(|s| s.bg == Some(Color::Cyan)) && !bold(after));
        let name = style_of(&line, "api");
        assert_eq!(name.map(|s| (s.fg, s.bg)), Some((None, None)), "{value}");
    }
}

// issue-130/AC-7
#[test]
fn issue_130_none_default_unknown_words_and_literal_hashes() {
    let value =
        "#[bold,italics]a#[none]b#[fg=red,bg=blue]c#[default]d#[fg=nocolour,blink2,fg=green]e";
    let line = first_line(&tagged(value, false));
    let a = style_of(&line, "a");
    assert!(a.is_some_and(|s| s.add_modifier.contains(Modifier::BOLD | Modifier::ITALIC)));
    let b = style_of(&line, "b");
    assert!(b.is_some_and(|s| s.add_modifier.is_empty()), "{b:?}");
    let c = style_of(&line, "c");
    assert_eq!(
        c.map(|s| (s.fg, s.bg)),
        Some((Some(Color::Red), Some(Color::Blue)))
    );
    assert_eq!(style_of(&line, "d"), Some(Style::default()));
    assert_eq!(style_of(&line, "e").and_then(|s| s.fg), Some(Color::Green));
    let literal = text(&first_line(&tagged("##[x] #[fg=red", false)));
    assert!(literal.starts_with("✓ #[x] #[fg=red api "), "{literal}");
}

// issue-130/AC-8
#[test]
fn issue_130_hidden_characters_go_and_spaces_stay() {
    let row = text(&first_line(&tagged("a\u{7}b\u{200b}\u{202e}c  d", false)));
    assert!(row.starts_with("✓ abc  d api "), "{row}");
}

// issue-130/AC-12
#[test]
fn issue_130_a_part_background_wins_over_the_cursor_and_the_window() {
    let selected = first_line(&tagged("#[bg=cyan]tag", true));
    let mut here = tagged("#[bg=cyan]tag", false);
    here.snapshot.window = here.snapshot.rows.iter().find_map(|r| match r {
        Row::Session(c) => c.pane.as_ref().map(|p| p.window_id),
        _ => None,
    });
    let here = first_line(&here);
    for (line, row) in [(selected, CURSOR), (here, Theme::DEFAULT.active)] {
        assert_eq!(style_of(&line, "tag").and_then(|s| s.bg), Some(Color::Cyan));
        let others = line.spans.iter().filter(|s| s.content != "tag");
        assert!(
            others.into_iter().all(|s| s.style.bg == Some(row)),
            "{line:?}"
        );
    }
}
