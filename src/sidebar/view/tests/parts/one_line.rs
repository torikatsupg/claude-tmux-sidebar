//! With both places of the second line set to `none`, each session takes one line.

use super::*;
use crate::sidebar::update::{Action, Msg, update};

const ONE_LINE: [(&str, &str); 2] = [("@cts_line2_left", "none"), ("@cts_line2_right", "none")];

fn done(id: &str, dir: &str) -> Claude {
    Claude {
        record: Record {
            session_id: id.to_owned(),
            cwd: format!("/src/{dir}"),
            ..record(Status::Done, "")
        },
        pane: None,
        latest: None,
    }
}

/// Sessions `a` (api), `b` (web) and `c` (cli) under one heading, loaded into a sidebar `height` lines tall.
fn sidebar(options: &[(&str, &str)], height: u16) -> Model {
    let groups = [Group {
        name: GroupName::Session("work".to_owned()),
        claudes: vec![done("a", "api"), done("b", "web"), done("c", "cli")],
    }];
    let snapshot = Snapshot {
        rows: rows::rows(&groups),
        ..Snapshot::default()
    };
    let model = Model {
        now: 102,
        height,
        help: true,
        ..configured(Model::default(), options)
    };
    update(model, Msg::Loaded(snapshot)).0
}

fn act(model: Model, action: Action) -> Model {
    update(model, Msg::Action(action)).0
}

/// The text of each list line, and whether the cursor is on it.
fn list(model: &Model) -> Vec<(String, bool)> {
    let end = usize::from(model.list_end(model.height));
    lines(model, &EN, WIDTH, model.height)
        .iter()
        .take(end)
        .skip(usize::from(rows::FIRST_ROW))
        .map(|line| {
            let cursor = line.spans.iter().all(|s| s.style.bg == Some(CURSOR));
            (text(line), cursor && line.width() > 0)
        })
        .collect()
}

fn shown(list: &[(String, bool)]) -> Vec<&str> {
    list.iter()
        .map(|(line, _)| line.split_whitespace().nth(1).unwrap_or(line.as_str()))
        .collect()
}

fn cursor(list: &[(String, bool)]) -> Option<usize> {
    list.iter().position(|&(_, on)| on)
}

/// The id of the selected Claude session.
fn selected(model: &Model) -> Option<&str> {
    match &model.selection.selected {
        Some(RowKey::Claude(id)) => Some(id.as_str()),
        _ => None,
    }
}

#[test]
fn issue_133_each_session_takes_one_line_when_both_second_line_places_are_none() {
    let list = list(&sidebar(&ONE_LINE, 8));
    assert_eq!(shown(&list), ["work", "api", "web", "cli", ""]);
    assert_eq!(
        list.get(1).map(|(line, _)| line.as_str()),
        Some("✓ api                          2s ")
    );
}

#[test]
fn issue_133_a_second_line_with_one_place_left_still_takes_its_line() {
    for options in [
        [("@cts_line2_left", "none"), ("@cts_line2_right", "context")],
        [("@cts_line2_left", "corner"), ("@cts_line2_right", "none")],
        [("@cts_line2_left", "none"), ("@cts_line2_right", "bogus")],
    ] {
        let list = list(&sidebar(&options, 9));
        assert_eq!(shown(&list).first(), Some(&"work"), "{options:?}");
        assert_eq!(shown(&list).get(3), Some(&"web"), "{options:?}");
    }
}

#[test]
fn issue_133_the_cursor_moves_one_line_per_session() {
    let model = sidebar(&ONE_LINE, 8);
    assert_eq!(cursor(&list(&model)), Some(1));
    let down = act(model, Action::Move(1));
    assert_eq!(selected(&down), Some("b"));
    assert_eq!(cursor(&list(&down)), Some(2));
    let wrapped = act(down, Action::Move(-2));
    assert_eq!(cursor(&list(&wrapped)), Some(3));
    assert_eq!(selected(&wrapped), Some("c"));
}

#[test]
fn issue_133_the_list_scrolls_by_one_line_sessions() {
    let last = act(sidebar(&ONE_LINE, 5), Action::Last);
    let at_last = list(&last);
    assert_eq!(shown(&at_last), ["web", "cli"]);
    assert_eq!(cursor(&at_last), Some(1));
    let first = act(last, Action::First);
    assert_eq!(shown(&list(&first)), ["work", "api"]);
}

#[test]
fn issue_133_a_click_selects_the_session_drawn_on_that_line() {
    let model = sidebar(&ONE_LINE, 8);
    let clicked = update(
        model,
        Msg::Clicked {
            y: rows::FIRST_ROW + 2,
        },
    )
    .0;
    assert_eq!(selected(&clicked), Some("b"));
    let scrolled = act(sidebar(&ONE_LINE, 5), Action::Last);
    let clicked = update(scrolled, Msg::Clicked { y: rows::FIRST_ROW }).0;
    assert_eq!(selected(&clicked), Some("b"));
}
