//! Who runs a command part for a session now: one list at a time, across processes. The claim file holds its
//! owner's token, so that an owner whose claim was taken over neither writes the output nor removes the new
//! owner's claim.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{Duration, SystemTime};

use super::super::{PRIVATE_FILE, ensure_dir, remove};
use super::{claim_path, dir};

/// A claim older than this outlived any run (`TIMEOUT` of the sidebar's command runner), so its owner died.
const STALE_CLAIM: Duration = Duration::from_secs(5);

/// Takes the run of `name` in `session_id` and returns its token: only one process gets one until it
/// [releases](release) it. A claim left by a process that died is taken over.
pub fn claim(state_dir: &Path, session_id: &str, name: &str) -> Option<String> {
    let path = claim_path(state_dir, session_id, name)?;
    let token = token();
    let create = || {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(PRIVATE_FILE)
            .open(&path)
            .and_then(|mut file| file.write_all(token.as_bytes()))
            .is_ok()
    };
    let _ = ensure_dir(&dir(state_dir));
    (create() || (take_over(&path) && create())).then_some(token)
}

/// Whether the claim with `token` is still its owner's.
pub fn holds(state_dir: &Path, session_id: &str, name: &str, token: &str) -> bool {
    claim_path(state_dir, session_id, name)
        .is_some_and(|path| fs::read_to_string(path).is_ok_and(|held| held == token))
}

/// Gives up the claim with `token`, unless another process has taken it over since.
pub fn release(state_dir: &Path, session_id: &str, name: &str, token: &str) {
    if let Some(path) = claim_path(state_dir, session_id, name)
        .filter(|_| holds(state_dir, session_id, name, token))
    {
        remove(&path);
    }
}

/// This process and this moment, unique among the lists that may race for a claim.
fn token() -> String {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("{}-{nanos}", std::process::id())
}

/// Moves a stale claim aside; only one process's rename succeeds. Should another process have replaced it
/// with a fresh claim in the meantime, that claim is put back.
pub fn take_over(path: &Path) -> bool {
    let aside = path.with_extension(format!("run.{}", token()));
    if !stale(path) || fs::rename(path, &aside).is_err() {
        return false;
    }
    let taken = stale(&aside);
    if !taken {
        let _ = fs::hard_link(&aside, path);
    }
    remove(&aside);
    taken
}

fn stale(path: &Path) -> bool {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|at| at.elapsed().ok())
        .is_some_and(|age| age > STALE_CLAIM)
}
