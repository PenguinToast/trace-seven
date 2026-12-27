//! Cross-set Runner rulings for bypasses, hosted cards and access windows.
use super::*;
use crate::{Kind, Occurrence};
use trace7_cards::selection::ProgramArea;

#[test]
fn amanuensis_ignores_a_corp_tag_spend_for_b_1001() {
    ruling!([987], "Amanuensis ignores Corp tag removal by B-1001");
    let mut g = table();
    let p = rig(&mut g, "amanuensis");
    let bot = rez(&mut g, "b_1001", "new");
    g.runner.tags = 1;
    g.piece_mut(p).unwrap().power = 1;
    approach(&mut g, "hq");
    drive(&mut g, done, |g, _| ability(g, bot));
    assert_eq!(g.runner.tags, 0);
    assert_eq!(piece(&g, p).power, 1);
}

#[test]
fn wizards_chest_shuffles_even_a_short_search_and_installs_x_for_zero() {
    ruling!(
        [988, 989, 990],
        "Wizard’s Chest shuffles unchosen cards even on a short search; a free X install pays zero (fixture)"
    );
    for accept in [true, false] {
        let mut g = table();
        let p = rig(&mut g, "the_wizards_chest");
        g.successful = ["rd".into(), "archives".into(), "hq".into()].into();
        let x = add(&mut g, "bug_out_bag");
        let card = g.runner.hand.pop().unwrap();
        g.runner.deck.insert(0, card);
        let before = g
            .runner
            .deck
            .iter()
            .skip(1)
            .map(|p| p.uid)
            .collect::<Vec<_>>();
        activate(&mut g, p);
        let mut offered = false;
        play(&mut g, |g, m| {
            if target(g, m, x).is_some() {
                offered = true;
                assert!(g.runner.deck.is_empty());
                if !accept {
                    return prefer(m, Action::Runner(runner::Choice::Pass))
                        .or_else(|| prefer(m, Answer(false)));
                }
                return target(g, m, x);
            }
            prefer(m, Action::Runner(runner::Choice::Type(Kind::Resource)))
        });
        assert!(offered);
        assert_eq!(g.runner.deck.len(), 9 - usize::from(accept));
        assert_eq!(has(&g.rig, x), accept);
        assert_eq!(has(&g.runner.deck, x), !accept);
        assert_ne!(
            g.runner
                .deck
                .iter()
                .filter(|p| p.uid != x)
                .map(|p| p.uid)
                .collect::<Vec<_>>(),
            before
        );
        if accept {
            assert_eq!(piece(&g, x).power, 0);
        }
    }
}

#[test]
fn heliamphora_handles_a_short_purge_and_hosts_unseen_archives_cards_without_access() {
    ruling!(
        [991, 992],
        "Heliamphora purges short HQ and cannot inspect an Archives card added mid-breach"
    );
    for n in 0..=1 {
        let mut g = table();
        let p = rig(&mut g, "heliamphora");
        if n > 0 {
            add(&mut g, "hedge_fund");
        }
        g.purge().unwrap();
        settle(&mut g);
        assert!(has(&g.runner.discard, p));
        assert_eq!(g.corp.discard.len(), n);
    }
    let mut g = table();
    let p = rig(&mut g, "heliamphora");
    approach(&mut g, "archives");
    let secret = discard(&mut g, "offworld_office");
    g.begin_recording();
    assert!(runner::archive_replacements(&mut g, secret).unwrap());
    play(&mut g, |g, m| {
        assert!(
            m.iter()
                .all(|a| view::action(g, a)["id"] != "offworld_office")
        );
        prefer(m, Answer(true))
    });
    assert_eq!(piece(&g, secret).host, Some(p));
    assert_eq!(access_count(&g), 0);
}

#[test]
fn jeitinho_uses_an_ordinary_paid_install_from_the_heap_after_bypass() {
    ruling!(
        [999],
        "Jeitinho’s bypass installation from the heap costs a click and credits"
    );
    let mut g = table();
    let p = discard(&mut g, "jeitinho");
    g.corp.points = 4;
    let ice = rez(&mut g, "palisade", "hq");
    encounter(&mut g, ice);
    g.begin_recording();
    runner::bypassed(&mut g).unwrap();
    play(&mut g, |_, m| prefer(m, Answer(true)));
    assert!(has(&g.rig, p));
    assert_eq!((g.runner.credits, g.runner.clicks), (29, 3));
    let copy = piece(&g, p);
    assert!(copy.faceup);
    for seat in [Runner, Corp] {
        let board = crate::visibility::Board { g: &g, seat };
        assert!(board.visible(copy, crate::visibility::Zone::Installed));
    }
    assert!(g.activity().events.iter().any(|e|matches!(&e.fact,Occurrence::Installed{from:crate::Location::Discard,public:true,card,..} if card.uid==p&&card.handle==copy.handle&&card.print.name()=="jeitinho")));
}

fn host_access(m: &[Action], source: Uid) -> Option<Action> {
    m.iter()
        .find(|a| matches!(a,Encounter(Choice::HostAccess{uid,..}) if *uid==source))
        .cloned()
}

#[test]
fn cupellation_hosts_after_ambushes_and_from_archives_without_stealing_or_trashing() {
    ruling!(
        [1000, 1001, 1002, 1003, 1004],
        "Cupellation works after ambushes and from Archives without trashing, stealing, or replacing its host (fixture)"
    );
    for remote in [true, false] {
        let mut g = table();
        let tool = rig(&mut g, "cupellation");
        let card = if remote {
            put(&mut g, "urtica_cipher", "new")
        } else {
            discard(&mut g, "hedge_fund")
        };
        grip(&mut g, 3);
        let server = if remote {
            super::liberation::remote(&g, card)
        } else {
            "archives".into()
        };
        g.begin_recording();
        approach(&mut g, &server);
        drive(&mut g, done, |g, m| {
            if let Some(a) = host_access(m, tool) {
                assert_eq!(g.runner.hand.len(), if remote { 1 } else { 3 });
                return Some(a);
            }
            prefer(m, Answer(true))
        });
        assert_eq!(piece(&g, card).host, Some(tool));
        assert!(!g.stolen_this_turn && !g.trashed_corp_this_turn);
        assert_eq!(access_count(&g), 1);
        assert_eq!(
            remote,
            !g.activity()
                .events
                .iter()
                .any(|e| matches!(&e.fact,Occurrence::Accessed{from,..}if from=="archives"))
        );
        add(&mut g, "tithe");
        approach(&mut g, "hq");
        drive(&mut g, done, |_, m| {
            assert!(host_access(m, tool).is_none());
            prefer(m, Answer(false))
        });
    }
}

#[test]
fn hosting_flagship_removes_its_limit_for_the_remaining_rd_accesses() {
    ruling!(
        [1005, 1375],
        "Hosting Flagship lifts its persistent limit before further R&D accesses"
    );
    let mut g = table();
    let flag = rez(&mut g, "flagship", "rd");
    let tool = rig(&mut g, "cupellation");
    g.begin_recording();
    approach(&mut g, "rd");
    run::extra_access(&mut g, 2).unwrap();
    drive(&mut g, done, |g, m| {
        if g.accessed_card() == Some(flag) {
            return host_access(m, tool);
        }
        target(g, m, flag)
    });
    assert_eq!(piece(&g, flag).host, Some(tool));
    assert_eq!(access_count(&g), 4);
}

#[test]
fn spending_cupellation_for_two_more_accesses_discards_its_inactive_campaign() {
    ruling!(
        [1006],
        "A hosted campaign is inactive when Cupellation trashes itself for two more accesses (fixture)"
    );
    let mut g = table();
    let tool = rig(&mut g, "cupellation");
    let q = rez(&mut g, "nico_campaign", "new");
    let site = super::liberation::remote(&g, q);
    approach(&mut g, &site);
    drive(&mut g, done, |_, m| host_access(m, tool));
    assert_eq!(piece(&g, q).host, Some(tool));
    assert!(!piece(&g, q).rezzed);
    for _ in 0..4 {
        add(&mut g, "hedge_fund");
    }
    g.begin_recording();
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| prefer(m, Answer(true)));
    assert_eq!(access_count(&g), 3);
    assert!(has(&g.corp.discard, q));
    assert!(
        g.activity()
            .events
            .iter()
            .any(|e| matches!(&e.fact,Occurrence::Trash{card,by:None,..}if card.uid==q))
    );
}

#[test]
fn physarum_bypass_triggers_damage_and_installing_during_the_paid_window_is_too_late() {
    ruling!(
        [1007, 1008],
        "Physarum bypasses trigger damage and late installs miss the encounter (fixture)"
    );
    let mut g = table();
    let ice = rez(&mut g, "anansi", "hq");
    grip(&mut g, 4);
    rig(&mut g, "physarum_entangler");
    g.begin_recording();
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| prefer(m, Answer(true)));
    assert_eq!(g.runner.hand.len(), 1);
    assert!(
        g.activity()
            .events
            .iter()
            .any(|e| matches!(&e.fact,Occurrence::Bypassed{ice:p,..}if p.uid==ice))
    );
    let mut g = table();
    let target_ice = rez(&mut g, "whitespace", "hq");
    let p = discard(&mut g, "physarum_entangler");
    let chip = rig(&mut g, "simulchip");
    g.runner_state.trashed_program = true;
    encounter(&mut g, target_ice);
    g.begin_recording();
    activate(&mut g, chip);
    play(&mut g, |g, m| target(g, m, p));
    assert_eq!(piece(&g, p).host, Some(target_ice));
    drive(&mut g, done, |g, _| {
        assert!(!at(g, Window::Bypass));
        None
    });
    assert_eq!(g.runner.credits, 27);
}

#[test]
fn malandragem_uses_effective_strength_before_encounter_abilities() {
    ruling!(
        [1009],
        "Malandragem sees a static reduction at encounter start (fixture)"
    );
    let mut g = table();
    let ice = rez(&mut g, "palisade", "hq");
    let p = rig(&mut g, "malandragem");
    approach(&mut g, "hq");
    let base = run::strength(&g, ice).unwrap();
    g.run.as_mut().unwrap().strengthen(ice, 3 - base);
    drive(&mut g, done, |_, m| {
        prefer(m, Encounter(Choice::BypassPower))
    });
    assert_eq!(piece(&g, p).power, 1);
    assert!(!g.successful.is_empty());
}

#[test]
fn cataloguer_trashed_for_world_tree_cannot_replace_the_breach() {
    ruling!(
        [1021],
        "Cataloguer trashed through World Tree cannot replace the subsequent breach"
    );
    let mut g = table();
    let old = rig(&mut g, "cataloguer");
    rig(&mut g, "world_tree");
    g.begin_recording();
    approach(&mut g, "rd");
    drive(&mut g, done, |g, m| {
        target(g, m, old)
            .filter(|a| matches!(a, Action::Runner(runner::Choice::Pick(_))))
            .or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.runner.discard, old));
    assert_eq!(access_count(&g), 1);
}

#[test]
fn lobisomem_pays_a_single_counter_to_break_three_barrier_rows() {
    ruling!(
        [1022],
        "Lobisomem uses one counter to break several barrier subroutines"
    );
    let mut g = table();
    let ice = rez(&mut g, "pharos", "hq");
    let p = rig(&mut g, "lobisomem");
    encounter(&mut g, ice);
    run::boost(&mut g, p, 5);
    let a = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Encounter(Choice::PerRow {uid,count:3, cost:3,..}) if *uid==p))
        .unwrap();
    g.apply(a).unwrap();
    play(&mut g, |_, m| {
        m.iter()
            .find(|a| matches!(a, Encounter(Choice::Sub(_))))
            .cloned()
    });
    assert!(g.run.as_ref().unwrap().subs.iter().all(|s| s.broken));
    assert_eq!(piece(&g, p).power, 0);
    assert_eq!(g.runner.credits, 27);
}

#[test]
fn muse_reinstalls_the_program_trashed_for_memory_and_reserves_its_own_slot() {
    ruling!(
        [1023, 1024, 1025],
        "Muse reuses a program trashed for memory, reserves its own slot and counts hosted memory"
    );
    let mut g = table();
    let old = rig(&mut g, "unity");
    for _ in 0..3 {
        rig(&mut g, "gauss");
    }
    let muse = add(&mut g, "muse");
    runner::install_free(&mut g, muse).unwrap();
    play(&mut g, |g, m| {
        if has(&g.rig, muse) {
            assert!(!m.contains(&Action::Runner(runner::Choice::Trash(muse))));
        }
        prefer(m, Action::Runner(runner::Choice::Area(ProgramArea::Heap)))
            .or_else(|| target(g, m, old))
    });
    assert_eq!(piece(&g, old).host, Some(muse));
    assert_eq!(runner::memory(&g), 4);
}

#[test]
fn muse_can_use_environmental_testing_income_but_cannot_choose_an_unhostable_trojan() {
    ruling!(
        [1026, 1027],
        "Muse cannot search an uninstallable trojan but can spend Environmental Testing income"
    );
    let mut g = table();
    let resource = rig(&mut g, "environmental_testing");
    g.piece_mut(resource).unwrap().power = 3;
    g.runner.deck[0].id = id("hush").unwrap();
    g.runner.deck[1].id = id("carmen").unwrap();
    let hush = g.runner.deck[0].uid;
    let carmen = g.runner.deck[1].uid;
    g.runner.credits = 0;
    let muse = add(&mut g, "muse");
    runner::install_free(&mut g, muse).unwrap();
    play(&mut g, |g, m| {
        assert!(target(g, m, hush).is_none());
        prefer(m, Action::Runner(runner::Choice::Order(resource))).or_else(|| target(g, m, carmen))
    });
    assert_eq!(piece(&g, carmen).host, Some(muse));
    assert_eq!(g.runner.credits, 4);
    assert!(has(&g.runner.deck, hush));
}

#[test]
fn steelskin_redraw_resolves_before_piranhas_checks_the_remaining_grip() {
    ruling!(
        [1035],
        "Steelskin redraw from Piranhas damage precedes the grip comparison"
    );
    let mut g = table();
    rez(&mut g, "piranhas", "hq");
    add(&mut g, "steelskin_scarring");
    approach(&mut g, "hq");
    pass(&mut g);
    assert_eq!(g.runner.hand.len(), 2);
    assert!(!g.successful.is_empty());
}

#[test]
fn descent_stays_in_archives_and_hammer_shares_its_non_killer_limit() {
    ruling!(
        [1047, 1048],
        "Descent stays in Archives and Hammer’s non-killer limit is shared"
    );
    let mut g = table();
    let old = discard(&mut g, "descent");
    let ice = rez(&mut g, "hammer", "hq");
    g.begin_turn(Corp).unwrap();
    drive(&mut g, done, |_, _| None);
    assert!(has(&g.corp.discard, old));
    g.active = Runner;
    g.side = Runner;
    let [a, b, c] = ["boomerang", "botulus", "carmen"].map(|print| rig(&mut g, print));
    encounter(&mut g, ice);
    for source in [a, b, c] {
        let r = g.run.as_ref().unwrap();
        let limit = g.break_limits(source);
        if let Some((i, _)) = r.subs.iter().enumerate().find(|(_, s)| limit.eligible(s)) {
            let row = r.row_id(i).unwrap();
            run::confirm_break(&mut g, ice, source, vec![row]).unwrap();
            settle(&mut g);
        }
    }
    let rows = &g.run.as_ref().unwrap().subs;
    assert_eq!(rows.iter().filter(|s| s.broken).count(), 2);
    assert_eq!(rows[1].by, Some(c));
}

#[test]
fn lycian_keeps_chosen_subtypes_under_hush_but_drops_them_before_departed_rows_resolve() {
    ruling!(
        [1058, 1059, 1060, 1061],
        "Lycian retains chosen subtypes under Hush but loses them before a trashed ice resolves"
    );
    use crate::corp_extra::orders::Choice as Order;
    let mut g = table();
    let ice = put(&mut g, "lycian_multi_munition", "hq");
    g.rez(ice, 0).unwrap();
    play(&mut g, |_, _| Some(Action::CorpChoice(Order::GainTypes(1))));
    assert!(g.ice_has_type(piece(&g, ice), "barrier"));
    assert_eq!(run::live_subroutines(&g, piece(&g, ice)).count(), 3);
    rig(&mut g, "hush");
    g.trigger(ice, Event::TurnEnded).unwrap();
    settle(&mut g);
    assert!(piece(&g, ice).rezzed && g.ice_has_type(piece(&g, ice), "barrier"));
    encounter(&mut g, ice);
    let rows = run::live_subroutines(&g, piece(&g, ice)).collect::<Vec<_>>();
    g.trash(ice).unwrap();
    let before = g.corp.credits;
    for (index, row) in rows.into_iter().enumerate() {
        run::fire_captured(&mut g, ice, index as u16, row).unwrap();
        settle(&mut g);
    }
    assert_eq!(g.corp.credits, before);
    assert!(!ended(&g));
    assert!(!g.ice_has_type(piece(&g, ice), "barrier"));
}

#[test]
fn sorocaban_forces_one_corp_trash_and_allows_thunderbolts_runner_trash_separately() {
    ruling!(
        [1062, 1063],
        "Sorocaban Blade forces one Corp trash and allows a separate Runner trash from Thunderbolt"
    );
    let mut g = table();
    g.corp.identity.id = id("thunderbolt_armaments_peace_through_power").unwrap();
    let ice = put(&mut g, "sorocaban_blade", "hq");
    let resource = rig(&mut g, "red_team");
    let hw = rig(&mut g, "docklands_pass");
    g.begin_recording();
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        if g.side == Corp && target(g, m, resource).is_some() {
            assert!(!m.contains(&Answer(false)) && !m.contains(&Encounter(Choice::Decline)));
            return target(g, m, resource);
        }
        m.iter()
            .find(|a| matches!(a,Action::Rez{uid,..}if *uid==ice))
            .cloned()
            .or_else(|| target(g, m, hw))
            .or_else(|| prefer(m, Answer(true)))
    });
    let trash = g
        .activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            Occurrence::Trash { card, by, .. } => Some((card.uid, by)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(trash.contains(&(resource, Some(Corp))));
    assert!(trash.contains(&(hw, Some(Runner))));
    assert!(has(&g.runner.discard, hw));
    assert!(!g.successful.is_empty());
}

#[test]
fn cloud_eater_makes_the_nested_choice_before_selecting_a_target_on_a_forced_encounter() {
    ruling!(
        [1075, 1076],
        "Cloud Eater applies after a forced encounter, with the nested choice before the Corp selects a target"
    );
    let mut g = table();
    let ice = rez(&mut g, "cloud_eater", "hq");
    let p = rig(&mut g, "mayfly");
    let hw = rig(&mut g, "docklands_pass");
    approach(&mut g, "rd");
    run::encounter_ice(&mut g, ice).unwrap();
    g.settle().unwrap();
    let mut order = Vec::new();
    drive(&mut g, done, |g, m| {
        if let Some(a) = m.iter().find(|a| view::action(g, a)["mode"] == "trash") {
            order.push("choose");
            return Some(a.clone());
        }
        if g.side == Corp && target(g, m, hw).is_some() {
            order.push("target");
            return target(g, m, hw);
        }
        super::liberation::full(m, p)
    });
    assert_eq!(order, ["choose", "target"]);
}

#[test]
fn front_company_checks_protection_when_it_resolves_after_tributary_moves() {
    ruling!(
        [1077],
        "Front Company checks protection after Tributary moves to Archives"
    );
    let mut checks = 0;
    for first in [true, false] {
        let mut g = table();
        g.active = Corp;
        let root = rez(&mut g, "front_company", "new");
        let site = super::liberation::remote(&g, root);
        let ice = rez(&mut g, "tributary", &site);
        g.active = Runner;
        grip(&mut g, 3);
        g.begin_recording();
        approach(&mut g, "archives");
        drive(&mut g, done, |g, m| {
            if target(g, m, ice).is_some() && target(g, m, root).is_some() {
                checks += 1;
                return target(g, m, if first { ice } else { root });
            }
            prefer(m, Answer(true))
        });
        assert_eq!(super::liberation::remote(&g, ice), "archives");
        assert!(g.activity().events.iter().any(|e|matches!(&e.fact,Occurrence::IceMoved{card,server,outermost:true,..}if card.uid==ice&&server=="archives")));
        assert_eq!(g.runner.hand.len(), if first { 1 } else { 3 });
    }
    assert_eq!(checks, 2);
}

#[test]
fn detente_requires_its_own_hosted_cards_and_accesses_hq_once_without_a_breach() {
    ruling!(
        [1143, 1144],
        "Détente requires its own hosted cards and grants a single direct access without a breach"
    );
    let mut g = table();
    let hw = rig(&mut g, "detente");
    rig(&mut g, "docklands_pass");
    rez(&mut g, "palisade", "hq");
    rig(&mut g, "hush");
    rig(&mut g, "saci");
    g.combined = true;
    assert!(ability(&g, hw).is_none());
    let old = [0; 2].map(|_| {
        let uid = add(&mut g, "hedge_fund");
        g.host_corp(uid, hw).unwrap();
        crate::Source::from(piece(&g, uid))
    });
    g.begin_recording();
    activate(&mut g, hw);
    drive(&mut g, done, |_, _| None);
    assert_eq!(access_count(&g), 1);
    let mut returned = 0;
    for e in &g.activity().events {
        match &e.fact {
            Occurrence::Returned {
                card, hand, public, ..
            } => {
                returned += 1;
                assert!(*public && old.contains(card));
                assert_eq!(*hand, Some(crate::Source::from(piece(&g, card.uid))));
                assert_ne!(card.handle, hand.unwrap().handle);
            }
            Occurrence::Accessed { direct, from, .. } => assert!(*direct && from == "hq"),
            Occurrence::StandaloneBreach(_) => panic!("Détente does not breach"),
            _ => {}
        }
    }
    assert_eq!(returned, 2);
    assert!(g.successful.is_empty());
}

#[test]
fn scatter_field_sees_unrezzed_ice_and_stops_firing_after_replacing_itself() {
    ruling!(
        [1166, 1167, 1168],
        "Scatter Field loses its bonus even to unrezzed ice and stops firing after a self-replacement"
    );
    let mut g = table();
    let ice = rez(&mut g, "scatter_field", "hq");
    let other = put(&mut g, "m_i_c", "hq");
    let printed = piece(&g, ice).id.card().strength.unwrap();
    assert_eq!(run::strength(&g, ice), Some(printed));
    g.rez(other, 0).unwrap();
    settle(&mut g);
    g.runner.clicks = 0;
    approach(&mut g, "hq");
    drive(&mut g, done, |g, _| ability(g, other));
    assert_eq!(run::strength(&g, ice), Some(printed + 4));
    let fresh = add(&mut g, "palisade");
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        if g.phase == Phase::Replace {
            return target(g, m, ice);
        }
        target(g, m, fresh).or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.server("hq").unwrap().ice, fresh));
    assert!(has(&g.corp.discard, ice));
    assert_eq!(
        g.successful
            .servers()
            .iter()
            .filter(|s| s.as_str() == "hq")
            .count(),
        1
    );
}

#[test]
fn mycoweb_can_copy_its_own_sentry_row_three_times_then_choose_a_different_one() {
    ruling!(
        [1178],
        "Mycoweb can repeatedly target its own sentry subroutine before choosing a different one"
    );
    let mut g = table();
    let ice = rez(&mut g, "mycoweb", "hq");
    rig(&mut g, "chromatophores");
    encounter(&mut g, ice);
    fire(&mut g, ice, 2);
    let mut n = 0;
    play(&mut g, |g, m| {
        if m.contains(&Encounter(Choice::Sub(2))) {
            n += 1;
            return Some(Encounter(Choice::Sub(if n < 4 { 2 } else { 0 })));
        }
        target(g, m, ice)
    });
    assert_eq!(n, 4);
}

#[test]
fn a_recorded_damage_decision_keeps_only_legal_answers_on_the_exact_ice() {
    let mut g = table();
    let ice = rez(&mut g, "semak_samun", "hq");
    let other = rez(&mut g, "semak_samun", "rd");
    grip(&mut g, 2);
    approach(&mut g, "hq");
    for stop in [None, Some(other), Some(ice)] {
        let mut branch = g.clone();
        branch.set_recovery_stop(stop.map(crate::RecoveryStop::EncounterCost));
        drive(
            &mut branch,
            |g| done(g) || at(g, Window::SufferDamage),
            |_, _| None,
        );
        if stop == Some(ice) {
            assert_eq!(branch.actions(), [Encounter(Choice::EndRun)]);
            branch = super::super::ice_rows::restore(&branch);
            assert!(branch.recovery_stop.is_none());
            assert!(branch.apply(Encounter(Choice::TakeDamage(3))).is_err());
            branch.apply(Encounter(Choice::EndRun)).unwrap();
            drive(&mut branch, done, |_, _| None);
        }
        assert!(done(&branch) && branch.successful.is_empty());
        assert_eq!(branch.runner.hand.len(), 2);
    }
}

#[test]
fn semak_samun_nested_damage_cost_is_unpreventable_and_not_dealt_by_the_corp() {
    ruling!(
        [1180, 1253, 1254],
        "Semak-samun’s nested damage cost cannot be prevented or attributed to the Corp"
    );
    let mut g = table();
    rez(&mut g, "semak_samun", "hq");
    let shield = rig(&mut g, "airbladex_jsrf_ed");
    let p = rez(&mut g, "prana_condenser", "new");
    grip(&mut g, 3);
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| {
        assert!(!m.iter().any(|a| matches!(a, Action::Prevent(_))));
        prefer(m, Encounter(Choice::TakeDamage(3)))
    });
    assert!(!g.successful.is_empty());
    assert_ne!(g.runner_state.damaged_by_corp, Some(g.serial));
    assert!(g.runner.hand.is_empty());
    assert_eq!(piece(&g, shield).power, 3);
    assert_eq!(piece(&g, p).power, 0);
}
