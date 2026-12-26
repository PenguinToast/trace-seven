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

#[test]
fn sustained_flood_with_recirculating_draws_contests_a_defended_room() {
    let mut t = Office::standard();
    t.game.corp.clicks = 1;
    t.game.corp.points = 4;
    t.game.runner.points = 4;
    t.game.runner.credits = 30;
    t.rig("gordian_blade");
    t.live("wall_of_static", "hq");
    t.own = pool(&[
        ("project_vitruvius", 3),
        ("hedge_fund", 39),
        ("wall_of_static", 1),
        ("enigma", 1),
    ]);
    let wall = t.live("enigma", "new");
    let room = t.site(wall);
    t.add("project_vitruvius");
    t.add("project_vitruvius");
    let mut v = t.observe();
    let mut memory = crate::Memory::default();
    for turn in 30..=35 {
        v.turn = turn;
        v.corp_draws = turn as u64;
        memory.knowledge.observe(&v, ARCHITECT, true);
    }
    let stages = |v: &Observation, m: &crate::Memory| {
        let i = crate::decide(v, m, t.context()).unwrap().index;
        v.offers[i].kind == "play" && v.offers[i].server.as_ref() == Some(&room)
    };
    assert!(!stages(&v, &memory), "the normal draws still change HQ");
    v.corp_draws = 55;
    assert!(!stages(&v, &Default::default()), "no sustained pressure");
    assert!(
        stages(&v, &memory),
        "stop banking for an unreachable ideal room"
    );
}

#[test]
fn a_spare_ice_rez_cannot_turn_a_funded_contest_into_endless_banking() {
    let mut t = Office::standard();
    t.game.corp.clicks = 1;
    t.game.corp.credits = 40;
    t.game.corp.points = 6;
    t.game.runner.points = 6;
    t.game.runner.credits = 30;
    t.game.corp.deck.truncate(1);
    t.rig("gordian_blade");
    t.live("wall_of_static", "hq");
    let wall = t.live("enigma", "new");
    let room = t.site(wall);
    t.own = pool(&[
        ("project_vitruvius", 3),
        ("hedge_fund", 39),
        ("wall_of_static", 2),
        ("enigma", 1),
    ]);
    t.add("project_vitruvius");
    t.add("project_vitruvius");
    // Both states can already pay every rez. Comparing the unused
    // Archives defense must not give a basic credit the value of waiting.
    for spare in [false, true] {
        if spare {
            t.put("wall_of_static", "archives");
        }
        let mut v = t.observe();
        let mut memory = crate::Memory::default();
        for turn in 46..=51 {
            v.turn = turn;
            v.corp_draws = turn as u64;
            memory.knowledge.observe(&v, ARCHITECT, true);
        }
        let i = crate::decide(&v, &memory, t.context()).unwrap().index;
        let action = &v.offers[i];
        assert_eq!(action.kind, "play", "spare defense: {spare}");
        assert_eq!(action.server.as_ref(), Some(&room));
    }
}
