//! Being tagged, counting effective tags and removing physical tokens are
//! three distinct operations, including when the cost spends the last token.
use super::*;

fn informer() -> Board {
    let mut b = fixture();
    let host = install(&mut b, "kati_jones", "");
    let op = hand(&mut b, "mca_informant");
    granted(&mut b, op, &[host]);
    assert_eq!(piece(&b, op).host, Some(host));
    b.game.corp.clicks = 3;
    b.game.corp.credits = 20;
    b.game.phase = Phase::Action;
    b.game.side = Corp;
    b
}

#[test]
fn hosted_tag_counts_toward_thresholds_advancement_and_net_damage() {
    let mut b = informer();
    let wall = install(&mut b, "ice_wall", "rd");
    b.game.runner.tags = 1;
    play(&mut b, "shipment_from_vladisibirsk");
    for _ in 0..4 {
        if !b.game.actions().contains(&Action::Select(wall)) {
            break;
        }
        select(&mut b, wall);
    }
    assert_eq!(piece(&b, wall).advancement, 4);
    play(&mut b, "psychographics");
    assert!(!b.game.actions().contains(&Action::CorpChoice(
        crate::corp_extra::orders::Choice::Amount(3)
    )));
    amount(&mut b, 2);
    if b.game.actions().contains(&Action::Select(wall)) {
        select(&mut b, wall);
    }
    assert_eq!(piece(&b, wall).advancement, 6);
    let grip = b.game.runner.hand.len();
    play(&mut b, "mindscaping");
    boolean(&mut b, false);
    assert_eq!(b.game.runner.hand.len(), grip - 2);
    assert_eq!(b.game.runner.tags, 1);
}

#[test]
fn hosted_tags_cannot_pay_for_operations_or_an_install_bonus() {
    let mut b = informer();
    install(&mut b, "ice_wall", "hq");
    super::super::roots::finish(&mut b);
    for print in ["backroom_machinations", "unleash", "end_of_the_line"] {
        let op = hand(&mut b, print);
        denied(&mut b, op);
        b.game.runner.tags = 1;
        assert!(playable(&b, op), "{print}");
        b.game.runner.tags = 0;
    }
    let agenda = hand(&mut b, "project_atlas");
    play(&mut b, "greasing_the_palm");
    install_from_offer(&mut b, agenda);
    assert!(!b.game.actions().contains(&Action::Answer(true)));
    assert_eq!(piece(&b, agenda).advancement, 0);
}

#[test]
fn enforcement_spends_only_counters_then_checks_whether_the_runner_is_still_tagged() {
    for source in ["mca", "paparazzi", "neither"] {
        let mut b = if source == "mca" {
            informer()
        } else {
            fixture()
        };
        if source == "paparazzi" {
            install(&mut b, "paparazzi", "");
        }
        let stolen = scored(&mut b, Runner, "hostile_takeover");
        b.game.runner.tags = 1;
        play(&mut b, "ip_enforcement");
        assert!(!b.game.actions().contains(&Action::CorpChoice(
            crate::corp_extra::orders::Choice::Amount(2)
        )));
        amount(&mut b, 1);
        install_from_offer(&mut b, stolen);
        assert_eq!(b.game.runner.tags, 0, "{source}");
        assert_eq!(
            piece(&b, stolen).advancement,
            i16::from(source != "neither"),
            "{source}"
        );
    }
}

#[test]
fn always_tagged_satisfies_the_play_restriction_even_without_counters() {
    for print in [
        "closed_accounts",
        "scorched_earth",
        "big_brother",
        "freelancer",
        "bad_times",
        "the_all_seeing_i",
        "exchange_of_information",
        "subcontract",
        "self_growth_program",
        "market_forces",
        "high_profile_target",
        "retribution",
        "trust_operation",
        "hypoxia",
        "bigger_picture",
    ] {
        let mut b = fixture();
        b.game.corp.credits = 20;
        install(&mut b, "kati_jones", "");
        install(&mut b, "cleaver", "");
        scored(&mut b, Corp, "hostile_takeover");
        scored(&mut b, Runner, "project_atlas");
        let op = hand(&mut b, print);
        denied(&mut b, op);
        install(&mut b, "paparazzi", "");
        assert!(playable(&b, op), "{print}");
    }
}

#[test]
fn two_tag_operations_refuse_one_then_resolve_in_full() {
    for (print, damage) in [
        ("traffic_accident", 2),
        ("boom", 7),
        ("shipment_from_vladisibirsk", 0),
    ] {
        let mut b = fixture();
        b.game.corp.credits = 20;
        let wall = install(&mut b, "ice_wall", "rd");
        for _ in 0..3 {
            hand(&mut b, "sure_gamble");
        }
        let grip = b.game.runner.hand.len();
        let op = hand(&mut b, print);
        b.game.runner.tags = 1;
        denied(&mut b, op);
        b.game.runner.tags = 2;
        granted(&mut b, op, &[wall]);
        assert_eq!(b.game.runner.hand.len(), grip - damage, "{print}");
        if damage == 0 {
            assert_eq!(piece(&b, wall).advancement, 4);
        }
    }
}
