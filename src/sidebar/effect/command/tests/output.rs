//! Which part of the output counts: the last line with text after the last marker.

use super::super::output as marked;
use super::*;

fn run(exec: &Exec, line: &str) -> Option<String> {
    exec::run(exec, &job("s1", line, &[]), &Untracked)
}

fn fold(chunks: &[&[u8]]) -> Option<Vec<u8>> {
    chunks
        .iter()
        .fold(None, |kept, chunk| marked::after_marker(kept, chunk))
}

#[test]
fn only_what_follows_the_last_marker_counts_across_reads() {
    assert_eq!(fold(&[b"banner\n"]), None);
    assert_eq!(fold(&[b"banner\n\x1e"]), Some(Vec::new()));
    assert_eq!(
        fold(&[b"rc\x1ehi\n", b"there\n"]),
        Some(b"hi\nthere\n".to_vec())
    );
    assert_eq!(
        fold(&[b"\x1eold\n", b"a\x1enew\n"]),
        Some(b"new\n".to_vec())
    );
    let long = vec![b'x'; 5000];
    assert_eq!(fold(&[b"\x1e", &long]).map(|k| k.len()), Some(4096));
    assert_eq!(fold(&[&long, b"\x1eend"]), Some(b"end".to_vec()));
}

#[test]
fn a_marker_the_command_prints_itself_starts_the_output_over() -> io::Result<()> {
    let home = tempdir()?;
    let sh = sh(home.path());
    assert_eq!(
        run(&sh, "printf 'old\\n\\036new\\n'").as_deref(),
        Some("new")
    );
    assert_eq!(run(&sh, "echo kept; printf '\\036'").as_deref(), Some(""));
    Ok(())
}

#[test]
fn without_a_marker_the_part_is_empty() -> io::Result<()> {
    let home = tempdir()?;
    // `echo` stands for a shell that never reaches the command: it prints the text, not the marker.
    let echo = exec(&["/bin/echo"], home.path(), TIMEOUT);
    assert_eq!(run(&echo, "hi").as_deref(), Some(""));
    Ok(())
}

#[test]
fn the_last_line_with_text_counts() {
    assert_eq!(marked::last_line(b"banner\nbadge\n\n  \n"), "badge");
    assert_eq!(marked::last_line(b"a\r\nb\r\n"), "b");
    assert_eq!(marked::last_line(b" spaced \n"), " spaced ");
    assert_eq!(marked::last_line(b"\n\n"), "");
    assert_eq!(marked::last_line(b"caf\xc3\xa9 \xff"), "café \u{fffd}");
}

#[test]
fn a_long_output_is_read_in_part_and_the_command_still_ends() -> io::Result<()> {
    let home = tempdir()?;
    let line = "i=0; while [ $i -lt 2000 ]; do echo line$i; i=$((i+1)); done";
    let out = run(&sh(home.path()), line).unwrap_or_default();
    assert!(out.starts_with("line") && out != "line1999", "{out}");
    Ok(())
}
