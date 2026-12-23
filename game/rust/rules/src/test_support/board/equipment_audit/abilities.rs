use super::*;
use crate::run::Choice;

// Resources:383
#[test]
fn always_be_running_spends_two_clicks_on_one_subroutine_once() {
    let mut b = board();
    let directive = rig(&mut b, "always_be_running");
    let ice = live(&mut b, "eli_1_0", "rd");
    active(&mut b, Runner);
    ice_rows::encounter(&mut b.game, ice);
    b.game.runner.clicks = 1;
    assert!(!offered(&b, directive));
    b.game.runner.clicks = 4;
    choose(&mut b, directive);
    if b.offers().iter().any(|a| a["subIndex"] == 0) {
        b.choose(|a| a["subIndex"] == 0);
    }
    let run = b.game.run.as_ref().unwrap();
    assert_eq!(run.subs.iter().filter(|s| s.broken).count(), 1);
    assert_eq!(b.game.runner.clicks, 2);
    assert!(!offered(&b, directive));
}

// Resources:400
#[test]
fn tyson_only_tutors_hardware_and_reveals_the_chosen_copy() {
    let mut b = board();
    let tutor = rig(&mut b, "tyson_observatory");
    let hardware = top(&mut b, "comet");
    let prog = top(&mut b, "corroder");
    activate(&mut b, tutor);
    assert!(!offered(&b, prog));
    choose(&mut b, hardware);
    assert_eq!(b.game.runner.clicks, 2);
    assert!(has(&b.game.runner.hand, hardware));
    assert!(b.game.activity().events.iter().any(
        |e| matches!(&e.fact,crate::Occurrence::Reveal{ids,..} if ids==&[id("comet").unwrap()])
    ));
}

// Resources:414
#[test]
fn political_operative_requires_an_hq_success_and_not_just_any_central() {
    let mut b = board();
    let op = hand(&mut b, "political_operative");
    b.run("rd");
    finish(&mut b);
    assert!(!offered(&b, op));
    b.run("hq");
    finish(&mut b);
    assert!(offered(&b, op));
    choose(&mut b, op);
    assert!(installed(&b, op));
}

// Resources:425
#[test]
fn a_first_derez_before_keros_is_installed_still_consumes_the_opportunity() {
    let mut decks = crate::test_support::rig::starter_decks();
    let keros = id("keros_mcintyre").unwrap();
    decks[1].copies.push(keros);
    let mut b = Board::start(
        crate::Game::new("late Keros", decks).unwrap(),
        "late Keros".into(),
    );
    b.game.serial = 5;
    b.game.runner.credits = 10;
    b.game.runner.clicks = 4;
    let wall = live(&mut b, "ice_wall", "hq");
    b.game.successful.push("hq".into());
    for first in [true, false] {
        active(&mut b, Runner);
        let op = hand(&mut b, "emergency_shutdown");
        choose(&mut b, op);
        if offered(&b, wall) {
            choose(&mut b, wall);
        }
        assert!(!piece(&b, wall).rezzed);
        if first {
            let p = &mut b.game.runner;
            if let Some(index) = p.deck.iter().position(|p| p.id == keros) {
                p.hand.push(p.deck.remove(index));
            }
            let uid = p.hand.iter().find(|p| p.id == keros).unwrap().uid;
            runner::install_free(&mut b.game, uid).unwrap();
            settle(&mut b);
            b.game.rez(wall, 0).unwrap();
            settle(&mut b);
        }
    }
    assert_eq!(b.game.runner.credits, 10);
}

// Resources:445
#[test]
fn slums_can_use_scrubber_and_paricia_but_not_miss_bones_for_removal() {
    let mut b = board();
    let pad = install(&mut b, "pad_campaign", "new");
    let slums = rig(&mut b, "salsette_slums");
    rig(&mut b, "miss_bones");
    b.game.runner.credits = 0;
    active(&mut b, Runner);
    b.run("remote1");
    through(&mut b, |b| {
        b.offers().iter().any(|a| a["access"] == "leave")
    });
    let remove = Action::Encounter(Choice::RemoveAccess {
        uid: slums,
        cost: 4,
    });
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Encounter(Choice::RemoveAccess{uid,..}) if *uid==slums))
    );
    finish(&mut b);
    let sources = ["scrubber", "paricia"].map(|p| rig(&mut b, p));
    b.run("remote1");
    through(&mut b, |b| b.game.actions().contains(&remove));
    choose_action(&mut b, remove);
    assert!(has(&b.game.corp.removed, pad));
    for source in sources {
        assert_eq!(piece(&b, source).credits, 0);
    }
}

// Resources:461
#[test]
fn virtual_tour_allows_imp_unless_neutralize_all_threats_requires_the_paid_trash() {
    for forced in [false, true] {
        let mut b = board();
        let slums = rig(&mut b, "salsette_slums");
        let imp = rig(&mut b, "imp");
        if forced {
            rig(&mut b, "neutralize_all_threats");
        }
        let target = install(&mut b, "mumbad_virtual_tour", "new");
        active(&mut b, Runner);
        b.run("remote1");
        through(&mut b, |b| {
            has(&b.game.corp.discard, target)
                || b.game.actions().iter().any(|a| {
                    matches!(
                        a,
                        Action::Encounter(Choice::TrashWithVirus(_) | Choice::Trash(_))
                    )
                })
        });
        let actions = b.game.actions();
        assert!(
            !actions.iter().any(
                |a| matches!(a,Action::Encounter(Choice::RemoveAccess{uid,..}) if *uid==slums)
            )
        );
        let via_imp = Action::Encounter(Choice::TrashWithVirus(imp));
        assert_eq!(actions.contains(&via_imp), !forced);
        if !forced {
            choose_action(&mut b, via_imp);
        } else if !has(&b.game.corp.discard, target) {
            choose_action(&mut b, Action::Encounter(Choice::Trash(5)));
        }
        finish(&mut b);
        assert!(has(&b.game.corp.discard, target));
        assert_eq!(b.game.runner.credits, if forced { 25 } else { 30 });
        assert_eq!(piece(&b, imp).virus, if forced { 2 } else { 1 });
    }
}

// Resources:480
#[test]
fn oracle_mays_wrong_prediction_reveals_and_loses_the_card_and_exhausts_the_ability() {
    let mut b = board();
    let oracle = rig(&mut b, "oracle_may");
    let card = top(&mut b, "corroder");
    activate(&mut b, oracle);
    let event = trace7_cards::selection::CARD_TYPES
        .iter()
        .position(|k| *k == crate::Kind::Event)
        .unwrap();
    choose_action(&mut b, Action::Runner(runner::Choice::Amount(event as i16)));
    assert_eq!(b.game.runner.credits, 30);
    assert!(has(&b.game.runner.discard, card));
    assert!(b.game.activity().events.iter().any(
        |e| matches!(&e.fact,crate::Occurrence::Reveal{ids,..} if ids==&[id("corroder").unwrap()])
    ));
    finish(&mut b);
    assert!(!offered(&b, oracle));
}

// Resources:491
#[test]
fn net_mercur_can_draw_only_on_the_first_stealth_payment_of_the_run() {
    let mut b = board();
    set_identity(&mut b, "ele_smoke_scovak_cynosure_of_the_net");
    let breaker = rig(&mut b, "corroder");
    let net = rig(&mut b, "net_mercur");
    let next = top(&mut b, "sure_gamble");
    run::begin(&mut b.game, "hq", 0, None, trace7_cards::Run::ANY).unwrap();
    for first in [true, false] {
        b.game.runner.identity.credits = 1;
        pay::stealth_pay(&mut b.game, breaker, 1).unwrap();
        settle(&mut b);
        let draw = Action::Runner(runner::Choice::Amount(1));
        assert_eq!(b.game.actions().contains(&draw), first);
        if first {
            choose_action(&mut b, draw);
        }
        assert!(has(&b.game.runner.hand, next));
        assert_eq!(b.game.runner.hand.len(), 1);
        assert_eq!(piece(&b, net).credits, 0);
    }
}

fn mode(b: &mut Board, source: Uid, key: &str) {
    let menu = b.game.actions();
    let offers = b.offers();
    let mut terms = Vec::new();
    for (action, offer) in menu.iter().zip(offers) {
        if offer["card"] == b.game.uid(source) {
            let identity = serde_json::to_vec(&(action, b.game.offer_terms(action))).unwrap();
            assert!(!terms.contains(&identity));
            terms.push(identity);
        }
    }
    use_mode(b, source, key);
}

// Resources:509
#[test]
fn combined_modes_are_distinct_and_keep_hosted_targets_on_the_correct_copy() {
    let mut b = table();
    let [kati, library, temple, workshop, university] = [
        "kati_jones",
        "london_library",
        "temple_of_the_liberated_mind",
        "personal_workshop",
        "chatterjee_university",
    ]
    .map(|p| install(&mut b, p, ""));
    edit(&mut b, kati).credits = 3;
    edit(&mut b, temple).power = 1;
    start(&mut b);
    for _ in 0..3 {
        through(&mut b, |b| b.game.actions().contains(&Action::Credit));
        b.kind("credit");
    }
    let program = hand(&mut b, "corroder");
    let other = hand(&mut b, "gordian_blade");
    through(&mut b, |b| b.game.actions().contains(&Action::EndTurn));
    b.kind("end-turn");
    while b.game.phase == Phase::Discard {
        b.kind("select");
    }
    finish(&mut b);
    let credits = b.game.runner.credits;
    mode(&mut b, kati, "take");
    assert_eq!(b.game.runner.credits, credits + 3);
    mode(&mut b, temple, "gain-click");
    assert_eq!(b.game.runner.clicks, 4);
    mode(&mut b, workshop, "host");
    choose(&mut b, program);
    mode(&mut b, workshop, "remove-power");
    assert_eq!(piece(&b, program).power, 1);
    mode(&mut b, university, "power");
    assert_eq!(piece(&b, university).power, 1);
    mode(&mut b, library, "install-grip");
    if offered(&b, other) {
        choose(&mut b, other);
    }
    assert_eq!(piece(&b, other).host, Some(library));
    mode(&mut b, library, "return");
    if offered(&b, other) {
        choose(&mut b, other);
    }
    assert!(has(&b.game.runner.hand, other));
}

// Resources:552
#[test]
fn the_crew_weakens_palisade_for_baklan_and_keros_collects_on_derez() {
    let mut b = board();
    let crew = rig(&mut b, "arruaceiras_crew");
    let baklan = rig(&mut b, "baklan_bochkin");
    rig(&mut b, "keros_mcintyre");
    let ice = live(&mut b, "palisade", "rd");
    active(&mut b, Runner);
    ice_rows::encounter(&mut b.game, ice);
    edit(&mut b, baklan).power = 1;
    use_mode(&mut b, crew, "weaken");
    assert_eq!(run::strength(&b.game, ice), Some(0));
    assert_eq!(b.game.runner.tags, 1);
    activate(&mut b, baklan);
    choose_action(&mut b, Action::Runner(runner::Choice::Amount(0)));
    assert!(!piece(&b, ice).rezzed);
    assert!(has(&b.game.runner.discard, baklan));
    assert_eq!(b.game.runner.tags, 2);
    assert_eq!(b.game.runner.credits, 32);
}
