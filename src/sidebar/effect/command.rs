//! Running the `@cts_cmd_<name>` commands off the drawing loop. The loop sends the runs a list asks for on
//! each reload; one thread picks those that are due and not running anywhere, starts each on a thread of
//! its own, and leaves the last line in the shared outputs, whose change makes every list reload.

mod exec;
mod output;
mod running;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, SystemTime};

use signal_hook::consts::{SIGHUP, SIGTERM};
use signal_hook::iterator::Signals;
use signal_hook::low_level::emulate_default_handler;

pub use exec::Exec;
use running::{Run, Shared, Tracked, lock, stop};

use crate::session::store::outputs::{self, Output};

/// A command that takes longer is stopped with its process group, and its part is left empty.
pub const TIMEOUT: Duration = Duration::from_secs(3);
/// At most this many commands of one list run at a time; the others wait for a later reload.
const MAX_RUNNING: usize = 4;
/// A change of status runs a command again, but not sooner than this after its last run.
const RERUN_AFTER: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub session_id: String,
    /// The option, `@` included.
    pub name: String,
    pub line: String,
    pub interval: Duration,
    /// The session's status, which the output keeps so that a change runs the command again.
    pub status: String,
    pub env: Vec<(String, String)>,
}

/// Where a list sends its runs. Dropping it kills the commands still running.
pub struct Runner {
    jobs: Sender<Vec<Job>>,
    running: Shared,
    state_dir: PathBuf,
}

impl Runner {
    pub fn start(exec: Exec, state_dir: PathBuf) -> Self {
        let (jobs, waiting) = mpsc::channel::<Vec<Job>>();
        let running = Shared::default();
        let shared = Arc::clone(&running);
        let dir = state_dir.clone();
        let exec = Arc::new(exec);
        thread::spawn(move || {
            while let Ok(first) = waiting.recv() {
                let jobs = waiting.try_iter().last().unwrap_or(first);
                dispatch(&exec, &dir, &shared, jobs);
            }
        });
        Self {
            jobs,
            running,
            state_dir,
        }
    }

    pub fn send(&self, jobs: Vec<Job>) {
        if !jobs.is_empty() {
            let _ = self.jobs.send(jobs);
        }
    }

    /// Kills the commands when the pane or popup closes (`SIGHUP`) or the process is told to end
    /// (`SIGTERM`), then ends the process as the signal does. A thread of its own waits for them: the
    /// drawing loop can be stuck reading the closed terminal.
    pub fn stop_on_signals(&self) {
        let Ok(mut signals) = Signals::new([SIGHUP, SIGTERM]) else {
            return;
        };
        let (running, dir) = (Arc::clone(&self.running), self.state_dir.clone());
        thread::spawn(move || {
            if let Some(signal) = signals.forever().next() {
                stop(&running, &dir);
                let _ = emulate_default_handler(signal);
            }
        });
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        stop(&self.running, &self.state_dir);
    }
}

fn dispatch(exec: &Arc<Exec>, dir: &Path, running: &Shared, jobs: Vec<Job>) {
    for job in jobs {
        let key = (job.session_id.clone(), job.name.clone());
        let mut guard = lock(running);
        if guard.stopped || guard.runs.len() >= MAX_RUNNING {
            return;
        }
        let token = Some(())
            .filter(|()| !guard.runs.contains_key(&key))
            .and_then(|()| claim_if_due(dir, &job));
        if let Some(token) = token {
            guard.runs.insert(key, Run { token, pid: None });
            drop(guard);
            let (exec, dir, running) = (Arc::clone(exec), dir.to_owned(), Arc::clone(running));
            thread::spawn(move || finish(&exec, &dir, &running, &job));
        }
    }
}

/// The claim on `job` when it is due. Due is read again once claimed: another list may have written the
/// output and let go in between.
fn claim_if_due(dir: &Path, job: &Job) -> Option<String> {
    let (id, name) = (&job.session_id, &job.name);
    let due_now = || {
        let cached = outputs::read(dir, id, name);
        due(
            SystemTime::now(),
            cached.as_ref(),
            job.interval,
            &job.status,
        )
    };
    Some(())
        .filter(|()| due_now())
        .and_then(|()| outputs::claim(dir, id, name))
        .filter(|token| {
            due_now() || {
                outputs::release(dir, id, name, token);
                false
            }
        })
}

/// Runs `job`, keeps what it printed (nothing when it failed or timed out) and lets the next run go. A run
/// whose claim was taken over writes nothing.
fn finish(exec: &Exec, dir: &Path, running: &Shared, job: &Job) {
    let key = (job.session_id.clone(), job.name.clone());
    let tracked = Tracked {
        running,
        key: key.clone(),
    };
    let out = exec::run(exec, job, &tracked).unwrap_or_default();
    let mut guard = lock(running);
    let token = guard.runs.remove(&key).map(|run| run.token);
    if let Some(token) = token.filter(|_| !guard.stopped) {
        let (id, name) = (&job.session_id, &job.name);
        if outputs::holds(dir, id, name, &token) {
            let _ = outputs::write(dir, id, name, [&job.status, &out]);
        }
        outputs::release(dir, id, name, &token);
    }
}

/// Whether a command whose last output is `cached` runs again `now`: it never ran, its interval is over,
/// or the session's status changed since and a second has passed. A new tool alone does not count: it
/// changes many times a turn.
pub fn due(now: SystemTime, cached: Option<&Output>, interval: Duration, status: &str) -> bool {
    cached.is_none_or(|cached| {
        let age = now.duration_since(cached.at).unwrap_or_default();
        age >= interval || (cached.status != status && age >= RERUN_AFTER)
    })
}

#[cfg(test)]
mod tests;
