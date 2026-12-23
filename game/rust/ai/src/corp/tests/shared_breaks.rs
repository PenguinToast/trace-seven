//! The same public counters cannot break two different layers. Pricing
//! an entire run also differs from the estimate after the next install.
use super::office::*;
use crate::Seat;

#[test]
fn charge_a_shared_power_pool_once_across_the_existing_and_proposed_layers() {
    let mut t = Office::new();
    let current = t.live("maskirovka", "new");
    let site = t.site(current);
    let proposed = t.add("palisade");
    let ship = t.rig("endurance");
    t.game.piece_mut(ship).unwrap().power = 3;
    t.rig("cleaver");
    let extra = |t: &Office, budget| {
        let v = t.observe();
        let x = Seat::new(&v, &t.memory, t.context());
        let ice = x
            .hand
            .iter()
            .find(|p| Some(&p.uid) == t.handle(proposed).as_ref())
            .unwrap();
        x.added_defense(ice, x.server(&site), budget)
    };
    assert_eq!(extra(&t, 4), 1.);
    assert_eq!(extra(&t, 3), 0.);
    t.game.piece_mut(ship).unwrap().power = 4;
    assert_eq!(extra(&t, 4), 0.);
}

#[test]
fn a_public_heap_swap_changes_the_next_scoring_window_but_not_the_current_rig() {
    let mut t = Office::new();
    let first = t.live("diviner", "new");
    let site = t.site(first);
    t.live("palisade", &site);
    let agenda = t.add("send_a_message");
    let ship = t.rig("endurance");
    t.game.piece_mut(ship).unwrap().power = 2;
    for name in ["gauss", "conduit", "simulchip"] {
        t.rig(name);
    }
    t.game.runner.credits = 1;
    t.next_turn();
    let euler = t.add("euler");
    let check = |t: &Office, public: bool| {
        let v = t.observe();
        let x = Seat::new(&v, &t.memory, t.context());
        let s = x.server(&site);
        let id = t.piece(agenda).id;
        assert_eq!(x.guard(s, 0).tax, 5.);
        assert_eq!(
            x.coverage_after(s, 0, None).tax,
            if public { 1. } else { 5. }
        );
        assert_eq!(x.stage_agenda(Some(id), id.card(), s) == 0, public);
    };
    check(&t, false);
    let mut p = t.game.runner.hand.remove(0);
    assert_eq!(p.uid, euler);
    p.faceup = true;
    t.game.runner.discard.push(p);
    check(&t, true);
}
