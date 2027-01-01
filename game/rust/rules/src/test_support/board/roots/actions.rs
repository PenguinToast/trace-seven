use super::*;

pub(super) fn choose_remote(b: &mut Board) {
    // A single uncontested destination may have been accepted already.
    // A basic installation on the next click can also name a new remote.
    if b.game.phase != Phase::Choice {
        return;
    }
    if b.offers()
        .iter()
        .any(|a| a["server"] == "new" || a["mode"] == "new")
    {
        b.choose(|a| a["server"] == "new" || a["mode"] == "new");
    }
}

fn begin_with_optional_start(b: &mut Board, root: Uid) {
    begin(b);
    through(b, |b| {
        b.game.phase == Phase::Action || b.game.prompt.is_some()
    });
    if b.game.prompt.is_some() {
        decline(b, root);
    }
    finish(b);
}

#[test]
fn searching_shuffles_on_a_miss_and_moves_the_selected_copy_on_a_hit() {
    for (print, prize) in [
        ("executive_boot_camp", "pad_campaign"),
        ("executive_search_firm", "jackson_howard"),
        ("levy_university", "tithe"),
        ("lily_lockwell", "hedge_fund"),
        ("shannon_claire", "project_atlas"),
        ("mumbad_city_hall", "museum_of_history"),
    ] {
        for take in [true, false] {
            let mut b = table();
            let root = live(&mut b, print, "new");
            b.game.runner.tags = 1;
            let bin = archived(&mut b, "project_atlas");
            let selected = top(&mut b, prize);
            let marker = top(&mut b, prize);
            top(&mut b, "ice_wall");
            begin_with_optional_start(&mut b, root);
            let old = b.game.uid(marker);
            let size = b.game.corp.deck.len();
            if print == "shannon_claire" {
                ability(&mut b, root, 1);
                answer(&mut b, root, true);
                assert!(has(&b.game.corp.discard, bin));
            } else {
                activate(&mut b, root);
            }
            if take {
                select(&mut b, root, selected);
            } else {
                decline(&mut b, root);
                assert!(
                    b.game
                        .activity()
                        .events
                        .iter()
                        .all(|e| !matches!(e.fact, crate::Occurrence::Reveal { .. }))
                );
            }
            if print == "mumbad_city_hall" {
                choose_remote(&mut b);
            }
            finish(&mut b);
            assert_ne!(b.game.uid(marker), old, "{print}");
            let c = &b.game.corp;
            if !take {
                assert_eq!(c.deck.len(), size);
                assert!(has(&c.deck, selected));
                assert!(b.game.revealed.is_empty());
            } else {
                match print {
                    "shannon_claire" => assert_eq!(c.deck.last().unwrap().uid, selected),
                    "lily_lockwell" => assert_eq!(c.deck[0].uid, selected),
                    "mumbad_city_hall" => assert!(installed(&b, selected)),
                    _ => assert!(has(&c.hand, selected)),
                }
            }
        }
    }
}

#[test]
fn alexa_protects_one_random_card_per_pair_of_credits() {
    for paid in [0, 1, 3, 12] {
        let mut b = table();
        let root = live(&mut b, "alexa_belsky", "new");
        b.game.runner.credits = 14;
        start(&mut b);
        let old = b.game.corp.hand.clone();
        activate(&mut b, root);
        amount(&mut b, root, paid);
        finish(&mut b);
        assert_eq!(b.game.runner.credits, 14 - paid);
        assert_eq!(b.game.corp.hand.len(), (paid / 2) as usize);
        assert!(
            old.iter()
                .all(|p| has(&b.game.corp.hand, p.uid) || has(&b.game.corp.deck, p.uid))
        );
        assert!(has(&b.game.corp.discard, root));
    }
}

#[test]
fn optional_benefits_keep_the_activation_price_even_at_zero() {
    for print in [
        "roughneck_repair_squad",
        "sealed_vault",
        "long_term_investment",
    ] {
        for n in [0, 2] {
            let mut b = table();
            let root = live(&mut b, print, "new");
            b.game.bad_pub = 1;
            edit(&mut b, root).credits = 8;
            start(&mut b);
            let before = piece(&b, root).credits;
            if print == "sealed_vault" {
                ability(&mut b, root, 0);
                amount(&mut b, root, n);
                assert_eq!(
                    (b.game.corp.credits, piece(&b, root).credits),
                    (4 - n, before + n)
                );
                ability(&mut b, root, 1);
            } else {
                activate(&mut b, root);
            }
            if print == "roughneck_repair_squad" {
                answer(&mut b, root, n > 0);
                assert_eq!(
                    (b.game.corp.clicks, b.game.corp.credits, b.game.bad_pub),
                    (0, 11, u8::from(n == 0))
                );
            } else {
                amount(&mut b, root, n);
                assert_eq!(
                    (
                        b.game.corp.clicks,
                        b.game.corp.credits,
                        piece(&b, root).credits
                    ),
                    if print == "sealed_vault" {
                        (2, 4, before)
                    } else {
                        (2, 5 + n, before - n)
                    }
                );
            }
        }
    }
}

#[test]
fn ice_operations_track_the_selected_tithe_among_two_copies() {
    for print in [
        "it_department",
        "corporate_troubleshooter",
        "security_subcontract",
        "tenma_line",
        "isabel_mcguire",
        "mumbad_construction_co",
        "elizas_toybox",
    ] {
        for &boost in if print == "corporate_troubleshooter" {
            &[2, 0][..]
        } else {
            &[2][..]
        } {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let server = site(&b, root);
            let put = if print == "elizas_toybox" {
                install
            } else {
                live
            };
            let first = put(&mut b, "tithe", &server);
            let ice = put(&mut b, "tithe", &server);
            let far = put(&mut b, "palisade", "hq");
            edit(&mut b, root).power = 2;
            start(&mut b);
            if print == "it_department" {
                ability(&mut b, root, 1);
            } else {
                activate(&mut b, root);
            }
            if print == "corporate_troubleshooter" {
                let credits = b.game.corp.credits;
                amount(&mut b, root, boost);
                assert!(has(&b.game.corp.discard, root));
                assert_eq!(b.game.corp.credits, credits - boost);
                assert_eq!(
                    crate::run::strength(&b.game, ice),
                    crate::run::strength(&b.game, first)
                );
            }
            if print == "it_department" {
                assert_eq!(piece(&b, root).power, 1);
            }
            select(&mut b, root, ice);
            if print == "tenma_line" {
                select(&mut b, root, far);
            }
            let difference = |b: &Board| {
                crate::run::strength(&b.game, ice).unwrap()
                    - crate::run::strength(&b.game, first).unwrap()
            };
            match print {
                "corporate_troubleshooter" => assert_eq!(difference(&b), boost),
                "it_department" => {
                    assert_eq!(difference(&b), boost);
                    ability(&mut b, root, 0);
                    finish(&mut b);
                    assert_eq!(difference(&b), boost + 1);
                }
                "security_subcontract" => {
                    assert!(has(&b.game.corp.discard, ice));
                    assert_eq!(b.game.corp.credits, 9);
                }
                "tenma_line" => assert_eq!((site(&b, ice), site(&b, far)), ("hq".into(), server)),
                "isabel_mcguire" => assert!(has(&b.game.corp.hand, ice)),
                "mumbad_construction_co" => assert_eq!(piece(&b, ice).advancement, 1),
                "elizas_toybox" => assert_eq!(
                    (
                        piece(&b, ice).rezzed,
                        piece(&b, first).rezzed,
                        b.game.corp.credits
                    ),
                    (true, false, 5)
                ),
                _ => unreachable!(),
            }
        }
    }
}

#[test]
fn local_advancement_commits_the_limit_and_price_before_a_target() {
    use crate::{Occurrence, PaymentReason};
    for (print, price, counters) in [("the_holo_man", 4, 0), ("vladisibirsk_city_grid", 0, 2)] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let server = site(&b, root);
        let agenda = install(&mut b, "project_atlas", &server);
        install(&mut b, "defense_construct", &server);
        // Enough resources to pay twice. Only the turn limit blocks a second action.
        edit(&mut b, root).advancement = 4;
        begin_with_optional_start(&mut b, root);
        b.game.corp.credits = 10;
        let check = |b: &Board, used| {
            for seat in [Corp, Runner] {
                let limits =
                    crate::observation::turn_limits(&b.game, piece(b, root), seat).unwrap();
                assert_eq!(limits[0].1, used, "{print} for {seat:?}");
            }
        };
        activate(&mut b, root);
        question(&mut b, root);
        check(&b, true);
        assert_eq!(piece(&b, agenda).advancement, 0);
        assert_eq!(piece(&b, root).advancement, 4 - counters);
        assert_eq!(b.game.corp.credits, 10 - price);
        let opening = (price > 0).then(|| {
            let entry = b
                .game
                .activity()
                .events
                .iter()
                .find(|e| {
                    matches!(
                        e.fact,
                        Occurrence::Clicks {
                            side: Corp,
                            amount: -1,
                            spent: true
                        }
                    )
                })
                .unwrap();
            assert_eq!(entry.origin.cause.source().unwrap().uid, root);
            (entry.id, entry.origin)
        });
        let events = &b.game.activity().events;
        let mut debits = events.iter().filter(
            |e| matches!(e.fact, Occurrence::Credits(t) if t.is_payment() && t.side == Corp),
        );
        let payment = opening.map(|(click, origin)| {
            let debit = debits.next().unwrap();
            assert_eq!((debit.parent, debit.origin), (Some(click), origin));
            assert!(matches!(debit.fact, Occurrence::Credits(t)
                if t.delta == -price && t.purpose == Some(PaymentReason::Activation)));
            // Both components belong to the one click activation.
            (click, origin)
        });
        assert!(debits.next().is_none());

        // Each answer starts a new activity batch, also checked on a
        // reopened board. Only the receipt link crosses that boundary.
        select(&mut b, root, agenda);
        let events = &b.game.activity().events;
        assert!(
            !events.iter().any(
                |e| matches!(e.fact, Occurrence::Credits(t) if t.is_payment() && t.side == Corp)
            )
        );
        if let Some((click, origin)) = payment {
            assert!(events.iter().any(|e| {
                e.parent == Some(click)
                    && e.origin == origin
                    && matches!(e.fact, Occurrence::Counter {
                        card, kind: crate::CounterKind::Advancement, delta: 1.., ..
                    } if card.uid == agenda)
            }));
        }
        finish(&mut b);
        check(&b, true);
        assert_eq!(piece(&b, root).advancement, 4 - counters);
        assert_eq!(b.game.corp.credits, 10 - price);
        assert!(
            !b.game
                .actions()
                .iter()
                .any(|a| { matches!(a, Action::Ability { uid, .. } if *uid == root) })
        );
    }
}

#[test]
fn advancing_an_agenda_leaves_the_neighboring_upgrade_untouched() {
    for (print, count) in [
        ("pad_factory", 1),
        ("vladisibirsk_city_grid", 2),
        ("the_holo_man", 3),
        ("calibration_testing", 1),
        ("hype_machine", 1),
        ("reconstruction_contract", 2),
        ("reconstruction_contract", 0),
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let target = if piece(&b, root).id.card().kind == crate::Kind::Asset {
            "new".into()
        } else {
            site(&b, root)
        };
        let agenda = install(&mut b, "project_atlas", &target);
        let server = site(&b, agenda);
        let next = install(&mut b, "defense_construct", &server);
        edit(&mut b, root).advancement = 2;
        begin_with_optional_start(&mut b, root);
        activate(&mut b, root);
        select(&mut b, root, agenda);
        if print == "reconstruction_contract" {
            amount(&mut b, root, count);
        }
        finish(&mut b);
        assert_eq!(piece(&b, agenda).advancement, count, "{print}");
        assert_eq!(piece(&b, next).advancement, 0, "{print}");
    }
}

#[test]
fn removing_a_resource_retains_the_other_copy() {
    for print in ["contract_killer", "elizabeth_mills", "working_prototype"] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let resource = if print == "elizabeth_mills" {
            "open_market"
        } else {
            "smartware_distributor"
        };
        let selected = install(&mut b, resource, "");
        let other = install(&mut b, resource, "");
        edit(&mut b, root).power = 5;
        edit(&mut b, root).advancement = 2;
        start(&mut b);
        if print == "working_prototype" {
            ability(&mut b, root, 1);
        } else {
            activate(&mut b, root);
        }
        if print == "contract_killer" {
            answer(&mut b, root, false);
            assert_eq!(b.game.runner.hand.len(), 5);
        }
        select(&mut b, root, selected);
        finish(&mut b);
        if print == "working_prototype" {
            assert_eq!(b.game.runner.deck[0].uid, selected);
        } else {
            assert!(has(&b.game.runner.discard, selected));
        }
        assert!(installed(&b, other));
    }
}

#[test]
fn agenda_and_transaction_abilities_consume_exactly_the_selected_copy_or_counter() {
    for print in [
        "bryan_stinson",
        "drudge_work",
        "lady_liberty",
        "lakshmi_smartfabrics",
        "mark_yale",
        "quarantine_system",
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let mut add_target = || match print {
            "bryan_stinson" => archived(&mut b, "hedge_fund"),
            "mark_yale" | "quarantine_system" => {
                let mut agenda = copy(&mut b, "project_atlas");
                let uid = agenda.uid;
                agenda.agenda = 1;
                agenda.faceup = true;
                b.game.corp.scored.insert(0, agenda);
                b.game.corp.points += 2;
                uid
            }
            _ => hand(&mut b, "project_atlas"),
        };
        let keep = add_target();
        let take = add_target();
        if matches!(print, "mark_yale" | "quarantine_system") {
            install(&mut b, "palisade", "rd");
        }
        edit(&mut b, root).power = if print == "lady_liberty" { 1 } else { 2 };
        start(&mut b);
        if print == "mark_yale" {
            ability(&mut b, root, 1);
        } else {
            activate(&mut b, root);
        }
        if print == "lakshmi_smartfabrics" {
            amount(&mut b, root, 2);
            assert_eq!(piece(&b, root).power, 0);
            assert!(has(&b.game.corp.hand, keep) && has(&b.game.corp.hand, take));
        }
        select(&mut b, root, take);
        if print == "quarantine_system" {
            decline(&mut b, root);
        }
        let c = &b.game.corp;
        match print {
            "quarantine_system" => {
                assert_eq!(c.points, 2);
                assert!(has(&c.scored, keep));
                assert!(
                    b.game
                        .servers
                        .iter()
                        .flat_map(|s| &s.ice)
                        .all(|p| !p.rezzed)
                );
            }
            "bryan_stinson" => {
                assert!(has(&c.discard, keep));
                assert_eq!(c.credits, 14);
            }
            "mark_yale" => assert_eq!(
                (piece(&b, take).agenda, piece(&b, keep).agenda, c.credits),
                (0, 1, 8)
            ),
            "lakshmi_smartfabrics" => {
                assert!(
                    b.game
                        .protected_titles
                        .contains(&(id("project_atlas").unwrap(), b.game.serial))
                );
                assert_eq!(piece(&b, root).power, 0);
            }
            "drudge_work" => {
                assert!(has(&c.deck, take) && has(&c.hand, keep));
                assert_eq!(c.credits, 7);
            }
            "lady_liberty" => {
                assert!(has(&c.scored, take) && has(&c.hand, keep));
                assert_eq!(c.points, 2);
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn installing_from_hq_preserves_host_and_optional_follow_up_play() {
    for print in [
        "advanced_assembly_lines",
        "worlds_plaza",
        "bioroid_work_crew",
        "humanoid_resources",
    ] {
        for &play in if print == "humanoid_resources" {
            &[true, false][..]
        } else {
            &[false][..]
        } {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let hedge = hand(&mut b, "hedge_fund");
            let pad = hand(&mut b, "pad_campaign");
            hand(&mut b, "pad_campaign");
            start(&mut b);
            if print == "bioroid_work_crew" {
                let handle = b.game.uid(hedge);
                b.choose(|a| a["kind"] == "play" && a["card"] == handle);
            }
            activate(&mut b, root);
            select(&mut b, root, pad);
            choose_remote(&mut b);
            if print == "humanoid_resources" {
                assert!(installed(&b, pad));
                let size = b.game.corp.hand.len();
                decline(&mut b, root);
                choose_remote(&mut b);
                assert_eq!(b.game.corp.hand.len(), size);
                if play {
                    select(&mut b, root, hedge);
                } else {
                    decline(&mut b, root);
                }
                assert_eq!(b.game.corp.credits, if play { 13 } else { 9 });
            }
            assert!(installed(&b, pad));
            if print == "worlds_plaza" {
                assert!(installed(&b, root));
                assert_eq!(piece(&b, pad).host, Some(root));
                assert!(piece(&b, pad).rezzed);
            } else {
                assert!(has(&b.game.corp.discard, root));
            }
        }
    }
}

#[test]
fn whampoa_pays_with_one_hq_card_to_bottom_an_archived_card() {
    let mut b = table();
    let root = live(&mut b, "whampoa_reclamation", "new");
    let bottom = archived(&mut b, "hedge_fund");
    let cost = b.game.corp.hand[0].uid;
    start(&mut b);
    activate(&mut b, root);
    select(&mut b, root, cost);
    assert!(!b.game.actions().contains(&Action::Answer(false)));
    select(&mut b, root, bottom);
    assert!(has(&b.game.corp.discard, cost));
    assert_eq!(b.game.corp.deck.last().unwrap().uid, bottom);
}

#[test]
fn bamboo_dome_takes_one_card_and_orders_the_other_two() {
    let mut b = table();
    let root = live(&mut b, "bamboo_dome", "rd");
    start(&mut b);
    let [first, take, top] = std::array::from_fn(|i| b.game.corp.deck[i].uid);
    activate(&mut b, root);
    select(&mut b, root, take);
    select(&mut b, root, top);
    assert!(has(&b.game.corp.hand, take));
    assert_eq!(
        [b.game.corp.deck[0].uid, b.game.corp.deck[1].uid],
        [top, first]
    );
}

#[test]
fn jackson_recycles_a_single_copy_and_stops() {
    let mut b = table();
    let root = live(&mut b, "jackson_howard", "new");
    let keep = archived(&mut b, "ice_wall");
    let recycle = archived(&mut b, "ice_wall");
    start(&mut b);
    ability(&mut b, root, 1);
    select(&mut b, root, recycle);
    if b.game.prompt.is_some() {
        decline(&mut b, root);
    }
    assert!(has(&b.game.corp.discard, keep));
    assert!(has(&b.game.corp.deck, recycle));
}

#[test]
fn moon_pool_awards_advancement_only_for_recycled_agendas() {
    for result in ["skip", "recycle", "advance"] {
        let mut b = table();
        let root = live(&mut b, "moon_pool", "new");
        let wall = install(&mut b, "ice_wall", "rd");
        let agenda = hand(&mut b, "project_atlas");
        let bin = archived(&mut b, "hedge_fund");
        edit(&mut b, bin).faceup = false;
        start(&mut b);
        let mut expected = b.game.corp.hand.clone();
        expected.retain(|p| p.uid != agenda);
        activate(&mut b, root);
        select(&mut b, root, agenda);
        if !has(&b.game.corp.discard, agenda) {
            decline(&mut b, root);
        }
        assert!(has(&b.game.corp.discard, agenda));
        if result == "skip" {
            decline(&mut b, root);
        } else {
            select(&mut b, root, agenda);
            select(&mut b, root, bin);
            if result == "advance" {
                select(&mut b, root, wall);
            } else {
                decline(&mut b, root);
            }
        }
        finish(&mut b);
        assert_eq!(b.game.corp.hand, expected);
        assert_eq!(piece(&b, wall).advancement, i16::from(result == "advance"));
        assert_eq!(has(&b.game.corp.discard, agenda), result == "skip");
        assert_eq!(has(&b.game.corp.discard, bin), result == "skip");
    }
}

#[test]
fn free_operation_opens_work_crew_until_the_next_click_or_pass() {
    for split in [true, false] {
        let mut b = table();
        let crew = live(&mut b, "bioroid_work_crew", "new");
        let plutus = live(&mut b, "plutus", "new");
        let op = archived(&mut b, "hedge_fund");
        begin(&mut b);
        select(&mut b, plutus, op);
        if split && b.game.combined() {
            b.game.reopen_response(Runner).unwrap();
        }
        let handle = b.game.uid(crew);
        assert!(b.offers().iter().any(|a| a["card"] == handle));
        b.kind(if split { "continue" } else { "credit" });
        finish(&mut b);
        assert!(!b.offers().iter().any(|a| a["card"] == handle));
        assert_eq!(
            (b.game.corp.credits, b.game.corp.clicks),
            if split { (9, 3) } else { (10, 2) }
        );
    }
}
