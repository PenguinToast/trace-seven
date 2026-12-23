//! A publicly installed search is useful only if a possible affordable
//! tool exists in the opponent registration. Never inspect stack order.
use super::office::{Office, pool};
use crate::Seat;

#[test]
fn trust_the_palisade_only_when_the_installed_search_has_no_affordable_answer() {
    let mut t = Office::new();
    t.game.corp.clicks = 3;
    t.game.corp.credits = 10;
    t.game.runner.credits = 5;
    let gate = t.live("palisade", "new");
    let room = t.site(gate);
    let agenda = t.add("send_a_message");
    t.rig("self_modifying_code");
    let gauss = t.top("gauss");
    let installs = |t: &Office| {
        let a = t.pick();
        a.card == t.handle(agenda) && a.server.as_deref() == Some(room.as_str())
    };
    assert!(installs(&t));
    t.opponent = pool(&[("self_modifying_code", 1), ("unity", 1), ("sure_gamble", 8)]);
    assert!(installs(&t));
    t.opponent = pool(&[("self_modifying_code", 1), ("gauss", 1), ("sure_gamble", 8)]);
    let v = t.observe();
    let x = Seat::new(&v, &t.memory, t.context());
    let guard = x.coverage_after(x.server(&room), 10, None);
    assert!(
        !installs(&t),
        "search price {} with {} toll, stopped {}",
        guard.tax,
        guard.toll,
        guard.stop
    );
    t.game.runner.credits = 0;
    assert!(installs(&t));
    t.game.runner.credits = 5;
    let mut tool = t.game.runner.deck.remove(0);
    assert_eq!(tool.uid, gauss);
    tool.faceup = true;
    t.game.runner.discard.push(tool);
    assert!(installs(&t));
}

#[test]
fn self_trash_frees_memory_and_one_search_pays_for_the_same_breaker_on_every_layer() {
    let mut t = Office::listed(&[
        ("self_modifying_code", 1),
        ("conduit", 1),
        ("leech", 1),
        ("gauss", 1),
        ("unity", 1),
        ("sure_gamble", 8),
    ]);
    let gate = t.live("palisade", "new");
    let room = t.site(gate);
    t.rig("self_modifying_code");
    t.rig("conduit");
    t.rig("leech");
    t.top("gauss");
    t.top("unity");
    let quote = |t: &Office| {
        let v = t.observe();
        let x = Seat::new(&v, &t.memory, t.context());
        assert_eq!(v.runner.memory, v.runner.max_memory);
        x.coverage_after(x.server(&room), 0, None)
    };
    // Three credit clicks before a run still cannot fund both the
    // activation and the install from an empty pool.
    t.game.runner.credits = 0;
    assert!(quote(&t).stop);
    t.game.runner.credits = 5;
    let first = quote(&t);
    assert_eq!(
        (first.tax, first.toll, first.paid, first.stop),
        (5., 1, 0, false)
    );
    t.live("palisade", &room);
    assert_eq!(quote(&t).tax, 6.);
    t.live("afshar", &room);
    assert!(quote(&t).stop);
}
