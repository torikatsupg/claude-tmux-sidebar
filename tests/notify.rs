//! `@cts_notify` from the hook's side: with it off, the hook only writes the pane options.

mod common;

use std::fs;
use std::io;

use common::{hook_in_pane, tmux_log};

const WAIT: &str =
    r#"{"hook_event_name":"PermissionRequest","session_id":"ci","tool_name":"Bash"}"#;

#[test]
fn off_or_unset_calls_tmux_only_for_the_pane_options() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    hook_in_pane(tmp.path(), WAIT)?;
    hook_in_pane(
        tmp.path(),
        r#"{"hook_event_name":"Stop","session_id":"ci"}"#,
    )?;
    fs::write(tmp.path().join("state").join("notify"), "off\n")?;
    hook_in_pane(tmp.path(), WAIT)?;
    let log = tmux_log(tmp.path());
    assert_eq!(log.len(), 3, "{log:?}");
    assert!(
        log.iter()
            .all(|l| l.starts_with("-S /tmp/fake-tmux set -p")),
        "{log:?}"
    );
    Ok(())
}

#[test]
fn on_asks_tmux_where_the_pane_is() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    fs::create_dir_all(tmp.path().join("state"))?;
    fs::write(tmp.path().join("state").join("notify"), "tmux\n")?;
    hook_in_pane(tmp.path(), WAIT)?;
    let log = tmux_log(tmp.path());
    assert!(
        log.iter().any(|l| l.starts_with("display -p -t %1")),
        "{log:?}"
    );
    Ok(())
}
