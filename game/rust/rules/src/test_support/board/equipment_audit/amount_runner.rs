//! Exercise the preferred offer through the same selection and checkpoint
//! boundary as an explicit choice, including costs already paid.
use super::super::amounts::{number, recommended, series};
use super::*;
use crate::test_support::rig::runner_table::Pick::{Access, Card, Site};
use serde_json::{Value, json};

#[track_caller]
fn amounts(b: &mut Board) {
    through(b, |b| {
        b.offers().iter().any(|o| o.get("amountOffer").is_some())
    });
}

#[track_caller]
fn suggest(b: &mut Board, value: i16) {
    let index = recommended(b, value, None);
    b.choose_index(index, None);
}

#[track_caller]
fn previews(b: &Board, values: std::ops::RangeInclusive<i16>, preview: impl Fn(i16) -> Value) {
    let offers = b.offers();
    for n in values {
        let row = offers.iter().find(|o| o["mode"] == n).unwrap();
        assert_eq!(row["amountOffer"]["value"], n);
        assert_eq!(row["amountOffer"]["preview"], preview(n));
    }
}

// amountRunner:17
#[test]
fn medium_and_nerve_agent_access_all_extras_without_spending_viruses() {
    for (source, server) in [("medium", "rd"), ("nerve_agent", "hq")] {
        let mut b = board();
        let tool = rig(&mut b, source);
        edit(&mut b, tool).virus = 4;
        for _ in 0..5 {
            if server == "hq" {
                hand(&mut b, "hostile_takeover");
            } else {
                top(&mut b, "hostile_takeover");
            }
        }
        b.run(server);
        amounts(&mut b);
        suggest(&mut b, 4);
        b.finish_script(source, &[], &[Access("steal"); 5]);
        assert_eq!(b.game.runner.scored.len(), 5);
        assert_eq!(piece(&b, tool).virus, 5);
    }
}

// amountRunner:28
#[test]
fn counter_surveillance_offers_the_full_already_paid_count() {
    let mut b = board();
    let tool = rig(&mut b, "counter_surveillance");
    b.game.runner.tags = 4;
    for _ in 0..4 {
        top(&mut b, "hostile_takeover");
    }
    activate(&mut b, tool);
    choose_action(&mut b, Action::Runner(runner::Choice::Run("rd".into())));
    amounts(&mut b);
    assert_eq!(b.game.runner.credits, 26);
    suggest(&mut b, 4);
    b.finish_script("counter_surveillance", &[], &[Access("steal"); 4]);
    assert_eq!(b.game.runner.credits, 26);
    assert_eq!(b.game.runner.scored.len(), 4);
    assert!(has(&b.game.runner.discard, tool));
}

// amountRunner:44
#[test]
fn severnius_recommends_one_pair_and_an_extra_access_from_a_six_card_grip() {
    let mut b = board();
    let tool = rig(&mut b, "severnius_stim_implant");
    let grip: Vec<_> = (0..6).map(|_| hand(&mut b, "sure_gamble")).collect();
    for _ in 0..3 {
        top(&mut b, "hostile_takeover");
    }
    activate(&mut b, tool);
    previews(&b, 2..=6, |n| {
        series([
            number("Trash {0} cards from your grip", n),
            json!({"key":"Access {0}", "args":{"0":format!("+{}", n/2)}}),
        ])
    });
    suggest(&mut b, 2);
    choose(&mut b, grip[0]);
    choose(&mut b, grip[1]);
    choose_action(&mut b, Action::Runner(runner::Choice::Run("rd".into())));
    b.finish_script("severnius_stim_implant", &[], &[Access("steal"); 2]);
    assert_eq!(b.game.runner.hand.len(), 4);
    assert_eq!(b.game.runner.scored.len(), 2);
}

// amountRunner:53
#[test]
fn misdirection_removes_only_affordable_tags() {
    let mut b = board();
    let tool = rig(&mut b, "misdirection");
    b.game.runner.tags = 8;
    b.game.runner.credits = 5;
    activate(&mut b, tool);
    suggest(&mut b, 5);
    assert_eq!(b.game.runner.tags, 3);
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(b.game.runner.clicks, 2);
}

// amountRunner:63
#[test]
fn bank_job_and_jackpot_each_offer_their_remaining_balance() {
    let mut b = board();
    let bank = rig(&mut b, "bank_job");
    let jackpot = rig(&mut b, "jackpot");
    edit(&mut b, bank).credits = 3;
    edit(&mut b, jackpot).credits = 6;
    let agenda = install(&mut b, "project_atlas", "new");
    active(&mut b, Runner);
    b.run("remote1");
    amounts(&mut b);
    let seat = b.game.observe(Runner, &b.game.actions()).unwrap();
    assert!(
        seat.offers
            .iter()
            .any(|a| a.mode.as_deref() == Some("breach") && a.answer.is_none())
    );
    suggest(&mut b, 3);
    finish(&mut b);
    assert_eq!(b.game.runner.credits, 33);
    assert!(has(&b.game.runner.discard, bank));
    assert!(installed(&b, agenda));
    b.run("remote1");
    steal(&mut b);
    if offered(&b, jackpot) {
        choose(&mut b, jackpot);
    }
    previews(&b, 0..=6, |n| {
        series([number("Take {0}₡", n), json!({"key":"Trash this card"})])
    });
    suggest(&mut b, 6);
    finish(&mut b);
    assert_eq!(b.game.runner.credits, 39);
    assert!(has(&b.game.runner.discard, jackpot));
    assert!(has(&b.game.runner.scored, agenda));
}

#[test]
fn short_jackpot_menu_keeps_direct_amount_choices_and_decline() {
    let mut b = board();
    let source = rig(&mut b, "jackpot");
    edit(&mut b, source).credits = 3;
    hand(&mut b, "project_atlas");
    b.run("hq");
    steal(&mut b);
    if offered(&b, source) {
        choose(&mut b, source);
    }
    let offers = b.offers();
    assert!(offers.iter().all(|o| o.get("amountOffer").is_none()));
    for n in 0..=3 {
        assert!(offers.iter().any(|o| o["mode"] == n));
    }
    identity::decline(&mut b);
    finish(&mut b);
    assert_eq!(piece(&b, source).credits, 3);
    assert!(installed(&b, source));
}

// amountRunner:78
#[test]
fn rng_key_never_recommends_a_guess_even_if_it_would_be_correct() {
    for print in ["hedge_fund", "ice_wall"] {
        let mut b = board();
        rig(&mut b, "rng_key");
        top(&mut b, print);
        b.run("rd");
        amounts(&mut b);
        let seat = b.game.observe(Runner, &b.game.actions()).unwrap();
        assert!(
            seat.offers
                .iter()
                .any(|a| a.mode.as_deref() == Some("decline") && a.answer.is_none())
        );
        for row in b.offers().iter().filter(|o| o["mode"].is_number()) {
            assert_eq!(row["amountOffer"]["deliberate"], true);
            assert_ne!(row["amountOffer"]["preferred"], true);
        }
        b.choose(|o| o["mode"] == 5);
        if print == "hedge_fund" {
            boolean(&mut b, true);
        }
        finish(&mut b);
        assert_eq!(
            b.game.runner.credits,
            if print == "hedge_fund" { 33 } else { 30 }
        );
    }
}

// amountRunner:93
#[test]
fn baklan_recommends_exactly_the_encountered_advanced_strength() {
    let mut b = board();
    let source = rig(&mut b, "baklan_bochkin");
    let ice = live(&mut b, "ice_wall", "rd");
    active(&mut b, Runner);
    ice_rows::encounter(&mut b.game, ice);
    edit(&mut b, ice).advancement = 2;
    edit(&mut b, source).power = 6;
    activate(&mut b, source);
    suggest(&mut b, 3);
    assert!(!piece(&b, ice).rezzed);
    assert!(has(&b.game.runner.discard, source));
    assert_eq!(b.game.runner.tags, 1);
}

fn play(b: &mut Board, print: &str) {
    active(b, Runner);
    // Match.play starts after the basic click. Go through the public play
    // action here, reserving that click separately from any Double cost.
    b.game.runner.clicks += 1;
    let event = hand(b, print);
    choose(b, event);
}

// amountRunner:105
#[test]
fn brute_force_hack_ignores_the_cheaper_unrezzed_ice() {
    let mut b = board();
    let hidden = install(&mut b, "ice_wall", "hq");
    let target = live(&mut b, "enigma", "rd");
    play(&mut b, "brute_force_hack");
    suggest(&mut b, 3);
    b.finish_script("brute_force_hack", &[], &[Card(target)]);
    assert_eq!(b.game.runner.credits, 27);
    assert_eq!(b.game.runner.clicks, 3);
    assert!(!piece(&b, target).rezzed);
    assert!(!piece(&b, hidden).rezzed);
}

// amountRunner:114
#[test]
fn ghosttongue_includes_a_second_brute_force_target_for_free() {
    let mut b = board();
    let free = live(&mut b, "pop_up_window", "hq");
    let wall = live(&mut b, "ice_wall", "rd");
    active(&mut b, Runner);
    hand(&mut b, "sure_gamble");
    rig(&mut b, "ghosttongue");
    play(&mut b, "brute_force_hack");
    suggest(&mut b, 1);
    assert!(offered(&b, free) && offered(&b, wall));
    choose(&mut b, wall);
    assert_eq!(b.game.runner.credits, 30);
    assert!(piece(&b, free).rezzed);
    assert!(!piece(&b, wall).rezzed);
}

// amountRunner:124
#[test]
fn bribery_offers_zero_for_an_unprotected_server_and_still_runs() {
    let mut b = board();
    let prize = hand(&mut b, "project_atlas");
    play(&mut b, "bribery");
    suggest(&mut b, 0);
    b.finish_script("bribery", &[Site("hq")], &[Access("steal")]);
    assert!(has(&b.game.runner.scored, prize));
    assert_eq!(b.game.runner.credits, 30);
}

// amountRunner:131
#[test]
fn bribery_prices_hidden_ice_from_the_public_credit_pool_alone() {
    let mut previous = None;
    for print in ["ice_wall", "enigma"] {
        let mut b = board();
        let ice = install(&mut b, print, "hq");
        let prize = hand(&mut b, "project_atlas");
        b.game.corp.credits = 3;
        play(&mut b, "bribery");
        let offers = b
            .offers()
            .iter()
            .map(|a| a["amountOffer"].clone())
            .collect::<Vec<_>>();
        if let Some(expected) = previous.replace(offers.clone()) {
            assert_eq!(offers, expected);
        }
        suggest(&mut b, 4);
        b.finish_script("bribery", &[Site("hq")], &[Access("steal")]);
        assert!(!piece(&b, ice).rezzed);
        assert!(has(&b.game.runner.scored, prize));
        assert_eq!(b.game.runner.credits, 26);
    }
}

// amountRunner:142
#[test]
fn grouped_trash_recommends_one_virus_per_trashed_card() {
    for print in ["consume", "friday_chip"] {
        let mut b = board();
        let source = rig(&mut b, print);
        let cards: Vec<_> = (0..5).map(|_| hand(&mut b, "hedge_fund")).collect();
        b.game.trash_random_hq(Runner, 5).unwrap();
        settle(&mut b);
        suggest(&mut b, 5);
        assert!(cards.iter().all(|&uid| has(&b.game.corp.discard, uid)));
        assert_eq!(piece(&b, source).virus, 5);
    }
}
