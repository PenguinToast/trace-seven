//! tests/ai/comboPlan.test.ts. Each choice consumes the ordinary acting
//! observation, including the menus reached between two action clicks.
use super::office::{Office, pool};
use crate::corp::defense::Guard;
use crate::{ARCHITECT, Memory, Seat};
use trace7_rules::{Action, Kind, Side::Corp, id};

const CI: &str = "cerebral_imaging_infinite_frontiers";
const LABOR: &str = "biotic_labor";
const DIAGNOSTICS: &str = "accelerated_diagnostics";
const COMMITTEE: &str = "efficiency_committee";
const SHIPMENT: &str = "shipment_from_sansan";
const PV: &str = "project_vitruvius";

fn corp(identity: &str) -> Office {
    let mut t = Office::standard();
    t.identity(identity);
    t
}

fn guard(t: &Office, site: &str) -> Guard {
    let v = t.observe();
    let mut memory = Memory::default();
    memory.knowledge.observe(&v, ARCHITECT, true);
    let seat = Seat::new(&v, &memory, t.context());
    seat.guard(seat.server(site), 20)
}

fn archived(t: &Office, name: &str) -> bool {
    t.game.corp.discard.iter().any(|p| p.id.name() == name)
}

#[test]
fn use_the_committee_click_for_shipment_only_after_the_last_basic_advance() {
    let mut t = corp(CI);
    let ec = t.add(COMMITTEE);
    t.add(LABOR);
    t.add(LABOR);
    t.turn(3);
    assert!(t.scored(ec));
    let pv = t.add(PV);
    t.add(SHIPMENT);
    t.next_turn();
    t.turn(3);
    assert_eq!(t.piece(ec).agenda, 2);
    assert!(t.scored(pv));
}

#[test]
fn a_bank_limited_hand_must_not_discard_another_agenda_to_score() {
    let mut t = corp(CI);
    t.game.corp.credits = 5;
    let agenda = t.add(PV);
    for id in [COMMITTEE, LABOR, SHIPMENT, "hedge_fund"] {
        t.add(id);
    }
    t.turn(3);
    assert!(t.in_hq(agenda));
    assert!(t.game.corp.credits >= 9);
    t.next_turn();
    t.turn(3);
    assert!(t.scored(agenda));
    assert!(t.game.corp.credits >= 4);
}

#[test]
fn a_tag_floater_does_not_face_a_hard_stop_or_a_mandatory_toll() {
    let mut t = Office::standard();
    for name in ["data_raven", "hunter", "matrix_analyzer"] {
        t.live(name, "hq");
    }
    t.game.runner.tags = 3;
    let g = guard(&t, "hq");
    assert_eq!(g.toll, 0);
    assert!(g.tax < 1.3, "{}", g.tax);
    t.put("ice_wall", "hq");
    assert!(guard(&t, "hq").stop);
}

#[test]
fn reserve_the_stock_of_advancements_for_the_next_protected_turn() {
    let mut t = corp("weyland_consortium_builder_of_nations");
    t.game.goal = 7;
    let wall = t.live("fire_wall", "new");
    t.game.piece_mut(wall).unwrap().advancement = 4;
    let source = t.live("ice_wall", "rd");
    t.game.piece_mut(source).unwrap().advancement = 3;
    let gov = t.add("government_takeover");
    t.add("red_planet_couriers");
    t.turn(3);
    assert_eq!(t.site(gov), t.site(wall));
    assert_eq!(t.piece(gov).advancement, 2);
    t.next_turn();
    t.turn(3);
    assert!(t.scored(gov));
    assert_eq!(t.piece(wall).advancement + t.piece(source).advancement, 0);
}

#[test]
fn spend_an_agenda_counter_to_replace_it_with_a_fresh_score() {
    let mut t = corp("titan_transnational_investing_in_your_future");
    let first = t.put("project_atlas", "new");
    t.game.piece_mut(first).unwrap().advancement = 3;
    t.apply(Action::Score(first));
    t.settle();
    assert_eq!(t.piece(first).agenda, 1);
    t.top(LABOR);
    let second = t.add("project_atlas");
    t.turn(3);
    assert!(t.scored(second));
    assert_eq!(t.piece(second).agenda, 1);
}

#[test]
fn play_three_operations_after_relocation_without_exposing_an_agenda() {
    let mut t = corp(CI);
    t.add("hasty_relocation");
    t.add(DIAGNOSTICS);
    t.add("global_food_initiative");
    t.turn(3);
    assert!(archived(&t, "hasty_relocation"));
    assert!(archived(&t, DIAGNOSTICS));
    assert!(t.game.corp.credits >= 41);
    assert!(
        t.game
            .corp
            .discard
            .iter()
            .all(|p| p.id.card().kind == Kind::Operation)
    );
}

#[test]
fn enable_a_stop_then_advance_a_second_discounted_layer() {
    let mut t = corp("weyland_consortium_because_we_built_it");
    let gate = t.put("tyrant", "rd");
    assert!(!guard(&t, "rd").stop);
    t.game.piece_mut(gate).unwrap().rezzed = true;
    let belt = t.put("asteroid_belt", "hq");
    t.add("shipment_from_kaguya");
    t.game.corp.identity.credits = 1;
    t.turn(3);
    assert!(archived(&t, "shipment_from_kaguya"));
    assert!(t.piece(gate).advancement >= 1);
    assert!(t.piece(belt).advancement >= 2);
    assert_eq!(t.game.corp.identity.credits, 0);
    assert!(guard(&t, "rd").stop);
}

#[test]
fn retrieve_both_operations_without_deselecting_the_first() {
    let mut t = corp(CI);
    let copies = [t.copy(LABOR), t.copy(LABOR)];
    let uids = copies.each_ref().map(|p| p.uid);
    t.game.corp.discard.extend(copies);
    t.add(COMMITTEE);
    t.add("reclamation_order");
    t.turn(3);
    assert!(uids.iter().all(|&uid| t.in_hq(uid)));
    t.next_turn();
    t.turn(3);
    assert_eq!(t.game.corp.scored[0].id, id(COMMITTEE).unwrap());
}

#[test]
fn empty_the_deck_only_when_three_shipments_can_win_the_game() {
    for copies in [3, 2] {
        let mut t = corp(CI);
        t.game.goal = 7;
        t.game.corp.points = 4;
        t.game.last_runner.attempted = true;
        t.own = pool(&[
            (SHIPMENT, copies),
            ("jackson_howard", 1),
            (DIAGNOSTICS, 1),
            ("power_shutdown", 1),
        ]);
        let agenda = t.add("priority_requisition");
        t.add("power_shutdown");
        t.add(DIAGNOSTICS);
        t.live("jackson_howard", "new");
        let shipped = t.copy(SHIPMENT);
        t.game.corp.discard.push(shipped);
        for _ in 1..copies {
            t.top(SHIPMENT);
        }
        t.turn(3);
        if copies == 3 {
            assert_eq!(t.game.winner, Some(Corp));
            assert!(t.scored(agenda));
        } else {
            assert!(!t.game.corp.deck.is_empty());
        }
    }
}

#[test]
fn rearranged_top_is_a_one_action_intent_and_only_on_the_selected_branch() {
    let mut t = corp(CI);
    t.add("hasty_relocation");
    t.add(DIAGNOSTICS);
    t.add("global_food_initiative");
    let start = t.observe();
    let declined = start
        .offers
        .iter()
        .position(|a| a.kind == "credit")
        .unwrap();
    let branch = crate::memory_after(&start, &t.memory, t.context(), declined).unwrap();
    assert_eq!(branch.arranged_top, None);
    let a = t.act();
    assert_eq!(a.id, id("hasty_relocation").ok());
    let image = serde_json::to_vec(&t.memory).unwrap();
    t.memory = serde_json::from_slice(&image).unwrap();
    assert_eq!(t.memory.arranged_top, Some(t.game.turn));
    let prepared = t.observe();
    let alternative = prepared
        .offers
        .iter()
        .position(|a| a.kind == "credit")
        .unwrap();
    assert_eq!(
        crate::memory_after(&prepared, &t.memory, t.context(), alternative)
            .unwrap()
            .arranged_top,
        None
    );
    let selected = t.act();
    assert_eq!(selected.id, id(DIAGNOSTICS).ok());
    assert_eq!(t.memory.arranged_top, None);
}

#[test]
fn avoid_spending_a_click_filling_hq_slots_that_vanish_when_paying_to_score() {
    let mut t = corp(CI);
    t.game.corp.credits = 8;
    t.game.corp.clicks = 2;
    for card in [LABOR, LABOR, SHIPMENT, SHIPMENT] {
        t.add(card);
    }
    assert_eq!(t.pick().kind, "draw");
    t.add(LABOR);
    assert_eq!(t.pick().kind, "credit");
    t.game.corp.clicks = 3;
    let agenda = t.add(PV);
    t.turn(3);
    assert!(t.scored(agenda));
}

#[test]
fn a_free_double_places_two_counters_even_without_a_click_counter() {
    let mut t = corp(CI);
    let prize = t.put(PV, "new");
    t.put("urtica_cipher", "new");
    t.game.corp.credits = 1;
    t.add(SHIPMENT);
    t.turn(3);
    assert!(t.scored(prize));
    assert!(archived(&t, SHIPMENT));
}

#[test]
fn couriers_collect_advancements_on_a_hosted_installation_once() {
    let mut t = corp("weyland_consortium_builder_of_nations");
    t.game.goal = 6;
    t.game.corp.credits = 10;
    let ice = t.live("ice_wall", "rd");
    let host = t.live("full_immersion_recstudio", "new");
    let site = t.site(host);
    let child = t.put("offworld_office", &site);
    t.game.piece_mut(child).unwrap().host = Some(host);
    t.game.piece_mut(child).unwrap().advancement = 2;
    t.game.piece_mut(ice).unwrap().advancement = 7;
    let prize = t.put("government_takeover", "new");
    t.add("red_planet_couriers");
    t.turn(3);
    assert!(t.scored(prize));
    assert_eq!(t.game.winner, Some(Corp));
    assert_eq!(t.piece(child).advancement, 0);
    assert_eq!(t.piece(ice).advancement, 0);
}

#[test]
fn add_the_fourth_click_to_install_and_move_all_counters_for_a_winning_score() {
    let mut t = corp("weyland_consortium_builder_of_nations");
    t.game.goal = 6;
    t.game.corp.credits = 10;
    let ice = t.live("ice_wall", "rd");
    let asset = t.put("urtica_cipher", "new");
    t.game.piece_mut(ice).unwrap().advancement = 5;
    t.game.piece_mut(asset).unwrap().advancement = 4;
    let prize = t.add("government_takeover");
    t.add("red_planet_couriers");
    t.add(LABOR);
    t.turn(3);
    assert!(t.scored(prize));
    assert_eq!(t.game.winner, Some(Corp));
    assert_eq!(t.piece(ice).advancement + t.piece(asset).advancement, 0);
}

#[test]
fn hold_the_fast_score_until_the_credit_based_limit_can_keep_the_other_agenda() {
    let mut t = corp(CI);
    let prize = t.add(PV);
    t.add("global_food_initiative");
    t.add(LABOR);
    t.game.corp.credits = 7;
    let v = t.observe();
    assert!(Seat::new(&v, &t.memory, t.context()).fast_score().is_none());
    t.game.corp.credits += 1;
    t.turn(3);
    assert!(t.scored(prize));
    assert_eq!(t.game.corp.hand.len(), 1);
}
