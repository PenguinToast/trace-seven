use super::*;
use crate::Kind::{Asset, Program};
use Want::CardType;

// Kitara:303
#[test]
fn no_one_home_prevents_the_entire_tag_batch_and_white_hat_shuffles_a_revealed_card() {
    let mut b = turn(Runner);
    let p = put(&mut b, "no_one_home");
    b.game.tag(3).unwrap();
    settle(&mut b);
    complete(&mut b, &[Card(p), Branch(true), Answer(true)]);
    assert!(has(&b.game.runner.discard, p));
    assert_eq!(b.game.runner.tags, 0);
    let t = hand(&mut b, "offworld_office");
    let event = copy(&mut b, "white_hat");
    b.game.play_card(event).unwrap();
    settle(&mut b);
    until(&mut b, &[], |b| {
        b.game.side == Runner && b.game.actions().contains(&Action::Bid(3))
    });
    exact(&mut b, Action::Bid(3));
    complete(&mut b, &[Card(t), Branch(false)]);
    assert!(has(&b.game.corp.deck, t));
}

// Kitara:318
#[test]
fn kuwinda_charges_for_failure_then_deals_core_and_tempus_can_cost_two_clicks() {
    let mut b = turn(Corp);
    grip(&mut b, "sure_gamble", 4);
    let p = live(&mut b, "kuwinda_k4h1u3", "new");
    fire(&mut b, p, Event::TurnStarted, &[Branch(true), Answer(true)]);
    assert_eq!(piece(&b, p).power, 1);
    fire(&mut b, p, Event::TurnStarted, &[Branch(true), Answer(true)]);
    assert!(has(&b.game.corp.discard, p));
    assert_eq!(b.game.runner.core, 1);
    b.game.runner.clicks = 4;
    action(&mut b, Runner);
    hand(&mut b, "tempus");
    breach(&mut b, Central::Hq, &[Branch(true), Answer(true)]);
    assert_eq!(b.game.runner.clicks, 2);
}

// Kitara:332
#[test]
fn amani_uses_the_scored_requirement_and_trojan_horse_uses_the_winning_margin() {
    let mut b = turn(Corp);
    let amani = live(&mut b, "amani_senai", "new");
    let breaker = put(&mut b, "corroder");
    let agenda = hand(&mut b, "offworld_office");
    b.game
        .trigger_on(amani, Event::AgendaScored, Some(agenda))
        .unwrap();
    settle(&mut b);
    complete(&mut b, &[Card(breaker), Answer(true), Branch(true)]);
    assert!(has(&b.game.runner.hand, breaker));
    let decoder = put(&mut b, "gordian_blade");
    effect(
        &mut b,
        "trojan_horse",
        &[Card(decoder), Branch(true), Answer(true)],
    );
    assert!(has(&b.game.runner.discard, decoder));
}

// Kitara:345
#[test]
fn azmari_rewards_only_the_first_matching_install_and_a_correct_forgery_pays_five() {
    let mut b = turn(Corp);
    let id = identity(&mut b, "azmari_edtech_shaping_the_future");
    let credits = b.game.corp.credits;
    b.game.trigger(id, Event::DiscardEnded).unwrap();
    settle(&mut b);
    exact(
        &mut b,
        Action::CorpChoice(crate::corp_extra::orders::Choice::Type(Program)),
    );
    complete(&mut b, &[]);
    action(&mut b, Runner);
    put(&mut b, "corroder");
    put(&mut b, "gordian_blade");
    assert_eq!(b.game.corp.credits, credits + 2);
    let target = install(&mut b, "pad_campaign", "new");
    let credits = b.game.runner.credits;
    effect(
        &mut b,
        "falsified_credentials",
        &[CardType(Asset), Card(target)],
    );
    assert_eq!(b.game.runner.credits, credits + 5);
}

fn replace(b: &mut Board, name: &str, answers: &[Want<'_>]) {
    let seen = b.accesses.len();
    effect(b, name, answers);
    assert_eq!(b.accesses.len(), seen, "{name}");
}

// Kitara:360
#[test]
fn hq_and_archives_replacements_skip_access_even_with_too_few_archives_cards() {
    let mut b = turn(Runner);
    for _ in 0..4 {
        archived(&mut b, "hedge_fund");
    }
    let asset = hand(&mut b, "pad_campaign");
    let agenda = hand(&mut b, "offworld_office");
    let n = b.game.runner.credits;
    replace(
        &mut b,
        "embezzle",
        &[CardType(Asset), Branch(true), Answer(true)],
    );
    assert!(has(&b.game.corp.discard, asset));
    assert!(has(&b.game.corp.hand, agenda));
    assert_eq!(b.game.runner.credits, n + 4);
    replace(
        &mut b,
        "diversion_of_funds",
        &[Number(3), Branch(true), Answer(true)],
    );
    assert_eq!(b.game.runner.credits, n + 7);
    replace(&mut b, "glut_cipher", &[Branch(true), Answer(true)]);
    assert_eq!(b.game.corp.hand.len(), 1);
    b.game.corp.deck.append(&mut b.game.corp.discard);
    replace(&mut b, "glut_cipher", &[Branch(true), Answer(true)]);
    assert_eq!(b.game.corp.hand.len(), 1);
}

// Kitara:388
#[test]
fn prevented_exposure_does_not_pay_and_wari_returns_a_matching_barrier() {
    let mut b = turn(Runner);
    let wari = put(&mut b, "wari");
    let ice = install(&mut b, "eli_1_0", "hq");
    let target = install(&mut b, "pad_campaign", "new");
    let protection = live(&mut b, "zaibatsu_loyalty", "new");
    let credits = b.game.runner.credits;
    let event = copy(&mut b, "falsified_credentials");
    b.game.play_card(event).unwrap();
    settle(&mut b);
    let protect = Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(0));
    until(&mut b, &[CardType(Asset), Card(target)], |b| {
        b.game.actions().contains(&protect)
    });
    exact(&mut b, protect);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.credits, credits);
    assert!(has(&b.game.corp.discard, protection));
    assert!(!piece(&b, target).runner_seen);
    b.game.trigger(wari, Event::FirstHqSuccess).unwrap();
    settle(&mut b);
    let barrier = Action::Runner(Pick::Subtype("barrier".into()));
    until(&mut b, &[Branch(true), Answer(true)], |b| {
        b.game.actions().contains(&barrier)
    });
    exact(&mut b, barrier);
    complete(&mut b, &[Card(ice)]);
    assert!(has(&b.game.runner.discard, wari));
    assert!(has(&b.game.corp.hand, ice));
}

// Kitara:403
#[test]
fn rng_key_rewards_only_the_first_access_and_mwanza_counts_the_whole_breach() {
    let mut b = turn(Runner);
    put(&mut b, "rng_key");
    let grid = live(&mut b, "mwanza_city_grid", "rd");
    let (n, m) = (b.game.runner.credits, b.game.corp.credits);
    complete(&mut b, &[]);
    b.run("rd");
    let select = Action::Runner(Pick::Amount(5));
    until(&mut b, &[], |b| b.game.actions().contains(&select));
    exact(&mut b, select);
    let central = Action::Encounter(AccessChoice::Central);
    until(&mut b, &[], |b| b.game.actions().contains(&central));
    exact(&mut b, central);
    complete(&mut b, &[Access("leave"), Branch(true), Answer(true)]);
    assert_eq!(b.accesses.len(), 5);
    assert_eq!(b.game.corp.credits, m + 10);
    assert_eq!(b.game.runner.credits, n + 3);
    assert!(installed(&b, grid));
}

// Kitara:420
#[test]
fn wu_removes_her_temporary_install_and_compile_returns_the_heap_program_to_the_stack() {
    let mut b = turn(Runner);
    let wu = identity(&mut b, "kabonesa_wu_netspace_thrillseeker");
    let breaker = top(&mut b, "corroder");
    ability(&mut b, wu);
    complete(
        &mut b,
        &[Card(breaker), Print("corroder"), Answer(true), Branch(true)],
    );
    assert!(installed(&b, breaker));
    fire(&mut b, wu, Event::DiscardEnded, &[]);
    assert!(has(&b.game.runner.removed, breaker));
    let decoder = discard(&mut b, "gordian_blade");
    live(&mut b, "enigma", "rd");
    complete(&mut b, &[]);
    launch(&mut b, "compile");
    until(
        &mut b,
        &[
            Site("rd"),
            Want::Area(trace7_cards::selection::ProgramArea::Heap),
            Card(decoder),
            Branch(true),
            Answer(true),
        ],
        |b| installed(b, decoder),
    );
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.deck.last().unwrap().uid, decoder);
}

// Kitara:440
#[test]
fn assimilator_trashes_an_event_and_malia_blanks_a_resource_only_while_installed() {
    let mut b = turn(Runner);
    let a = put(&mut b, "assimilator");
    let event = hand(&mut b, "sure_gamble");
    b.game.install_facedown(event).unwrap();
    settle(&mut b);
    ability(&mut b, a);
    complete(&mut b, &[Card(event)]);
    assert!(has(&b.game.runner.discard, event));
    let lewi = put(&mut b, "lewi_guilherme");
    let malia = live(&mut b, "malia_z0l0k4", "new");
    complete(&mut b, &[Card(lewi)]);
    assert_eq!(b.game.hand_limit(Corp), 5);
    b.game.trash_corp_cost(malia).unwrap();
    settle(&mut b);
    assert_eq!(b.game.hand_limit(Corp), 4);
}
