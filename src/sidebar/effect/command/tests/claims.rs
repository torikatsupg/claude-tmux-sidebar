//! A run whose claim another list took over.

use super::*;

#[test]
fn a_run_that_lost_its_claim_writes_nothing_and_leaves_the_new_claim() -> io::Result<()> {
    let home = tempdir()?;
    let runner = Runner::start(sh(home.path()), home.path().to_owned());
    let slow = job("s1", "sleep 0.5; echo mine", &[]);
    runner.send(vec![slow.clone()]);
    let run = home.path().join("parts/s1.cts_cmd_x.run");
    let claimed = eventually(Duration::from_secs(2), || {
        fs::read_to_string(&run)
            .ok()
            .filter(|token| !token.is_empty())
    });
    assert!(claimed.is_some());
    fs::write(&run, "another-list")?;
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(outputs::read(home.path(), "s1", &slow.name), None);
    assert_eq!(fs::read_to_string(&run)?, "another-list");
    Ok(())
}
