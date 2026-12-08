//! Other processes: whether one is alive, which Claude process started this hook, and running a command
//! with a deadline.

use std::io::Read;
use std::iter;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use rustix::io::Errno;
use rustix::process::{Pid, test_kill_process};

/// How far up the process tree to look for Claude (hook runner, shells, then Claude itself).
const MAX_ANCESTORS: usize = 6;
const POLL: Duration = Duration::from_millis(10);

/// Whether a process exists. A process owned by someone else counts as alive.
pub fn alive(pid: u32) -> bool {
    i32::try_from(pid)
        .ok()
        .and_then(Pid::from_raw)
        .is_none_or(|pid| test_kill_process(pid).err() != Some(Errno::SRCH))
}

/// Replaces this process with `argv` in a session of its own, which has no terminal and is its own process
/// group. Under the sidebar's terminal, an interactive shell (`bash -ic`) would stop, or take the terminal
/// from the sidebar. Returns only on failure.
pub fn exec_detached(argv: &[String]) -> std::io::Error {
    let Some((program, rest)) = argv.split_first() else {
        return std::io::Error::other("no program");
    };
    match rustix::process::setsid() {
        Ok(_) => Command::new(program).args(rest).exec(),
        Err(error) => error.into(),
    }
}

/// The pid of the Claude Code process among this process's ancestors.
pub fn claude_ancestor() -> Option<u32> {
    iter::successors(Some(std::os::unix::process::parent_id()), |&pid| {
        parent_of(pid)
    })
    .take(MAX_ANCESTORS)
    .take_while(|&pid| pid > 1)
    .find(|&pid| is_claude(&ps(pid, "comm="), || ps(pid, "args=")))
}

/// Claude runs as `claude`, or as `node .../@anthropic-ai/claude-code/cli.js` when installed with npm.
pub fn is_claude(command: &str, args: impl FnOnce() -> String) -> bool {
    match command.rsplit('/').next() {
        Some("claude") => true,
        Some("node") => args().contains("claude"),
        _ => false,
    }
}

fn parent_of(pid: u32) -> Option<u32> {
    ps(pid, "ppid=").parse().ok()
}

fn ps(pid: u32, field: &str) -> String {
    Command::new("ps")
        .args(["-o", field, "-p", &pid.to_string()])
        .stderr(Stdio::null())
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned())
        .unwrap_or_default()
}

/// The trimmed stdout of `program ARGS`; `None` when it fails or outlasts `timeout`, which kills it.
pub fn run_with_timeout(program: &str, args: &[String], timeout: Duration) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + timeout;
    let status = iter::repeat(())
        .take_while(|()| Instant::now() < deadline)
        .find_map(|()| finished(&mut child));
    let Some(status) = status else {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    let mut out = String::new();
    child.stdout.take()?.read_to_string(&mut out).ok()?;
    status.then(|| out.trim().to_owned())
}

/// Whether the child succeeded, once it has exited.
fn finished(child: &mut Child) -> Option<bool> {
    match child.try_wait() {
        Ok(Some(status)) => Some(status.success()),
        Ok(None) => {
            thread::sleep(POLL);
            None
        }
        Err(_) => Some(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_is_alive() {
        assert!(alive(std::process::id()));
    }

    #[test]
    fn a_slow_command_is_given_up() {
        let started = Instant::now();
        assert_eq!(
            run_with_timeout("sleep", &["5".to_owned()], Duration::from_millis(100)),
            None
        );
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(
            run_with_timeout("echo", &["hi".to_owned()], Duration::from_secs(2)).as_deref(),
            Some("hi")
        );
    }

    #[test]
    fn recognises_claude_commands() {
        assert!(is_claude("/usr/local/bin/claude", String::new));
        assert!(is_claude("node", || {
            "node /x/@anthropic-ai/claude-code/cli.js".to_owned()
        }));
        assert!(!is_claude("node", || "node server.js".to_owned()));
        assert!(!is_claude("zsh", String::new));
    }
}
