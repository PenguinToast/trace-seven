use super::super::roots::{during, finish, site, through};
use super::*;
use crate::Occurrence;

fn advance(b: &mut Board, uid: Uid, n: i16) {
    b.game.piece_mut(uid).unwrap().advancement = n - 1;
    // The reference emits the already-paid advancement. Isolate the
    // optional install price from the advance click's own credit cost.
    b.game.corp.credits += 1;
    passes(b);
    exact(b, Action::Advance(uid));
}

pub(super) fn revealed(b: &Board, print: &str) -> bool {
    b.game
        .activity()
        .events
        .iter()
        .any(|e| matches!(&e.fact,Occurrence::Reveal{ids,..} if ids.iter().any(|p|p.name()==print)))
}

#[test]
fn alternate_origins_rez_the_asset_but_keep_the_agenda_unrezzed() {
    for (print, in_hand) in [
        ("architect_deployment_test", false),
        ("new_construction", true),
        ("eminent_domain", true),
        ("eminent_domain", false),
    ] {
        for rez in [false, true] {
            let mut b = board();
            let expend = print == "eminent_domain" && in_hand;
            let source = if expend {
                hand(&mut b, print)
            } else {
                agenda(&mut b, print, "new")
            };
            let add = if in_hand { hand } else { top };
            let prize = add(&mut b, "hostile_takeover");
            let asset = add(&mut b, "pad_campaign");
            let (target, left) = if rez { (asset, prize) } else { (prize, asset) };
            if expend {
                b.kind("expend");
            } else if print == "new_construction" {
                advance(&mut b, source, 5);
            } else {
                exact(&mut b, Action::Score(source));
                if print == "eminent_domain" {
                    boolean(&mut b, true);
                }
            }
            choose(&mut b, target);
            if !installed(&b, target)
                && b.offers()
                    .iter()
                    .any(|a| a["server"] == "new" || a["mode"] == "new")
            {
                b.choose(|a| a["server"] == "new" || a["mode"] == "new");
            }
            if matches!(b.game.phase, Phase::Choice | Phase::Replace) {
                decline(&mut b);
            }
            assert!(installed(&b, target));
            assert_eq!(piece(&b, target).rezzed, rez);
            assert!(
                has(
                    if in_hand {
                        &b.game.corp.hand
                    } else {
                        &b.game.corp.deck
                    },
                    left
                ),
                "{print} {in_hand:?} {rez:?} HQ {:?} RD {:?} Archives {:?}",
                ids(&b.game.corp.hand),
                ids(&b.game.corp.deck),
                ids(&b.game.corp.discard)
            );
            assert_eq!(b.game.corp.credits, if expend { 29 } else { 30 });
            assert!(if expend {
                has(&b.game.corp.discard, source)
            } else if print == "new_construction" {
                installed(&b, source)
            } else {
                has(&b.game.corp.scored, source)
            });
        }
    }
}

#[test]
fn intake_excludes_connections_and_hardware_from_both_trace_choices() {
    for resource in [true, false] {
        let mut b = board();
        top(&mut b, "intake");
        let ordinary = install(&mut b, "kati_jones", "");
        let hardware = install(&mut b, "clone_chip", "");
        let program = install(&mut b, "corroder", "");
        let virtual_card = install(&mut b, "ice_carver", "");
        let (chosen, left) = if resource {
            (virtual_card, program)
        } else {
            (program, virtual_card)
        };
        act(&mut b, Runner);
        b.run("rd");
        through(&mut b, |b| b.game.side == Corp && offered(b, chosen));
        assert!(!offered(&b, ordinary) && !offered(&b, hardware));
        assert!(offered(&b, left));
        choose(&mut b, chosen);
        assert!(has(&b.game.runner.hand, chosen));
        assert!(installed(&b, left) && installed(&b, ordinary) && installed(&b, hardware));
    }
}

#[test]
fn perfect_recall_protects_only_matching_prints_and_expires_after_one_run() {
    for theft in [false, true] {
        let mut b = board();
        let source = live(&mut b, "perfect_recall", "rd");
        let agenda = hand(&mut b, "hostile_takeover");
        let asset = hand(&mut b, "pad_campaign");
        let target = if theft { agenda } else { asset };
        let copy = top(
            &mut b,
            if theft {
                "hostile_takeover"
            } else {
                "pad_campaign"
            },
        );
        act(&mut b, Runner);
        b.run("rd");
        during(&mut b, |a| {
            a["kind"] == "ability" && a["id"] == "perfect_recall"
        });
        choose(&mut b, target);
        for protected in [true, false] {
            if !protected {
                b.run("rd");
            }
            passes(&mut b);
            exact(&mut b, Action::Encounter(crate::run::Choice::Central));
            passes(&mut b);
            let verb = if theft { "steal" } else { "trash" };
            assert_eq!(b.offers().iter().any(|a| a["access"] == verb), !protected);
            if protected {
                use crate::view::{printed_title, view};
                let menu = view(&b.game, Runner, &b.game.actions());
                let hint = &menu["pickHintMessage"];
                assert_eq!(
                    hint["key"],
                    "{0} protects every copy of {1} for the rest of the run."
                );
                assert_eq!(hint["args"]["0"], printed_title(piece(&b, source).id));
                assert_eq!(hint["args"]["1"], printed_title(piece(&b, copy).id));
                assert!(view(&b.game, Corp, &[])["pickHintMessage"].is_null());
            } else {
                b.choose(|a| a["access"] == verb);
            }
            if b.game.run.is_some() {
                through(&mut b, |b| {
                    b.game
                        .actions()
                        .contains(&Action::Encounter(crate::run::Choice::Root(source)))
                        || b.game.run.is_none()
                });
                if b.game.run.is_some() {
                    exact(&mut b, Action::Encounter(crate::run::Choice::Root(source)));
                }
                finish(&mut b);
            }
            if protected {
                assert!(has(&b.game.corp.deck, copy));
                assert_eq!(piece(&b, source).power, 0);
            } else {
                assert!(has(
                    if theft {
                        &b.game.runner.scored
                    } else {
                        &b.game.corp.discard
                    },
                    copy
                ));
            }
        }
    }
}

#[test]
fn the_dividend_always_reveals_its_selection_even_when_only_an_operation_is_taken() {
    for take in [true, false] {
        let mut b = board();
        hold_agendas(&mut b, "off_the_books", 1, 1);
        let operation = top(&mut b, "ipo");
        let asset = top(&mut b, "pad_campaign");
        let target = if take { operation } else { asset };
        end(&mut b);
        boolean(&mut b, true);
        choose(&mut b, target);
        assert!(revealed(&b, if take { "ipo" } else { "pad_campaign" }));
        if !take {
            boolean(&mut b, true);
            if !installed(&b, target) {
                b.choose(|a| a["server"] == "new" || a["mode"] == "new");
            }
        }
        assert!(if take {
            has(&b.game.corp.hand, target)
        } else {
            installed(&b, target)
        });
        assert_eq!(b.game.corp.scored[0].agenda, 0);
        assert!(!piece(&b, asset).rezzed);
    }
}

#[test]
fn reeducation_returns_the_whole_matching_grip_and_respects_hq_order() {
    let mut b = board();
    let a = hand(&mut b, "ice_wall");
    let c = hand(&mut b, "ipo");
    let x = hand(&mut b, "diesel");
    let y = hand(&mut b, "sure_gamble");
    let drawn = [b.game.corp.deck[0].uid, b.game.corp.deck[1].uid];
    score(&mut b, "reeducation", 0);
    choose(&mut b, c);
    choose(&mut b, a);
    let deck = &b.game.corp.deck;
    assert_eq!(
        deck[deck.len() - 2..]
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [c, a]
    );
    assert_eq!(b.game.corp.hand.len(), 2);
    assert!(drawn.iter().all(|&uid| has(&b.game.corp.hand, uid)));
    let stack = &b.game.runner.deck;
    assert!(
        [x, y]
            .iter()
            .all(|&uid| has(&stack[stack.len() - 2..], uid))
    );
    assert!(b.game.runner.hand.is_empty());
}

#[test]
fn ares_gives_exactly_one_publicity_only_for_actual_rig_losses() {
    for (extra, count) in [(0, 2), (2, 0), (3, 2)] {
        let mut b = board();
        let rig = ["corroder", "clone_chip"]
            .into_iter()
            .take(count)
            .map(|name| install(&mut b, name, ""))
            .collect::<Vec<_>>();
        score(&mut b, "project_ares", extra);
        for &uid in &rig {
            if b.game.phase != Phase::Action && offered(&b, uid) {
                choose(&mut b, uid);
            }
        }
        assert_eq!(b.game.bad_pub, u8::from(extra != 0 && count != 0));
        for uid in rig {
            assert_eq!(installed(&b, uid), extra == 0);
            assert_eq!(has(&b.game.runner.discard, uid), extra != 0);
        }
    }
}

#[test]
fn success_and_run_end_observers_have_distinct_credit_grip_and_click_thresholds() {
    for (credits, grip, clicks) in [(6, 2, 1), (5, 2, 1), (6, 1, 1), (6, 2, 0)] {
        let mut b = board();
        let swap = live(&mut b, "nihongai_grid", "rd");
        let first = b.game.corp.deck[0].uid;
        let next = hand(&mut b, "palisade");
        for _ in 0..grip {
            hand(&mut b, "diesel");
        }
        b.game.runner.credits = credits;
        b.game.runner.clicks = clicks + 1;
        act(&mut b, Runner);
        b.run("rd");
        passes(&mut b);
        let offered = credits < 6 || grip < 2;
        if offered {
            boolean(&mut b, true);
            choose(&mut b, first);
            if super::offered(&b, next) {
                choose(&mut b, next);
            }
        }
        assert_eq!(b.game.corp.deck[0].uid, if offered { next } else { first });
        b.game.trash(swap).unwrap();
        b.game.settle().unwrap();
        live(&mut b, "manta_grid", "rd");
        if b.game.actions().contains(&Action::Answer(false)) {
            boolean(&mut b, false);
        }
        crate::run::finish(&mut b.game).unwrap();
        b.game.settle().unwrap();
        assert_eq!(
            b.game.next_clicks,
            if credits < 6 || clicks == 0 { 1 } else { 0 }
        );
    }
}

#[test]
fn new_construction_filters_central_upgrades_and_reveals_at_five_advancements() {
    for n in [4, 5] {
        let mut b = board();
        let source = agenda(&mut b, "new_construction", "new");
        let upgrade = hand(&mut b, "bamboo_dome");
        let target = hand(&mut b, "hostile_takeover");
        advance(&mut b, source, n);
        assert!(!offered(&b, upgrade));
        choose(&mut b, target);
        assert!(installed(&b, target));
        assert_ne!(site(&b, target), site(&b, source));
        assert!(!piece(&b, target).rezzed);
        assert_eq!(revealed(&b, "hostile_takeover"), n == 5);
    }
}
