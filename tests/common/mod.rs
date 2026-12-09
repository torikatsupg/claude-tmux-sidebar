//! Running the hook in a tmux pane, with a fake `tmux` that only logs its arguments.

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

/// Runs the hook in pane `%1` with a `tmux` on `PATH` that only logs its arguments to `tmux.log`.
pub fn hook_in_pane(dir: &Path, payload: &str) -> io::Result<()> {
    install_fake_tmux(dir)?;
    let path = format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_claude-tmux-sidebar"))
        .arg("hook")
        .env("CTS_STATE_DIR", dir.join("state"))
        .env("TMUX", "/tmp/fake-tmux,1,0")
        .env("TMUX_PANE", "%1")
        .env("PATH", path)
        .stdin(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("no stdin"))?
        .write_all(payload.as_bytes())?;
    assert!(child.wait()?.success());
    Ok(())
}

/// Writes the fake `tmux` once per `dir` and runs it once before the hook does. The hook gives tmux a
/// 300ms deadline, and the first run of a script just written took over 200ms under load (measured), so
/// the hook's own call must not be that first run.
fn install_fake_tmux(dir: &Path) -> io::Result<()> {
    let fake = dir.join("tmux");
    if fake.exists() {
        return Ok(());
    }
    let log = dir.join("tmux.log");
    fs::write(
        &fake,
        format!(
            "#!/bin/sh\n[ \"$1\" = warm ] || echo \"$@\" >>'{}'\n",
            log.display()
        ),
    )?;
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755))?;
    let warmed = warm(&fake)?;
    assert!(warmed.status.success());
    Ok(())
}

/// Runs the fake once, again while Linux refuses it as busy: a process another test forked while the
/// script was being written keeps it open for writing until that process execs.
fn warm(fake: &Path) -> io::Result<std::process::Output> {
    let mut tries = 0;
    loop {
        match Command::new(fake).arg("warm").output() {
            Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy && tries < 50 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            result => return result,
        }
    }
}

/// The lines the fake `tmux` logged, none when it never ran.
pub fn tmux_log(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join("tmux.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}
