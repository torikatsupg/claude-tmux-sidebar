//! The status panel of a Claude row, by status.

use super::*;
use crate::session::Task;
use crate::session::transcript::{Ask, Said};

fn task(kind: &str, agent: &str, text: &str, since: u64) -> Task {
    Task {
        id: format!("{kind}{since}"),
        kind: kind.to_owned(),
        agent: agent.to_owned(),
        text: text.to_owned(),
        since,
        foreground: false,
    }
}

/// A Claude session in `/src/api` at time 1000, with two subagents and a background shell an older hook
/// recorded.
fn claude(state: Status, said: Said) -> Claude {
    Claude {
        record: Record {
            tasks: vec![
                task("subagent", "Explore", "docsを調査", 940),
                task("subagent", "review", "PR #118", 760),
                task("shell", "", "cargo build", 970),
            ],
            since: Some(880),
            ..record(state, "Bash")
        },
        pane: Some(pane(1, 2)),
        latest: Some(Latest {
            said,
            usage: Some(Usage {
                tokens: 84_000,
                model: "claude-opus-4-6".to_owned(),
            }),
            ..Latest::default()
        }),
    }
}

fn claude_model(state: Status, said: Said, height: u16) -> Model {
    let model = model_of(claude(state, said), true);
    Model {
        snapshot: Snapshot {
            focused: true,
            ..model.snapshot.clone()
        },
        preview: Preview {
            mode: Mode::Pane,
            ..Preview::default()
        },
        git: Some(Git {
            changes: Some(Changes {
                files: 3,
                added: 128,
                removed: 14,
            }),
            ..git("/src/api")
        }),
        now: 1000,
        height,
        ..model
    }
}

/// `model` with its Claude row's record changed by `change`.
fn with_record(model: Model, change: impl Fn(Record) -> Record) -> Model {
    let rows = model
        .snapshot
        .rows
        .iter()
        .map(|row| match row {
            Row::Session(c) => Row::Session(Claude {
                record: change(c.record.clone()),
                ..c.clone()
            }),
            Row::Detail(c) => Row::Detail(Claude {
                record: change(c.record.clone()),
                ..c.clone()
            }),
            other => other.clone(),
        })
        .collect();
    Model {
        snapshot: Snapshot {
            rows,
            ..model.snapshot.clone()
        },
        ..model
    }
}

fn call(tool: &str, detail: &str) -> Ask {
    Ask {
        tool: tool.to_owned(),
        detail: detail.to_owned(),
    }
}

fn asking(command: &str) -> Said {
    Said {
        pending: vec![call("Bash", command)],
        ..replied("All done.")
    }
}

fn replied(text: &str) -> Said {
    Said {
        reply: text.to_owned(),
        ..Said::default()
    }
}

fn panel(model: &Model, lines: usize) -> Vec<String> {
    screen(model, &EN)
        .into_iter()
        .skip(usize::from(model.list_end(model.height)) + 1)
        .take(lines)
        .collect()
}

#[test]
fn a_waiting_session_shows_what_it_asks_for_then_its_tasks_and_changes() {
    let model = claude_model(Status::Waiting, asking("cargo test --all"), 30);
    assert_eq!(
        panel(&model, 8),
        [
            "◆ Bash: cargo test --all",
            "⠋ agents 2",
            "  Explore  docsを調査          1m ",
            "  review   PR #118             4m ",
            "± +128 -14 (3 files)",
            "",
            "",
            "",
        ]
    );
}

#[test]
fn a_long_ask_wraps_and_goes_before_everything_else() {
    let command = "cargo test --workspace --all-features -- --nocapture sidebar::preview";
    let model = claude_model(Status::Waiting, asking(command), 18);
    assert_eq!(
        panel(&model, 4),
        [
            "◆ Bash: cargo test --workspace",
            "  --all-features -- --nocapture",
            "  sidebar::preview",
            "⠋ agents 2",
        ]
    );
}

#[test]
fn a_running_session_shows_its_tool_and_tasks_without_changes() {
    let model = claude_model(Status::Running, asking("cargo build"), 30);
    let lines = panel(&model, 8);
    assert_eq!(
        lines.first().map(String::as_str),
        Some("⠋ Bash: cargo build")
    );
    assert_eq!(
        lines.get(3).map(String::as_str),
        Some("  review   PR #118             4m ")
    );
    assert!(
        lines
            .iter()
            .all(|l| !l.contains("bg") && !l.contains("cargo build "))
    );
    assert!(lines.iter().all(|l| !l.contains('±')));
    let bare = claude_model(Status::Running, Said::default(), 30);
    assert_eq!(panel(&bare, 1), ["⠋ Bash"]);
}

#[test]
fn a_finished_session_shows_the_end_of_its_reply_then_tasks_and_changes() {
    let reply = "## Summary\n\nI added retry with backoff to the HTTP client.\n```go\nfor {}\n```\n全部のテストが通りました。";
    let model = claude_model(Status::Done, replied(reply), 30);
    assert_eq!(
        panel(&model, 8),
        [
            "Summary",
            "",
            "I added retry with backoff to the",
            "HTTP client.",
            "for {}",
            "全部のテストが通りました。",
            "⠋ agents 2",
            "± +128 -14 (3 files)",
        ]
    );
}

mod recap;
mod rows;
mod short;
