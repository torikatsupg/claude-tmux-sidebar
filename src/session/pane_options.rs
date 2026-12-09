//! The pane options cts sets on each Claude pane, so that tmux formats can read the session's status, tool
//! and id: their values, and the `tmux` arguments that write them.

use std::collections::BTreeMap;

use super::live::Claude;
use super::{Record, valid_session_id};
use crate::tmux::pane::{Pane, PaneId, Published};

const SESSION_ID: &str = "@cts_session_id";
const STATUS: &str = "@cts_status";
const TOOL: &str = "@cts_tool";
const MAX_TOOL: usize = 64;
/// Set by a sidebar that reconciles the options; the sidebars of versions before it never set it.
const RECONCILER: &str = "@cts_reconciler";
/// Separates commands in one `tmux` call.
const THEN: &str = ";";

/// What the options of the pane `record` runs in should hold; `None` for a session id that is not plain.
pub fn of(record: &Record) -> Option<Published> {
    valid_session_id(&record.session_id).then(|| Published {
        session_id: record.session_id.clone(),
        status: record.state.name().to_owned(),
        tool: tool_name(record.tool()),
    })
}

/// A tool name cut to its plain characters and 64 of them: an argument ending in `;` would end the tmux
/// command and start another from the arguments after it.
pub fn tool_name(tool: &str) -> String {
    tool.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '-'))
        .take(MAX_TOOL)
        .collect()
}

/// Whether a hook's new `record` must be written to its pane: the status, the tool or the pane changed, or
/// a Claude process `started`, whose pane may still hold another session's values.
pub fn changed(prev: Option<&Record>, record: &Record, started: bool) -> bool {
    started
        || prev.is_none_or(|prev| {
            prev.pane != record.pane || prev.state != record.state || prev.tool() != record.tool()
        })
}

/// `tmux` arguments that set the options of `pane` to `values`, unsetting those whose value is empty.
pub fn set(pane: PaneId, values: &Published) -> Vec<String> {
    let target = pane.to_string();
    let commands = [
        (STATUS, &values.status),
        (TOOL, &values.tool),
        (SESSION_ID, &values.session_id),
    ]
    .map(|(name, value)| {
        let flags = if value.is_empty() { "-pu" } else { "-p" };
        let command = ["set", flags, "-t", &target, name].map(str::to_owned);
        command
            .into_iter()
            .chain(Some(value.clone()).filter(|v| !v.is_empty()))
            .collect()
    });
    chain(commands)
}

/// `tmux` arguments that unset the options of `pane` while they still name `session_id`, so that a session
/// that ends after a newer one started in the pane (`/clear`) leaves the newer one's values alone.
pub fn unset_owned(pane: PaneId, session_id: &str) -> Option<Vec<String>> {
    let target = pane.to_string();
    let condition = format!("#{{==:#{{{SESSION_ID}}},{session_id}}}");
    let unset = [STATUS, TOOL, SESSION_ID]
        .map(|name| format!("set -pu -t {target} {name}"))
        .join(" ; ");
    let args = ["if-shell", "-F", "-t", &target, &condition, &unset];
    valid_session_id(session_id).then(|| args.map(str::to_owned).to_vec())
}

/// `tmux` arguments that bring the options of `panes` in line with the live `claudes`, empty when they
/// agree: the values of a Claude pane that differ, and the removal of a session's values from a pane where
/// it no longer runs (it ended without `SessionEnd`, or moved).
pub fn reconcile(claudes: &[Claude], panes: &[Pane]) -> Vec<String> {
    let wanted: BTreeMap<PaneId, Published> = claudes
        .iter()
        .filter_map(|c| Some((c.pane.as_ref()?.id, of(&c.record)?)))
        .collect();
    let commands = panes.iter().filter_map(|pane| match wanted.get(&pane.id) {
        Some(values) => (pane.published != *values).then(|| set(pane.id, values)),
        None => (!pane.published.session_id.is_empty()).then(|| clear(pane)),
    });
    chain(commands)
}

/// `tmux` arguments that mark the sidebar `pane` as one that reconciles the options.
pub fn mark_reconciler(pane: PaneId) -> Vec<String> {
    ["set", "-p", "-t", &pane.to_string(), RECONCILER, "1"]
        .map(str::to_owned)
        .to_vec()
}

/// Unsets the options of a pane whose Claude is gone, but only while they still name the session read
/// from it, so that a session that started since keeps its fresh values.
fn clear(pane: &Pane) -> Vec<String> {
    unset_owned(pane.id, &pane.published.session_id)
        .unwrap_or_else(|| set(pane.id, &Published::default()))
}

/// Whether the sidebar `me` writes the options: only the reconciling sidebar with the lowest pane id does,
/// so one writes however many are open, and an older sidebar that never reconciles is never chosen. A popup
/// never does.
pub fn writer(panes: &[Pane], me: Option<PaneId>, popup: bool) -> bool {
    let first = panes.iter().filter(|p| p.reconciler).map(|p| p.id).min();
    !popup && me.is_some() && first == me
}

fn chain(commands: impl IntoIterator<Item = Vec<String>>) -> Vec<String> {
    let commands: Vec<Vec<String>> = commands.into_iter().collect();
    commands.join(&THEN.to_owned())
}

#[cfg(test)]
mod tests;
