use super::*;
use crate::session::Status;
use crate::tmux::pane::fixture::pane;

fn record(id: &str, state: Status, detail: &str) -> Record {
    Record {
        session_id: id.to_owned(),
        state,
        detail: detail.to_owned(),
        pane: "%1".to_owned(),
        ..Record::default()
    }
}

fn published(id: &str, status: &str, tool: &str) -> Published {
    Published {
        session_id: id.to_owned(),
        status: status.to_owned(),
        tool: tool.to_owned(),
    }
}

fn claude_in(id: u32, record: Record) -> Claude {
    Claude {
        record,
        pane: Some(pane(id, 0)),
        latest: None,
    }
}

fn holding(id: u32, values: Published) -> Pane {
    Pane {
        published: values,
        ..pane(id, 0)
    }
}

fn args(words: &str) -> Vec<String> {
    words.split(' ').map(str::to_owned).collect()
}

// issue-141/AC-1, issue-141/AC-3
#[test]
fn issue_141_a_waiting_session_publishes_its_status_tool_and_id() {
    let values = of(&record("ci", Status::Waiting, "Bash"));
    assert_eq!(values, Some(published("ci", "waiting", "Bash")));
    assert_eq!(
        values.map(|v| set(PaneId::default(), &v)),
        Some(args(
            "set -p -t %0 @cts_status waiting ; set -p -t %0 @cts_tool Bash ; set -p -t %0 @cts_session_id ci"
        ))
    );
}

#[test]
fn the_tool_is_unset_unless_running_or_waiting() {
    let values = of(&record("ci", Status::Done, "Bash"));
    assert_eq!(values, Some(published("ci", "done", "")));
    assert_eq!(
        values.map(|v| set(PaneId::default(), &v)),
        Some(args(
            "set -p -t %0 @cts_status done ; set -pu -t %0 @cts_tool ; set -p -t %0 @cts_session_id ci"
        ))
    );
    let running = of(&record(
        "ci",
        Status::Running,
        "mcp__github__create_pull_request",
    ));
    assert_eq!(
        running.map(|v| v.tool),
        Some("mcp__github__create_pull_request".to_owned())
    );
}

// A value ending in `;` would end the tmux command there and run the next arguments as another command.
#[test]
fn no_value_can_split_the_tmux_command() {
    assert_eq!(tool_name("x; set -g @pwned yes"), "xset-gpwnedyes");
    assert_eq!(tool_name("Bash;"), "Bash");
    assert_eq!(tool_name(&"a".repeat(100)).len(), 64);
    let values = of(&record("ci", Status::Running, "x;"));
    let words = values
        .map(|v| set(PaneId::default(), &v))
        .unwrap_or_default();
    assert!(!words.is_empty());
    assert!(
        words.iter().all(|w| w == ";" || !w.contains(';')),
        "{words:?}"
    );
    assert_eq!(of(&record("ci;", Status::Running, "Bash")), None);
    assert_eq!(unset_owned(PaneId::default(), "ci;"), None);
}

// issue-141/AC-4
#[test]
fn issue_141_session_end_unsets_only_its_own_values() {
    assert_eq!(
        unset_owned(PaneId::default(), "ci"),
        Some(
            [
                "if-shell",
                "-F",
                "-t",
                "%0",
                "#{==:#{@cts_session_id},ci}",
                "set -pu -t %0 @cts_status ; set -pu -t %0 @cts_tool ; set -pu -t %0 @cts_session_id",
            ]
            .map(str::to_owned)
            .to_vec()
        )
    );
}

#[test]
fn a_hook_writes_only_when_the_values_or_the_pane_change() {
    let waiting = record("ci", Status::Waiting, "Bash");
    let edit = record("ci", Status::Waiting, "Edit");
    let moved = Record {
        pane: "%2".to_owned(),
        ..waiting.clone()
    };
    assert!(changed(None, &waiting, false));
    assert!(!changed(Some(&waiting), &waiting, false));
    assert!(changed(Some(&waiting), &waiting, true));
    assert!(changed(Some(&waiting), &edit, false));
    assert!(changed(Some(&waiting), &moved, false));
    let done = record("ci", Status::Done, "Bash");
    let done_later = record("ci", Status::Done, "Edit");
    assert!(changed(Some(&waiting), &done, false));
    assert!(!changed(Some(&done), &done_later, false));
}

#[test]
fn reconcile_writes_only_what_differs() {
    let claude = claude_in(1, record("ci", Status::Waiting, "Bash"));
    let right = holding(1, published("ci", "waiting", "Bash"));
    assert!(reconcile(std::slice::from_ref(&claude), &[right]).is_empty());
    let stale = holding(1, published("ci", "running", "Edit"));
    assert_eq!(
        reconcile(&[claude], &[stale]),
        args(
            "set -p -t %1 @cts_status waiting ; set -p -t %1 @cts_tool Bash ; set -p -t %1 @cts_session_id ci"
        )
    );
}

// issue-141/AC-4
#[test]
fn issue_141_reconcile_clears_a_pane_whose_claude_is_gone() {
    let gone = holding(2, published("old", "running", "Bash"));
    let plain = pane(3, 0);
    assert_eq!(
        reconcile(&[], &[gone, plain]),
        unset_owned(pane(2, 0).id, "old").unwrap_or_default()
    );
}

// A session that started in the pane after the sidebar read it must keep the values it just wrote.
#[test]
fn reconcile_unsets_only_while_the_pane_still_names_the_session_it_read() {
    let gone = holding(2, published("old", "running", "Bash"));
    let words = reconcile(&[], &[gone]);
    assert_eq!(words.first().map(String::as_str), Some("if-shell"));
    assert!(words.contains(&"#{==:#{@cts_session_id},old}".to_owned()));
}

#[test]
fn only_the_first_reconciling_sidebar_writes() {
    let sidebar = |id, reconciler| Pane {
        sidebar: true,
        reconciler,
        ..pane(id, 0)
    };
    // The lowest sidebar (%2) is from an older version, which never reconciles.
    let panes = [
        pane(1, 0),
        sidebar(4, true),
        sidebar(2, false),
        sidebar(6, true),
    ];
    let me = |id| Some(pane(id, 0).id);
    assert!(writer(&panes, me(4), false));
    assert!(!writer(&panes, me(6), false));
    assert!(!writer(&panes, me(2), false));
    assert!(!writer(&panes, me(4), true));
    assert!(!writer(&[pane(1, 0)], None, false));
    assert!(!writer(&[sidebar(2, false)], me(2), false));
}
