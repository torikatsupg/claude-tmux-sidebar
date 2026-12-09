//! The runs of one list in progress, shared by the threads that start them, run them and stop them.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rustix::process::Pid;

use super::exec::{self, Track};
use crate::session::store::outputs;

/// A run in progress.
pub struct Run {
    /// Its claim on the shared output.
    pub token: String,
    /// The child, while it may still be killed: from its spawn until just before it is reaped.
    pub pid: Option<Pid>,
}

/// The runs in progress, by session and part.
#[derive(Default)]
pub struct Running {
    pub runs: BTreeMap<(String, String), Run>,
    /// The list has closed: nothing more starts, and what still ends writes nothing, since it was killed.
    pub stopped: bool,
}

pub type Shared = Arc<Mutex<Running>>;

pub fn lock(running: &Shared) -> MutexGuard<'_, Running> {
    running.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Kills the commands still running and gives up their claims.
pub fn stop(running: &Shared, dir: &Path) {
    let mut running = lock(running);
    running.stopped = true;
    for ((session_id, name), run) in &running.runs {
        if let Some(pid) = run.pid {
            exec::kill(pid);
        }
        outputs::release(dir, session_id, name, &run.token);
    }
}

/// One run's place in [`Running`].
pub struct Tracked<'a> {
    pub running: &'a Shared,
    pub key: (String, String),
}

impl Track for Tracked<'_> {
    fn spawn(&self, command: &mut Command) -> Option<Child> {
        let mut running = lock(self.running);
        if running.stopped {
            return None;
        }
        let child = command.spawn().ok()?;
        if let Some(run) = running.runs.get_mut(&self.key) {
            run.pid = Some(Pid::from_child(&child));
        }
        Some(child)
    }

    fn forget(&self) {
        if let Some(run) = lock(self.running).runs.get_mut(&self.key) {
            run.pid = None;
        }
    }
}
