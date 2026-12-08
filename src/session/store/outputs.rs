//! What each command part last printed for each session, shared by every sidebar and popup of the user so
//! that a command runs once however many lists show it. `parts/<session_id>.<option>` holds the session's
//! status when the command ran on its first line and the output on the second; its mtime is when it ended.

mod claim;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub use claim::{claim, holds, release};

use super::{ensure_dir, remove, write_private};
use crate::session::valid_session_id;

const DIR: &str = "parts";
const CLAIM: &str = ".run";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    /// The session's status when the command ran.
    pub status: String,
    pub text: String,
    pub at: SystemTime,
}

pub fn dir(state_dir: &Path) -> PathBuf {
    state_dir.join(DIR)
}

/// The file of the command part `name` (`@` included) in session `session_id`, with `suffix`; `None` when
/// the id or the name is not plain, since both become part of a file name.
fn path_with(state_dir: &Path, session_id: &str, name: &str, suffix: &str) -> Option<PathBuf> {
    let name = name.trim_start_matches('@');
    (valid_session_id(session_id) && valid_session_id(name))
        .then(|| dir(state_dir).join(format!("{session_id}.{name}{suffix}")))
}

fn path(state_dir: &Path, session_id: &str, name: &str) -> Option<PathBuf> {
    path_with(state_dir, session_id, name, "")
}

fn claim_path(state_dir: &Path, session_id: &str, name: &str) -> Option<PathBuf> {
    path_with(state_dir, session_id, name, CLAIM)
}

pub fn read(state_dir: &Path, session_id: &str, name: &str) -> Option<Output> {
    let path = path(state_dir, session_id, name)?;
    let text = fs::read_to_string(&path).ok()?;
    let at = fs::metadata(&path).and_then(|m| m.modified()).ok()?;
    let (status, text) = text.split_once('\n').unwrap_or((&text, ""));
    Some(Output {
        status: status.to_owned(),
        text: text.to_owned(),
        at,
    })
}

/// Replaces the output with the session's `status` and the command's `text`, atomically, so a reader never
/// sees half of it.
pub fn write(
    state_dir: &Path,
    session_id: &str,
    name: &str,
    [status, text]: [&str; 2],
) -> io::Result<()> {
    let suffix = format!(".tmp.{}", std::process::id());
    let (Some(target), Some(tmp)) = (
        path(state_dir, session_id, name),
        path_with(state_dir, session_id, name, &suffix),
    ) else {
        return Err(io::Error::other("not a plain session id or name"));
    };
    ensure_dir(&dir(state_dir))?;
    write_private(&tmp, format!("{status}\n{text}").as_bytes())
        .and_then(|()| fs::rename(&tmp, &target))
        .inspect_err(|_| remove(&tmp))
}

/// Removes the outputs of sessions without a state file, such as one that ended without its hook removing
/// the outputs (a hook of an older version), or whose last run ended just after the session did.
pub fn sweep(state_dir: &Path) {
    let gone = |session_id: &str| !super::path(state_dir, session_id).exists();
    entries(state_dir)
        .filter(|(_, session_id)| gone(session_id))
        .for_each(|(path, _)| remove(&path));
}

/// Removes the outputs of the session whose state file is `state_file`.
pub fn remove_session(state_file: &Path) {
    let (Some(state_dir), Some(id)) = (state_file.parent(), state_file.file_stem()) else {
        return;
    };
    let id = id.to_string_lossy();
    entries(state_dir)
        .filter(|(_, session_id)| *session_id == id)
        .for_each(|(path, _)| remove(&path));
}

/// Each file in the directory with the session id its name starts with.
fn entries(state_dir: &Path) -> impl Iterator<Item = (PathBuf, String)> {
    fs::read_dir(dir(state_dir))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let (session_id, _) = name.split_once('.')?;
            Some((entry.path(), session_id.to_owned()))
        })
}

#[cfg(test)]
mod tests;
