use super::*;

#[test]
fn scored_clones_survives_replacement_and_fan_site_allows_voter_intimidation() {
    ruling!(
        [170, 193],
        "Scored Clones stays in place and Fan Site allows Voter Intimidation"
    );
    let mut b = setup(Corp);
    let current = hand(&mut b, "clones_are_not_people");
    let site = install(&mut b, "fan_site", "");
    let voter = hand(&mut b, "voter_intimidation");
    assert!(!playable(&b, voter));
    play_copy(&mut b, current);
    finish(&mut b);
    let agenda = score(&mut b, "hostile_takeover");
    resolve(&mut b, |b, a| card(b, a, agenda).or_else(|| accept(b)));
    assert!(has(&b.game.runner.scored, site));
    assert!(has(&b.game.corp.scored, current));
    assert!(playable(&b, voter));
    play(&mut b, "service_outage");
    finish(&mut b);
    act(&mut b, Runner);
    top(&mut b, "hostile_takeover");
    start_run(&mut b, "rd");
    resolve(&mut b, |_, a| a.iter().position(|v| v["access"] == "steal"));
    assert!(has(&b.game.corp.scored, current));
    assert_eq!(b.game.corp.points, 2);
}

#[test]
fn the_exchange_compares_even_its_own_rez_against_the_corp_identity() {
    ruling!(
        [179],
        "Stock Exchange compares factions against the identity, even on rez"
    );
    for (identity_name, n) in [
        ("weyland_consortium_built_to_last", 5),
        ("jinteki_personal_evolution", 6),
    ] {
        let mut b = setup(Corp);
        identity(&mut b, identity_name);
        live(&mut b, "indian_union_stock_exchange", "new");
        assert_eq!(b.game.corp.credits, n);
        live(&mut b, "pad_campaign", "new");
        assert_eq!(b.game.corp.credits, n + 1);
        play(&mut b, "hedge_fund");
        resolve(&mut b, |_, _| None);
        assert_eq!(b.game.corp.credits, n + 6);
    }
}

#[test]
fn license_can_install_an_unrezzable_judge_excluded_from_worlds_plaza() {
    ruling!(
        [196],
        "Unrezable Judge can be installed by License Acquisition, not Worlds Plaza"
    );
    let mut b = table();
    let plaza = live(&mut b, "worlds_plaza", "new");
    roots::start(&mut b);
    b.game.corp.hand.clear();
    let judge = hand(&mut b, "zealous_judge");
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|v| matches!(v,Action::Ability{uid,..} if *uid==plaza))
    );
    score(&mut b, "license_acquisition");
    resolve(&mut b, |b, a| {
        card(b, a, judge).or_else(|| install_at_new(b, a))
    });
    assert!(installed(&b, judge));
    assert!(!piece(&b, judge).rezzed);
}

#[test]
fn subcontract_remains_in_play_when_the_first_operation_enables_the_second() {
    ruling!(
        [198],
        "Subcontract stays in play while choosing a newly drawn or newly affordable operation"
    );
    for draw in [false, true] {
        let mut b = setup(Corp);
        let sub = hand(&mut b, "subcontract");
        let pay = if draw {
            top(&mut b, "hedge_fund")
        } else {
            hand(&mut b, "hedge_fund")
        };
        let first = hand(
            &mut b,
            if draw {
                "anonymous_tip"
            } else {
                "beanstalk_royalties"
            },
        );
        b.game.runner.tags = 1;
        b.game.corp.credits = piece(&b, sub).id.card().cost.unwrap_or(0) + if draw { 5 } else { 2 };
        play_copy(&mut b, sub);
        resolve(&mut b, |b, a| {
            assert!(!has(&b.game.corp.discard, sub));
            card(b, a, first).or_else(|| card(b, a, pay))
        });
        assert_eq!(b.game.corp.credits, 9);
        assert!(has(&b.game.corp.discard, sub) && has(&b.game.corp.discard, pay));
    }
}

#[test]
fn trashing_inactive_assets_cannot_recycle_or_give_publicity() {
    ruling!(
        [215, 220],
        "Inactive assets cannot recycle or give bad publicity when trashed"
    );
    let mut b = setup(Corp);
    let marilyn = install(&mut b, "marilyn_campaign", "new");
    let factory = install(&mut b, "illegal_arms_factory", "new");
    b.game
        .trash_corp_group(Runner, vec![marilyn, factory], true)
        .unwrap();
    settle(&mut b);
    resolve(&mut b, |b, _| accept(b));
    assert!(has(&b.game.corp.discard, marilyn));
    assert_eq!(b.game.bad_pub, 0);
}

#[test]
fn audacity_requires_at_least_two_other_cards_in_hq() {
    ruling!([233], "Audacity needs exactly two other cards at minimum");
    let mut b = setup(Corp);
    b.game.corp.hand.clear();
    let op = hand(&mut b, "audacity");
    hand(&mut b, "ice_wall");
    assert!(!playable(&b, op));
    hand(&mut b, "ice_wall");
    assert!(playable(&b, op));
}

#[test]
fn success_advances_five_times_after_jemison_and_triggers_built_to_last_once() {
    ruling!(
        [246, 543],
        "Success advances one card five separate times for NAPD, after Jemison and only once for Built to Last"
    );
    for jemison in [true, false] {
        let mut b = setup(Corp);
        let source = identity(
            &mut b,
            if jemison {
                "jemison_astronautics_sacrifice_audacity_success"
            } else {
                "weyland_consortium_built_to_last"
            },
        );
        let wall = install(&mut b, "ice_wall", "rd");
        let target = install(&mut b, "oaktown_renovation", "new");
        let agenda = scored(&mut b, Corp, "napd_contract");
        b.game.bad_pub = 1;
        let op = play(&mut b, "success");
        resolve(&mut b, |b, a| {
            if !b.game.trigger_order().is_empty() {
                assert!(!jemison);
                assert_eq!(b.game.trigger_order(), [source, target]);
                assert_eq!(piece(b, target).advancement, 1);
                return card(b, a, target);
            }
            if b.game.prompt.is_some_and(|p| p.source == source) {
                assert!(jemison);
                assert_eq!(piece(b, target).advancement, 0);
                return card(b, a, wall);
            }
            card(b, a, agenda).or_else(|| card(b, a, target))
        });
        assert_eq!(piece(&b, wall).advancement, if jemison { 3 } else { 0 });
        assert_eq!(piece(&b, target).advancement, 5);
        assert_eq!(
            b.game.corp.credits,
            5 - piece(&b, op).id.card().cost.unwrap() + 11 + if jemison { 0 } else { 2 }
        );
    }
}

#[test]
fn restore_reveals_the_unrezzed_copy_and_removes_each_duplicate() {
    ruling!(
        [267],
        "Restore reveals unrezzed installs and removes duplicate agendas and ice"
    );
    for print in ["project_beale", "wotan"] {
        let mut b = setup(Corp);
        let first = roots::archived(&mut b, print);
        let second = roots::archived(&mut b, print);
        for uid in [first, second] {
            edit(&mut b, uid).faceup = false;
        }
        play(&mut b, "restore");
        let mut disclosed = false;
        resolve(&mut b, |b, a| {
            disclosed |= b.game.activity().events.iter().any(|e|matches!(&e.fact,crate::Occurrence::Reveal{ids,..} if ids.contains(&id(print).unwrap())));
            card(b, a, first).or_else(|| install_at_new(b, a))
        });
        disclosed |= b.game.activity().events.iter().any(|e|matches!(&e.fact,crate::Occurrence::Reveal{ids,..} if ids.contains(&id(print).unwrap())));
        assert!(installed(&b, first) && !piece(&b, first).rezzed);
        assert!(has(&b.game.corp.removed, second));
        assert!(disclosed);
    }
}

#[test]
fn harishchandra_shows_the_remaining_grip_without_choosing_a_damage_victim() {
    ruling!(
        [194],
        "Harishchandra exposes the remaining grip without choosing damage victims"
    );
    let mut results = std::collections::HashSet::new();
    for offset in 0..8 {
        let mut b = setup(Corp);
        let source = identity(&mut b, "harishchandra_ent_where_youre_the_star");
        for _ in 0..offset {
            b.game.random(10000);
        }
        b.game.runner.tags = 1;
        let grip = ids(&b.game.runner.hand);
        b.game.start_card(source);
        b.game.damage(1, DamageType::Net).unwrap();
        settle(&mut b);
        assert_eq!(b.game.phase, Phase::Action);
        results.insert(
            grip.iter()
                .position(|&uid| has(&b.game.runner.discard, uid))
                .unwrap(),
        );
        let frame = frame(&b, Corp);
        let visible = frame["runner"]["hand"].as_array().unwrap();
        assert_eq!(visible.len(), 4);
        assert!(visible.iter().all(|v| v["id"].is_string()));
    }
    assert!(results.len() > 1);
}

#[test]
fn two_work_crews_can_rez_and_install_after_a_terminal() {
    ruling!(
        [228],
        "Work Crew can rez after a terminal operation and use multiple copies in the next window"
    );
    let mut b = setup(Corp);
    let left = install(&mut b, "bioroid_work_crew", "new");
    let right = install(&mut b, "bioroid_work_crew", "new");
    let wall = hand(&mut b, "ice_wall");
    let pad = hand(&mut b, "pad_campaign");
    b.game.corp.credits = 8;
    b.game.corp.hand.retain(|p| p.uid == wall || p.uid == pad);
    b.hold(Corp, "end-window");
    play(&mut b, "ipo");
    assert_eq!(b.game.corp.clicks, 0);
    for (crew, card) in [(left, wall), (right, pad)] {
        let handle = b.game.uid(crew);
        roots::during(&mut b, |r| r["kind"] == "rez" && r["card"] == handle);
        roots::during(&mut b, |r| r["kind"] == "ability" && r["card"] == handle);
        if b.game.actions().contains(&Action::Select(card)) {
            exact(&mut b, Action::Select(card));
        }
        exact(
            &mut b,
            Action::Install {
                uid: card,
                server: Some("new".into()),
                cost: 0,
            },
        );
        assert!(installed(&b, card));
    }
}

#[test]
fn wake_up_call_requires_a_target_and_lets_the_runner_trash_protected_mercs() {
    ruling!(
        [276],
        "Wake Up Call requires a target and lets the Runner trash protected Mercs"
    );
    let mut b = setup(Corp);
    let op = hand(&mut b, "wake_up_call");
    b.game.trashed_corp_last_turn = true;
    assert!(!playable(&b, op));
    let mercs = install(&mut b, "jarogniew_mercs", "");
    let other = install(&mut b, "kati_jones", "");
    assert!(playable(&b, op));
    play_copy(&mut b, op);
    resolve(&mut b, |b, a| {
        card(b, a, mercs)
            .or_else(|| a.iter().position(|x| x["mode"] == "trash"))
            .or_else(|| accept(b))
    });
    assert!(has(&b.game.runner.discard, mercs));
    assert!(installed(&b, other));
}

#[test]
fn amani_sees_the_new_medical_breakthrough_at_the_score_checkpoint() {
    ruling!(
        [302],
        "Medical Breakthrough already modifies Amani Senai at the score checkpoint"
    );
    let mut b = setup(Corp);
    live(&mut b, "amani_senai", "new");
    for expected in [3, 2] {
        let target = install(&mut b, "daily_casts", "");
        score(&mut b, "medical_breakthrough");
        let mut seen = false;
        resolve(&mut b, |b, a| {
            let frame = frame(b, b.game.side);
            if frame["traceBid"].is_object() {
                seen = true;
                assert_eq!(frame["traceBid"]["base"], expected);
                return bid(a, 0);
            }
            card(b, a, target).or_else(|| accept(b))
        });
        assert!(seen);
    }
}

#[test]
fn loki_copies_wardens_prefix_and_gets_a_distinct_new_one() {
    ruling!(
        [313, 318],
        "Newest static subroutine comes first and Loki copies the granted Warden row too"
    );
    for last in [false, true] {
        let mut b = setup(Corp);
        let eli = live(&mut b, "eli_1_0", "rd");
        let warden = install(&mut b, "warden_fatuma", "new");
        if !last {
            b.game.rez(warden, 0).unwrap();
            settle(&mut b);
        }
        play(&mut b, "wetwork_refit");
        resolve(&mut b, |b, a| card(b, a, eli));
        if last {
            b.game.rez(warden, 0).unwrap();
            settle(&mut b);
        }
        let rows =
            |b: &Board, uid| run::live_subroutines(&b.game, piece(b, uid)).collect::<Vec<_>>();
        let original = rows(&b, eli);
        let is_warden = |row: &crate::cards::ice::Row| {
            matches!(row.instruction, crate::cards::ice::Subroutine::Resolve(_))
        };
        assert!(is_warden(&original[usize::from(!last)]));
        let loki = live(&mut b, "loki", "hq");
        act(&mut b, Runner);
        b.hold(Runner, "encounter-ice");
        start_run(&mut b, "hq");
        roots::through(&mut b, |b| b.game.actions().contains(&Action::Select(eli)));
        select(&mut b, eli);
        let copied = rows(&b, loki);
        assert_eq!(copied.iter().filter(|r| is_warden(r)).count(), 2);
        assert!(is_warden(&copied[original.len()]));
    }
}

#[test]
fn standard_procedure_offers_every_type_regardless_of_grip_contents() {
    ruling!(
        [316],
        "Standard Procedure allows all real types, even one absent from the grip"
    );
    use crate::{Kind::*, corp_extra::orders::Choice};
    let mut b = setup(Corp);
    b.game.successful_last_turn = true;
    let op = play(&mut b, "standard_procedure");
    let menu = b.game.actions();
    let all = [
        Event, Resource, Hardware, Program, Ice, Agenda, Operation, Upgrade, Asset, Identity,
    ]
    .map(|k| Action::CorpChoice(Choice::Type(k)));
    assert_eq!(menu.len(), all.len());
    assert!(all.iter().all(|x| menu.contains(x)));
    exact(&mut b, Action::CorpChoice(Choice::Type(Asset)));
    assert_eq!(
        b.game.corp.credits,
        5 - piece(&b, op).id.card().cost.unwrap()
    );
}

#[test]
fn fast_break_commits_the_number_before_drawing_then_allows_early_completion() {
    ruling!(
        [344],
        "Fast Break fixes draw count before drawing, while later installs are optional"
    );
    let mut b = setup(Corp);
    for _ in 0..2 {
        let mut p = super::super::super::identity::copy(&mut b, "fan_site");
        p.score_value = Some(0);
        b.game.enter_score_area(p, Runner, false).unwrap();
    }
    let wall = top(&mut b, "ice_wall");
    let pad = hand(&mut b, "pad_campaign");
    play(&mut b, "fast_break");
    let mut count = false;
    resolve(&mut b, |b, a| {
        if bid(a, 2).is_some() {
            assert!(has(&b.game.corp.deck, wall));
            count = true;
            return bid(a, 1);
        }
        if installed(b, wall) {
            return None;
        }
        card(b, a, wall).or_else(|| install_at_new(b, a))
    });
    assert!(count);
    assert!(installed(&b, wall));
    assert!(has(&b.game.corp.hand, pad));
}

#[test]
fn hangeki_permits_accessing_an_installed_ice_and_removing_it_with_imp() {
    ruling!(
        [349],
        "Installed ice is a legal Hangeki access, including an Imp trash"
    );
    let mut b = setup(Corp);
    let wall = install(&mut b, "ice_wall", "rd");
    let imp = install(&mut b, "imp", "");
    b.game.trashed_corp_last_turn = true;
    let op = play(&mut b, "hangeki");
    resolve(&mut b, |b, a| {
        card(b, a, wall)
            .or_else(|| card(b, a, imp))
            .or_else(|| {
                a.iter()
                    .position(|v| v["accessSource"] == "imp" || v["mode"] == "access")
            })
            .or_else(|| accept(b))
    });
    assert!(has(&b.game.corp.discard, wall));
    assert!(has(&b.game.corp.removed, op));
}

#[test]
fn hunting_grounds_cannot_prevent_a_condition_counter_triggering_on_encounter() {
    ruling!(
        [352],
        "Hunting Grounds cannot prevent an encounter trace from a condition counter"
    );
    let mut b = setup(Corp);
    let wall = live(&mut b, "ice_wall", "rd");
    let grounds = install(&mut b, "hunting_grounds", "");
    play(&mut b, "eavesdrop");
    resolve(&mut b, |b, a| card(b, a, wall));
    act(&mut b, Runner);
    start_run(&mut b, "rd");
    resolve(&mut b, |b, a| {
        assert!(!b.game.prompt.is_some_and(|p| p.source == grounds));
        bid(a, 0)
    });
    assert_eq!(b.game.runner.tags, 1);
}

#[test]
fn starting_publicity_is_not_gained_for_the_outfit() {
    ruling!(
        [353],
        "Valencia gives starting publicity without The Outfit income"
    );
    let mut b = table();
    identity(&mut b, "valencia_estevez_the_angel_of_cayambe");
    let source = identity(&mut b, "the_outfit_family_owned_and_operated");
    roots::start(&mut b);
    assert_eq!(b.game.bad_pub, 1);
    assert_eq!(b.game.corp.credits, 5);
    b.game
        .effects(Corp, source, &[crate::Effect::BadPublicity(1)])
        .unwrap();
    settle(&mut b);
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.corp.credits, 8);
}

#[test]
fn the_seventh_point_precedes_lethal_identity_damage() {
    ruling!(
        [574],
        "Winning the last point beats lethal Personal Evolution damage"
    );
    let mut b = setup(Runner);
    identity(&mut b, "jinteki_personal_evolution");
    b.game.goal = 7;
    for _ in 0..2 {
        scored(&mut b, Runner, "priority_requisition");
    }
    b.game.runner.hand.clear();
    top(&mut b, "hostile_takeover");
    start_run(&mut b, "rd");
    resolve(&mut b, |_, a| a.iter().position(|v| v["access"] == "steal"));
    assert_eq!(b.game.winner, Some(Runner));
    assert_eq!(b.game.runner.points, 7);
    assert!(b.game.actions().is_empty());
}
