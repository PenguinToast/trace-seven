//! Cost, access and turn-event decisions in auditUpgradeChoices.test.ts.
use super::super::roots::{activate, amount, answer, decline, question, select, through};
use super::*;
use crate::Event;
use trace7_cards::behavior::Damage;

#[test]
fn optional_root_access_can_be_declined_without_suppressing_unconditional_damage() {
    for print in [
        "angelique_garza_correa",
        "mr_hendrik",
        "prisec",
        "ganked",
        "cyberdex_virus_suite",
        "mavirus",
        "disposable_hq",
    ] {
        let mut b = table(Runner);
        let root = live(&mut b, print, "rd");
        live(&mut b, "ice_wall", "rd");
        let card = hand(&mut b, "hedge_fund");
        let virus = install(&mut b, "datasucker", "");
        b.game.piece_mut(virus).unwrap().virus = 2;
        for _ in 0..3 {
            hand(&mut b, "sure_gamble");
        }
        start(&mut b, "rd");
        run::access_root(&mut b.game, root).unwrap();
        b.game.settle().unwrap();
        assert_eq!(b.game.side, Corp, "{print}");
        decline(&mut b, root);
        through(&mut b, |b| {
            b.game.actions().contains(&Encounter(Run::Leave))
        });
        explicit(&mut b, Encounter(Run::Leave));
        let g = &b.game;
        assert!(installed(&b, root));
        assert!(has(&g.corp.hand, card));
        assert_eq!((g.runner.tags, g.runner.core), (0, 0));
        assert_eq!(g.runner.hand.len(), if print == "mavirus" { 2 } else { 3 });
        assert_eq!(piece(&b, virus).virus, 2);
        assert_eq!(g.corp.credits, 30);
        assert!(g.run.is_some());
    }
}

#[test]
fn tempus_allows_voluntary_core_damage_with_four_clicks() {
    let mut b = table(Runner);
    let grip = hand(&mut b, "diesel");
    let root = hand(&mut b, "tempus");
    run::access_random_hq(&mut b.game).unwrap();
    b.game.settle().unwrap();
    question(&mut b, root);
    let mut paid = b.reopen();
    assert_eq!(paid.game.selected_price(&Answer(true)).1, None);
    assert_eq!(paid.game.selected_price(&Answer(false)).1, None);
    explicit(&mut paid, Answer(true));
    assert_eq!((paid.game.runner.clicks, paid.game.runner.core), (2, 0));
    assert_eq!(reply_clicks(&paid.game), [(-2, false)]);
    answer(&mut b, root, false);
    finish(&mut b);
    assert!(has(&b.game.runner.discard, grip));
    let r = &b.game.runner;
    assert_eq!((r.core, r.hand.len(), r.clicks), (1, 0, 4));
}

#[test]
fn tori_hanzo_gets_only_one_replacement_chance_even_after_declining() {
    let mut b = table(Runner);
    let root = live(&mut b, "tori_hanzo", "rd");
    for _ in 0..4 {
        hand(&mut b, "diesel");
    }
    start(&mut b, "rd");
    for n in [2, 1] {
        b.game.damage_from(root, n, Damage::Net).unwrap();
        b.game.settle().unwrap();
        if n == 2 {
            assert_eq!(b.game.side, Corp);
            assert_eq!(b.game.selected_price(&Answer(true)), (Some(2), None));
            assert_eq!(b.game.selected_price(&Answer(false)), (None, None));
            let mut paid = b.reopen();
            explicit(&mut paid, Answer(true));
            assert_eq!(paid.game.corp.credits, 28);
            assert_eq!(paid.game.runner.core, 1);
            explicit(&mut b, Answer(false));
        }
        assert!(b.game.run.is_some());
        assert_eq!(b.game.phase, Phase::Run);
        assert_eq!(b.game.runner.hand.len(), n);
    }
    assert_eq!(b.game.runner.core, 0);
    assert_eq!(b.game.corp.credits, 30);
}

#[test]
fn optional_rez_discounts_leave_other_ice_and_strength_unchanged() {
    for print in [
        "amazon_industrial_zone",
        "surat_city_grid",
        "brasilia_government_grid",
    ] {
        let mut b = table(Runner);
        let root = live(&mut b, print, "rd");
        let brasilia = print == "brasilia_government_grid";
        let outside = if brasilia {
            live(&mut b, "ice_wall", "hq")
        } else {
            install(&mut b, "ice_wall", "hq")
        };
        let ice = install(&mut b, "enigma", "rd");
        let rez = print != "amazon_industrial_zone";
        if rez {
            start(&mut b, "rd");
            through(&mut b, |b| {
                b.game.actions().contains(&Rez { uid: ice, cost: 3 })
            });
            take(&mut b, Rez { uid: ice, cost: 3 });
        }
        decline(&mut b, root);
        assert_eq!(piece(&b, ice).rezzed, rez);
        assert_eq!(piece(&b, outside).rezzed, brasilia);
        assert_eq!(run::strength(&b.game, ice), Some(2));
        assert_eq!(b.game.corp.credits, if rez { 27 } else { 30 });
    }
}

#[test]
fn embolus_can_pass_and_reduced_service_buys_exactly_zero_through_three() {
    let mut b = table(Corp);
    let root = live(&mut b, "embolus", "hq");
    b.game.trigger_rezzed_roots(Event::TurnStarted).unwrap();
    b.game.settle().unwrap();
    answer(&mut b, root, false);
    assert_eq!(b.game.corp.credits, 30);
    assert_eq!(piece(&b, root).power, 0);
    for n in 0..=3 {
        let q = install(&mut b, "reduced_service", "new");
        let before = b.game.corp.credits;
        b.game.rez(q, 0).unwrap();
        b.game.settle().unwrap();
        amount(&mut b, q, n);
        assert_eq!(b.game.corp.credits, before - n);
        assert_eq!(piece(&b, q).power, n);
    }
}

#[test]
fn overseer_may_spare_the_runner_even_when_funded() {
    let mut b = table(Runner);
    let root = live(&mut b, "overseer_matrix", "new");
    let server = site(&b, root);
    let pad = live(&mut b, "pad_campaign", &server);
    b.game.trash_by(Runner, pad).unwrap();
    b.game.settle().unwrap();
    answer(&mut b, root, false);
    assert!(has(&b.game.corp.discard, pad));
    assert_eq!(b.game.runner.tags, 0);
    assert_eq!(b.game.corp.credits, 30);
}

#[test]
fn troubleshooter_can_self_trash_for_zero_or_an_exact_boost_to_one_defender() {
    for n in [0, 1, 4] {
        let mut b = table(Corp);
        let root = live(&mut b, "corporate_troubleshooter", "rd");
        let wall = live(&mut b, "ice_wall", "rd");
        let other = live(&mut b, "ice_wall", "hq");
        b.game.corp.credits = 4;
        activate(&mut b, root);
        if b.game.actions().contains(&Select(wall)) {
            select(&mut b, root, wall);
        }
        amount(&mut b, root, n);
        if b.game.actions().contains(&Select(wall)) {
            select(&mut b, root, wall);
        }
        assert_eq!(b.game.corp.credits, 4 - n);
        assert_eq!(
            run::strength(&b.game, wall),
            Some(run::strength(&b.game, other).unwrap() + n)
        );
        assert!(has(&b.game.corp.discard, root));
    }
}

#[test]
fn sysops_can_stay_then_move_without_advancing_the_new_ice() {
    for print in [
        "adrian_seis",
        "the_holo_man",
        "isaac_liberdade",
        "vovo_ozetti",
    ] {
        let mut b = table(Corp);
        let root = live(&mut b, print, "rd");
        let ice = live(&mut b, "ice_wall", "archives");
        let event = if print == "the_holo_man" {
            Event::TurnStarted
        } else {
            Event::TurnEnded
        };
        b.game.trigger_rezzed_roots(event).unwrap();
        b.game.settle().unwrap();
        decline(&mut b, root);
        assert_eq!(site(&b, root), "rd");
        b.game.serial += 1;
        b.game.trigger_rezzed_roots(event).unwrap();
        b.game.settle().unwrap();
        question(&mut b, root);
        b.choose(|a| a["server"] == "archives" || a["mode"] == "archives");
        if print == "isaac_liberdade" {
            decline(&mut b, root);
        }
        assert_eq!(site(&b, root), "archives");
        assert_eq!(piece(&b, ice).advancement, 0);
        assert_eq!(run::strength(&b.game, ice), Some(1));
    }
}

fn reply_clicks(g: &crate::Game) -> Vec<(i16, bool)> {
    g.activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            crate::Occurrence::Clicks {
                side: Runner,
                amount,
                spent,
            } => Some((amount, spent)),
            _ => None,
        })
        .collect()
}

#[test]
fn hendrik_costs_two_whether_the_runner_loses_clicks_or_suffers_core_damage() {
    for prevent in [true, false] {
        let mut b = table(Runner);
        let root = install(&mut b, "mr_hendrik", "hq");
        let grip = hand(&mut b, "diesel");
        run::access_root(&mut b.game, root).unwrap();
        b.game.settle().unwrap();
        assert_eq!(b.game.selected_price(&Answer(true)).0, Some(2));
        answer(&mut b, root, true);
        assert_eq!(b.game.selected_price(&Answer(true)).1, None);
        explicit(&mut b, Answer(prevent));
        assert_eq!(
            reply_clicks(&b.game),
            if prevent { vec![(-4, false)] } else { vec![] }
        );
        let r = &b.game.runner;
        assert_eq!(b.game.corp.credits, 28);
        assert_eq!(r.clicks, if prevent { 0 } else { 4 });
        assert_eq!(r.core, u8::from(!prevent));
        assert!(has(if prevent { &r.hand } else { &r.discard }, grip));
    }
}
