use std::fs;
use std::io;
use std::path::Path;
use std::time::Instant;

use rustix::process::Pid;
use tempfile::tempdir;

use super::exec::Untracked;
use super::*;
use crate::process;

mod claims;
mod kill;
mod output;
mod shell;

/// The command of the issue's example, as `set -g @cts_cmd_tag '…'` gives it.
const TAG: &str = r##"awk -F"\t" -v id="$CTS_SESSION_ID" "\$1==id{t=\$2} END{if(t!=\"\")print \"#[fg=black bg=cyan] \" t \" \"}" ~/.tags.tsv"##;

fn job(session_id: &str, line: &str, env: &[(&str, &str)]) -> Job {
    Job {
        session_id: session_id.to_owned(),
        name: "@cts_cmd_x".to_owned(),
        line: line.to_owned(),
        interval: Duration::from_secs(5),
        status: "running".to_owned(),
        env: [("CTS_SESSION_ID", session_id)]
            .iter()
            .chain(env)
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
    }
}

fn exec(shell: &[&str], home: &Path, timeout: Duration) -> Exec {
    Exec {
        launcher: Vec::new(),
        shell: shell.iter().map(|&w| w.to_owned()).collect(),
        home: home.to_string_lossy().into_owned(),
        timeout,
    }
}

fn sh(home: &Path) -> Exec {
    exec(&["/bin/sh", "-c"], home, TIMEOUT)
}

/// `claude-tmux-sidebar detach`, from the binary next to this test's (`target/<profile>/deps/..`), which
/// `cargo test` builds for the tests in `tests/`.
fn detach() -> io::Result<Vec<String>> {
    let exe = std::env::current_exe()?;
    let bin = exe
        .parent()
        .and_then(Path::parent)
        .map(|dir| dir.join("claude-tmux-sidebar"))
        .filter(|bin| bin.exists())
        .ok_or_else(|| io::Error::other("build claude-tmux-sidebar first"))?;
    Ok(vec![
        bin.to_string_lossy().into_owned(),
        "detach".to_owned(),
    ])
}

fn eventually<T>(within: Duration, check: impl Fn() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + within;
    std::iter::repeat(())
        .take_while(|()| Instant::now() < deadline)
        .find_map(|()| {
            let answer = check();
            if answer.is_none() {
                thread::sleep(Duration::from_millis(20));
            }
            answer
        })
}

fn output(dir: &Path, job: &Job) -> Option<String> {
    eventually(Duration::from_secs(5), || {
        outputs::read(dir, &job.session_id, &job.name).map(|o| o.text)
    })
}

/// The pid a command wrote to `file`, once it has.
fn pid_in(file: &Path) -> Option<u32> {
    eventually(Duration::from_secs(2), || {
        fs::read_to_string(file).ok()?.trim().parse().ok()
    })
}

fn ends(pid: Option<u32>) -> bool {
    eventually(Duration::from_secs(2), || {
        pid.filter(|&pid| !process::alive(pid))
    })
    .is_some()
}

// issue-142/AC-1
#[test]
fn issue_142_the_tag_example_badges_only_the_session_in_the_file() -> io::Result<()> {
    let home = tempdir()?;
    fs::write(home.path().join(".tags.tsv"), "s0\tweb\ns1\tapi\n")?;
    let home_var = home.path().to_string_lossy().into_owned();
    let env = [("HOME", home_var.as_str())];
    let dir = home.path().join("state");
    let runner = Runner::start(sh(home.path()), dir.clone());
    let (tagged, untagged) = (job("s1", TAG, &env), job("s2", TAG, &env));
    runner.send(vec![tagged.clone(), untagged.clone()]);
    assert_eq!(
        output(&dir, &tagged).as_deref(),
        Some("#[fg=black bg=cyan] api ")
    );
    assert_eq!(output(&dir, &untagged).as_deref(), Some(""));
    Ok(())
}

// issue-142/AC-2
#[test]
fn issue_142_sending_a_slow_command_does_not_wait_for_it() -> io::Result<()> {
    let home = tempdir()?;
    let runner = Runner::start(sh(home.path()), home.path().to_owned());
    let slow = job("s1", "sleep 1; echo done", &[]);
    let started = Instant::now();
    runner.send(vec![slow.clone()]);
    assert!(started.elapsed() < Duration::from_millis(50));
    assert_eq!(outputs::read(home.path(), "s1", &slow.name), None);
    assert_eq!(output(home.path(), &slow).as_deref(), Some("done"));
    Ok(())
}

// issue-142/AC-3
#[test]
fn issue_142_a_command_that_times_out_or_fails_leaves_its_part_empty() -> io::Result<()> {
    let home = tempdir()?;
    let short = exec(&["/bin/sh", "-c"], home.path(), Duration::from_millis(300));
    let runner = Runner::start(short, home.path().to_owned());
    let timed_out = job("s1", "sleep 30", &[]);
    let failed = job("s2", "echo half; exit 1", &[]);
    runner.send(vec![timed_out.clone(), failed.clone()]);
    assert_eq!(output(home.path(), &timed_out).as_deref(), Some(""));
    assert_eq!(output(home.path(), &failed).as_deref(), Some(""));
    Ok(())
}

// issue-142/AC-4
#[test]
fn issue_142_a_command_runs_again_after_its_interval_or_a_second_after_a_new_status() {
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
    let cached = Output {
        status: "running".to_owned(),
        text: "x".to_owned(),
        at,
    };
    let five = Duration::from_secs(5);
    let after = |ms| at + Duration::from_millis(ms);
    assert!(due(after(0), None, five, "running"));
    assert!(!due(after(4900), Some(&cached), five, "running"));
    assert!(due(after(5000), Some(&cached), five, "running"));
    assert!(!due(after(900), Some(&cached), five, "done"));
    assert!(due(after(1000), Some(&cached), five, "done"));
}

// issue-142/AC-4
#[test]
fn issue_142_a_fresh_output_is_not_run_again() -> io::Result<()> {
    let home = tempdir()?;
    let runner = Runner::start(sh(home.path()), home.path().to_owned());
    let count = home.path().join("count");
    let line = format!("echo run >> '{}'; echo ok", count.display());
    let counted = job("s1", &line, &[]);
    runner.send(vec![counted.clone()]);
    assert_eq!(output(home.path(), &counted).as_deref(), Some("ok"));
    for _ in 0..5 {
        runner.send(vec![counted.clone()]);
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(fs::read_to_string(&count)?.lines().count(), 1);
    Ok(())
}
