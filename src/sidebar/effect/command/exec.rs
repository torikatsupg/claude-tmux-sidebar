//! Running one command with a deadline, in a process group of its own, which is stopped when the command
//! ends: what the command left in it (a `sleep` in the background) goes with it.
//!
//! Every kill comes before the child is reaped. Until then the child's pid, which is also its group's id,
//! cannot be given to another process, so no kill can reach a process group the command never had.

use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use rustix::process::{
    Pid, Signal, WaitId, WaitIdOptions, kill_process, kill_process_group, waitid,
};

use super::Job;
use super::output::{self, MARK_FIRST};

const POLL: Duration = Duration::from_millis(10);

/// What runs a command: the launcher's words, the shell's, then the command as the last argument.
pub struct Exec {
    /// `claude-tmux-sidebar detach`, which gives the shell a session of its own; without it, the shell
    /// only gets a process group of its own.
    pub launcher: Vec<String>,
    pub shell: Vec<String>,
    /// The working directory: `$HOME`, so that a command does not pick up the settings of a repository
    /// it was not written for. The session's directory is in `CTS_CWD`.
    pub home: String,
    pub timeout: Duration,
}

/// Who else may kill a run: the runner kills it when its list closes. `spawn` records the child as it
/// starts, so a close never misses it, and [`run`] calls `forget` after its own kill and before it reaps the
/// child, so the other side never kills a reaped pid.
pub trait Track {
    fn spawn(&self, command: &mut Command) -> Option<Child>;
    fn forget(&self);
}

/// A run nothing else kills.
#[cfg(test)]
pub struct Untracked;

#[cfg(test)]
impl Track for Untracked {
    fn spawn(&self, command: &mut Command) -> Option<Child> {
        command.spawn().ok()
    }

    fn forget(&self) {}
}

/// Kills the child `pid`, which must not have been reaped, and its process group. The pid itself too, and
/// first: a detached child has no group of its own until it calls `setsid`.
pub fn kill(pid: Pid) {
    let _ = kill_process(pid, Signal::KILL);
    let _ = kill_process_group(pid, Signal::KILL);
}

/// The command for `job`: the user's command unchanged, after a fixed [`MARK_FIRST`]. `TMUX_PANE` would
/// name the sidebar's pane, not the session's (`CTS_PANE`).
pub fn command(exec: &Exec, job: &Job) -> Option<Command> {
    let mut argv = exec.launcher.iter().chain(&exec.shell);
    let program = argv.next()?;
    let home = if exec.home.is_empty() {
        "/"
    } else {
        &exec.home
    };
    let mut command = Command::new(program);
    if exec.launcher.is_empty() {
        command.process_group(0);
    }
    command
        .args(argv)
        .arg(format!("{MARK_FIRST}{}", job.line))
        .current_dir(Path::new(home))
        .env_remove("TMUX_PANE")
        .envs(job.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    Some(command)
}

/// The last line `job` printed after the marker, empty when it failed or printed no marker; `None` when it
/// could not start or outlasted the deadline.
pub fn run(exec: &Exec, job: &Job, track: &impl Track) -> Option<String> {
    let mut child = track.spawn(&mut command(exec, job)?)?;
    let pid = Pid::from_child(&child);
    let deadline = Instant::now() + exec.timeout;
    let head = child
        .stdout
        .take()
        .map(|stdout| output::read(stdout, deadline));
    let exited = exited_by(pid, deadline);
    // Also once the shell has exited, so that a process it left holding the output ends it; what is already
    // in the pipe stays readable.
    kill(pid);
    let out = head
        .filter(|_| exited)
        .and_then(|head| head.recv_timeout(left(deadline)).ok());
    track.forget();
    let success = child.wait().is_ok_and(|status| status.success());
    let out = out?.filter(|_| exited && success);
    Some(out.map(|out| output::last_line(&out)).unwrap_or_default())
}

/// Whether the child `pid` has exited by `deadline`. It is left unreaped, so its pid stays its own.
fn exited_by(pid: Pid, deadline: Instant) -> bool {
    let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    std::iter::repeat(())
        .take_while(|()| Instant::now() < deadline)
        .find_map(|()| match waitid(WaitId::Pid(pid), options) {
            Ok(None) => {
                thread::sleep(POLL);
                None
            }
            Ok(Some(_)) | Err(_) => Some(()),
        })
        .is_some()
}

fn left(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(Instant::now())
}
