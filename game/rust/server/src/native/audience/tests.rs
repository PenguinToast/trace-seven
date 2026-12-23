use super::*;

fn viewer(joined: bool) -> Event {
    let mut e = Event::seat("private", "account", "Watcher", Side::Runner, joined);
    e.change.side = None;
    e
}

#[test]
fn remote_tabs_do_not_duplicate_arrival_or_remove_other_replicas() {
    let mut roster = Roster::default();
    let join = viewer(true);
    assert!(roster.apply(1, &join));
    assert!(!roster.apply(1, &join));
    assert!(!roster.apply(2, &join));
    assert!(!roster.apply(1, &viewer(false)));
    assert_eq!(roster.0[&join.change.table].len(), 1);
    assert!(roster.apply(2, &viewer(false)));
    assert!(!roster.apply(2, &viewer(false)));
    assert!(roster.0.is_empty());
}

#[test]
fn taking_a_seat_closes_all_watching_tabs_without_a_duplicate_departure() {
    let mut roster = Roster::default();
    roster.apply(1, &viewer(true));
    roster.apply(2, &viewer(true));
    let seat = Event::seat("private", "account", "Watcher", Side::Runner, true);
    assert!(roster.apply(3, &seat));
    assert!(roster.0.is_empty());
    assert!(!roster.apply(1, &viewer(false)));
    assert!(!roster.apply(2, &viewer(false)));
    let message = seat.message("watch-only");
    let chat = &message["spectatorEvent"];
    assert_eq!(chat["side"], "runner");
    assert_eq!(chat["room"], "watch-only");
    for key in ["account", "private"] {
        assert!(!message.to_string().contains(key));
    }
    assert!(roster.apply(1, &viewer(true)));
}

mod presence;

mod chat;
