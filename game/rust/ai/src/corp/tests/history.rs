use super::office::*;
use crate::{ARCHITECT, Seat};
use trace7_rules::observation::Observation;

#[test]
fn a_stolen_room_stays_unsafe_until_the_bank_or_draw_clock_changes() {
    let mut t = Office::standard();
    t.opponent.clear();
    t.game.turn = 8;
    let first = t.live("n_pot", "new");
    let site = t.site(first);
    t.live("n_pot", &site);
    let agenda = t.put("superconducting_hub", &site);
    t.game.steal(agenda).unwrap();
    t.game.corp.points = t.game.goal - 2;
    t.add("project_ingatan");
    let mut v = t.observe();
    let room = |v: &Observation| {
        let mut context = t.context();
        context.opponent = Some(&t.opponent);
        let seat = Seat::new(v, &t.memory, context);
        let target = &v.hand[0];
        seat.stage_agenda(target.id, target.id.unwrap().card(), seat.server(&site)) > 0
    };
    // Lost rooms are a list of public facts carried by the observation
    // across turns. No inference from subsequent card locations is needed.
    let lost = std::mem::take(&mut v.runner.stolen_from);
    assert!(room(&v));
    assert_eq!(lost.as_slice(), std::slice::from_ref(&site));
    v.runner.stolen_from = lost;
    assert!(!room(&v));
    v.turn += 1;
    assert!(!room(&v));
    v.runner.credits = 1;
    assert!(room(&v));
    v.runner.credits = 30;
    v.corp.deck = 4;
    assert!(room(&v));
}

#[test]
fn hq_pressure_counts_distinct_turns_and_resets_after_a_score_or_gap() {
    let mut t = Office::standard();
    t.add("project_ingatan");
    t.add("offworld_office");
    let mut v = t.observe();
    let mut count = |v: &Observation| {
        t.memory.knowledge.observe(v, ARCHITECT, true);
        t.memory.knowledge.flood_turns()
    };
    assert_eq!(count(&v), 1);
    assert_eq!(count(&v), 1);
    v.turn += 1;
    assert_eq!(count(&v), 2);
    v.corp.points += 2;
    assert_eq!(count(&v), 1);
    let agenda = v.hand.pop().unwrap();
    v.turn += 1;
    count(&v);
    v.turn += 1;
    v.hand.push(agenda);
    assert_eq!(count(&v), 1);
}
