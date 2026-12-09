# Contributing

## How it works

One binary, `claude-tmux-sidebar`, does everything; `bin/cts` and `bin/cts-hook` are small shell entry points for it. `scripts/fetch-binary.sh` puts the binary in `bin/` on first run: it downloads it from the GitHub release matching the version (verifying its SHA-256 and its SSH signature against `scripts/allowed_signers`, and that it reports this version; a binary that fails is never installed and is not replaced by a build), or builds it with `cargo` when the release has no binary for the platform. Claude Code skips the hook events that arrive before the binary is ready.

- `claude-tmux-sidebar hook` runs on each Claude Code hook and writes the status, `$TMUX_PANE` and Claude's PID to `~/.cache/claude-tmux-sidebar/<session_id>.json`. `SessionEnd` removes the file, and the session's command-part outputs in `parts/`. In a tmux pane (`TMUX` and `TMUX_PANE` set), when a session starts or its status, tool or pane changes, it also sets `@cts_status`, `@cts_tool` and `@cts_session_id` on the pane, in one `tmux -S <socket>` call made under the session lock and killed after 0.3 seconds; on `SessionEnd` it unsets them with `if-shell -F` only while `@cts_session_id` still names the ending session, so a session started in the same pane by `/clear` keeps its values. Tool names keep only `[A-Za-z0-9_.:-]` and session ids pass `valid_session_id`, so no value can end the tmux command with `;`.
- `claude-tmux-sidebar toggle`, `ensure`, `fix-width`, … control tmux: tmux hooks such as `after-new-window` add a full-height pane on the left of each window and restore its width after layout changes. Closing the sidebar restores the window's layout from before it opened.
- `claude-tmux-sidebar sidebar` draws the list and cleans up state files whose pane or process is gone. It closes itself in a window where only the sidebar is left. It reads the three pane options with the panes it lists and fixes what differs from the state files (values an older hook or a timed-out call did not write, values of a session that ended without its `SessionEnd` hook). Only one sidebar writes: the lowest-numbered pane that sets `@cts_reconciler`, so a sidebar still running an older binary never does.
- Command parts (`@cts_cmd_<name>`) run on a thread of the list (`sidebar::effect::command`), only while the list is on screen, at most 4 at a time. A run starts as `claude-tmux-sidebar detach <@cts_cmd_shell words…> "printf '\036'; <command>"`: `detach` calls `setsid` and execs, because an interactive shell left in the sidebar's process group under its terminal stops itself, and safe Rust cannot call `setsid` in a spawned child. Session values go only into `CTS_*` environment variables. The output after the last `\036` is read without blocking until the 3-second deadline. The run waits for the exit with `waitid(…, NOWAIT)`, kills the process group, and only then reaps the child, so a kill can never reach a reused id. The pid is recorded under the runner's lock in the same step as the spawn, and closing the list (drop, or SIGHUP / SIGTERM on a `signal-hook` thread, since the main loop spins once its pane is gone) kills every recorded pid and group.
- The last output of each run is `parts/<session_id>.<option>` (the status it ran with, then the line), shared by the sidebar, the popup and other clients. A run first takes `parts/<session_id>.<option>.run` (created exclusively, holding an owner token; one older than 5 seconds is renamed aside and taken over), writes its output only while it still holds that token, and removes the claim only if the token is still its own. Lists reload when `parts/` changes. Listing the sessions also removes the outputs of sessions that have no state file.

Statuses come from these Claude Code hooks:

| Status | Hook |
|---|---|
| running | `UserPromptSubmit` / `PreToolUse` / `PostToolUse` / `PostToolUseFailure` / `ElicitationResult`, or `Stop` whose `background_tasks` still has a running task |
| waiting for you | `PermissionRequest` / `Elicitation` / `PreToolUse(AskUserQuestion)` / `Notification(permission_prompt, elicitation_dialog, elicitation_url_dialog)` |
| done | `Stop` with no running background task, `StopFailure` (the turn ended on an API error) |
| idle | `SessionStart`, `Notification(idle_prompt)` (unless background tasks are running) |

Those notifications fire only after a prompt has waited about six seconds, so one can arrive after the prompt was answered. Once a wait ends, they are ignored until the next tool call (`PreToolUse`), `PermissionRequest`, `Elicitation` or prompt you send. A sandboxed command's network request raises no `PermissionRequest`, so the next `PreToolUse` lets its notification through again.

A turn interrupted with Esc, or by denying a permission prompt, fires no `Stop`; `idle_prompt` turns it idle 60 seconds later, even from waiting. Claude Code sends `idle_prompt` only about 60 seconds after Claude finished responding and while no background agent runs, so no prompt is still pending then.

Hooks from subagents carry the parent's `session_id` and an `agent_id`. While a prompt is pending, only the agent that raised it (its tool events, or `SubagentStop` for a subagent) ends the wait; other agents' events, a `Stop` with background tasks still running, and a `UserPromptSubmit` while a subagent waits (a background task's notification; no prompt can be typed over an open dialog) keep it waiting. Only main-thread events update the session's `cwd`.

The state file's `tasks` lists the subagents still running, for the sidebar's preview. Background shells and monitors are not recorded: no hook reports their start, and none their end, so they would only appear at the next `Stop` and stay until the one after. A main-thread `Agent` call adds a foreground subagent under its tool call id; a background launch (`async_launched`) moves it to its agent id. The call's return removes a foreground one and `SubagentStop` removes the one with its `agent_id`. A new prompt, `Stop` and `StopFailure` end the turn, so they drop the foreground ones (an `Agent` call denied or interrupted with Esc fires no return). `Stop` also replaces the background ones with the running subagents among the `background_tasks` it reports, so a background entry whose end was missed lasts until the next `Stop`. The status rules above (`Stop` with a running shell keeps the session running) are unchanged. A new process (`SessionStart` startup / resume) starts empty. Hooks of one session take a lock file next to its state file (`<session_id>.lock`, created exclusively) around reading and writing it, so that parallel hooks do not lose updates; a hook that cannot get it within 1.5 seconds goes on without it, and a lock older than 10 seconds is taken over: it is renamed aside (only one hook's rename succeeds) and put back should it turn out to be fresh. The lock file holds its hook's pid and start time, and a hook removes it only while it still holds that token, so a hook that finishes late never removes another's lock. Removing a session removes its lock too.

## Development

Requires a Rust toolchain (the version is pinned in `rust-toolchain.toml`), [shellcheck](https://www.shellcheck.net) and [shfmt](https://github.com/mvdan/sh).

```sh
cargo xtask ci                   # rustfmt, clippy, tests, shellcheck, shfmt, the fetch-binary.sh test (needs curl and ssh-keygen) and module size limits (what CI runs)
scripts/fetch-binary.sh --build  # build bin/claude-tmux-sidebar from this checkout for a live tmux
scripts/screenshot.sh            # regenerate docs/screenshot.svg (scripts/screenshot.sh ja for the Japanese one)
scripts/demo.sh                  # re-record docs/demo.gif (needs vhs)
```

Code layout (`src/`): pure modules turn values into values, and side effects stay at the edges.

| Module | Role |
|---|---|
| `cli`, `lib`, `main` | argument parsing and dispatch |
| `tmux`, `session::store`, `process` | side effects: the tmux server, state files, other processes (`process` also runs commands with a deadline and holds `detach`) |
| `session::pane_options` | the `@cts_status` / `@cts_tool` / `@cts_session_id` values, the tmux arguments that set and unset them, and which sidebar reconciles (pure) |
| `session::store::outputs` | the command-part outputs and their claims in `parts/` |
| `hook` | hook payload → status transition (`transition` is a pure state machine) |
| `control` | opening / closing sidebars and restoring layouts |
| `sidebar` | the list UI: `update` is a pure `(model, msg) → (model, effects)` function, `view` renders, `effect` runs effects; `parts` and `commands` read the `@cts_line*` and `@cts_cmd_*` options, and `effect::command` runs command parts |
| `listing`, `jump` | grouping in tmux order, next / previous done or waiting session |
| `status` | the counts line for `status-right` |
| `notify` | `@cts_notify`: whether a change is worth notifying and the message (pure), `send` runs it from the hook |

Style rules, enforced by clippy (`Cargo.toml` `[workspace.lints]`, `clippy.toml`) and `cargo xtask ci`: no `unwrap` / `expect` / `panic` / indexing / `as` casts, functions of at most 30 lines, modules of at most 200 lines, and iterator adapters (`map`, `filter`, `fold`) over mutable loops.

## Releasing

1. Open a PR that bumps the version in `Cargo.toml`, `Cargo.lock`, `.claude-plugin/plugin.json` and `.claude-plugin/marketplace.json`, adds the section and compare links to `CHANGELOG.md`, and updates the `#vX.Y.Z` pins in `README.md` and `README.ja.md`.
2. Once it is merged, run the **Release** workflow on `main` (Actions tab, or `gh workflow run release.yml --ref main`). It builds the binaries for macOS and Linux (arm64 / x86_64) with build provenance attestations, signs each binary with the release key (the `release` environment's `RELEASE_SIGNING_KEY`; the public key is `scripts/allowed_signers`), tags `v<version>` and publishes an immutable GitHub release with them. Only the repository owner can run it.
