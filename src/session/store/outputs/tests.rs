use std::fs::File;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use tempfile::tempdir;

use super::claim::take_over;
use super::*;
use crate::session::Record;
use crate::session::store;

const TAG: &str = "@cts_cmd_tag";

fn files(state_dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir(state_dir))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn an_output_keeps_the_status_and_one_line_privately() -> io::Result<()> {
    let state = tempdir()?;
    write(state.path(), "s1", TAG, ["running", "#[bg=cyan] api "])?;
    let output = read(state.path(), "s1", TAG);
    assert_eq!(output.as_ref().map(|o| o.status.as_str()), Some("running"));
    assert_eq!(output.map(|o| o.text), Some("#[bg=cyan] api ".to_owned()));
    let mode = fs::metadata(state.path().join("parts/s1.cts_cmd_tag"))?
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(
        fs::metadata(dir(state.path()))?.permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(read(state.path(), "s2", TAG), None);
    Ok(())
}

// issue-142/AC-4
#[test]
fn issue_142_only_one_list_claims_a_run_until_it_is_released() -> io::Result<()> {
    let state = tempdir()?;
    let token = claim(state.path(), "s1", TAG).unwrap_or_default();
    assert!(claim(state.path(), "s1", TAG).is_none());
    assert!(claim(state.path(), "s2", TAG).is_some());
    release(state.path(), "s1", TAG, &token);
    assert!(claim(state.path(), "s1", TAG).is_some());
    Ok(())
}

fn age(path: &Path) -> io::Result<()> {
    let old = SystemTime::now() - Duration::from_secs(10);
    File::options().write(true).open(path)?.set_modified(old)
}

#[test]
fn a_claim_left_by_a_dead_list_is_taken_over_once() -> io::Result<()> {
    let state = tempdir()?;
    let run = state.path().join("parts/s1.cts_cmd_tag.run");
    assert!(claim(state.path(), "s1", TAG).is_some());
    assert!(claim(state.path(), "s1", TAG).is_none());
    age(&run)?;
    assert!(claim(state.path(), "s1", TAG).is_some());
    assert!(claim(state.path(), "s1", TAG).is_none());
    assert_eq!(files(state.path()), ["s1.cts_cmd_tag.run"]);
    Ok(())
}

#[test]
fn a_claim_taken_over_is_no_longer_held_and_its_release_leaves_the_new_one() -> io::Result<()> {
    let state = tempdir()?;
    let run = state.path().join("parts/s1.cts_cmd_tag.run");
    let lost = claim(state.path(), "s1", TAG).unwrap_or_default();
    age(&run)?;
    let taken = claim(state.path(), "s1", TAG).unwrap_or_default();
    assert_ne!(lost, taken);
    assert!(!holds(state.path(), "s1", TAG, &lost));
    release(state.path(), "s1", TAG, &lost);
    assert!(holds(state.path(), "s1", TAG, &taken));
    release(state.path(), "s1", TAG, &taken);
    assert!(!run.exists());
    Ok(())
}

#[test]
fn only_one_takes_a_stale_claim_over_and_a_fresh_one_stays() -> io::Result<()> {
    let state = tempdir()?;
    let run = state.path().join("parts/s1.cts_cmd_tag.run");
    assert!(claim(state.path(), "s1", TAG).is_some());
    assert!(!take_over(&run));
    assert!(run.exists());
    age(&run)?;
    assert!(take_over(&run));
    assert!(!take_over(&run));
    assert!(files(state.path()).is_empty());
    Ok(())
}

#[test]
fn ids_and_names_that_are_not_plain_have_no_file() -> io::Result<()> {
    let state = tempdir()?;
    for (id, name) in [("../x", TAG), ("", TAG), ("s1", "@../x"), ("s1", "@a.b")] {
        assert!(write(state.path(), id, name, ["idle", "x"]).is_err());
        assert!(claim(state.path(), id, name).is_none());
        assert_eq!(read(state.path(), id, name), None);
    }
    assert!(files(state.path()).is_empty());
    Ok(())
}

#[test]
fn outputs_go_with_their_session() -> io::Result<()> {
    let state = tempdir()?;
    let record = |id: &str| Record {
        session_id: id.to_owned(),
        ..Record::default()
    };
    store::write(state.path(), &record("s1"))?;
    store::write(state.path(), &record("s2"))?;
    for id in ["s1", "s2", "s3"] {
        write(state.path(), id, TAG, ["idle", "x"])?;
    }
    sweep(state.path());
    assert_eq!(files(state.path()), ["s1.cts_cmd_tag", "s2.cts_cmd_tag"]);
    store::remove_session(&store::path(state.path(), "s1"));
    assert_eq!(files(state.path()), ["s2.cts_cmd_tag"]);
    Ok(())
}
