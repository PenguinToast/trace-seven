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
    let offers = b.offers();
    let action = offers
        .iter()
        .find(|a| a["id"] == "always_be_running")
        .unwrap();
    assert_eq!(action["breakQuote"]["clicks"], 2);
    assert_eq!(action["breakQuote"]["price"], 0);
    choose(&mut b, directive);
    if b.offers().iter().any(|a| a["subIndex"] == 0) {
        b.choose(|a| a["subIndex"] == 0);
    }
    let run = b.game.run.as_ref().unwrap();
    assert_eq!(run.subs.iter().filter(|s| s.broken).count(), 1);
    assert_eq!(b.game.runner.clicks, 2);
    assert!(run.run_effects().clicks_to_break);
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
    b.game.this_turn.successful.push("hq".into());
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
    choose_action(
        &mut b,
        Action::Runner(runner::Choice::Type(crate::Kind::Event)),
    );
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
        let draw = Action::Runner(runner::Choice::Mode(runner::Mode::Draw));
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

fn check_power_offer(b: &Board, spent: i16, effective: bool) {
    let observation = b.game.observe(Runner, &b.game.actions()).unwrap();
    let offer = observation
        .offers
        .iter()
        .find(|o| o.amount == Some(i64::from(spent)))
        .unwrap();
    assert_eq!(
        offer.interaction,
        Some(crate::observation::Interaction::Derez { effective })
    );
    let row = b
        .offers()
        .into_iter()
        .find(|row| row["mode"] == spent)
        .unwrap();
    assert_eq!(
        row["labelMessage"]["args"]["1"]["key"],
        if effective { "Derez" } else { "No derez" }
    );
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
    check_power_offer(&b, 0, true);
    choose_action(&mut b, Action::Runner(runner::Choice::Amount(0)));
    assert!(!piece(&b, ice).rezzed);
    assert!(has(&b.game.runner.discard, baklan));
    assert_eq!(b.game.runner.tags, 2);
    assert_eq!(b.game.runner.credits, 32);
}

#[test]
fn baklan_waits_for_the_heap_replacement_then_checks_power_before_derez_reactions_and_tags() {
    use crate::Occurrence::{Credits, Derezzed, PowerCheck, Tags, Trash};

    for (spent, met) in [(0, false), (2, false), (3, true), (4, true)] {
        let mut b = board();
        set_identity(&mut b, "skorpios_defense_systems_persuasive_power");
        let source = rig(&mut b, "baklan_bochkin");
        let keros = rig(&mut b, "keros_mcintyre");
        let ice = live(&mut b, "ice_wall", "rd");
        active(&mut b, Runner);
        ice_rows::encounter(&mut b.game, ice);
        edit(&mut b, ice).advancement = 2;
        edit(&mut b, source).power = 4;
        assert_eq!(run::strength(&b.game, ice), Some(3));
        let before = b.game.runner.credits;
        let tool = crate::Source::from(piece(&b, source));
        let target = crate::Source::from(piece(&b, ice));
        activate(&mut b, source);
        check_power_offer(&b, spent, met);
        choose_action(&mut b, Action::Runner(runner::Choice::Amount(spent)));
        assert!(b.game.actions().contains(&Action::Select(source)));
        assert!(piece(&b, ice).rezzed);
        assert_eq!((b.game.runner.credits, b.game.runner.tags), (before, 0));
        let first = &b.game.activity().events;
        assert!(
            !first
                .iter()
                .any(|e| matches!(e.fact, PowerCheck { .. } | Derezzed { .. } | Tags { .. }))
        );
        let cost = first
            .iter()
            .find(|e| matches!(e.fact, Trash { card, .. } if card == tool))
            .unwrap()
            .origin;
        assert_eq!(cost.cause.source(), Some(tool));
        let mut payments = first.iter().filter_map(|e| {
            let crate::Occurrence::Counter {
                card,
                kind: crate::CounterKind::Power,
                delta,
                remaining,
                ..
            } = e.fact
            else {
                return None;
            };
            (card == tool && delta < 0).then_some((e.id, e.origin, delta, remaining))
        });
        let payment = payments.next();
        assert_eq!(payment.is_some(), spent > 0);
        if let Some((_, origin, delta, remaining)) = payment {
            assert_eq!((origin, delta, remaining), (cost, -spent, 4 - spent));
        }
        assert!(payments.next().is_none());

        // The cost can remove the source before its instruction resumes.
        let mut b = b.reopen();
        choose_action(&mut b, Action::Select(source));
        assert!(has(&b.game.runner.removed, source));
        assert_eq!(piece(&b, ice).rezzed, !met);
        assert_eq!(b.game.runner.tags, 1);
        assert_eq!(b.game.runner.credits, before + if met { 2 } else { 0 });
        let mut events = b.game.activity().events.iter().filter(|e| {
            matches!(
                e.fact,
                PowerCheck { .. } | Derezzed { .. } | Credits(_) | Tags { .. }
            )
        });
        let check = events.next().unwrap();
        assert_eq!(check.origin, cost);
        assert_eq!(check.parent, payment.map(|(id, ..)| id));
        assert_eq!(check.fact, PowerCheck { target, spent, met });
        if met {
            let derez = events.next().unwrap();
            assert!(matches!(derez.fact, Derezzed { card, by: Runner, .. } if card == target));
            assert_eq!(derez.parent, Some(check.id));
            assert_eq!(derez.origin, cost);
            let gain = events.next().unwrap();
            assert!(matches!(gain.fact, Credits(t) if t.delta == 2));
            assert_eq!(gain.origin.cause.source().unwrap().uid, keros);
        }
        let tag = events.next().unwrap();
        assert!(matches!(tag.fact, Tags { delta: 1, .. }));
        assert_eq!(tag.origin, cost);
        assert!(events.next().is_none());
    }
}
