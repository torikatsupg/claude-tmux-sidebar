//! The settings a sidebar reads once, when it opens.

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use super::commands::{self, Commands};
use super::effect::{
    self,
    command::{self, Exec, Runner},
};
use super::preview::GitAsk;
use super::preview::{self, Preview};
use super::update::Msg;
use super::{Mode, indent::Indent, label::Label, parts::Parts, snapshot, theme::Theme};
use crate::context::Context;
use crate::i18n::{self, Messages};
use crate::tmux;

/// Everything a step needs that never changes.
pub struct Env<'a> {
    pub ctx: &'a Context,
    pub scope: snapshot::Scope,
    pub help: bool,
    pub indent: Indent,
    pub theme: Theme,
    pub preview: Preview,
    pub messages: &'static Messages,
    /// `$HOME`, read once.
    pub home: String,
    /// Where git requests go, and where the loop picks up the answers.
    pub git: Sender<GitAsk>,
    pub answered: Receiver<Msg>,
    /// The spinner runs on the clock, not on the number of events.
    pub started: Instant,
    pub commands: Commands,
    pub runner: Runner,
}

impl<'a> Env<'a> {
    pub fn new(ctx: &'a Context, mode: Mode) -> Self {
        let lang = tmux::global_option("@cts_lang");
        let (answers, answered) = mpsc::channel();
        let scope = scope(ctx, mode);
        let popup = scope.popup;
        let commands = commands(&scope);
        let home = std::env::var("HOME").unwrap_or_default();
        let runner = runner(ctx, &commands, &home);
        Env {
            ctx,
            scope,
            help: tmux::global_option("@cts_help").as_deref() != Some("off"),
            indent: Indent::from_options(tmux::global_option),
            theme: Theme::from_options(tmux::global_option),
            preview: Preview {
                rule: preview::border_color(
                    tmux::global_window_option("pane-border-style").as_deref(),
                ),
                ..in_popup(Preview::from_options(tmux::global_option), popup)
            },
            messages: i18n::messages(lang.as_deref()),
            home,
            git: effect::git::worker(answers),
            answered,
            started: Instant::now(),
            runner,
            commands,
        }
    }

    /// The key that opens the preview popup, when that is the preview.
    pub fn popup_key(&self) -> Option<char> {
        (self.preview.mode == preview::Mode::Popup).then_some(self.preview.key)
    }
}

fn scope(ctx: &Context, mode: Mode) -> snapshot::Scope {
    let (me, popup) = match mode {
        Mode::Sidebar => (ctx.pane, false),
        Mode::Popup { origin } => (origin, true),
    };
    snapshot::Scope {
        me,
        popup,
        all_windows: tmux::global_option("@cts_all_windows").as_deref() == Some("on"),
        label: Label::from_options(tmux::global_option),
        parts: Parts::from_options(tmux::global_option),
    }
}

/// The command parts' commands as the user wrote them; they are not tmux formats, so a `$` in them is the
/// shell's.
fn commands(scope: &snapshot::Scope) -> Commands {
    let names = scope.parts.command_names();
    let escaped = !names.is_empty() && tmux::escapes_dollars();
    Commands::from_options(names, |name| {
        let value = tmux::global_option(name)?;
        Some(if escaped {
            commands::unescape_dollars(&value)
        } else {
            value
        })
    })
}

fn runner(ctx: &Context, commands: &Commands, home: &str) -> Runner {
    let exec = Exec {
        launcher: vec![ctx.exe.to_string_lossy().into_owned(), "detach".to_owned()],
        shell: commands.shell.clone(),
        home: home.to_owned(),
        timeout: command::TIMEOUT,
    };
    let runner = Runner::start(exec, ctx.state_dir.clone());
    if !commands.list.is_empty() {
        runner.stop_on_signals();
    }
    runner
}

/// tmux opens no popup over another, so the list's own popup shows the preview below the list instead.
fn in_popup(preview: Preview, popup: bool) -> Preview {
    match preview.mode {
        preview::Mode::Popup if popup => Preview {
            mode: preview::Mode::Pane,
            ..preview
        },
        _ => preview,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview(mode: preview::Mode) -> Preview {
        Preview {
            mode,
            ..Preview::default()
        }
    }

    #[test]
    fn the_list_popup_shows_a_popup_preview_below_the_list() {
        let popup = preview(preview::Mode::Popup);
        assert_eq!(in_popup(popup, true).mode, preview::Mode::Pane);
        assert_eq!(in_popup(popup, false).mode, preview::Mode::Popup);
        let off = preview(preview::Mode::Off);
        assert_eq!(in_popup(off, true).mode, preview::Mode::Off);
    }
}
