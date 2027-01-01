//! tests/ai/grinder.test.ts. Play the actual paid windows, discard and
//! damage decisions so a preferred operation alone cannot satisfy the test.
use super::{
    office::{Office, pool},
    turn_assets::start,
};
use trace7_rules::observation::PickPurpose;
use trace7_rules::{
    Action, DamageType, Phase,
    Side::{Corp, Runner},
    runner,
};

fn office(identity: &str) -> Office {
    let mut t = Office::new();
    t.identity(identity);
    t
}

#[test]
fn leave_the_income_denial_server_unprotected_then_rez_before_turn_start() {
    let mut t = office("jinteki_potential_unleashed");
    let gate = t.put("kakugo", "new");
    let source = t.add("bio_ethics_association");
    t.add("sure_gamble");
    t.turn(1);
    assert_ne!(t.site(gate), t.site(source));
    assert!(!t.piece(source).rezzed);
    let before = t.game.runner.deck.len();
    start(&mut t);
    assert!(t.piece(source).rezzed);
    assert!(t.game.runner.hand.is_empty());
    assert_eq!(t.game.runner.deck.len(), before - 1);
}

#[test]
fn three_clicks_and_three_credits_fund_the_remaining_advance_the_hit_and_one_qualified_operation() {
    // The same paid line works without a damage identity or a list.
    for identity in ["jinteki_personal_evolution", "nbn_making_news"] {
        let mut t = office(identity);
        let ronin = t.put("ronin", "new");
        t.game.piece_mut(ronin).unwrap().advancement = 3;
        for _ in 0..3 {
            t.add("sure_gamble");
        }
        let emp = t.add("neural_emp");
        t.add("genetics_pavilion");
        t.game.last_runner.attempted = true;
        t.game.corp.credits = 3;
        t.turn(3);
        assert_eq!(t.game.winner, Some(Corp));
        assert_eq!(t.game.corp.credits, 0);
        assert!(t.game.corp.discard.iter().any(|p| p.uid == ronin));
        assert!(!t.game.corp.hand.iter().any(|p| p.uid == emp));
    }
}

#[test]
fn museum_recovers_the_damage_engine_and_leaves_the_archives_ambush() {
    let mut t = office("industrial_genomics_growing_solutions");
    let museum = t.live("museum_of_history", "new");
    assert!(t.piece(museum).rezzed);
    let bio = t.copy("bio_ethics_association");
    let shock = t.copy("shock");
    let ids = (bio.uid, shock.uid);
    t.game.corp.discard.extend([bio, shock]);
    for _ in 0..2 {
        start(&mut t);
        // Keep the automatic draw outside the two reference activations.
        let drawn = t.game.corp.hand.pop().unwrap();
        t.game.corp.deck.insert(0, drawn);
        t.next_turn();
    }
    assert!(t.game.corp.deck.iter().any(|p| p.uid == ids.0));
    assert!(t.game.corp.discard.iter().any(|p| p.uid == ids.1));
}

#[test]
fn turn_start_uses_only_the_open_damage_source_without_an_identity_payoff() {
    let mut t = office("nbn_making_news");
    let gate = t.put("kakugo", "new");
    let protected = t.put("bio_ethics_association", &t.site(gate));
    let open = t.put("bio_ethics_association", "new");
    t.add("sure_gamble");
    start(&mut t);
    assert!(t.piece(open).rezzed);
    assert!(!t.piece(protected).rezzed);
    assert_eq!(t.game.runner.hand.len(), 0);
}

#[test]
fn remove_a_missing_breaker_only_if_the_published_recovery_accepts_programs() {
    for source in ["reboot_clone_chip", "reboot_same_old_thing"] {
        let mut t = office("nbn_making_news");
        t.put("kakugo", "rd");
        let mut heap = t.copy("corroder");
        heap.faceup = true;
        t.game.runner.discard.push(heap);
        let operation = t.add("ark_lockdown");
        t.opponent = pool(&[("corroder", 1), (source, 1)]);
        t.turn(1);
        let usable = source == "reboot_clone_chip";
        assert_eq!(!t.in_hq(operation), usable);
        assert_eq!(t.game.runner.discard.is_empty(), usable);
    }
}

#[test]
fn a_selectable_nonlethal_hit_must_leave_the_winning_hq_prize_defended() {
    for cash in [3, 5] {
        let mut t = Office::standard();
        t.identity("chronos_protocol_selective_mind_mapping");
        t.put("enigma", "hq");
        t.add("global_food_initiative");
        let hit = t.add("neural_emp");
        t.game.last_runner.attempted = true;
        t.game.runner.points = 5;
        for _ in 0..3 {
            t.add("sure_gamble");
        }
        t.own = pool(&[
            ("global_food_initiative", 1),
            ("neural_emp", 1),
            ("enigma", 1),
            ("hedge_fund", 8),
        ]);
        t.game.corp.credits = cash;
        t.turn(1);
        assert_eq!(t.in_hq(hit), cash == 3);
        assert!(t.game.corp.credits >= 3);
        assert_eq!(t.game.runner.hand.len(), if cash == 3 { 3 } else { 2 });
    }
}

#[test]
fn a_non_prison_deck_funds_two_taxed_resource_attacks_through_a_sacrifice() {
    let mut t = office("nbn_making_news");
    t.game.this_turn.successful.push("rd".to_owned());
    let leak = t.rig("data_leak_reversal");
    let guard = t.rig("fall_guy");
    t.rig("wireless_net_pavilion");
    t.rig("paparazzi");
    assert_eq!(t.game.runner.tags, 0);
    t.game.corp.credits = 5;
    t.game.corp.clicks = 3;
    t.add("hedge_fund");
    for goal in [2, 1, 0] {
        let a = t.step();
        assert_eq!(
            (a.kind.key(), a.credit_cost),
            if goal == 2 {
                ("play", 5)
            } else {
                ("trash-resource", 4)
            }
        );
        if goal != 2 {
            assert_eq!(a.id.unwrap().name(), "data_leak_reversal");
        }
        t.ai_both_until(32, |t| t.game.phase == Phase::Action);
        assert_eq!(t.game.corp.clicks, goal);
    }
    assert!(t.game.runner.discard.iter().any(|p| p.uid == guard));
    assert!(t.game.runner.discard.iter().any(|p| p.uid == leak));
    assert_eq!(t.game.corp.credits, 1);
}

fn chronos() -> Office {
    office("chronos_protocol_selective_mind_mapping")
}

#[test]
fn remove_the_missing_fracter_before_an_installed_recovery_can_reinstall_it() {
    let mut t = chronos();
    t.put("kakugo", "rd");
    t.add("daily_casts");
    let target = t.add("corroder");
    t.add("gordian_blade");
    let mut heap = t.copy("sure_gamble");
    heap.faceup = true;
    t.game.runner.discard.push(heap);
    t.add("neural_emp");
    t.add("ark_lockdown");
    t.game.last_runner.attempted = true;
    t.opponent = pool(&[
        ("corroder", 1),
        ("gordian_blade", 1),
        ("clone_chip", 3),
        ("sure_gamble", 3),
    ]);
    t.turn(2);
    assert!(t.game.runner.removed.iter().any(|p| p.uid == target));
    assert_eq!(t.game.runner.hand.len(), 2);
}

#[test]
fn install_three_counters_on_an_agenda_then_score_it_to_force_a_negative_grip_limit() {
    let mut t = office("cybernetics_division_humanity_upgraded");
    t.game.runner.core = 4;
    t.add("cerebral_overwriter");
    let chips = t.add("self_destruct_chips");
    t.add("mushin_no_shin");
    t.turn(2);
    assert_eq!(t.piece(chips).advancement, 3);
    assert!(
        t.game
            .servers
            .iter()
            .any(|s| s.root.iter().any(|p| p.uid == chips))
    );
    t.next_turn();
    start(&mut t);
    t.turn(1);
    assert_eq!(runner::grip_limit(&t.game), -1);
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.runner.clicks = 0;
    t.apply(Action::EndTurn);
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn without_a_follow_up_remove_income_instead_of_enabling_drawing_or_heap_install() {
    let mut t = chronos();
    t.put("kakugo", "rd");
    t.game.active = Runner;
    let program = t.add("paperclip");
    let draw = t.add("ive_had_worse");
    let money = t.add("sure_gamble");
    t.add("ark_lockdown");
    t.opponent = pool(&[("paperclip", 1), ("ive_had_worse", 1), ("sure_gamble", 3)]);
    t.game.damage(1, DamageType::Net).unwrap();
    let answer = t.step();
    assert_eq!(answer.pick_purpose, Some(PickPurpose::InspectGrip));
    assert_eq!(answer.answer, Some(true));
    // The one-effect inspection exposes printed alternatives only.
    let menu = t.observe();
    assert_eq!(menu.offers.len(), 3);
    assert!(menu.offers.iter().all(|a| a.card.is_none()
        && a.id.is_some()
        && a.pick_purpose == Some(PickPurpose::DamageTrash)));
    t.settle();
    assert!(t.game.runner.discard.iter().any(|p| p.uid == money));
    for uid in [program, draw] {
        assert!(t.game.runner.hand.iter().any(|p| p.uid == uid));
    }
}

#[test]
fn reserve_a_nonlethal_repeat_for_the_next_selectable_damage_turn() {
    let mut t = chronos();
    t.game.last_runner.attempted = true;
    t.add("neural_emp");
    t.add("neural_emp");
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    t.turn(2);
    assert_eq!(t.game.runner.hand.len(), 2);
    assert_eq!(
        t.game
            .corp
            .hand
            .iter()
            .filter(|p| p.id.name() == "neural_emp")
            .count(),
        1
    );
}

#[test]
fn a_negative_grip_limit_still_matters_when_damage_cannot_flatline() {
    let mut t = office("reboot_echo_memvaults_reality_reimagined");
    t.game.corp.identity.face = 1;
    t.game.corp.credits = 9;
    t.game.runner.core = 5;
    let ordinary = t.add("project_vitruvius");
    let threat = t.add("self_destruct_chips");
    t.turn(4);
    assert!(t.in_hq(ordinary));
    assert!(t.scored(threat));
    assert_eq!(runner::grip_limit(&t.game), -1);
}

#[test]
fn spend_the_conditional_net_hit_when_it_also_depletes_the_stack() {
    let mut t = Office::standard();
    t.identity("jinteki_potential_unleashed");
    t.game.corp.clicks = 1;
    t.game.last_runner.attempted = true;
    let shot = t.add("neural_emp");
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    t.rig("feedback_filter");
    t.game.runner.credits = 3;
    let v = t.observe();
    let seat = crate::Seat::new(&v, &t.memory, t.context());
    let offer = v.offers.iter().find(|a| a.card == t.handle(shot)).unwrap();
    assert_eq!(seat.net_pressure(offer), 0);
    t.game.runner.credits = 0;
    let cap = t.put("genetics_pavilion", "new");
    let before = t.game.runner.deck.len();
    assert_eq!(t.pick().card, t.handle(shot));
    t.ai_both_until(24, |t| t.game.runner.deck.len() < before);
    assert_eq!(t.game.runner.hand.len(), 2);
    t.ai_both_until(24, |t| t.piece(cap).rezzed);
}

#[test]
fn remove_repeatable_mill_before_scoring_if_it_denies_the_next_mandatory_draw() {
    for size in [4, 8] {
        let mut t = Office::standard();
        t.game.corp.deck.truncate(size);
        t.game.corp.credits = 7;
        t.game.corp.clicks = 3;
        t.game.this_turn.successful.push("rd".to_owned());
        t.rig("data_leak_reversal");
        t.game.runner.tags = 1;
        t.add("hostile_takeover");
        t.own = pool(&[("hedge_fund", size as u16), ("hostile_takeover", 1)]);
        let first = t.step();
        assert_eq!(first.kind == "trash-resource", size == 4);
        t.ai_both_until(32, |t| t.game.phase == Phase::Action);
        if size == 8 {
            t.turn(2);
            assert_eq!(t.game.corp.points, 1);
        }
    }
}

#[test]
fn the_first_recurring_shuffle_rescues_the_winning_prize_before_restoring_damage() {
    let mut t = office("nbn_making_news");
    t.live("museum_of_history", "new");
    t.game.goal = 2;
    let hit = t.copy("bio_ethics_association");
    let prize = t.copy("project_atlas");
    let ids = (hit.uid, prize.uid);
    t.game.corp.discard.extend([hit, prize]);
    start(&mut t);
    assert!(t.game.corp.discard.iter().any(|p| p.uid == ids.0));
    assert!(!t.game.corp.discard.iter().any(|p| p.uid == ids.1));
}
