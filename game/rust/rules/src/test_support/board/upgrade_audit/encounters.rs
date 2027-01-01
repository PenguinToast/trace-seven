//! Ice- and encounter-specific choices in auditUpgradeChoices.test.ts.
use super::super::roots::{answer, archived, decline, question, select, through};
use super::*;
use crate::corp_extra::orders::Choice as Order;

#[test]
fn tyrs_hand_may_stay_unrezzed_or_decline_to_prevent_a_two_row_break() {
    for rezzed in [false, true] {
        let mut b = table(Runner);
        let ice = live(&mut b, "viktor_1_0", "rd");
        let root = if rezzed {
            live(&mut b, "tyrs_hand", "rd")
        } else {
            install(&mut b, "tyrs_hand", "rd")
        };
        start(&mut b, "rd");
        through(&mut b, |b| {
            b.game.actions().contains(&Encounter(Run::ClickBreak(1)))
        });
        run::select(&mut b.game, ice, trace7_cards::ice::BreakLimit::Fixed(2)).unwrap();
        take(&mut b, Encounter(Run::Sub(0)));
        if b.game.actions().contains(&Encounter(Run::Sub(1))) {
            take(&mut b, Encounter(Run::Sub(1)));
        }
        answer(&mut b, root, false);
        assert!(installed(&b, root));
        assert_eq!(piece(&b, root).rezzed, rezzed);
        assert_eq!(
            b.game
                .run
                .as_ref()
                .unwrap()
                .subs
                .iter()
                .filter(|r| r.broken)
                .count(),
            2
        );
        assert_eq!(b.game.corp.credits, 30);
    }
}

#[test]
fn awakening_center_keeps_the_hosted_ice_for_later_without_injuring_the_runner() {
    let mut b = table(Runner);
    let root = live(&mut b, "awakening_center", "rd");
    let host = format!("host/{}", b.game.uid(root));
    let ice = install(&mut b, "viktor_1_0", &host);
    let grip = hand(&mut b, "diesel");
    start(&mut b, "rd");
    question(&mut b, root);
    assert!(b.offers().iter().any(|a| a["card"] == b.game.uid(ice)));
    decline(&mut b, root);
    finish(&mut b);
    assert_eq!(piece(&b, ice).host, Some(root));
    assert!(!piece(&b, ice).rezzed);
    assert!(has(&b.game.runner.hand, grip));
    assert_eq!(b.game.runner.core, 0);
    assert!(success(&b, "rd"));
}

#[test]
fn declining_pass_reactions_preserves_the_position_and_does_not_start_an_encounter() {
    for print in ["mumbad_city_grid", "code_replicator", "the_twins"] {
        let mut b = table(Runner);
        let root = live(&mut b, print, "rd");
        let inner = live(&mut b, "ice_wall", "rd");
        let outer = live(&mut b, "enigma", "rd");
        let copy = hand(&mut b, "enigma");
        start(&mut b, "rd");
        let r = b.game.run.as_mut().unwrap();
        r.phase = run::Window::Movement;
        r.ice = Some(outer);
        r.position = 2;
        b.game
            .pass_ice_reactions(crate::run::at_pass::Passage::Unencountered(outer))
            .unwrap();
        b.game.settle().unwrap();
        question(&mut b, root);
        let menu = b.game.actions();
        let i = b
            .offers()
            .iter()
            .position(|a| {
                a["answer"] == false || a["mode"] == "decline" || a["defaultDecline"] == true
            })
            .unwrap();
        explicit(&mut b, menu[i].clone());
        let ice = &b.game.server("rd").unwrap().ice;
        assert_eq!(
            ice.iter().map(|p| p.uid).collect::<Vec<_>>(),
            [inner, outer]
        );
        let r = b.game.run.as_ref().unwrap();
        assert_eq!(r.position, 2);
        assert!(installed(&b, root));
        assert!(has(&b.game.corp.hand, copy));
        assert_eq!(r.run_effects().encounters, 0);
    }
}

#[test]
fn nanisivik_keeps_enigma_secret_or_reveals_it_to_fire_either_instruction() {
    for sub in [None, Some(0), Some(1)] {
        let mut b = table(Runner);
        let root = live(&mut b, "nanisivik_grid", "rd");
        let ice = archived(&mut b, "enigma");
        start(&mut b, "rd");
        if let Some(i) = sub {
            select(&mut b, root, ice);
            question(&mut b, ice);
            take(&mut b, CorpChoice(Order::Subroutine(i)));
        } else {
            decline(&mut b, root);
        }
        assert_eq!(piece(&b, ice).faceup, sub.is_some());
        assert_eq!(b.game.runner.clicks, if sub == Some(0) { 3 } else { 4 });
        assert_eq!(b.game.run.is_none(), sub == Some(1));
        assert!(has(&b.game.corp.discard, ice));
    }
}

fn zato(print: &str) -> (Board, Uid, Uid) {
    let mut b = table(Runner);
    let root = live(&mut b, "zato_city_grid", "new");
    let server = site(&b, root);
    let ice = live(&mut b, print, &server);
    start(&mut b, &server);
    question(&mut b, root);
    take(&mut b, CorpChoice(Order::Subroutine(1)));
    (b, root, ice)
}

#[test]
fn zato_allows_keeping_enigma_and_cannot_pay_with_protected_architect() {
    for print in ["enigma", "architect"] {
        let (mut b, root, ice) = zato(print);
        let offered = b.game.actions().contains(&Answer(true));
        assert_eq!(offered, print != "architect");
        if offered {
            answer(&mut b, root, false);
        }
        assert!(installed(&b, ice));
        assert!(b.game.run.is_some());
        assert!(b.game.corp.hand.is_empty());
    }
}

#[test]
fn zato_can_trash_enigma_and_end_the_run_without_spending_a_click() {
    let (mut b, root, ice) = zato("enigma");
    answer(&mut b, root, true);
    assert!(has(&b.game.corp.discard, ice));
    assert!(b.game.run.is_none());
    assert_eq!(b.game.runner.clicks, 4);
}

#[test]
fn midori_allows_skipping_or_swapping_and_an_immediate_outermost_jack_out() {
    for choice in ["skip", "continue", "jack out"] {
        let mut b = table(Runner);
        let root = live(&mut b, "midori", "rd");
        let old = install(&mut b, "ice_wall", "rd");
        let new = hand(&mut b, "enigma");
        start(&mut b, "rd");
        let swap = choice != "skip";
        if swap {
            select(&mut b, root, new);
            answer(&mut b, root, choice == "jack out");
        } else {
            decline(&mut b, root);
        }
        assert_eq!(b.game.run.is_none(), choice == "jack out");
        assert!(if swap {
            installed(&b, new)
        } else {
            has(&b.game.corp.hand, new)
        });
        assert!(!piece(&b, new).rezzed);
        assert!(if swap {
            has(&b.game.corp.hand, old)
        } else {
            installed(&b, old)
        });
        assert_eq!(b.game.corp.credits, 30);
    }
}

#[test]
fn declining_mitra_keeps_both_defenders_and_pays_nothing() {
    let mut b = table(Runner);
    let root = live(&mut b, "mitra_aman", "rd");
    let ice = install(&mut b, "ice_wall", "rd");
    let other = live(&mut b, "palisade", "hq");
    start(&mut b, "rd");
    answer(&mut b, root, false);
    assert_eq!(b.game.corp.credits, 30);
    assert!(installed(&b, root));
    assert_eq!(site(&b, ice), "rd");
    assert_eq!(site(&b, other), "hq");
}
