//! A done or idle session's panel shows Claude Code's recap when it is newer than the last reply.

use super::*;

fn recapped(reply: &str, recap: &str) -> Said {
    Said {
        recap: recap.to_owned(),
        ..replied(reply)
    }
}

#[test]
fn a_finished_or_idle_session_shows_its_recap_in_place_of_the_reply() {
    for state in [Status::Done, Status::Idle] {
        let said = recapped(
            "Merged.",
            "Added retry to the client. Next: pick a release.",
        );
        let model = claude_model(state, said, 30);
        assert_eq!(
            panel(&model, 3),
            [
                "Added retry to the client. Next:",
                "pick a release.",
                "⠋ agents 2",
            ],
            "{state:?}"
        );
    }
}

#[test]
fn without_a_recap_a_finished_session_still_shows_its_reply() {
    let model = claude_model(Status::Done, recapped("Merged.", ""), 30);
    assert_eq!(panel(&model, 1), ["Merged."]);
}

#[test]
fn a_recap_changes_neither_the_waiting_nor_the_running_panel() {
    for state in [Status::Waiting, Status::Running] {
        let plain = claude_model(state, asking("cargo test"), 30);
        let said = Said {
            recap: "Added retry.".to_owned(),
            ..asking("cargo test")
        };
        let with_recap = claude_model(state, said, 30);
        assert_eq!(panel(&with_recap, 8), panel(&plain, 8), "{state:?}");
    }
}
