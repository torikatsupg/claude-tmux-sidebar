//! The fields of the `@` row parts in the `list-panes` format.

use super::*;

// issue-130/AC-6
#[test]
fn issue_130_each_custom_part_gets_a_field_read_for_each_pane() {
    let names = ["@my_badge".to_owned(), "@my-tag".to_owned()];
    let format = format(&names);
    assert!(
        format.ends_with("#{s/[\t\n]/ /;E:@my_badge}\t#{s/[\t\n]/ /;E:@my-tag}\t#{window_name}"),
        "{format}"
    );
    assert!(format.starts_with(FORMAT.trim_end_matches("#{window_name}")));
    let panes = parse_with(
        "%1\twork\t2\t0\t@4\t\t1\t0\t1\t3\t1\tnvim\t/src\t\t1\t\t\t\t#[fg=red]api\t\tvim\n\
         %2\twork\t2\t1\t@4\t\t0\t0\t1\t3\t1\tzsh\t/\t\t0\t\t\t\t\tx y\ta\tb",
        2,
    );
    let parts: Vec<_> = panes.iter().map(|p| p.parts.clone()).collect();
    assert_eq!(parts, [["#[fg=red]api", ""], ["", "x y"]]);
    let names: Vec<_> = panes.iter().map(|p| p.window_name.as_str()).collect();
    assert_eq!(names, ["vim", "a\tb"]);
}
