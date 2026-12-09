//! The pane options the hook sets on its Claude pane, as the arguments it passes to tmux.

mod common;

use std::io;

use common::{hook_in_pane, tmux_log};

const START: &str = r#"{"hook_event_name":"SessionStart","session_id":"ci","source":"startup"}"#;
const WAIT: &str =
    r#"{"hook_event_name":"PermissionRequest","session_id":"ci","tool_name":"Bash"}"#;
const END: &str = r#"{"hook_event_name":"SessionEnd","session_id":"ci"}"#;

// issue-141/AC-1, issue-141/AC-3
#[test]
fn issue_141_a_waiting_session_sets_its_status_tool_and_id() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    hook_in_pane(tmp.path(), WAIT)?;
    assert_eq!(
        tmux_log(tmp.path()),
        [
            "-S /tmp/fake-tmux set -p -t %1 @cts_status waiting ; set -p -t %1 @cts_tool Bash ; set -p -t %1 @cts_session_id ci"
        ]
    );
    Ok(())
}

// A stale `TMUX` after a server restart must not send the call to another server: it names the socket.
#[test]
fn every_call_names_the_socket_it_runs_under() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    hook_in_pane(tmp.path(), WAIT)?;
    hook_in_pane(tmp.path(), END)?;
    let log = tmux_log(tmp.path());
    assert_eq!(log.len(), 2, "{log:?}");
    assert!(
        log.iter().all(|l| l.starts_with("-S /tmp/fake-tmux ")),
        "{log:?}"
    );
    Ok(())
}

#[test]
fn a_hook_that_changes_nothing_does_not_call_tmux() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    hook_in_pane(tmp.path(), START)?;
    hook_in_pane(
        tmp.path(),
        r#"{"hook_event_name":"Notification","session_id":"ci","notification_type":"idle_prompt"}"#,
    )?;
    hook_in_pane(tmp.path(), START)?;
    assert_eq!(
        tmux_log(tmp.path()),
        ["-S /tmp/fake-tmux set -p -t %1 @cts_status idle ; set -pu -t %1 @cts_tool ; set -p -t %1 @cts_session_id ci";
            2]
    );
    Ok(())
}

// issue-141/AC-4
#[test]
fn issue_141_session_end_unsets_the_options_it_still_owns() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    hook_in_pane(tmp.path(), WAIT)?;
    hook_in_pane(tmp.path(), END)?;
    let log = tmux_log(tmp.path());
    assert_eq!(
        log.last().map(String::as_str),
        Some(
            "-S /tmp/fake-tmux if-shell -F -t %1 #{==:#{@cts_session_id},ci} set -pu -t %1 @cts_status ; set -pu -t %1 @cts_tool ; set -pu -t %1 @cts_session_id"
        ),
        "{log:?}"
    );
    Ok(())
}

#[test]
fn a_tool_name_cannot_add_a_tmux_command() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    hook_in_pane(
        tmp.path(),
        r#"{"hook_event_name":"PreToolUse","session_id":"ci","tool_name":"x; set -g @pwned yes;"}"#,
    )?;
    assert_eq!(
        tmux_log(tmp.path()),
        [
            "-S /tmp/fake-tmux set -p -t %1 @cts_status running ; set -p -t %1 @cts_tool xset-gpwnedyes ; set -p -t %1 @cts_session_id ci"
        ]
    );
    Ok(())
}
