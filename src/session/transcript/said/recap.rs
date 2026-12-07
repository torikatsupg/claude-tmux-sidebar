//! The recap Claude Code writes after the last reply.

use super::tests::{assistant, prompt, text};
use super::*;

fn away(content: &str) -> String {
    format!(r#"{{"type":"system","subtype":"away_summary","content":"{content}"}}"#)
}

#[test]
fn a_recap_after_the_last_reply_is_kept_without_its_config_hint() {
    let lines = [
        assistant(&text("Merged."), false),
        away("Fixed the parser and merged it. Next: pick a release. (turn off recaps in /config)"),
    ];
    let said = said(&lines.join("\n"));
    assert_eq!(
        said.recap,
        "Fixed the parser and merged it. Next: pick a release."
    );
    assert_eq!(said.reply, "Merged.");
}

#[test]
fn any_trailing_recaps_in_config_hint_is_dropped() {
    let recap_of =
        |content: &str| said(&[assistant(&text("Hi."), false), away(content)].join("\n")).recap;
    assert_eq!(
        recap_of("Fixed it. (disable recaps in /config)"),
        "Fixed it."
    );
    assert_eq!(
        recap_of("Fixed it (see notes). (some other recaps in /config)"),
        "Fixed it (see notes)."
    );
    assert_eq!(recap_of("Kept (as is)."), "Kept (as is).");
    assert_eq!(recap_of("No hint."), "No hint.");
}

#[test]
fn a_recap_older_than_the_last_reply_is_dropped() {
    let lines = [
        assistant(&text("First."), false),
        away("Old recap."),
        prompt("go on"),
        assistant(&text("Second."), false),
    ];
    assert_eq!(said(&lines.join("\n")).recap, "");
}

#[test]
fn no_recap_or_an_unreadable_one_leaves_it_empty() {
    let reply = assistant(&text("Hi."), false);
    assert_eq!(said(&reply).recap, "");
    let odd = r#"{"type":"system","subtype":"away_summary","content":42}"#;
    assert_eq!(said(&format!("{reply}\n{odd}")).recap, "");
    assert_eq!(said(&format!("{reply}\n{}", away(""))).recap, "");
}

#[test]
fn the_latest_of_several_recaps_wins() {
    let lines = [assistant(&text("Hi."), false), away("One."), away("Two.")];
    assert_eq!(said(&lines.join("\n")).recap, "Two.");
}
