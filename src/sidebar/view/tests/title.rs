use super::*;
use crate::sidebar::parts::Parts;

fn titled(title: &str, state: Status, pane_present: bool) -> Claude {
    Claude {
        record: Record {
            prompt: "ok go ahead".to_owned(),
            agent: if state == Status::Waiting {
                "reviewer".to_owned()
            } else {
                String::new()
            },
            ..record(state, if state == Status::Waiting { "Bash" } else { "" })
        },
        pane: pane_present.then(|| Pane {
            title: title.to_owned(),
            ..pane(1, 2)
        }),
        latest: None,
    }
}

fn second_line(claude: Claude) -> String {
    screen(&model_of(claude, false), &EN)
        .get(4)
        .map(|line| line.trim_end().to_owned())
        .unwrap_or_default()
}

#[test]
fn the_pane_title_replaces_the_prompt_without_its_state_mark() {
    assert_eq!(
        second_line(titled("✳ Fix the login test", Status::Done, true)),
        "└ Fix the login test"
    );
    assert_eq!(
        second_line(titled("⠋  Fix the login test", Status::Running, true)),
        "└ Fix the login test"
    );
}

#[test]
fn a_title_without_a_mark_is_shown_whole() {
    assert_eq!(
        second_line(titled("承認フローを直す", Status::Done, true)),
        "└ 承認フローを直す"
    );
}

#[test]
fn only_a_leading_word_without_letters_or_digits_is_dropped() {
    for (title, shown) in [
        ("✳ 未対応のIssue対応", "未対応のIssue対応"),
        ("[WIP] fix", "[WIP] fix"),
        ("#123 fix", "#123 fix"),
        ("「承認」を直す", "「承認」を直す"),
        ("✳ ✳ fix", "✳ fix"),
    ] {
        assert_eq!(
            second_line(titled(title, Status::Done, true)),
            format!("└ {shown}"),
            "{title:?}"
        );
    }
}

#[test]
fn the_placeholder_title_falls_back_to_the_prompt() {
    for title in ["✳ Claude Code", "Claude Code", "⠋ Claude Code"] {
        assert_eq!(
            second_line(titled(title, Status::Done, true)),
            "└ ok go ahead",
            "{title:?}"
        );
    }
}

#[test]
fn a_waiting_session_shows_what_it_waits_for() {
    assert_eq!(
        second_line(titled("✳ Fix the login test", Status::Waiting, true)),
        "└ Bash"
    );
}

#[test]
fn an_empty_or_mark_only_title_falls_back_to_the_prompt() {
    for title in ["", "✳", "⠋ ", " ✳  "] {
        assert_eq!(
            second_line(titled(title, Status::Done, true)),
            "└ ok go ahead",
            "{title:?}"
        );
    }
}

#[test]
fn the_title_part_shows_only_the_pane_title_without_its_mark() {
    let second_line = |claude| {
        let parts = Parts::from_options(|name| {
            (name == "@cts_line2_left").then(|| "corner title".to_owned())
        });
        let model = Model {
            parts,
            ..model_of(claude, false)
        };
        screen(&model, &EN)
            .get(4)
            .map(|line| line.trim_end().to_owned())
            .unwrap_or_default()
    };
    let titled_with = |title, state| second_line(titled(title, state, true));
    assert_eq!(
        titled_with("✳ Fix the login test", Status::Waiting),
        "└ Fix the login test"
    );
    assert_eq!(titled_with("✳ Claude Code", Status::Done), "└");
    assert_eq!(second_line(titled("", Status::Done, false)), "└");
}

#[test]
fn a_row_without_a_pane_shows_the_prompt() {
    assert_eq!(
        second_line(titled("", Status::Done, false)),
        "└ ok go ahead"
    );
}
