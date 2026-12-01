//! The subagents a session still runs, as a panel section.
//!
//! Only subagents are shown: hooks report their start and end. A background shell or monitor shows up
//! only at the next `Stop` and is not reported when it ends, so a row for it would be stale.

use super::fit::Section;
use super::panel::Item;
use crate::session::Task;
use crate::text;

/// A subagent's type is padded to the longest of them, up to this many cells (`general-purpose` fits).
const MAX_NAME_WIDTH: usize = 15;
/// The type Claude Code runs a subagent as when its call names none.
const DEFAULT_AGENT: &str = "general-purpose";

/// The subagent's type; one started without a type runs as `general-purpose`.
fn name(task: &Task) -> String {
    let agent = text::printable(&task.agent);
    if agent.is_empty() {
        DEFAULT_AGENT.to_owned()
    } else {
        agent
    }
}

/// A count over one row per subagent: its type, description and age.
pub fn tasks(tasks: &[Task], now: u64) -> Vec<Section> {
    let agents: Vec<&Task> = tasks.iter().filter(|t| t.kind == "subagent").collect();
    if agents.is_empty() {
        return Vec::new();
    }
    let name_width = agents
        .iter()
        .map(|t| text::width(&name(t)))
        .max()
        .unwrap_or(0)
        .min(MAX_NAME_WIDTH);
    let row = |t: &&Task| Item::Task {
        name: name(t),
        name_width,
        text: text::printable(&t.text),
        age: now.saturating_sub(t.since),
    };
    vec![Section {
        head: vec![Item::Count {
            count: agents.len(),
        }],
        body: agents.iter().map(row).collect(),
        ..Section::default()
    }]
}
