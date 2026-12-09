use super::*;
use crate::sidebar::parts::Parts;

/// `model` with the `@cts_line*` options set to `options`.
fn configured(model: Model, options: &[(&str, &str)]) -> Model {
    let parts = Parts::from_options(|name| {
        options
            .iter()
            .find(|(option, _)| *option == name)
            .map(|(_, value)| (*value).to_owned())
    });
    Model { parts, ..model }
}

/// `claude` whose pane expands the `@` parts to `values`.
fn valued(mut claude: Claude, values: &[&str]) -> Claude {
    claude.pane = claude.pane.map(|p| Pane {
        parts: values.iter().map(|&v| v.to_owned()).collect(),
        ..p
    });
    claude
}

fn waiting(values: &[&str]) -> Claude {
    let claude = Claude {
        record: record(Status::Waiting, "Edit"),
        pane: Some(pane(1, 2)),
        latest: None,
    };
    valued(claude, values)
}

fn rows(model: &Model) -> (String, String) {
    let screen = screen(model, &EN);
    let row = |i: usize| screen.get(i).cloned().unwrap_or_default();
    (row(3), row(4))
}

const DEFAULT_ROWS: [&str; 2] = [
    "✓ api feat/rows                2s ",
    "└ fix the failing sidebar te… 42% ",
];

// issue-130/AC-1
#[test]
fn issue_130_unset_or_spelled_out_default_places_draw_as_before() {
    let unset = configured(model_of(busy_claude(1, Some(84_000)), false), &[]);
    let spelled = configured(
        model_of(busy_claude(1, Some(84_000)), false),
        &[
            ("@cts_line1_left", "icon name branch"),
            ("@cts_line1_right", "tool age"),
            ("@cts_line2_left", "corner detail"),
            ("@cts_line2_right", "context"),
        ],
    );
    for model in [unset, spelled] {
        let (first, second) = rows(&model);
        assert_eq!([first.as_str(), second.as_str()], DEFAULT_ROWS);
    }
}

// issue-130/AC-2
#[test]
fn issue_130_a_line1_left_without_branch_hides_the_branch() {
    let model = configured(
        model_of(busy_claude(1, Some(84_000)), false),
        &[("@cts_line1_left", "icon name")],
    );
    assert_eq!(rows(&model).0, "✓ api                          2s ");
}

// issue-130/AC-3
#[test]
fn issue_130_line1_right_follows_the_given_order() {
    let model = configured(
        model(Status::Waiting, "Edit", false),
        &[("@cts_line1_right", "age tool")],
    );
    assert_eq!(rows(&model).0, "◆ api                     2s Edit ");
}

// issue-130/AC-4
#[test]
fn issue_130_none_empties_a_place_and_an_empty_value_is_unset() {
    let model = configured(
        model_of(busy_claude(1, Some(84_000)), false),
        &[("@cts_line2_right", "none"), ("@cts_line1_left", "")],
    );
    let (first, second) = rows(&model);
    assert_eq!(first, DEFAULT_ROWS[0]);
    assert_eq!(second, "└ fix the failing sidebar test p… ");
}

// issue-130/AC-5
#[test]
fn issue_130_only_a_place_with_a_bad_word_falls_back_to_its_default() {
    for bad in ["icon bogus", "none icon", "icon @bad!name", "icon @"] {
        let model = configured(
            model_of(busy_claude(1, Some(84_000)), false),
            &[("@cts_line1_left", bad), ("@cts_line2_left", "detail")],
        );
        let (first, second) = rows(&model);
        assert_eq!(first, DEFAULT_ROWS[0], "{bad}");
        assert_eq!(second, "fix the failing sidebar test… 42% ", "{bad}");
    }
}

// issue-130/AC-9
#[test]
fn issue_130_an_empty_part_takes_its_spaces_with_it() {
    let model = configured(
        model_of(waiting(&["", "x"]), false),
        &[
            ("@cts_line1_left", "icon @a name"),
            ("@cts_line1_right", "tool @b @a age"),
        ],
    );
    assert_eq!(rows(&model).0, "◆ api                   Edit x 2s ");
}

// issue-130/AC-10
#[test]
fn issue_130_custom_parts_are_empty_without_a_pane() {
    let options = [("@cts_line1_left", "icon @tag name branch")];
    let mut claude = valued(busy_claude(1, Some(84_000)), &["T"]);
    let shown = configured(model_of(claude.clone(), false), &options);
    assert_eq!(rows(&shown).0, "✓ T api feat/rows              2s ");
    claude.pane = None;
    let model = configured(model_of(claude, false), &options);
    assert_eq!(rows(&model).0, DEFAULT_ROWS[0]);
}

// issue-130/AC-11
#[test]
fn issue_130_a_long_right_place_leaves_twelve_cells_and_cuts_from_its_end() {
    let model = configured(
        model_of(waiting(&["abcdefghijklmnop"]), false),
        &[("@cts_line1_right", "@long tool age")],
    );
    assert_eq!(rows(&model).0, "◆ api      abcdefghijklmnop Edit… ");
}

// issue-130/AC-11
#[test]
fn issue_130_a_branch_without_four_cells_is_dropped_whole() {
    let model = configured(
        model_of(valued(busy_claude(1, None), &["xy"]), false),
        &[("@cts_line1_left", "icon name @tag branch")],
    );
    let row = |width| lines(&model, &EN, width, model.height).get(3).map(text);
    assert_eq!(row(17).as_deref(), Some("✓ api xy fea… 2s "));
    assert_eq!(row(16).as_deref(), Some("✓ api xy     2s "));
}

mod command;
mod moved;
mod narrow;
mod one_line;
mod style;
