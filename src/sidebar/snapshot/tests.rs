use super::*;
use crate::tmux::pane::fixture::pane;

fn sidebar(id: u32) -> Pane {
    Pane {
        sidebar: true,
        ..pane(id, 0)
    }
}

#[test]
fn a_lone_or_newer_sidebar_is_redundant() {
    let me = sidebar(5);
    assert!(from_parts(vec![], std::slice::from_ref(&me), Some(me.id), false).redundant);
    assert!(
        from_parts(
            vec![],
            &[sidebar(4), me.clone(), pane(1, 0)],
            Some(me.id),
            false
        )
        .redundant
    );
    assert!(!from_parts(vec![], &[me.clone(), pane(1, 0)], Some(me.id), false).redundant);
}

#[test]
fn a_sidebar_is_focused_only_with_the_focus_on_a_shown_window() {
    let focused =
        |me: Pane| from_parts(vec![], &[me.clone(), pane(1, 0)], Some(me.id), false).focused;
    let active = Pane {
        active: true,
        ..sidebar(5)
    };
    assert!(focused(active.clone()));
    assert!(!focused(sidebar(5)));
    assert!(!focused(Pane {
        window_active: false,
        ..active.clone()
    }));
    assert!(!focused(Pane {
        attached: false,
        ..active
    }));
}

#[test]
fn popups_never_count_as_active_or_redundant() {
    let origin = Pane {
        active: true,
        ..pane(1, 0)
    };
    let snapshot = from_parts(vec![], std::slice::from_ref(&origin), Some(origin.id), true);
    assert!(!snapshot.sidebar_active && !snapshot.redundant && snapshot.focused);
    assert_eq!(snapshot.focus.map(|p| p.id), Some(origin.id));
}

#[test]
fn a_sidebar_is_shown_in_the_current_window_of_an_attached_session_even_without_the_focus() {
    let shown = |me: Pane| from_parts(vec![], &[me.clone(), pane(1, 0)], Some(me.id), false).shown;
    assert!(shown(sidebar(5)));
    assert!(!shown(Pane {
        window_active: false,
        ..sidebar(5)
    }));
    assert!(!shown(Pane {
        attached: false,
        ..sidebar(5)
    }));
    let origin = pane(1, 0);
    assert!(from_parts(vec![], std::slice::from_ref(&origin), Some(origin.id), true).shown);
}
