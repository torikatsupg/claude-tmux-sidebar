//! `hook`: records a Claude Code session's status from a hook payload on stdin.

pub mod compose;
pub mod event;
pub mod tasks;
pub mod transition;

use std::io;
use std::time::Duration;

use compose::compose;
use event::{Event, Payload};
use transition::Outcome;

use crate::context::{self, Context};
use crate::notify;
use crate::process;
use crate::session::{Record, Task, lock, pane_options, store, valid_session_id};
use crate::tmux::pane::PaneId;

const DEBUG_LOG: &str = "debug.log";
const TMUX_DEADLINE: Duration = Duration::from_millis(300);

/// Handles one payload. A hook must never fail Claude, so errors are swallowed.
pub fn run(ctx: &Context, input: &str) {
    let _ = handle(ctx, input);
}

fn handle(ctx: &Context, input: &str) -> io::Result<()> {
    store::ensure_dir(&ctx.state_dir)?;
    if ctx.debug {
        store::append(&ctx.state_dir.join(DEBUG_LOG), input)?;
    }
    let payload: Payload = serde_json::from_str(input).unwrap_or_default();
    if !valid_session_id(&payload.session_id) {
        return Ok(());
    }
    let event = Event::of(&payload);
    let lock = lock::acquire(&ctx.state_dir, &payload.session_id);
    let written = record(ctx, &payload, input, &event)?;
    drop(lock);
    if let Some((prev, record)) = written {
        let by_notification = matches!(event, Event::Notification { .. });
        notify::send::run(ctx, prev.as_ref(), &record, by_notification);
    }
    Ok(())
}

/// Reads, updates and writes the state file under the session's lock; the records to notify about, if a
/// status was written.
fn record(
    ctx: &Context,
    payload: &Payload,
    input: &str,
    event: &Event<'_>,
) -> io::Result<Option<(Option<Record>, Record)>> {
    let prev = store::read(&ctx.state_dir, &payload.session_id);
    let now = context::now();
    let tasks = tasks::next(payload, input, prev.as_ref().map_or(&[], |r| &r.tasks), now);
    match transition::next(event, prev.as_ref()) {
        Outcome::Ignore => prev.map_or(Ok(None), |prev| retask(ctx, prev, tasks).map(|()| None)),
        Outcome::Remove => {
            store::remove_session(&store::path(&ctx.state_dir, &payload.session_id));
            unpublish(ctx, &payload.session_id);
            Ok(None)
        }
        Outcome::Update(change) => {
            let origin = Origin::current(ctx, prev.as_ref());
            let record = Record {
                tasks,
                ..compose(payload, prev.as_ref(), change, &origin)
            };
            store::write(&ctx.state_dir, &record)?;
            publish(ctx, prev.as_ref(), &record, event);
            Ok(Some((prev, record)))
        }
    }
}

/// Sets the session's pane options when they change. Under the lock, so that hooks write them in order.
fn publish(ctx: &Context, prev: Option<&Record>, record: &Record, event: &Event<'_>) {
    let started = matches!(event, Event::SessionStart { .. });
    let Some(pane) = tmux_pane(ctx).filter(|_| pane_options::changed(prev, record, started)) else {
        return;
    };
    if let Some(values) = pane_options::of(record) {
        tmux(ctx, &pane_options::set(pane, &values));
    }
}

fn unpublish(ctx: &Context, session_id: &str) {
    if let Some(args) = tmux_pane(ctx).and_then(|pane| pane_options::unset_owned(pane, session_id))
    {
        tmux(ctx, &args);
    }
}

/// The pane the hook runs in, only with `TMUX` set too: without it, tmux would talk to its default server.
fn tmux_pane(ctx: &Context) -> Option<PaneId> {
    ctx.pane.filter(|_| !ctx.socket.is_empty())
}

/// Runs tmux on the server the hook runs under (`-S`, so that a stale `TMUX` cannot reach another server),
/// giving up after a deadline so that a stuck server never holds Claude up; the sidebar writes what a
/// failed call missed.
fn tmux(ctx: &Context, args: &[String]) {
    let all: Vec<String> = ["-S".to_owned(), ctx.socket.clone()]
        .into_iter()
        .chain(args.iter().cloned())
        .collect();
    let _ = process::run_with_timeout("tmux", &all, TMUX_DEADLINE);
}

/// An event that leaves the status alone may still end a subagent; only the tasks change then.
fn retask(ctx: &Context, prev: Record, tasks: Vec<Task>) -> io::Result<()> {
    if tasks == prev.tasks {
        return Ok(());
    }
    store::write(&ctx.state_dir, &Record { tasks, ..prev })
}

/// Where and when the hook runs.
pub struct Origin {
    pub pane: String,
    pub socket: String,
    pub pid: Option<u32>,
    pub now: u64,
}

impl Origin {
    fn current(ctx: &Context, prev: Option<&Record>) -> Self {
        Self {
            pane: ctx.pane.map(|p| p.to_string()).unwrap_or_default(),
            socket: ctx.socket.clone(),
            // The Claude pid lets the sidebar drop sessions whose process died without SessionEnd.
            pid: prev.and_then(|r| r.pid).or_else(process::claude_ancestor),
            now: context::now(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The hook holds the session lock during its tmux call, so the lock wait must outlast two deadlines
    // with room to spare, or quick hooks behind a slow tmux would lose their updates.
    #[test]
    fn the_lock_wait_outlasts_two_tmux_deadlines() {
        assert!(lock::WAIT > TMUX_DEADLINE * 2 + Duration::from_millis(500));
    }
}
