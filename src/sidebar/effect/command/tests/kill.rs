//! What a run leaves behind: nothing in its process group once it ends, times out or its list closes.

use std::cell::Cell;
use std::process::{Child, Command};

use rustix::process::{WaitId, WaitIdOptions, waitid};

use super::super::exec::Track;
use super::*;

/// The pid of the run in progress, once it has started.
fn started(runner: &Runner) -> Option<Pid> {
    eventually(Duration::from_secs(2), || {
        let running = lock(&runner.running);
        running.runs.values().find_map(|run| run.pid)
    })
}

fn raw(pid: Option<Pid>) -> Option<u32> {
    pid.and_then(|pid| u32::try_from(pid.as_raw_nonzero().get()).ok())
}

/// Whether the child was still unreaped when `run` let go of it, after its own kill.
#[derive(Default)]
struct Order {
    pid: Cell<Option<Pid>>,
    unreaped: Cell<Option<bool>>,
}

impl Track for Order {
    fn spawn(&self, command: &mut Command) -> Option<Child> {
        let child = command.spawn().ok()?;
        self.pid.set(Some(Pid::from_child(&child)));
        Some(child)
    }

    fn forget(&self) {
        // Without `NOHANG` this waits for the exit; a child that was reaped already gives `ECHILD`.
        let unreaped = self.pid.get().is_some_and(|pid| {
            let options = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT;
            waitid(WaitId::Pid(pid), options).is_ok_and(|status| status.is_some())
        });
        self.unreaped.set(Some(unreaped));
    }
}

#[test]
fn every_run_kills_before_it_reaps() -> io::Result<()> {
    let home = tempdir()?;
    let short = exec(&["/bin/sh", "-c"], home.path(), Duration::from_millis(300));
    for (line, shown) in [
        ("echo ok", Some("ok")),
        ("exit 1", Some("")),
        ("sleep 30", None),
    ] {
        let order = Order::default();
        let out = exec::run(&short, &job("s1", line, &[]), &order);
        assert_eq!(out.as_deref(), shown, "{line}");
        assert_eq!(order.unreaped.get(), Some(true), "{line}");
    }
    Ok(())
}

// issue-142/AC-3
#[test]
fn issue_142_a_command_past_the_deadline_is_stopped_with_its_process_group() -> io::Result<()> {
    let home = tempdir()?;
    let pid_file = home.path().join("pid");
    let line = format!("sleep 30 & echo $! > '{}'; wait", pid_file.display());
    let short = exec(&["/bin/sh", "-c"], home.path(), Duration::from_millis(300));
    let started = Instant::now();
    assert_eq!(exec::run(&short, &job("s1", &line, &[]), &Untracked), None);
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(ends(pid_in(&pid_file)), "the background sleep still runs");
    Ok(())
}

#[test]
fn a_command_that_ends_takes_what_it_left_in_its_group_with_it() -> io::Result<()> {
    let home = tempdir()?;
    let pid_file = home.path().join("pid");
    let line = format!(
        "sleep 30 >/dev/null 2>&1 & echo $! > '{}'; echo ok",
        pid_file.display()
    );
    let out = exec::run(&sh(home.path()), &job("s1", &line, &[]), &Untracked);
    assert_eq!(out.as_deref(), Some("ok"));
    assert!(ends(pid_in(&pid_file)), "the background sleep still runs");
    Ok(())
}

#[test]
fn what_a_command_leaves_holding_its_output_does_not_hold_up_its_part() -> io::Result<()> {
    let home = tempdir()?;
    let started = Instant::now();
    let out = exec::run(
        &sh(home.path()),
        &job("s1", "echo ok; sleep 30 &", &[]),
        &Untracked,
    );
    assert_eq!(out.as_deref(), Some("ok"));
    assert!(started.elapsed() < Duration::from_secs(1));
    Ok(())
}

#[test]
fn a_closed_list_starts_nothing() -> io::Result<()> {
    let home = tempdir()?;
    let pid_file = home.path().join("pid");
    let running = Shared::default();
    lock(&running).stopped = true;
    let key = ("s1".to_owned(), "@cts_cmd_x".to_owned());
    let tracked = Tracked {
        running: &running,
        key,
    };
    let line = format!("echo $$ > '{}'", pid_file.display());
    assert_eq!(
        exec::run(&sh(home.path()), &job("s1", &line, &[]), &tracked),
        None
    );
    thread::sleep(Duration::from_millis(200));
    assert!(!pid_file.exists());
    Ok(())
}

#[test]
fn the_output_is_closed_at_the_deadline_even_while_another_session_holds_it() -> io::Result<()> {
    let home = tempdir()?;
    let file = home.path().join("held");
    let Some(bin) = detach()?.into_iter().next() else {
        return Err(io::Error::other("no binary"));
    };
    // Left running in a session of its own (the shell waits until it has one), so the group kill misses
    // it; it writes after the deadline.
    let line = format!(
        "'{bin}' detach /bin/sh -c 'touch \"$0.up\"; sleep 2; if echo x; then echo held > \"$0\"; fi' '{0}' & \
         while [ ! -e '{0}.up' ]; do sleep 0.05; done",
        file.display()
    );
    let short = exec(&["/bin/sh", "-c"], home.path(), Duration::from_secs(1));
    let started = Instant::now();
    assert_eq!(exec::run(&short, &job("s1", &line, &[]), &Untracked), None);
    assert!(started.elapsed() < Duration::from_secs(2));
    thread::sleep(Duration::from_millis(2500));
    assert!(
        !file.exists(),
        "the output was still read after the deadline"
    );
    Ok(())
}

#[test]
fn closing_the_list_kills_its_commands_and_releases_their_claims() -> io::Result<()> {
    let home = tempdir()?;
    let pid_file = home.path().join("pid");
    let line = format!("sleep 30 & echo $! > '{}'; wait", pid_file.display());
    let runner = Runner::start(sh(home.path()), home.path().to_owned());
    let long = job("s1", &line, &[]);
    runner.send(vec![long.clone()]);
    let sleep = pid_in(&pid_file);
    assert!(started(&runner).is_some());
    drop(runner);
    assert!(ends(sleep), "the command outlived the list");
    assert!(outputs::claim(home.path(), "s1", &long.name).is_some());
    assert_eq!(outputs::read(home.path(), "s1", &long.name), None);
    Ok(())
}

#[test]
fn closing_the_list_before_a_detached_command_has_its_own_group_kills_it() -> io::Result<()> {
    let home = tempdir()?;
    let pid_file = home.path().join("pid");
    // A slow start: the launcher calls `setsid` only after the list has closed.
    let launcher = ["/bin/sh", "-c", "sleep 0.3; exec \"$@\"", "sh"]
        .map(str::to_owned)
        .into_iter()
        .chain(detach()?)
        .collect();
    let slow = Exec {
        launcher,
        ..sh(home.path())
    };
    let runner = Runner::start(slow, home.path().to_owned());
    let line = format!("echo $$ > '{}'; exec sleep 30", pid_file.display());
    runner.send(vec![job("s1", &line, &[])]);
    let child = raw(started(&runner));
    assert!(child.is_some());
    drop(runner);
    assert!(ends(child), "the launcher outlived the list");
    thread::sleep(Duration::from_millis(700));
    assert!(
        !pid_file.exists(),
        "the command started after the list closed"
    );
    Ok(())
}
