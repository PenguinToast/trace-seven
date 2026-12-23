use super::*;
use crate::{Kind, corp_extra::orders::Choice};
use trace7_cards::selection::CARD_TYPES;

fn inspect(b: &mut Board, kind: Kind) {
    let crate::Effect::Inspect(step) = b.game.prompt.unwrap().effect else {
        panic!("expected inspection")
    };
    assert_eq!(step.types(), CARD_TYPES);
    explicit(b, Action::CorpChoice(Choice::Type(kind)));
}

#[test]
fn salem_names_one_of_ten_types_before_the_private_look_then_trashes_only_a_match() {
    for &kind in CARD_TYPES {
        let mut b = table();
        live(&mut b, "ibrahim_salem", "new");
        let r = &mut b.game.runner;
        r.deck.append(&mut r.hand);
        let grip = ["sure_gamble", "astrolabe", "corroder", "daily_casts"].map(|p| hand(&mut b, p));
        let mut prints = b.game.runner.hand.iter().map(|p| p.id).collect::<Vec<_>>();
        prints.sort_by_key(|id| id.name());
        let target = grip
            .into_iter()
            .find(|&uid| piece(&b, uid).id.card().kind == kind);
        turn_start(&mut b, Corp);
        assert!(
            !b.game
                .activity()
                .events
                .iter()
                .any(|e| matches!(e.fact, Occurrence::InspectHand { .. }))
        );
        inspect(&mut b, kind);
        let events = &b.game.activity().events;
        let naming = events
            .iter()
            .position(|e| e.fact == Occurrence::NamedType(kind))
            .unwrap();
        let look=events.iter().position(|e| {
            matches!(&e.fact, Occurrence::InspectHand {side: Corp, owner: Runner, ids} if ids == &prints)
        }).unwrap();
        assert!(naming < look);
        assert!(!events.iter().any(|e| matches!(
            e.fact,
            Occurrence::Reveal { .. } | Occurrence::InspectHand { side: Runner, .. }
        )));
        let targets: Vec<_> = b
            .game
            .actions()
            .into_iter()
            .filter_map(|a| {
                if let Action::Select(uid) = a {
                    Some(uid)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(targets, target.as_slice());
        if let Some(uid) = target {
            choose_action(&mut b, Action::Select(uid));
        }
        assert_eq!(ids(&b.game.runner.discard), target.as_slice());
        assert_eq!(b.game.runner.hand.len(), 4 - usize::from(target.is_some()));
    }
}

#[test]
fn the_current_type_menu_resumes_a_pool_five_program_declaration() {
    let mut b = table();
    b.game.pool_version = 5;
    live(&mut b, "ibrahim_salem", "new");
    let target = hand(&mut b, "mimic");
    turn_start(&mut b, Corp);
    assert_eq!(b.game.actions().len(), 10);
    inspect(&mut b, Kind::Program);
    choose_action(&mut b, Action::Select(target));
    assert!(has(&b.game.runner.discard, target));
    assert_eq!(b.game.pool_version, 5);
}

#[test]
fn boosted_traces_cost_both_sides_and_require_a_strict_win() {
    for print in ["kuwinda_k4h1u3", "siu", "amani_senai", "broadcast_square"] {
        for wins in [false, true] {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let agenda = atlas(&mut b);
            let program = install(&mut b, "mimic", "");
            b.game.corp.credits = 8;
            b.game.runner.credits = 8;
            if print == "kuwinda_k4h1u3" {
                edit(&mut b, root).power = 3;
            }
            match print {
                "broadcast_square" => {
                    act(&mut b, Corp);
                    let source = b.game.corp.identity.uid;
                    b.game
                        .effects(Corp, source, &[crate::Effect::BadPublicity(3)])
                        .unwrap();
                    b.game.settle().unwrap();
                    b.present();
                }
                "amani_senai" => score(&mut b, agenda),
                _ => turn_start(&mut b, Corp),
            }
            if b.game.actions().contains(&Action::Answer(true)) {
                answer(&mut b, root, true);
            }
            bids(&mut b, 2, if wins { 4 } else { 5 });
            if wins && print == "amani_senai" && !has(&b.game.runner.hand, program) {
                select(&mut b, root, program);
            }
            assert_eq!(
                (b.game.corp.credits, b.game.runner.credits),
                (6, if wins { 4 } else { 3 }),
                "{print}"
            );
            match print {
                "siu" => {
                    assert!(has(&b.game.corp.discard, root));
                    assert_eq!(b.game.runner.tags, u16::from(wins));
                }
                "kuwinda_k4h1u3" => {
                    assert_eq!(b.game.runner.core, u8::from(wins));
                    assert_eq!(has(&b.game.corp.discard, root), wins);
                    if !wins {
                        assert!(installed(&b, root));
                        assert_eq!(piece(&b, root).power, 4);
                    }
                }
                "broadcast_square" => assert_eq!(b.game.bad_pub, if wins { 0 } else { 3 }),
                _ => {
                    assert_eq!(has(&b.game.runner.hand, program), wins);
                    assert_eq!(has(&b.game.rig, program), !wins);
                }
            }
        }
    }
}

#[test]
fn matching_two_credit_psi_bids_preserve_the_entire_grip() {
    let mut b = table();
    let root = install(&mut b, "psychic_field", "new");
    let grip = ids(&b.game.runner.hand);
    attack(&mut b, root);
    through(&mut b, |b| b.game.actions().contains(&Action::Bid(2)));
    bids(&mut b, 2, 2);
    finish(&mut b);
    assert_eq!((b.game.corp.credits, b.game.runner.credits), (3, 3));
    assert_eq!(ids(&b.game.runner.hand), grip);
    assert!(installed(&b, root));
}

#[test]
fn federal_fundraising_separates_private_ordering_from_the_draw() {
    for look in [false, true] {
        let mut b = table();
        start(&mut b);
        let root = live(&mut b, "federal_fundraising", "new");
        let first = top(&mut b, "project_atlas");
        let second = b.game.corp.deck[1].uid;
        let last = b.game.corp.deck[2].uid;
        let h = b.game.corp.hand.len();
        turn_start(&mut b, Corp);
        answer(&mut b, root, look);
        if look {
            select(&mut b, root, last);
            select(&mut b, root, second);
        } else {
            assert!(
                !b.game
                    .activity()
                    .events
                    .iter()
                    .any(|e| matches!(e.fact, Occurrence::Look { .. }))
            );
            assert!(b.game.looks[Corp as usize].is_empty());
        }
        answer(&mut b, root, !look);
        assert_eq!(has(&b.game.corp.deck, first), look);
        assert_eq!(has(&b.game.corp.hand, first), !look);
        assert_eq!(b.game.corp.hand.len(), h + usize::from(!look));
        if look {
            assert_eq!(b.game.corp.deck[0].uid, last);
        }
    }
}

#[test]
fn an_unprotected_root_can_skip_either_moving_or_placing_advancement() {
    for transfer in [false, true] {
        let mut b = table();
        let from = live(&mut b, "ice_wall", "rd");
        let to = install(&mut b, "project_junebug", "new");
        let root = live(&mut b, "hearts_and_minds", "new");
        edit(&mut b, from).advancement = 1;
        turn_start(&mut b, Corp);
        if transfer {
            select(&mut b, root, from);
            assert_eq!(piece(&b, to).advancement, 1);
            decline(&mut b, root);
        } else {
            decline(&mut b, root);
            select(&mut b, root, to);
        }
        assert_eq!(piece(&b, from).advancement, i16::from(!transfer));
        assert_eq!(piece(&b, to).advancement, 1);
    }
}

#[test]
fn smart_moves_to_the_only_receiver_but_keeps_the_optional_extra_placement() {
    for manual in [false, true] {
        let mut b = table();
        b.game.manual_windows[Corp as usize] = manual;
        let from = install(&mut b, "akhet", "rd");
        let to = install(&mut b, "pharos", "hq");
        let root = live(&mut b, "hearts_and_minds", "new");
        for uid in [from, to] {
            edit(&mut b, uid).advancement = 1;
        }
        turn_start(&mut b, Corp);
        assert!(b.game.actions().contains(&Action::Answer(false)));
        select(&mut b, root, from);
        if manual {
            assert_eq!(b.game.actions(), [Action::Select(to)]);
            assert_eq!(piece(&b, from).advancement, 1);
            select(&mut b, root, to);
        }
        assert_eq!(piece(&b, from).advancement, 0);
        assert_eq!(piece(&b, to).advancement, 2);
        let mut declined = b.reopen();
        decline(&mut declined, root);
        assert_eq!(piece(&declined, to).advancement, 2);
        select(&mut b, root, to);
        assert_eq!(piece(&b, to).advancement, 3);
    }
}

#[test]
fn declining_the_install_does_not_prevent_the_second_derez() {
    let mut b = table();
    let root = live(&mut b, "warm_reception", "new");
    let wall = live(&mut b, "ice_wall", "hq");
    let atlas = hand(&mut b, "project_atlas");
    turn_start(&mut b, Corp);
    decline(&mut b, root);
    select(&mut b, root, wall);
    assert!(has(&b.game.corp.hand, atlas));
    assert!(!piece(&b, root).rezzed && !piece(&b, wall).rezzed);
}

#[test]
fn recycling_two_agendas_allows_either_advancement_to_be_skipped() {
    for skip in [1, 2] {
        let mut b = table();
        let root = live(&mut b, "moon_pool", "new");
        let trap = install(&mut b, "project_junebug", "new");
        let agendas = ["hostile_takeover", "project_atlas"].map(|p| archived(&mut b, p));
        act(&mut b, Corp);
        activate(&mut b, root);
        decline(&mut b, root);
        for uid in agendas {
            select(&mut b, root, uid);
        }
        for i in 1..=2 {
            if i == skip {
                decline(&mut b, root);
            } else {
                select(&mut b, root, trap);
            }
        }
        assert!(agendas.into_iter().all(|uid| has(&b.game.corp.deck, uid)));
        assert_eq!(piece(&b, trap).advancement, 1);
        assert!(has(&b.game.corp.removed, root));
    }
}

#[test]
fn predictions_only_reveal_a_matching_card_with_consent() {
    for &kind in CARD_TYPES {
        let print = match kind {
            Kind::Asset => "project_junebug",
            Kind::Ice => "ice_wall",
            Kind::Operation => "hedge_fund",
            Kind::Upgrade => "caprice_nisei",
            _ => "project_atlas",
        };
        for consent in [false, true] {
            let mut b = table();
            live(&mut b, "balanced_coverage", "new");
            let first = top(&mut b, print);
            let hit = piece(&b, first).id.card().kind == kind;
            if !hit && !consent {
                continue;
            }
            turn_start(&mut b, Corp);
            choose_action(&mut b, Action::CorpChoice(Choice::Predict(kind)));
            private_top(&b, Corp, first);
            if hit {
                answer(&mut b, first, consent);
            }
            assert_eq!(revealed(&b, first), hit && consent);
            assert_eq!(b.game.corp.credits, if hit && consent { 7 } else { 5 });
            assert_eq!(b.game.corp.deck[0].uid, first);
        }
    }
}

#[test]
fn revealing_an_archived_agenda_spends_the_last_power_and_discards_drudge_work() {
    let mut b = table();
    let root = live(&mut b, "drudge_work", "new");
    let chosen = archived(&mut b, "project_atlas");
    let spare = hand(&mut b, "hostile_takeover");
    edit(&mut b, root).power = 1;
    act(&mut b, Corp);
    b.game.corp.clicks = 1;
    activate(&mut b, root);
    select(&mut b, root, chosen);
    assert!(has(&b.game.corp.deck, chosen));
    assert!(has(&b.game.corp.hand, spare));
    assert!(has(&b.game.corp.discard, root));
    assert_eq!((b.game.corp.clicks, b.game.corp.credits), (0, 7));
    assert!(revealed(&b, chosen));
}
