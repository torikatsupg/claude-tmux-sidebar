//! `@cts_cmd_<name>` parts: the words that name one, and the output they show.

use super::*;
use crate::sidebar::parts::{Builtin, Part};

const TAG: &str = "@cts_cmd_tag";

/// A waiting session whose line 1 right place starts with the tag command, which printed `output`.
fn tagged(output: Option<&str>) -> Model {
    let model = configured(
        model(Status::Waiting, "Edit", false),
        &[("@cts_line1_right", "@cts_cmd_tag tool age")],
    );
    let outputs = output
        .map(|o| (("a".to_owned(), TAG.to_owned()), o.to_owned()))
        .into_iter()
        .collect();
    Model {
        snapshot: Snapshot {
            outputs,
            ..model.snapshot.clone()
        },
        ..model
    }
}

// issue-142/AC-1
#[test]
fn issue_142_a_session_shows_the_badge_its_command_printed() {
    let model = tagged(Some("#[fg=black bg=cyan] api "));
    assert_eq!(rows(&model).0, "◆ api                api  Edit 2s ");
    let line = lines(&model, &EN, WIDTH, model.height)
        .get(3)
        .cloned()
        .unwrap_or_default();
    let badge = line.spans.iter().find(|s| s.content == " api ");
    assert_eq!(
        badge.map(|s| (s.style.fg, s.style.bg)),
        Some((Some(Color::Black), Some(Color::Cyan)))
    );
}

// issue-142/AC-1, issue-142/AC-3
#[test]
fn issue_142_a_session_without_output_shows_no_part_and_no_space() {
    let row = "◆ api                     Edit 2s ";
    assert_eq!(rows(&tagged(None)).0, row);
    assert_eq!(rows(&tagged(Some(""))).0, row);
}

#[test]
fn a_cts_cmd_word_names_a_command_not_a_format() {
    let parts = Parts::from_options(|name| {
        (name == "@cts_line1_right").then(|| "@cts_cmd_tag @my_badge tool @cts_cmd_tag".to_owned())
    });
    assert_eq!(
        parts.line1_right,
        [
            Part::Command(TAG.to_owned()),
            Part::Custom("@my_badge".to_owned()),
            Part::Builtin(Builtin::Tool),
            Part::Command(TAG.to_owned()),
        ]
    );
    assert_eq!(parts.command_names(), [TAG]);
    assert_eq!(parts.custom_names(), ["@my_badge"]);
}

#[test]
fn an_interval_or_the_shell_is_not_a_command_part() {
    for bad in [
        "@cts_cmd_tag_interval tool",
        "@cts_cmd_shell tool",
        "@cts_cmd_ tool",
        "@cts_cmd_a.b tool",
    ] {
        let model = configured(
            model(Status::Waiting, "Edit", false),
            &[("@cts_line1_right", bad)],
        );
        assert_eq!(
            model.parts.line1_right,
            Parts::default().line1_right,
            "{bad}"
        );
        assert!(model.parts.command_names().is_empty(), "{bad}");
    }
}
