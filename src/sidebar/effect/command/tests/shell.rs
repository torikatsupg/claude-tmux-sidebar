//! The shell a command runs in, what it gets, and which line of its output counts.

use super::*;

fn run(exec: &Exec, line: &str, env: &[(&str, &str)]) -> Option<String> {
    exec::run(exec, &job("s1", line, env), &Untracked)
}

/// What `shell` (started with `-ic`, detached as the sidebar does) shows for each of `lines`, with an rc
/// file `rc` in a new home.
fn interactive(shell: &str, rc: &str, lines: &[&str]) -> io::Result<Vec<Option<String>>> {
    let home = tempdir()?;
    fs::write(
        home.path().join(rc),
        "echo banner\nf() { echo hi; }\nprintf 'no newline'\n",
    )?;
    let home_var = home.path().to_string_lossy().into_owned();
    let exec = Exec {
        launcher: detach()?,
        ..exec(&[shell, "-ic"], home.path(), TIMEOUT)
    };
    let env = [("HOME", home_var.as_str()), ("ZDOTDIR", home_var.as_str())];
    Ok(lines.iter().map(|line| run(&exec, line, &env)).collect())
}

const SHOWN: [&str; 4] = ["f", "echo hi", "true", "echo; echo"];
const EXPECTED: [Option<&str>; 4] = [Some("hi"), Some("hi"), Some(""), Some("")];

fn as_strs(shown: &[Option<String>]) -> Vec<Option<&str>> {
    shown.iter().map(Option::as_deref).collect()
}

// issue-142/AC-6
#[test]
fn issue_142_bash_ic_calls_a_bashrc_function_and_shows_nothing_the_bashrc_prints() -> io::Result<()>
{
    let shown = interactive("bash", ".bashrc", &SHOWN)?;
    assert_eq!(as_strs(&shown), EXPECTED);
    let home = tempdir()?;
    let plain = exec(&["bash", "-c"], home.path(), TIMEOUT);
    assert_eq!(
        run(&plain, "f() { echo hi; }; f", &[]).as_deref(),
        Some("hi")
    );
    Ok(())
}

// issue-142/AC-6
#[test]
fn issue_142_zsh_ic_shows_nothing_the_zshrc_prints() -> io::Result<()> {
    // zsh is not on every machine that runs the tests (Linux runners); macOS has it.
    if !Path::new("/bin/zsh").exists() {
        return Ok(());
    }
    let shown = interactive("/bin/zsh", ".zshrc", &SHOWN)?;
    assert_eq!(as_strs(&shown), EXPECTED);
    Ok(())
}

// issue-142/AC-7
#[test]
fn issue_142_the_default_shell_is_bin_sh() -> io::Result<()> {
    let home = tempdir()?;
    assert_eq!(
        run(&sh(home.path()), "echo \"$0\"", &[]).as_deref(),
        Some("/bin/sh")
    );
    Ok(())
}

#[test]
fn a_detached_command_leads_a_session_and_its_group_without_a_terminal() -> io::Result<()> {
    let home = tempdir()?;
    let detached = Exec {
        launcher: detach()?,
        ..sh(home.path())
    };
    let line = r#"[ "$(ps -o pgid= -p $$ | tr -d ' ')" = "$$" ] && ! (: </dev/tty) 2>/dev/null && echo alone"#;
    assert_eq!(run(&detached, line, &[]).as_deref(), Some("alone"));
    Ok(())
}

#[test]
fn values_reach_the_command_only_as_environment_variables() -> io::Result<()> {
    let home = tempdir()?;
    let cwd = "/src/$(echo pwned)`echo x`; echo y";
    let line = "printf '%s\\n' \"$CTS_CWD\"";
    let out = run(&sh(home.path()), line, &[("CTS_CWD", cwd)]);
    assert_eq!(out.as_deref(), Some(cwd));
    Ok(())
}

#[test]
fn a_command_runs_in_home_without_tmux_pane() -> io::Result<()> {
    let home = tempdir()?;
    let exec = sh(home.path());
    let job = job("s1", "pwd", &[]);
    let Some(command) = exec::command(&exec, &job) else {
        return Err(io::Error::other("no command"));
    };
    let removed = command
        .get_envs()
        .any(|(name, value)| name == "TMUX_PANE" && value.is_none());
    assert!(removed);
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(args, ["-c", "printf '\\036'; pwd"]);
    assert_eq!(command.get_current_dir(), Some(home.path()));
    Ok(())
}
