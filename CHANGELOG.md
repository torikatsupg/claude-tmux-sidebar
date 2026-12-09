# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.16.0] - 2026-12-09

### Added

- Each Claude pane in tmux has the pane options `@cts_status` (`waiting`, `running`, `done` or `idle`), `@cts_tool` (the tool while running or waiting, unset otherwise) and `@cts_session_id`, so any tmux format can read them: a part of your own such as `#{?#{==:#{@cts_status},waiting},#[fg=black bg=yellow] wait ,}`, or `window-status-format`. The hook sets them when a session starts and when its status or tool changes, and unsets them when the session ends, unless a newer session in the pane has set them since; an open sidebar sets values a hook could not write and unsets those of a session that ended without its `SessionEnd` hook. Options starting with `@cts_` are reserved for claude-tmux-sidebar (#141).
- The row part `title` shows the pane title alone, without Claude Code's leading mark, while `detail` still shows what a waiting session asks for or the last prompt (#141).
- Command parts: a word `@cts_cmd_<name>` in a place shows the last non-blank line printed by the command in that option, for each session, with `#[...]` styles, so a part can show the result of a script without the script writing pane options. The command gets the session in `CTS_SESSION_ID`, `CTS_STATUS`, `CTS_TOOL`, `CTS_CWD`, `CTS_PANE` and `CTS_TRANSCRIPT`, runs in your home directory without a terminal, and runs again no sooner than `@cts_cmd_<name>_interval` whole seconds after its last run ended (10 by default, at least 1) and when the session's status changes. Only a sidebar or popup on screen runs commands, at most 4 at a time; they share the outputs, so a command runs once per session however many lists are open. A command that fails or still runs after 3 seconds leaves its part empty, and what is left in its process group is stopped when it ends or is stopped. `@cts_cmd_shell` sets the shell (`/bin/sh -c` by default); `bash -ic` calls the functions of `~/.bashrc`. A marker is printed right before the command (`printf '\036'; `), and only what follows the last marker is shown, so output from the shell's startup files is never shown. Each command's last line is kept in `~/.cache/claude-tmux-sidebar/parts/` and removed with the session. The sidebar reads these options when it opens (#142).

### Changed

- With `@cts_notify off` (the default), a hook in tmux now calls tmux to set the pane options above: once, when a session starts or its status or tool changes, giving up after 0.3 seconds. It still asks tmux nothing about notifications (#141).

## [0.15.0] - 2026-12-08

### Added

- `@cts_line1_left`, `@cts_line1_right`, `@cts_line2_left` and `@cts_line2_right` choose the parts of a Claude row's two lines and their order: the built-in `icon`, `name`, `branch`, `tool`, `age`, `corner`, `detail` and `context`, `none`, and parts of your own, written as the name of another `@` option whose value is a tmux format expanded for each Claude pane (`#[...]` styles work; `#()` runs nothing). For example, a part can show a tag another tool sets with `tmux set -p -t "$TMUX_PANE" @my_tag api` as a badge. Unset, the rows look as before; a place with a word that is not a part keeps its default. The sidebar reads the four options when it opens (#130).
- With both `@cts_line2_left` and `@cts_line2_right` set to `none`, each session takes one line in the list; the cursor, scrolling and clicks follow the shorter rows. While either place has parts, the second line stays as before (#133).

### Changed

- The README says that `@cts_line*` changes what a row shows, that the window index is in the window's heading with the default `@cts_label auto` (in the row itself only with `dir` and `window`), and which text `@cts_color_muted` and `@cts_color_accent` color today (#137).
- On the cursor row, text the theme draws in `@cts_color_muted` (branch, the second line, context usage) is drawn in the default text color, and text drawn in `@cts_color_dim` is drawn in the muted color, so it stays readable on the cursor's grey background and keeps its place below the other text. Other rows are unchanged (#131).

## [0.14.0] - 2026-12-08

### Changed

- The release workflow signs each binary with an SSH key (`<binary>.sig`, namespace `claude-tmux-sidebar-release`), and `scripts/fetch-binary.sh` installs a downloaded binary only when its SHA-256 and `ssh-keygen -Y verify` against the public key in `scripts/allowed_signers` both pass and it reports the version of the checkout (so an older signed binary under a newer release's URL is refused). A binary that fails the check, a missing `.sig`, or a missing or too old `ssh-keygen` (before OpenSSH 8.1) stops the install with an error and does not fall back to `cargo build`; a release without a binary for the platform still builds locally. Releases before this one have no `.sig` (#125).
- The panel of a done or idle session shows Claude Code's session recap in place of the end of the last reply when the recap is newer than that reply, without its trailing hint in parentheses (`(turn off recaps in /config)`, `(disable recaps in /config)`). Without a recap, or after a newer reply, the end of the reply shows as before; waiting and running sessions are unchanged (#127).
- A row's second line shows the title Claude Code gives the pane (`pane_title`, without its leading status mark) in place of the last prompt, since the prompt is often a short "go ahead". A waiting session still shows what it asks for. With no title (none set, the mark alone, Claude Code's placeholder `Claude Code`, or `CLAUDE_CODE_DISABLE_TERMINAL_TITLE`), and for a session outside tmux, the last prompt is shown as before (#123).

## [0.13.0] - 2026-12-02

### Added

- `cts status` prints how many Claude sessions are waiting, running and done (`◆2 ⠹1 ✓3`) for tmux's `status-right`. The running mark turns like the sidebar's spinner, one frame per second, with `status-interval 1`; `--color` colors each count with the `@cts_color_*` options (#116).
- `@cts_notify` (`off` by default, `tmux`, `os` or `all`) notifies you when a session starts waiting for you or is done, unless the client you use shows its window: a tmux message and a bell in its window, or a desktop notification with `osascript` / `notify-send`. The hooks read the value from a file the plugin writes when tmux loads it, so reload the config after a change (#116).
- While the sidebar has the focus, a panel below the list shows the selected session by its status: what Claude asks for while it waits (the tool and its command, file or question); the tool in use and the running subagents with their ages while it runs; and the end of Claude's last reply with the working tree's change summary (`± +128 -14 (3 files)`, `shared` when another session works in the same repository) once it is done. A window without Claude shows its command, directory, branch and changes. The rule above names the row in the color of tmux's pane borders. The panel takes at most a third of the sidebar; without the focus the list keeps the full height. This is on by default, so the focused sidebar looks different after the update; `set -g @cts_preview off` brings back the list alone. `@cts_preview popup` shows the pane's screen in a tmux popup on a key instead (`Space`, set with `@cts_preview_key`) (#117).
- A waiting session's second row shows what Claude asks for (such as `Bash: cargo test`) in place of the last prompt (#117).
- The hooks record the subagents a session runs (from `Agent` calls, `SubagentStop` and `Stop`) in a new optional `tasks` field of the state file (#117).

## [0.12.1] - 2026-11-11

### Changed

- Updated the `unicode-width` (0.2.3) and `rustix` (1.1.6) dependencies (#112, #113).

## [0.12.0] - 2026-11-02

### Changed

- The window you are in is marked by the `@cts_color_active` background (default `colour235`) on its rows, instead of the bar in the left column. Rows now start at the left edge, one column wider (#108).
- When the cursor is on a row of the window you are in, the background is the cursor's and the window index (`2:`) takes the accent color, so the two marks do not hide each other (#108).
- The tree is indented one space per level instead of two. `@cts_indent` sets 0 to 4 spaces per level (#108).
- In the window tree, a window without Claude is a faint `#I:#W` at the window level, like the window headings, instead of a `·` row whose name sat one level deeper (#104).
- Every Claude session takes two lines: the detail line shows even before the first prompt, and a session that has not replied yet shows `0%` context usage. Right after `/compact` the usage is still left blank until the next reply (#105).

## [0.11.0] - 2026-11-02

### Changed

- The window tree of `@cts_label auto` is the default. Set `@cts_label dir` for the flat list of earlier versions (#97).

- `@cts_label auto` shows a tree of sessions, windows and Claude rows, and keeps the directory and branch on each row. In a session with several windows, each window is a heading: `#I:#W` when named by hand, otherwise `#I`. A session with one window has no window heading and reads `session/name` when the window is named; the new `@cts_single_window lines` option gives a named window its own heading instead (#94).
- Session headings lose their `▾`, which looked like a control that folds the list (#94).

## [0.10.0] - 2026-11-02

### Added

- `@cts_label auto` shows a window named by hand as `#I:#W` and keeps the directory and branch for any other, since tmux's automatic name for a Claude Code window is its version number (#89).

### Fixed

- Context usage is right without any setup for models that run with the 1M window by default: Opus 4.7 and later, Sonnet 5 and later, and Haiku 5.5 and later no longer show five times their real usage. The size follows Claude Code's documented rules (#88).

## [0.9.0] - 2026-11-02

### Added

- `claude-tmux-sidebar statusline` records each session's real context window size from Claude Code's status line input. Add one line to your status line script, as the README shows, and usage needs no `@cts_context_windows`; the recorded size goes before that option and the guess (#84).

## [0.8.0] - 2026-11-02

### Added

- `@cts_color_accent`, `@cts_color_cursor`, `@cts_color_muted`, `@cts_color_dim`, `@cts_color_waiting`, `@cts_color_running`, `@cts_color_done`, `@cts_color_warning` and `@cts_color_critical` options set the sidebar's colors as a basic tmux color name, `colourN` or `#rrggbb` (#71). Without them the sidebar looks as before.
- The `@cts_context_windows` option sets the context window size of each model, as space-separated `model=tokens` pairs. A model that runs with the 1M window but has no `[1m]` in its id, such as `claude-opus-5-5` on Claude Code 2.1.316, showed five times its real context usage; list it with its size to fix that. Models the option does not list keep the size guessed so far (#67).
- The `@cts_label` option chooses what each row names: `dir` (the default) shows the directory and branch as before, and `window` shows the tmux window as `#I:#W` (index and name), following a renamed window on the next refresh (#69).
- The `@cts_all_windows` option lists every tmux window when set to `on`: a window without Claude shows as a dim `#I:#W` row that `Enter` and a click go to, and that `n` / `p` skip (#68). A window linked into several sessions is listed once. Unset or `off` keeps the list as before.

### Fixed

- The list scrolls to keep the cursor on screen when its rows do not fit the pane; before, the cursor could move off the bottom and rows there could not be seen or clicked (#78).

## [0.7.5] - 2026-10-28

### Fixed

- A session that started before the update to 0.7.4 shows its branch and context usage again; its hooks keep writing the old format until Claude restarts (#62).

## [0.7.4] - 2026-10-27

### Fixed

- The context usage and branch are read by the sidebar instead of the hooks, so a finished turn's usage shows right away instead of one event late, and the row shows no percentage right after `/compact` instead of the pre-compaction value until the next prompt. A sidebar that was open before the update shows neither until you reopen it.

## [0.7.3] - 2026-10-27

### Fixed

- After `/compact`, a session's context usage is no longer shown at its pre-compaction value until Claude answers again; the row shows no percentage until then.

## [0.7.2] - 2026-10-23

### Fixed

- A subagent waiting for approval keeps the session "waiting" when a background task finishes and its notification reaches the main thread, instead of turning it "running" while the approval dialog is still open.

## [0.7.1] - 2026-10-20

### Fixed

- A session whose turn has ended no longer stays "running" because of a background monitor. Monitors wait for events and some never end, such as the watch Claude Code keeps on a published artifact, which left the session spinning for hours.
- A session waiting for approval or an answer stays "waiting" while other agents keep working: tool events from another subagent or the main thread, and a `Stop` with background tasks still running, no longer turn it "running". Only the agent that asked ends the wait, or a `SubagentStop` when that subagent ends. A subagent's directory, such as its worktree, no longer replaces the session's.
- A turn that ends on an API error turns the session "done" (the `StopFailure` hook) instead of leaving it "running". Run `install.sh --hooks-only` again if you installed the hooks with it.
- A permission prompt answered around six seconds after it appeared no longer turns the running session back to "waiting": the `permission_prompt` notification that Claude Code sends late is ignored once the tool has reported back.
- An MCP server asking for input (the `Elicitation` hook) turns the session "waiting" right away, including a request to open a URL, and the answer (`ElicitationResult`) turns it back to "running". Run `install.sh --hooks-only` again if you installed the hooks with it.
- A session whose permission prompt was denied no longer stays "waiting" until the next prompt: like an Esc interrupt, it turns idle 60 seconds later. A tool that fails after approval turns the session back to "running".

## [0.7.0] - 2026-10-17

### Changed

- A session stays "running" while background subagents, shells or monitors it started are still working, instead of showing "done" as soon as the turn ends. It turns done at the next `Stop` with nothing left running (Claude stops again after a background task reports back). Needs a Claude Code version whose `Stop` hook reports `background_tasks`; older versions behave as before.

## [0.6.0] - 2026-10-17

### Changed

- The cursor wraps around: moving up from the first row goes to the last, and down from the last goes to the first.
- The cursor skips session headings. It stops on Claude sessions, and on the `none` line of a tmux session without one (Enter jumps to that session).

## [0.5.0] - 2026-10-16

### Added

- Each session has a second line with the last prompt you sent and how full the context window is (yellow from 50%, red from 80%). Models with a 1M context window (`[1m]`, Fable, Mythos) are counted against 1M tokens.
- The git branch is shown after the directory.

### Changed

- The window index (`1:api`) is shown only when the tmux session has more than one window.

## [0.4.0] - 2026-10-15

### Added

- `@cts_help` option (`on` / `off`) to hide the key help at the bottom of the sidebar.

### Changed

- The session in the current window is marked with a bar on the left edge, separate from the cursor. The cursor is a background highlight that keeps the row's colors instead of reverse video.
- Rows no longer repeat the status word (`running`, `waiting`, …) that the icon already shows; the right side shows the tool and the elapsed time.
- The "none" placeholder and the key help are easier to read: keys are bold, labels are a lighter gray.

## [0.3.0] - 2026-10-15

### Changed

- The toggle key now focuses the sidebar when it is open but not focused, and closes it only when it already has the focus.
- The README no longer suggests `C-s` as a toggle key, since it is tmux-resurrect's default save key.

## [0.2.1] - 2026-10-15

### Security

- Release binaries carry a build provenance attestation (`gh attestation verify`), and are built without restoring a build cache.
- CI checks dependencies with `cargo deny` (advisories, licenses, sources); Dependabot also updates Cargo dependencies.
- The README recommends pinning a release tag.
- GitHub Actions updated (checkout v7, upload-artifact v7, download-artifact v8, setup-rust-toolchain v2), still pinned by commit SHA.

## [0.2.0] - 2026-10-14

### Changed

- Rewritten in Rust as a single binary. Python and jq are no longer needed at runtime; the binary is downloaded from the GitHub release on first use (or built with `cargo`).
- Development: `cargo xtask ci` runs rustfmt, clippy, tests, shellcheck, shfmt and module size limits.

### Fixed

- Closing the sidebar with `q` now restores the window layout too (the pane used to close before the layout could be restored).

## [0.1.2] - 2026-10-14

### Fixed

- Opening and closing the sidebar no longer shrinks panes over time: closing it restores the layout from before it opened, unless panes were added or removed meanwhile.

## [0.1.1] - 2026-10-14

### Changed

- Opening the sidebar focuses it; closing it (toggle or `q`) returns the focus to the pane you were in.

### Fixed

- The sidebar selection could disagree with the focused pane after jumping to another window and coming back.

## [0.1.0] - 2026-10-14

### Added

- Sidebar listing every tmux session and the Claude Code sessions running in it, with running / waiting / done / idle status.
- Popup list (`prefix + B`) that jumps to the selected pane and closes.
- Jump to the next / previous done or waiting Claude (`prefix + C-n` / `prefix + C-p`, `n` / `p` in the sidebar).
- `AskUserQuestion` shows as waiting.
- TPM support (`set -g @plugin 'torikatsupg/claude-tmux-sidebar'`).
- Claude Code plugin `tmux-sidebar` that registers the status hooks.
- `install.sh` for manual setups, with `--hooks-only` and `--uninstall`.
- Options: `@cts_width`, `@cts_toggle_key` (several keys allowed), `@cts_popup_key`, `@cts_next_key`, `@cts_prev_key`, `@cts_default`, `@cts_lang` (`en` / `ja`), `@cts_hook_index`.

[Unreleased]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.16.0...HEAD
[0.16.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.15.0...v0.16.0
[0.15.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.14.0...v0.15.0
[0.14.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.12.1...v0.13.0
[0.12.1]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.12.0...v0.12.1
[0.12.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.7.5...v0.8.0
[0.7.5]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.7.4...v0.7.5
[0.7.4]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.7.3...v0.7.4
[0.7.3]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.7.2...v0.7.3
[0.7.2]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.7.1...v0.7.2
[0.7.1]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/torikatsupg/claude-tmux-sidebar/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/torikatsupg/claude-tmux-sidebar/releases/tag/v0.1.0
