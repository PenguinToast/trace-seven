use super::*;

#[test]
fn only_scoring_loads_the_printed_agenda_reserve() {
    for (print, n) in [
        ("project_wotan", 3),
        ("geothermal_fracking", 2),
        ("firmware_updates", 3),
        ("high_risk_investment", 1),
        ("house_of_knives", 3),
        ("voting_machine_initiative", 3),
        ("sensor_net_activation", 1),
        ("armored_servers", 1),
        ("timely_public_release", 1),
    ] {
        let mut b = board();
        let scored = score(&mut b, print, 0);
        assert_eq!(piece(&b, scored).agenda, n, "{print}");
        let stolen = steal(&mut b, print);
        assert!(has(&b.game.runner.scored, stolen));
        assert_eq!(piece(&b, stolen).agenda, 0, "{print}");
    }
}

#[test]
fn unpreventable_assassination_bypasses_fall_guy() {
    let mut b = board();
    let guard = install(&mut b, "fall_guy", "");
    let target = install(&mut b, "kati_jones", "");
    score(&mut b, "character_assassination", 0);
    choose(&mut b, target);
    assert!(has(&b.game.runner.discard, target));
    assert!(installed(&b, guard));
}

#[test]
fn the_construct_can_prevent_drone_damage_to_a_program_but_cannot_pay_its_steal_cost() {
    let mut b = board();
    let guard = install(&mut b, "sacrificial_construct", "");
    let target = install(&mut b, "corroder", "");
    score(&mut b, "sds_drone_deployment", 0);
    if offered(&b, target) {
        choose(&mut b, target);
    }
    choose(&mut b, target);
    assert!(installed(&b, target));
    assert!(has(&b.game.runner.discard, guard));
    let second = install(&mut b, "sacrificial_construct", "");
    let stolen = steal(&mut b, "sds_drone_deployment");
    if offered(&b, target) {
        choose(&mut b, target);
    }
    assert!(has(&b.game.runner.scored, stolen));
    assert!(has(&b.game.runner.discard, target));
    assert!(installed(&b, second));
}

#[test]
fn both_informant_and_ordinary_tags_affect_advancement_and_income() {
    let mut b = board();
    let target = install(&mut b, "freedom_of_information", "new");
    let base = b.game.requirement(piece(&b, target));
    let host = install(&mut b, "kati_jones", "");
    hand(&mut b, "mca_informant");
    passes(&mut b);
    b.card("mca_informant");
    if offered(&b, host) {
        choose(&mut b, host);
    }
    passes(&mut b);
    b.game.runner.tags = 1;
    assert_eq!(b.game.requirement(piece(&b, target)), base - 2);
    act(&mut b, Corp);
    b.game.corp.clicks = 3;
    hold_agendas(&mut b, "escalate_vitriol", 1, 0);
    let before = b.game.corp.credits;
    b.card("escalate_vitriol");
    assert_eq!(b.game.corp.credits, before + 2);
}

#[test]
fn both_quarantines_round_each_runner_bid_down_separately() {
    let mut b = board();
    hold_agendas(&mut b, "net_quarantine", 2, 0);
    for _ in 0..2 {
        live(&mut b, "hunter", "hq");
    }
    act(&mut b, Runner);
    b.run("hq");
    for bid in [3, 4] {
        passes(&mut b);
        let before = b.game.corp.credits;
        bids(&mut b, 0, bid);
        assert_eq!(b.game.corp.credits, before + 2 * (bid / 2));
    }
}

#[test]
fn choosing_to_search_requires_taking_a_card_if_the_search_is_unrestricted() {
    for print in ["the_future_is_now", "off_the_books"] {
        let mut b = board();
        let chosen = top(&mut b, "ipo");
        let source = score(&mut b, print, 1);
        if print == "off_the_books" {
            end(&mut b);
            boolean(&mut b, true);
        }
        assert!(offered(&b, chosen));
        assert!(b.offers().iter().all(|a| a["card"].is_string()));
        choose(&mut b, chosen);
        assert!(has(&b.game.corp.hand, chosen));
        assert_eq!(piece(&b, source).agenda, 0);
    }
}

#[test]
fn azef_requires_an_unprotected_way_to_pay_before_scoring() {
    let mut b = board();
    let agenda = agenda(&mut b, "azef_protocol", "new");
    let guard = live(&mut b, "architect", "rd");
    assert!(!b.game.actions().contains(&Action::Score(agenda)));
    let cost = install(&mut b, "architect", "hq");
    hand(&mut b, "sure_gamble");
    hand(&mut b, "diesel");
    exact(&mut b, Action::Score(agenda));
    assert!(!offered(&b, guard));
    if offered(&b, cost) {
        choose(&mut b, cost);
    }
    assert!(installed(&b, guard));
    assert!(has(&b.game.corp.discard, cost));
    assert!(has(&b.game.corp.scored, agenda));
    assert!(b.game.runner.hand.is_empty());
}

#[test]
fn protected_ice_provides_no_follow_up_for_either_score_effect() {
    for print in ["kimberlite_field", "standoff"] {
        let mut b = board();
        let guard = live(&mut b, "architect", "rd");
        let sacrifice = install(&mut b, "corroder", "");
        let other = install(&mut b, "daily_casts", "");
        score(&mut b, print, 0);
        assert!(!offered(&b, guard));
        if print == "standoff" {
            choose(&mut b, sacrifice);
        }
        assert!(!offered(&b, guard));
        if b.game.phase != Phase::Action {
            decline(&mut b);
        }
        assert!(installed(&b, guard));
        assert_eq!(has(&b.game.runner.discard, sacrifice), print == "standoff");
        assert_eq!(installed(&b, sacrifice), print != "standoff");
        assert!(installed(&b, other));
        assert_eq!(b.game.corp.credits, 30);
    }
}
