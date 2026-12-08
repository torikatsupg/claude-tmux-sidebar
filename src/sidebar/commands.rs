//! The commands of the `@cts_cmd_<name>` parts, read once when the sidebar opens, and the runs they ask
//! for in each session.

use std::time::Duration;

use super::effect::command::Job;
use super::parts::INTERVAL_SUFFIX;
use super::rows::Row;
use crate::session::{Record, pane_options, valid_session_id};

/// The option that holds the shell's words.
const SHELL: &str = "@cts_cmd_shell";
const DEFAULT_SHELL: [&str; 2] = ["/bin/sh", "-c"];
const DEFAULT_INTERVAL: Duration = Duration::from_secs(10);
const MIN_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    /// The option, `@` included.
    pub name: String,
    pub line: String,
    pub interval: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commands {
    /// The program and its first arguments; the command is the last argument.
    pub shell: Vec<String>,
    /// The parts with a command; a part whose option is unset or empty stays empty and never runs.
    pub list: Vec<Command>,
}

impl Commands {
    /// The commands of the parts `names`, looked up with `option`.
    pub fn from_options(names: &[String], option: impl Fn(&str) -> Option<String>) -> Self {
        let list = names
            .iter()
            .filter_map(|name| {
                let line = option(name).filter(|line| !line.trim().is_empty())?;
                let interval = option(&format!("{name}{INTERVAL_SUFFIX}"));
                Some(Command {
                    name: name.clone(),
                    line,
                    interval: interval_of(interval.as_deref()),
                })
            })
            .collect();
        Self {
            shell: shell(option(SHELL).as_deref()),
            list,
        }
    }

    /// The runs of every command in every session the list shows.
    pub fn jobs(&self, rows: &[Row]) -> Vec<Job> {
        rows.iter()
            .filter_map(|row| match row {
                Row::Session(claude) => Some(claude),
                _ => None,
            })
            .filter(|c| valid_session_id(&c.record.session_id))
            .flat_map(|c| {
                self.list.iter().map(|command| Job {
                    session_id: c.record.session_id.clone(),
                    name: command.name.clone(),
                    line: command.line.clone(),
                    interval: command.interval,
                    status: c.record.state.name().to_owned(),
                    env: env(&c.record),
                })
            })
            .collect()
    }
}

/// `value` as tmux stores it, from what a tmux that [escapes dollars](crate::tmux::escapes_dollars)
/// printed: the `\` it put before each `$` followed by a letter, `_` or `{` is dropped.
pub fn unescape_dollars(value: &str) -> String {
    let escape = |rest: &str| {
        let mut chars = rest.chars();
        chars.next() == Some('$')
            && chars
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '{')
    };
    value
        .char_indices()
        .filter(|&(i, c)| !(c == '\\' && escape(value.get(i + 1..).unwrap_or_default())))
        .map(|(_, c)| c)
        .collect()
}

/// Seconds; the default when unset or not a number, and never below the minimum.
fn interval_of(value: Option<&str>) -> Duration {
    value
        .and_then(|v| v.trim().parse().ok())
        .map_or(DEFAULT_INTERVAL, Duration::from_secs)
        .max(MIN_INTERVAL)
}

/// The words before the command, split on spaces, not by a shell: one quoting rule is enough. `bash -ic`
/// reads `~/.bashrc` on every run.
fn shell(value: Option<&str>) -> Vec<String> {
    let words: Vec<String> = value
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    if words.is_empty() {
        DEFAULT_SHELL.map(str::to_owned).to_vec()
    } else {
        words
    }
}

/// What a command knows about its session. Values go only into the environment, never into the command.
pub fn env(record: &Record) -> Vec<(String, String)> {
    let pane = record.pane_id().map(|p| p.to_string()).unwrap_or_default();
    [
        ("CTS_SESSION_ID", record.session_id.clone()),
        ("CTS_STATUS", record.state.name().to_owned()),
        ("CTS_TOOL", pane_options::tool_name(record.tool())),
        ("CTS_CWD", record.cwd.clone()),
        ("CTS_PANE", pane),
        ("CTS_TRANSCRIPT", record.transcript.clone()),
    ]
    .map(|(name, value)| (name.to_owned(), value))
    .to_vec()
}

#[cfg(test)]
mod tests;
