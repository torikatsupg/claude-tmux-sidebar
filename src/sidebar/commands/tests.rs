use super::*;
use crate::listing::{Group, GroupName};
use crate::session::Status;
use crate::session::live::Claude;
use crate::sidebar::rows;

fn commands(options: &[(&str, &str)]) -> Commands {
    let names: Vec<String> = options
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .filter(|name| name.starts_with("@cts_cmd_") && !name.ends_with("_interval"))
        .filter(|name| name != SHELL)
        .collect();
    Commands::from_options(&names, |name| {
        options
            .iter()
            .find(|(option, _)| *option == name)
            .map(|(_, value)| (*value).to_owned())
    })
}

fn interval(value: &str) -> Duration {
    let commands = commands(&[("@cts_cmd_x", "true"), ("@cts_cmd_x_interval", value)]);
    commands
        .list
        .first()
        .map(|c| c.interval)
        .unwrap_or_default()
}

// issue-142/AC-7
#[test]
fn issue_142_an_unset_or_empty_shell_is_bin_sh_c() {
    for options in [vec![], vec![(SHELL, "")], vec![(SHELL, "   ")]] {
        assert_eq!(commands(&options).shell, ["/bin/sh", "-c"], "{options:?}");
    }
}

// issue-142/AC-6
#[test]
fn issue_142_the_shell_is_split_on_spaces_without_a_shell() {
    assert_eq!(commands(&[(SHELL, "bash -ic")]).shell, ["bash", "-ic"]);
    assert_eq!(commands(&[(SHELL, "  zsh   -c ")]).shell, ["zsh", "-c"]);
    assert_eq!(
        commands(&[(SHELL, "~/bin/sh '-c'")]).shell,
        ["~/bin/sh", "'-c'"]
    );
}

// issue-142/AC-4
#[test]
fn issue_142_the_interval_is_ten_seconds_unless_set_and_never_below_one() {
    assert_eq!(interval("5"), Duration::from_secs(5));
    assert_eq!(interval(" 30 "), Duration::from_secs(30));
    assert_eq!(interval(""), Duration::from_secs(10));
    assert_eq!(interval("soon"), Duration::from_secs(10));
    assert_eq!(interval("0"), Duration::from_secs(1));
    let unset = commands(&[("@cts_cmd_x", "true")]);
    assert_eq!(
        unset.list.first().map(|c| c.interval),
        Some(Duration::from_secs(10))
    );
}

#[test]
fn a_part_whose_option_is_unset_or_empty_never_runs() {
    let commands = commands(&[("@cts_cmd_a", "echo a"), ("@cts_cmd_b", " ")]);
    let names: Vec<&str> = commands.list.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["@cts_cmd_a"]);
}

// issue-142/AC-1
#[test]
fn issue_142_a_command_is_read_back_as_tmux_stores_it() {
    // What tmux 3.4 prints for `a$1 b$x c\$y d${z} e$_ f$ g"h`.
    let printed = r#"a$1 b\$x c\\$y d\${z} e\$_ f$ g"h"#;
    assert_eq!(
        unescape_dollars(printed),
        r#"a$1 b$x c\$y d${z} e$_ f$ g"h"#
    );
    let example = r#"awk -v id="\$CTS_SESSION_ID" "\$1==id{t=\$2}" ~/.tags.tsv"#;
    assert_eq!(
        unescape_dollars(example),
        r#"awk -v id="$CTS_SESSION_ID" "\$1==id{t=\$2}" ~/.tags.tsv"#
    );
}

fn claude(session_id: &str) -> Claude {
    Claude {
        record: Record {
            session_id: session_id.to_owned(),
            state: Status::Running,
            detail: "Bash".to_owned(),
            cwd: "/src/api".to_owned(),
            pane: "%3".to_owned(),
            transcript: "/t.jsonl".to_owned(),
            ..Record::default()
        },
        pane: None,
        latest: None,
    }
}

fn jobs(claudes: Vec<Claude>) -> Vec<Job> {
    let commands = commands(&[("@cts_cmd_a", "echo a"), ("@cts_cmd_b", "echo b")]);
    let groups = [Group {
        name: GroupName::Session("work".to_owned()),
        claudes,
    }];
    commands.jobs(&rows::rows(&groups))
}

// issue-142/AC-1
#[test]
fn issue_142_every_command_runs_in_every_listed_session_with_a_plain_id() {
    let jobs = jobs(vec![claude("s1"), claude("../x"), claude("s2")]);
    let runs: Vec<(&str, &str)> = jobs
        .iter()
        .map(|j| (j.session_id.as_str(), j.name.as_str()))
        .collect();
    assert_eq!(
        runs,
        [
            ("s1", "@cts_cmd_a"),
            ("s1", "@cts_cmd_b"),
            ("s2", "@cts_cmd_a"),
            ("s2", "@cts_cmd_b")
        ]
    );
}

// issue-142/AC-1
#[test]
fn issue_142_a_run_gets_the_sessions_values_in_its_environment() {
    let first = jobs(vec![claude("s1")]).into_iter().next();
    assert_eq!(first.as_ref().map(|j| j.status.as_str()), Some("running"));
    let env: Vec<(String, String)> = first.map(|j| j.env).unwrap_or_default();
    let expected = [
        ("CTS_SESSION_ID", "s1"),
        ("CTS_STATUS", "running"),
        ("CTS_TOOL", "Bash"),
        ("CTS_CWD", "/src/api"),
        ("CTS_PANE", "%3"),
        ("CTS_TRANSCRIPT", "/t.jsonl"),
    ]
    .map(|(k, v)| (k.to_owned(), v.to_owned()));
    assert_eq!(env, expected);
}
