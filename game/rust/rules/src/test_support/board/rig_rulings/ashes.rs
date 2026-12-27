//! Ashes rulings use printed physical cards. When the TS position injected a
//! custom effect, stage its result through the ordinary mutation API instead.
use super::*;
use crate::{Kind, Occurrence};

#[test]
fn chisel_checks_strength_before_leech_actions_and_the_encounter_toll() {
    ruling!(
        [361, 402, 587],
        "Chisel sees static and simultaneous reductions before a paid Leech or the ice encounter toll (fixture)"
    );
    for tool in ["leech", "devil_charm", "static"] {
        let mut g = table();
        let ice = rez(&mut g, "tollbooth", "hq");
        let chisel = rig(&mut g, "chisel");
        let aid = (tool != "static").then(|| rig(&mut g, tool));
        if let Some(p) = aid
            && tool == "leech"
        {
            g.piece_mut(p).unwrap().virus = 1;
        }
        approach(&mut g, "hq");
        let strength = run::strength(&g, ice).unwrap();
        g.run
            .as_mut()
            .unwrap()
            .strengthen(ice, i16::from(tool != "static") - strength);
        let mut leech = false;
        drive(
            &mut g,
            |g| ended(g) || at(g, Window::Movement),
            |g, m| {
                let p = aid?;
                if tool == "devil_charm" {
                    return prefer(m, Action::Runner(runner::Choice::Order(p)))
                        .or_else(|| prefer(m, Encounter(Choice::Order(p))))
                        .or_else(|| prefer(m, Answer(true)));
                }
                if let Some(a) = ability(g, p) {
                    leech = true;
                    assert_eq!(piece(g, chisel).virus, 1);
                    return Some(a);
                }
                None
            },
        );
        assert_eq!(leech, tool == "leech");
        assert_eq!(has(&g.corp.discard, ice), tool != "leech", "{tool}");
        assert_eq!(g.runner.credits, if tool == "leech" { 27 } else { 30 });
    }
}

#[test]
fn stargate_removes_only_the_selected_second_card_and_is_used_even_when_stopped() {
    ruling!(
        [362],
        "Stargate preserves the rest of R&D and expends its use even on failure"
    );
    for fail in [false, true] {
        let mut g = table();
        let p = rig(&mut g, "stargate");
        let mut expected = g.corp.deck.iter().map(|p| p.uid).collect::<Vec<_>>();
        let second = expected[1];
        if fail {
            rez(&mut g, "palisade", "rd");
        } else {
            expected.remove(1);
        }
        activate(&mut g, p);
        drive(&mut g, done, |_, m| {
            prefer(
                m,
                Action::Runner(runner::Choice::Resource(runner::resource::Choice::Card(
                    second,
                ))),
            )
        });
        assert_eq!(
            g.corp.deck.iter().map(|p| p.uid).collect::<Vec<_>>(),
            expected
        );
        assert!(ability(&g, p).is_none());
    }
}

#[test]
fn lucky_charm_interrupts_corp_choices_and_unless_costs_but_not_runner_effects() {
    ruling!(
        [369],
        "Lucky Charm interrupts Corp choices and unless costs, but not Runner effects (fixture)"
    );
    for print in ["funhouse", "gold_farmer", "runner"] {
        let mut g = table();
        let p = rig(&mut g, "lucky_charm");
        rez(
            &mut g,
            if print == "runner" { "palisade" } else { print },
            "hq",
        );
        g.successful.push("hq".into());
        approach(&mut g, "hq");
        if print == "runner" {
            run::end_from_card(&mut g, p).unwrap();
            settle(&mut g);
            assert!(ended(&g));
            assert!(has(&g.rig, p));
        } else {
            drive(&mut g, ended, |_, m| {
                prefer(m, Encounter(Choice::EndRun))
                    .or_else(|| {
                        m.iter()
                            .find(|a| matches!(a, Encounter(Choice::Resolve(_))))
                            .cloned()
                    })
                    .or_else(|| prefer(m, Answer(true)))
            });
            assert!(has(&g.runner.removed, p), "{print}");
        }
    }
}

fn hardware(g: &mut Game, print: &str) -> Uid {
    g.serial += 1;
    add(g, print)
}

#[test]
fn masterwork_can_combine_az_and_cezve_discounts_at_run_start() {
    ruling!(
        [370, 649],
        "Masterwork combines Az’s discount and can use Cezve at run start"
    );
    for az in [false, true] {
        let mut g = table();
        if az {
            g.runner.identity.id = id("az_mccaffrey_mechanical_prodigy").unwrap();
        }
        rig(&mut g, "masterwork_v37");
        let bank = rig(&mut g, "cezve");
        let hw = hardware(&mut g, "gachapon");
        g.runner.credits = 0;
        if az {
            g.piece_mut(bank).unwrap().credits = 0;
        }
        approach(&mut g, "hq");
        drive(&mut g, done, |g, m| {
            target(g, m, hw)
                .filter(|a| matches!(a, Action::Runner(_)))
                .or_else(|| prefer(m, Answer(true)))
        });
        assert!(has(&g.rig, hw));
        assert_eq!(piece(&g, bank).credits, i16::from(!az));
        assert_eq!(g.runner.credits, 0);
    }
}

#[test]
fn masterwork_and_topan_can_order_install_draw_and_damage_either_way() {
    ruling!(
        [1241],
        "Topán damage and Masterwork draw can be ordered either way"
    );
    for draw_first in [true, false] {
        let mut g = table();
        g.runner.identity.id = id("topan_ormas_leader").unwrap();
        let topan = g.runner.identity.uid;
        let console = rig(&mut g, "masterwork_v37");
        let switch = hardware(&mut g, "flip_switch");
        g.begin_recording();
        activate(&mut g, topan);
        let mut ordered = false;
        play(&mut g, |g, m| {
            if target(g, m, console).is_some() && target(g, m, topan).is_some() {
                ordered = true;
                for source in [console, topan] {
                    let action = target(g, m, source).unwrap();
                    assert_eq!(crate::view::action(g, &action)["trigger"], "install");
                }
                return target(g, m, if draw_first { console } else { topan });
            }
            target(g, m, switch).or_else(|| prefer(m, Answer(true)))
        });
        assert!(ordered);
        let log = &g.activity().events;
        let draw = log
            .iter()
            .position(|e| matches!(e.fact, Occurrence::Draw { side: Runner, .. }))
            .unwrap();
        let damage = log
            .iter()
            .position(|e| matches!(e.fact, Occurrence::Damage { .. }))
            .unwrap();
        assert_eq!(draw < damage, draw_first);
    }
}

fn confirm_live(g: &mut Game, p: Uid) {
    let r = g.run.as_ref().unwrap();
    let ice = r.ice.unwrap();
    let ids = r
        .subs
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.broken && !s.fired)
        .map(|(i, _)| r.row_id(i).unwrap())
        .collect();
    run::confirm_break(g, ice, p, ids).unwrap();
    settle(g);
}

#[test]
fn a_leech_assisted_full_break_pays_once_even_after_an_extra_row_is_broken() {
    ruling!(
        [371, 413],
        "A strength aid still allows a full-break reward and extra subs cannot pay it twice (fixture)"
    );
    for (print, wall, gain) in [("bukhgalter", "karuna", 2), ("makler", "palisade", 1)] {
        let mut g = table();
        let ice = rez(&mut g, wall, "hq");
        let p = rig(&mut g, print);
        let leech = rig(&mut g, "leech");
        g.piece_mut(leech).unwrap().virus = 1;
        encounter(&mut g, ice);
        activate(&mut g, leech);
        settle(&mut g);
        confirm_live(&mut g, p);
        assert_eq!(g.runner.credits, 30 + gain);
        run::grant(&mut g, ice, id("marker").unwrap()).unwrap();
        confirm_live(&mut g, p);
        assert_eq!(g.runner.credits, 30 + gain);
    }
}

#[test]
fn supercorridor_checks_equal_pools_on_resolution_after_other_turn_end_income() {
    ruling!(
        [376],
        "Supercorridor compares pools at resolution (fixture)"
    );
    let mut g = table();
    rig(&mut g, "supercorridor");
    g.runner.credits = 29;
    runner::notify(&mut g, Event::DiscardEnded).unwrap();
    g.gain(Runner, 1).unwrap();
    play(&mut g, |_, m| prefer(m, Answer(true)));
    assert_eq!(g.runner.credits, 32);
}

#[test]
fn gauss_refreshes_without_stacking_and_penrose_retains_fracter_after_its_install_turn() {
    ruling!(
        [377, 419],
        "Gauss refreshes without stacking; Penrose retains fracter after install turn"
    );
    let mut g = table();
    let a = rig(&mut g, "gauss");
    let b = rig(&mut g, "penrose");
    g.return_to_hand(a).unwrap();
    runner::install_free(&mut g, a).unwrap();
    settle(&mut g);
    assert_eq!(run::strength(&g, a), Some(4));
    g.serial += 1;
    assert_eq!(run::strength(&g, a), Some(1));
    assert!(piece(&g, b).id.card().has_subtype("fracter"));
    let ice = rez(&mut g, "palisade", "hq");
    encounter(&mut g, ice);
    assert!(breaking(&g.actions(), b).is_none());
}

#[test]
fn a_pelangi_subtype_granted_after_encounter_start_never_adds_a_bypass() {
    ruling!(
        [378, 412, 939],
        "Pelangi offers only ice subtypes and is too late to create encounter bypass triggers (fixture)"
    );
    for (print, breaker, ty) in [
        ("palisade", "afterimage", "sentry"),
        ("funhouse", "curupira", "barrier"),
    ] {
        let mut g = table();
        let ice = rez(&mut g, print, "hq");
        let b = rig(&mut g, breaker);
        let p = rig(&mut g, "pelangi");
        g.piece_mut(b).unwrap().power = 3;
        approach(&mut g, "hq");
        drive(
            &mut g,
            |g| at(g, Window::EncounterIce) && g.side == Runner,
            |_, m| prefer(m, Encounter(Choice::TakeTags(1))).or_else(|| prefer(m, Answer(true))),
        );
        activate(&mut g, p);
        play(&mut g, |_, m| {
            assert!(!m.contains(&runner::subtype_choice("fracter")));
            prefer(m, runner::subtype_choice(ty))
        });
        assert!(g.ice_has_type(piece(&g, ice), ty));
        assert_eq!(piece(&g, p).virus, 1);
        assert!(g.run.as_ref().unwrap().bypassed.is_none());
        assert!(at(&g, Window::EncounterIce));
    }
}

#[test]
fn type_choices_expire_with_encounter_and_added_damage_is_not_recursive() {
    ruling!(
        [390, 433],
        "Type selection expires with the encounter and Saisentan’s extra damage does not recurse (fixture)"
    );
    use crate::corp_extra::orders::Choice as Order;
    for print in ["engram_flush", "saisentan"] {
        let mut g = table();
        let ice = rez(&mut g, print, "hq");
        grip(&mut g, 12);
        approach(&mut g, "hq");
        drive(
            &mut g,
            |g| at(g, Window::EncounterIce),
            |_, m| prefer(m, Action::CorpChoice(Order::Type(Kind::Event))),
        );
        if print == "saisentan" {
            // A granted subroutine uses the same source as the printed ones.
            let row = run::live_subroutines(&g, piece(&g, ice)).next().unwrap();
            run::fire_captured(&mut g, ice, 3, row).unwrap();
            settle(&mut g);
        }
        drive(&mut g, |g| at(g, Window::Movement), |_, _| None);
        assert_eq!(
            g.runner.discard.len(),
            if print == "saisentan" { 8 } else { 2 }
        );
        arrow(&mut g, ice, 0);
        assert_eq!(
            g.runner.discard.len(),
            if print == "saisentan" { 9 } else { 2 }
        );
    }
}

#[test]
fn colossus_reads_the_copies_advancement_and_loot_box_trashes_the_copy() {
    ruling!(
        [393, 448],
        "A copied subroutine reads and trashes the ice that gained it (fixture)"
    );
    let mut g = table();
    let loot = rez(&mut g, "loot_box", "rd");
    let col = rez(&mut g, "colossus", "archives");
    let copy = rez(&mut g, "palisade", "hq");
    g.piece_mut(copy).unwrap().advancement = 3;
    encounter(&mut g, copy);
    for (source, i) in [(col, 0), (loot, 1)] {
        let row = run::live_subroutines(&g, piece(&g, source)).nth(i).unwrap();
        run::fire_captured(&mut g, copy, i as u16, row).unwrap();
        settle(&mut g);
        assert_eq!(g.runner.tags, 2);
    }
    assert!(has(&g.corp.discard, copy));
    assert!(has(&g.server("rd").unwrap().ice, loot));
}

#[test]
fn printed_row_limits_leave_the_granted_marker_row_breakable() {
    ruling!(
        [396, 447, 1179],
        "Limits on printed subroutines exclude gained subroutines (fixture)"
    );
    for print in ["afshar", "akhet", "semak_samun"] {
        let mut g = table();
        let p = rig(&mut g, "mayfly");
        let ice = rez(&mut g, print, "hq");
        g.piece_mut(ice).unwrap().advancement = 3;
        encounter(&mut g, ice);
        run::grant(&mut g, ice, id("marker").unwrap()).unwrap();
        run::boost(&mut g, p, 10);
        let offer = breaking(&g.actions(), p).unwrap();
        g.apply(offer).unwrap();
        play(&mut g, |_, m| {
            m.iter()
                .rev()
                .find(|a| matches!(a, Encounter(Choice::Sub(_))))
                .cloned()
        });
        if print != "semak_samun"
            && !g
                .run
                .as_ref()
                .unwrap()
                .subs
                .iter()
                .any(|s| !s.granted && s.broken)
        {
            let a = breaking(&g.actions(), p).unwrap_or_else(|| {
                panic!(
                    "{print} missing remaining break among {:?} rows {:?}",
                    g.actions(),
                    g.run.as_ref().unwrap().subs
                )
            });
            g.apply(a).unwrap();
            settle(&mut g);
        }
        let rows = &g.run.as_ref().unwrap().subs;
        assert!(
            rows.last().unwrap().granted && rows.last().unwrap().broken,
            "{print}"
        );
        assert_eq!(
            rows.iter().filter(|s| !s.granted && s.broken).count(),
            usize::from(print != "semak_samun")
        );
    }
}

#[test]
fn sandstone_counters_are_not_available_to_the_nihilist() {
    ruling!(
        [397],
        "Sandstone’s counters cannot pay a Runner virus cost (fixture)"
    );
    let mut g = table();
    let ice = rez(&mut g, "sandstone", "hq");
    g.piece_mut(ice).unwrap().virus = 4;
    rig(&mut g, "the_nihilist");
    runner::start(&mut g).unwrap();
    play(&mut g, |_, m| panic!("unexpected virus offer {m:?}"));
    assert_eq!(piece(&g, ice).virus, 4);
}

#[test]
fn a_reserved_program_waits_for_funding_before_activating() {
    let mut g = table();
    let bank = rig(&mut g, "paladin_poemu");
    let source = rig(&mut g, "gachapon");
    g.piece_mut(bank).unwrap().credits = 1;
    g.manual_funding = [true; 2];
    g.runner.deck[0].id = id("audrey_v2").unwrap();
    let program = g.runner.deck[0].uid;
    activate(&mut g, source);
    g.apply(Action::Select(program)).unwrap();
    assert!(has(&g.runner.resolving, program));
    assert!(!has(&g.rig, program));
    assert_eq!(runner::memory(&g), 0);
    let mut g = super::super::ice_rows::restore(&g);
    let credits = g.runner.credits;
    g.apply(Action::Funding(1)).unwrap();
    assert_eq!(piece(&g, bank).credits, 0);
    assert_eq!(g.runner.credits, credits);
    assert!(has(&g.rig, program));
    assert_eq!(runner::memory(&g), 2);
}

#[test]
fn gachapon_smart_keeps_the_install_optional_and_only_returns_the_last_card() {
    use super::super::ice_rows::restore;
    use crate::ForcedPrompt;

    for install in [false, true] {
        let mut manual = table();
        let source = rig(&mut manual, "gachapon");
        manual.runner.deck.truncate(if install { 2 } else { 1 });
        manual.runner.deck[0].id = id("leech").unwrap();
        let program = manual.runner.deck[0].uid;
        let last = manual.runner.deck.last().unwrap().uid;
        let mut smart = manual.clone();
        smart.manual_windows[Runner as usize] = false;
        for g in [&mut manual, &mut smart] {
            activate(g, source);
            let menu = g.legal_actions();
            assert_eq!(menu.len(), 2);
            assert!(menu.contains(&Action::Select(program)));
            assert!(menu.contains(&Answer(false)));
            assert!(!has(&g.rig, program));
            g.begin_recording();
            g.apply(if install {
                Action::Select(program)
            } else {
                Answer(false)
            })
            .unwrap();
        }
        assert_eq!(manual.legal_actions(), [Action::Select(last)]);
        let mut manual = restore(&manual);
        manual.apply(Action::Select(last)).unwrap();
        assert_eq!(smart.legal_actions(), manual.legal_actions());
        assert_eq!(smart.random_index, manual.random_index);
        assert_eq!(smart.runner.credits, manual.runner.credits);
        assert_eq!(has(&smart.rig, program), install);
        assert_eq!(smart.runner.deck.len(), 1);
        assert_eq!(smart.runner.deck[0].uid, last);
        assert!(smart.runner.resolving.is_empty());
        assert!(smart.runner.removed.is_empty());
        let facts = &smart.activity().events;
        let picked = facts
            .iter()
            .position(|e| {
                e.fact
                    == Occurrence::ForcedChoice {
                        side: Runner,
                        id: smart.runner.deck[0].id,
                        prompt: ForcedPrompt::RecycleAside(1),
                    }
            })
            .unwrap();
        assert!(
            facts[picked + 1..]
                .iter()
                .any(|e| matches!(e.fact, Occurrence::Shuffled { side: Runner, .. }))
        );
    }
}

#[test]
fn gachapon_keeps_multiple_return_choices_even_with_duplicate_prints() {
    use super::super::ice_rows::restore;
    let mut g = table();
    let source = rig(&mut g, "gachapon");
    g.manual_windows[Runner as usize] = false;
    g.runner.deck.truncate(3);
    let first = g.runner.deck[2].uid;
    let second = g.runner.deck[0].uid;
    let last = g.runner.deck[1].uid;
    activate(&mut g, source);
    assert_eq!(g.legal_actions().len(), 3);
    g.apply(Action::Select(first)).unwrap();
    assert_eq!(g.legal_actions().len(), 2);
    let mut manual = restore(&g);
    manual.manual_windows[Runner as usize] = true;
    g.begin_recording();
    for branch in [&mut manual, &mut g] {
        branch.apply(Action::Select(second)).unwrap();
    }
    assert_eq!(manual.legal_actions(), [Action::Select(last)]);
    manual.apply(Action::Select(last)).unwrap();
    let order = |g: &Game| g.runner.deck.iter().map(|p| p.uid).collect::<Vec<_>>();
    assert_eq!(order(&g), order(&manual));
    assert_eq!(g.random_index, manual.random_index);
    assert_eq!(g.legal_actions(), manual.legal_actions());
    assert!(g.activity().events.iter().any(|e| matches!(
        e.fact,
        Occurrence::ForcedChoice {
            prompt: crate::ForcedPrompt::RecycleAside(3),
            ..
        }
    )));
}

#[test]
fn gachapon_leaves_a_faceup_reservation_outside_the_stack_through_install() {
    ruling!(
        [403],
        "Gachapon sets aside faceup before install and shuffles up to three of the remainder"
    );
    for size in [2, 6] {
        let mut g = table();
        let p = rig(&mut g, "gachapon");
        g.runner.deck.truncate(size);
        g.runner.deck[0].id = id("leech").unwrap();
        let virus = g.runner.deck[0].uid;
        activate(&mut g, p);
        let mut observed = false;
        play(&mut g, |g, m| {
            if has(&g.rig, virus) && !observed {
                observed = true;
                assert!(g.runner.deck.is_empty());
                assert_eq!(
                    g.runner.resolving.iter().filter(|p| p.faceup).count(),
                    size - 1
                );
            }
            target(g, m, virus).or_else(|| {
                m.iter()
                    .find(|a| matches!(a, Action::Runner(runner::Choice::Pick(_))))
                    .cloned()
            })
        });
        assert!(observed);
        assert_eq!(g.runner.deck.len(), 3.min(size - 1));
        assert!(has(&g.rig, virus));
    }
}

#[test]
fn keiko_observes_its_own_install_unless_a_companion_funded_it() {
    ruling!(
        [404],
        "Keiko sees itself unless a companion paid for the install"
    );
    for spend in [false, true] {
        let mut g = table();
        let companion = rig(&mut g, "paladin_poemu");
        let p = hardware(&mut g, "keiko");
        g.piece_mut(companion).unwrap().credits = i16::from(spend);
        g.combined = true;
        let install = g
            .actions()
            .into_iter()
            .find(|a| matches!(a,Action::Install{uid,..}if *uid==p))
            .unwrap();
        g.apply(install).unwrap();
        if spend && g.funding.is_some() {
            g.apply(Action::Funding(1)).unwrap();
        }
        play(&mut g, |g, m| {
            target(g, m, companion).or_else(|| prefer(m, Action::Runner(runner::Choice::Keep)))
        });
        assert!(
            has(&g.rig, p),
            "{spend} {:?} {:?}",
            g.actions(),
            g.runner_pending
        );
        assert_eq!(g.runner.credits, 31 - piece(&g, p).id.card().cost.unwrap());
        assert_eq!(piece(&g, companion).credits, 0);
    }
}

#[test]
fn boomerang_tracks_a_single_installation_but_can_shuffle_a_different_heap_copy() {
    ruling!(
        [408],
        "Boomerang tracks an installed object and returns any heap copy on success (fixture)"
    );
    let mut g = table();
    let ice = rez(&mut g, "palisade", "hq");
    let p = rig(&mut g, "boomerang");
    g.derez(ice).unwrap();
    g.rez(ice, 0).unwrap();
    settle(&mut g);
    encounter(&mut g, ice);
    assert!(target(&g, &g.actions(), p).is_some());
    let mut changed = g.clone();
    changed.return_to_hand(ice).unwrap();
    changed.install_corp(ice, "rd".into(), 0).unwrap();
    settle(&mut changed);
    changed.rez(ice, 0).unwrap();
    settle(&mut changed);
    assert!(target(&changed, &changed.actions(), p).is_none());
    let action = target(&g, &g.actions(), p).unwrap();
    g.apply(action).unwrap();
    settle(&mut g);
    let original = g.runner.discard.iter().position(|t| t.uid == p).unwrap();
    let first = g.runner.discard.remove(original);
    g.runner.removed.push(first);
    let copy = discard(&mut g, "boomerang");
    drive(
        &mut g,
        |g| matches!(g.runner_pending, Some(runner::Pending::ShuffleCopy { .. })),
        |_, m| prefer(m, Answer(true)),
    );

    // Moving to the deck puts the chosen copy on top before the seeded shuffle.
    let mut expected = vec![copy];
    expected.extend(g.runner.deck.iter().map(|p| p.uid));
    g.chance.clone().unwrap().shuffle(&mut expected);
    let prior = g.next_handle();
    g.begin_recording();
    g.apply(target(&g, &g.actions(), copy).unwrap()).unwrap();
    assert!(g.runner.deck.iter().map(|p| p.uid).eq(expected));
    assert!(g.runner.deck.iter().all(|p| p.handle >= prior && !p.faceup));
    assert!(g.activity().events.iter().any(|event| matches!(
        event.fact,
        Occurrence::Shuffled {
            side: Runner,
            batch: Some(crate::ShuffleBatch::Discard(1)),
        }
    )));
    drive(&mut g, done, |_, m| prefer(m, Answer(true)));
}

#[test]
fn safecracker_consumes_just_one_of_two_stealth_credits_on_hq() {
    ruling!(
        [409],
        "Safecracker adds just one access with two stealth credits available"
    );
    let mut g = table();
    let source = rig(&mut g, "mu_safecracker");
    let bank = rig(&mut g, "mantle");
    g.piece_mut(bank).unwrap().credits = 2;
    for _ in 0..3 {
        add(&mut g, "hedge_fund");
    }
    g.begin_recording();
    approach(&mut g, "hq");
    drive(&mut g, ended, |g, m| {
        target(g, m, bank).or_else(|| prefer(m, Answer(true)))
    });
    assert_eq!(access_count(&g), 2);
    assert_eq!(piece(&g, bank).credits, 1);
    let reason = crate::PaymentReason::ExtraAccess {
        server: trace7_cards::Central::Hq,
        count: 1,
        stealth: true,
    };
    assert!(g.activity().events.iter().any(|e| {
        e.origin.cause.source().is_some_and(|s| s.uid == source)
            && matches!(e.fact, Occurrence::Credits(t)
                if t.purpose == Some(reason) && t.delta == -1
                && matches!(t.pool, crate::Pool::Hosted { card, remaining: 1 } if card.uid == bank))
    }));
}

#[test]
fn q_loop_privately_previews_both_cards_on_the_first_run() {
    let mut g = table();
    rig(&mut g, "prognostic_q_loop");
    let ids = ["swift", "cleaver"].map(|n| id(n).unwrap());
    for (p, print) in g.runner.deck.iter_mut().zip(ids) {
        p.id = print;
    }
    g.apply(Action::Run("hq".to_owned())).unwrap();
    play(&mut g, |_, m| prefer(m, Answer(true)));
    assert_eq!(g.runner_state.stack.for_seat(Runner).top, ids);
    assert!(
        g.runner_state
            .stack
            .for_seat(crate::Side::Corp)
            .top
            .is_empty()
    );
    g.draw(Runner, 1).unwrap();
    assert_eq!(g.runner_state.stack.for_seat(Runner).top, [ids[1]]);
    g.shuffle(Runner);
    assert!(g.runner_state.stack.for_seat(Runner).top.is_empty());
}

#[test]
fn q_loop_pays_the_install_cost_and_swift_grants_its_click_before_jailbreak_starts() {
    ruling!(
        [410, 411],
        "Q-Loop charges the install cost and Swift awards the click before run start"
    );
    let mut g = table();
    let q = rig(&mut g, "prognostic_q_loop");
    g.runner.deck[0].id = id("swift").unwrap();
    let p = g.runner.deck[0].uid;
    activate(&mut g, q);
    play(&mut g, |g, m| {
        target(g, m, p).or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.rig, p));
    assert_eq!(g.runner.credits, 29 - piece(&g, p).id.card().cost.unwrap());
    let before = g.runner.clicks;
    g.begin_recording();
    cast(&mut g, "jailbreak");
    drive(&mut g, |g| g.run.is_some(), |_, _| None);
    // Playing via the regular click action spends one click, which Swift restores.
    assert_eq!(g.runner.clicks, before);
}

#[test]
fn simulchip_can_reinstall_its_cost_and_later_activate_without_a_target() {
    ruling!(
        [417, 1123],
        "Simulchip can activate without a target and reinstall the program trashed to pay (fixture)"
    );
    let mut g = table();
    let p = rig(&mut g, "simulchip");
    let b = rig(&mut g, "gauss");
    for s in [p, rig(&mut g, "simulchip")] {
        activate(&mut g, s);
        play(&mut g, |g, m| target(g, m, b));
        assert!(has(&g.rig, b));
        assert!(has(&g.runner.discard, s));
    }
}

#[test]
fn buffer_drive_skips_play_and_discard_and_can_recycle_strike_fund_before_income() {
    ruling!(
        [422],
        "Buffer Drive skips played and discarded events, but may recycle a grip loss before its payout (fixture)"
    );
    let mut g = table();
    let p = rig(&mut g, "buffer_drive");
    let event = cast(&mut g, "sure_gamble");
    pass(&mut g);
    let extra = discard(&mut g, "sure_gamble");
    assert_eq!(
        g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [event, extra]
    );
    let fund = add(&mut g, "strike_fund");
    let pool = g.runner.credits;
    g.trash_by(Corp, fund).unwrap();
    play(&mut g, |g, m| {
        target(g, m, p)
            .or_else(|| target(g, m, fund))
            .or_else(|| prefer(m, Answer(true)))
    });
    assert_eq!(g.runner.deck.last().unwrap().uid, fund);
    assert_eq!(g.runner.credits, pool);
}

#[test]
fn tyr_grants_all_three_clicks_before_hippo_trashes_it() {
    ruling!(
        [428],
        "Týr grants a click before the last break trashes it (fixture)"
    );
    let mut g = table();
    let ice = rez(&mut g, "tyr", "hq");
    rig(&mut g, "hippo");
    approach(&mut g, "hq");
    drive(&mut g, ended, |_, m| {
        m.iter()
            .find(|a| matches!(a, Encounter(Choice::ClickBreak(_))))
            .cloned()
            .or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.corp.discard, ice));
    assert_eq!(g.next_clicks, 3);
}

#[test]
fn a_forced_stop_inside_konjin_ends_at_the_original_position() {
    ruling!(
        [434],
        "A forced encounter ending the run also ends Konjin at the original position"
    );
    let mut g = table();
    let psi = rez(&mut g, "konjin", "hq");
    let wall = rez(&mut g, "palisade", "rd");
    rig(&mut g, "john_masanori");
    rig(&mut g, "decoy");
    g.begin_recording();
    approach(&mut g, "hq");
    // Masanori's first-failure tag gives a real interruption after the
    // forced stop, before the game drops the completed Run.
    drive(
        &mut g,
        |g| g.failed_run == Some(g.serial),
        |g, m| prefer(m, Action::Bid(i16::from(g.side == Corp))).or_else(|| target(g, m, wall)),
    );
    let r = g.run.as_ref().unwrap();
    assert_eq!(r.ice, Some(psi));
    assert_eq!(r.position, 1);
    assert!(!r.successful);
    assert_eq!(r.passed, 0);
    assert!(g.activity().events.iter().any(|entry|matches!(&entry.fact,Occurrence::RunEnded{successful:false,stopped:Some((site,run::RunStop::Ice)),ice_ahead:1, via:Some(card)}if site=="hq"&&card.uid==wall)));
    pass(&mut g);
    assert!(g.run.is_none());
}

#[test]
fn gold_farmer_taxes_each_broken_row_unless_active_runner_trashes_it_first() {
    ruling!(
        [440],
        "Gold Farmer resolves per broken subroutine unless the active Runner trashes it first (fixture)"
    );
    for batch in [1, 2] {
        for active in [Corp, Runner] {
            let mut g = table();
            let ice = rez(&mut g, "gold_farmer", "hq");
            let p = rig(&mut g, "gauss");
            rig(&mut g, "hippo");
            encounter(&mut g, ice);
            g.active = active;
            for start in (0..2).step_by(batch) {
                let r = g.run.as_ref().unwrap();
                let rows = (start..start + batch)
                    .map(|i| r.row_id(i).unwrap())
                    .collect();
                run::confirm_break(&mut g, ice, p, rows).unwrap();
                play(&mut g, |_, m| prefer(m, Answer(true)));
            }
            assert!(has(&g.corp.discard, ice));
            let charged = if active == Corp { 2 } else { 2 - batch };
            assert_eq!(g.runner.credits, 30 - charged as i16);
        }
    }
}
