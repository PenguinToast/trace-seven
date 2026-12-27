//! Borealis Runner windows and successive breaches.
use super::*;
use crate::Occurrence;

fn marked() -> Game {
    let mut g = table();
    rig(&mut g, "virtuoso");
    g.runner_state.mark = Some("rd".into());
    g
}

fn choose_site(g: &Game, menu: &[Action], site: &str) -> Option<Action> {
    menu.iter()
        .find(|a| matches!(a,Action::Runner(runner::Choice::Run(s)|runner::Choice::Assign(Some(s))) if s==site) || view::action(g,a)["server"]==site && !matches!(a,Action::Install{..}))
        .cloned()
}

fn access_servers(g: &Game) -> Vec<&str> {
    g.activity()
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            Occurrence::Accessed { from, .. } => Some(from.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn virtuoso_gives_hq_its_own_access_modifiers_and_keeps_rd_private() {
    ruling!(
        [641, 642, 647, 648],
        "Virtuoso separates Jailbreak and Zahya from HQ while Twinning and Docklands work on the new breach"
    );
    let mut g = marked();
    g.runner.identity.id = id("zahya_sadeghi_versatile_smuggler").unwrap();
    rig(&mut g, "docklands_pass");
    let twin = rig(&mut g, "the_twinning");
    g.piece_mut(twin).unwrap().power = 4;
    for _ in 0..7 {
        add(&mut g, "hedge_fund");
    }
    g.begin_recording();
    cast(&mut g, "jailbreak");
    drive(&mut g, done, |g, m| {
        prefer(m, Action::Runner(runner::Choice::Amount(2)))
            .or_else(|| prefer(m, Answer(true)))
            .or_else(|| {
                choose_site(
                    g,
                    m,
                    if g.run.is_none() && access_servers(g).is_empty() {
                        "rd"
                    } else {
                        "hq"
                    },
                )
            })
    });
    assert_eq!(
        access_servers(&g),
        ["rd", "rd", "rd", "rd", "hq", "hq", "hq", "hq"]
    );
    let mut public = 0;
    let mut payments = vec![];
    let mut sources = Vec::new();
    for entry in &g.activity().events {
        let print = entry.origin.cause.source().map(|s| s.print.name());
        match &entry.fact {
            Occurrence::Accessed {
                public: visible,
                card,
                direct,
                from,
                ..
            } => {
                assert_eq!(card.print.name(), "hedge_fund");
                assert_eq!(*visible, from == "hq");
                // The transcript labels only direct card accesses. Preserve
                // the governing play in the causal graph.
                assert!(!direct);
                public += usize::from(*visible);
            }
            Occurrence::Counter {
                purpose: Some(crate::CounterPurpose::Access { count, server }),
                card,
                delta,
                ..
            } => {
                assert_eq!(card.uid, twin);
                payments.push((server.id(), *count, *delta));
            }
            Occurrence::ExtraAccess(n) => {
                sources.push((print, *n));
            }
            Occurrence::StandaloneBreach(site) => {
                assert_eq!(site.id(), "hq");
                sources.push((print, 0));
            }
            _ => {}
        }
    }
    assert_eq!(payments, [("rd", 2, -2), ("hq", 2, -2)]);
    assert_eq!(public, 4);
    assert_eq!(
        sources,
        [
            (Some("jailbreak"), 1),
            (Some("virtuoso"), 0),
            (Some("docklands_pass"), 1)
        ]
    );
    assert_eq!(g.runner.credits, 34);
    assert_eq!(piece(&g, twin).power, 0);
}

#[test]
fn a_failed_mark_never_uses_virtuoso_but_a_replaced_breach_does_even_across_reinstall() {
    ruling!(
        [643, 644, 645],
        "Virtuoso requires success once per turn, even across a replacement breach fixture and reinstall"
    );
    let mut g = marked();
    let ice = rez(&mut g, "palisade", "rd");
    add(&mut g, "hedge_fund");
    g.begin_recording();
    approach(&mut g, "rd");
    pass(&mut g);
    assert!(access_servers(&g).is_empty());
    g.trash_by(Runner, ice).unwrap();
    settle(&mut g);
    approach(&mut g, "rd");
    g.run.as_mut().unwrap().prevent_breach = true;
    drive(&mut g, |g| !g.successful.is_empty(), |_, _| None);
    g.gain(Runner, 2).unwrap();
    drive(&mut g, done, |g, m| {
        choose_site(g, m, "hq").or_else(|| prefer(m, Answer(true)))
    });
    assert_eq!(g.runner.credits, 32);
    assert_eq!(access_servers(&g), ["hq"]);
    let old = g
        .rig
        .iter()
        .find(|p| p.id.name() == "virtuoso")
        .unwrap()
        .uid;
    g.return_to_hand(old).unwrap();
    rig(&mut g, "virtuoso");
    approach(&mut g, "rd");
    drive(&mut g, done, |g, m| {
        choose_site(g, m, "hq").or_else(|| prefer(m, Answer(true)))
    });
    assert_eq!(access_servers(&g), ["hq", "rd"]);
}

#[test]
fn ending_an_encounter_inside_an_off_run_virtuoso_breach_leaves_the_next_access() {
    ruling!(
        [646],
        "Ending a forced encounter during Virtuoso’s off-run breach leaves further accesses intact (fixture)"
    );
    let mut g = marked();
    let ice = rez(&mut g, "palisade", "hq");
    rig(&mut g, "docklands_pass");
    for _ in 0..2 {
        add(&mut g, "hedge_fund");
    }
    g.begin_recording();
    approach(&mut g, "rd");
    let mut seen = Vec::new();
    for _ in 0..80 {
        if done(&g) {
            break;
        }
        if at(&g, Window::Access) && g.run.as_ref().is_some_and(|r| r.off_run()) {
            let uid = g.run.as_ref().unwrap().access.unwrap();
            if !seen.contains(&uid) {
                seen.push(uid);
                run::encounter_ice(&mut g, ice).unwrap();
                settle(&mut g);
                continue;
            }
        }
        let menu = g.actions();
        let pick = choose_site(&g, &menu, "hq")
            .or_else(|| prefer(&menu, Continue))
            .or_else(|| prefer(&menu, Answer(true)))
            .unwrap_or_else(|| menu[0].clone());
        g.apply(pick).unwrap();
    }
    assert!(done(&g));
    assert_eq!(seen.len(), 2, "{:?}", access_servers(&g));
    assert_eq!(access_servers(&g), ["rd", "hq", "hq"]);
}

#[test]
fn revolver_pays_one_counter_without_any_trash_or_credit_change() {
    ruling!(
        [651],
        "Revolver’s power ability pays a counter without triggering a trash reward fixture"
    );
    let mut g = table();
    let p = rig(&mut g, "revolver");
    let ice = rez(&mut g, "karuna", "hq");
    encounter(&mut g, ice);
    run::boost(&mut g, p, 10);
    g.begin_recording();
    let a = breaking(&g.actions(), p).unwrap();
    g.apply(a).unwrap();
    play(&mut g, |_, m| prefer(m, Encounter(Choice::Sub(0))));
    assert_eq!(piece(&g, p).power, 5);
    assert_eq!(g.runner.credits, 30);
    assert!(has(&g.rig, p));
    assert!(g.runner.discard.is_empty());
}

#[test]
fn rigging_up_can_charge_a_counter_created_by_the_install() {
    ruling!(
        [667, 736],
        "Rigging Up can charge an on-install counter after the install completes"
    );
    for print in ["hyperbaric", "time_bomb"] {
        let mut g = table();
        g.successful.push("hq".into());
        let p = add(&mut g, print);
        cast(&mut g, "rigging_up");
        play(&mut g, |g, m| {
            target(g, m, p).or_else(|| prefer(m, Answer(true)))
        });
        assert_eq!(piece(&g, p).power, 2, "{print}");
    }
}

#[test]
fn off_approach_rez_effects_see_the_run_but_stavka_boost_expires_outside_it() {
    ruling!(
        [677, 678, 688, 725],
        "Run-dependent rez effects work away from approach, Stavka expires outside a run"
    );
    for print in ["hakarl_1_0", "wave", "anemone", "stavka"] {
        let mut g = table();
        let old = rez(&mut g, "palisade", "hq");
        let p = put(&mut g, print, "hq");
        add(&mut g, "hedge_fund");
        g.corp.deck[0].id = id("karuna").unwrap();
        let found = g.corp.deck[0].uid;
        grip(&mut g, 3);
        encounter(&mut g, old);
        g.rez(p, 0).unwrap();
        play(&mut g, |g, m| {
            target(g, m, old)
                .or_else(|| target(g, m, found))
                .or_else(|| prefer(m, Answer(true)))
        });
        match print {
            "hakarl_1_0" => {
                assert!(!piece(&g, old).rezzed);
                assert!(g.printed_ice_locks.iter().any(|s| s.uid == p));
            }
            "wave" => assert!(has(&g.corp.hand, found)),
            "anemone" => assert_eq!(g.runner.hand.len(), 1),
            _ => {
                let base = piece(&g, p).id.card().strength.unwrap();
                assert_eq!(run::strength(&g, p), Some(base + 5));
                pass(&mut g);
                let other = put(&mut g, print, "hq");
                g.rez(other, 0).unwrap();
                play(&mut g, |g, m| {
                    target(g, m, p).or_else(|| prefer(m, Answer(true)))
                });
                assert!(has(&g.corp.discard, p));
                assert_eq!(run::strength(&g, other), Some(base));
            }
        }
    }
}

#[test]
fn ivik_counts_its_new_code_gate_subtype_only_after_the_rez_payment() {
    ruling!(
        [689],
        "Ivik gains code gate but cannot discount its own rez before becoming active (fixture)"
    );
    let mut g = table();
    let p = put(&mut g, "ivik", "hq");
    rig(&mut g, "chromatophores");
    assert!(g.ice_has_type(piece(&g, p), "code gate"));
    let price = piece(&g, p).id.card().cost.unwrap();
    let cost = g.discounted_rez_cost(piece(&g, p), 0).unwrap();
    g.begin_rez(p, cost).unwrap();
    settle(&mut g);
    assert_eq!(g.corp.credits, 30 - price);
    assert_eq!(g.ice_rez_cost(piece(&g, p)), Some(price - 1));
}

#[test]
fn spending_the_last_mestnichestvo_advancement_dodges_builder_of_nations() {
    ruling!(
        [698],
        "Spending Mestnichestvo’s last advancement prevents an advanced-ice trigger fixture"
    );
    for spend in [false, true] {
        let mut g = table();
        g.corp.identity.id = id("weyland_consortium_builder_of_nations").unwrap();
        let ice = rez(&mut g, "mestnichestvo", "hq");
        g.piece_mut(ice).unwrap().advancement = 1;
        grip(&mut g, 1);
        approach(&mut g, "hq");
        drive(&mut g, done, |_, m| prefer(m, Answer(spend)));
        assert_eq!(piece(&g, ice).advancement, i16::from(!spend));
        assert_eq!(g.runner.discard.len(), usize::from(!spend));
    }
}

#[test]
fn sabotage_exhausts_short_piles_and_defers_one_corp_trash_until_all_hq_picks() {
    ruling!(
        [737, 738, 739, 740, 741, 747, 748, 749, 750, 751],
        "Sabotage picks before the simultaneous Corp trash and exhausts whichever pile is short"
    );
    for (hq, rd) in [(3, 4), (1, 2), (1, 1), (0, 1)] {
        let mut g = table();
        rig(&mut g, "demolisher");
        g.corp.deck.truncate(rd);
        for _ in 0..hq {
            add(&mut g, "hedge_fund");
        }
        let source = g.runner.identity.uid;
        g.begin_recording();
        runner::resource::resolve_effect(&mut g, source, trace7_cards::Response::Sabotage(2))
            .unwrap();
        play(&mut g, |g, m| {
            assert!(g.corp.discard.is_empty());
            for a in m {
                let projected = view::action(g, a);
                if let Some(handle) = projected.get("card") {
                    assert!(g.corp.hand.iter().any(|p| g.uid(p.uid) == *handle));
                }
                if rd == 1 {
                    assert!(!matches!(
                        a,
                        Answer(false) | Action::Runner(runner::Choice::Pass)
                    ));
                }
            }
            None
        });
        let n = 2.min(hq + rd);
        assert_eq!(g.corp.discard.len(), n);
        assert!(g.corp.discard.iter().all(|p| !p.faceup));
        let batches = g
            .activity()
            .events
            .iter()
            .filter_map(|e| match &e.fact {
                Occurrence::Sabotage { cards, .. } => Some(cards.len()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(batches, [n]);
        assert_eq!(g.runner.credits, 30);
    }
}

#[test]
fn hush_suppresses_magnets_blanking_before_saci_checks_its_host() {
    ruling!(
        [742, 744, 940, 941],
        "Hush takes precedence over the host’s blanking effect; Saci uses activity after each change (fixture)"
    );
    let mut g = table();
    let ice = put(&mut g, "magnet", "hq");
    let saci = rig(&mut g, "saci");
    g.rez(ice, 0).unwrap();
    settle(&mut g);
    assert!(g.suppressed(saci));
    assert_eq!(g.runner.credits, 30);
    g.derez(ice).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.credits, 33);
    rig(&mut g, "hush");
    g.rez(ice, 0).unwrap();
    settle(&mut g);
    assert!(!g.suppressed(saci));
    assert_eq!(g.runner.credits, 36);
}

#[test]
fn hush_requires_a_legal_ice_and_blanks_variable_strength_without_erasing_rows() {
    ruling!(
        [743, 745],
        "Hush cannot target prohibited hosts, and blanks variable strength on an eligible host (fixture)"
    );
    let mut g = table();
    rez(&mut g, "tithonium", "hq");
    let p = add(&mut g, "hush");
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a,Action::Install{uid,..} if *uid==p))
    );
    for _ in 0..4 {
        add(&mut g, "hedge_fund");
    }
    let ice = rez(&mut g, "iq", "hq");
    assert_eq!(run::strength(&g, ice), Some(4));
    install_on(&mut g, p, ice);
    assert_eq!(piece(&g, p).host, Some(ice));
    assert_eq!(run::strength(&g, ice), Some(0));
    encounter(&mut g, ice);
    arrow(&mut g, ice, 0);
    assert_eq!(g.corp.credits, 30);
}

#[test]
fn an_ansel_click_break_allows_poison_vial_to_break_the_remaining_rows() {
    ruling!([759], "Ansel’s click break enables Poison Vial (fixture)");
    let mut g = table();
    rez(&mut g, "ansel_1_0", "hq");
    let vial = rig(&mut g, "poison_vial");
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| at(g, Window::Movement),
        |g, m| {
            target(g, m, vial).or_else(|| {
                (g.runner.clicks == 4)
                    .then(|| prefer(m, Encounter(Choice::ClickBreak(1))))
                    .flatten()
            })
        },
    );
    assert!(g.run.as_ref().unwrap().subs.iter().all(|s| s.broken));
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(piece(&g, vial).power, 2);
}

#[test]
fn cybernetic_install_damage_prevention_future_clicks_and_zero_price_tremolo() {
    ruling!(
        [760, 761, 769],
        "WAKE damage can be prevented; Basilar changes future allotment and Tremolo floors cost at zero (fixture)"
    );
    let mut g = table();
    let shield = rig(&mut g, "plascrete_carapace");
    assert_eq!(piece(&g, shield).power, 4);
    let wake = add(&mut g, "wake_implant_v2a_jrj");
    runner::install_free(&mut g, wake).unwrap();
    play(&mut g, |g, m| {
        prefer(m, Action::Prevent(1)).or_else(|| target(g, m, shield))
    });
    assert!(g.winner.is_none());
    assert!(g.runner.discard.is_empty());
    grip(&mut g, 3);
    rig(&mut g, "basilar_synthgland_2kvj");
    assert_eq!(g.runner.clicks, 4);
    assert_eq!(g.runner_bonuses().map(|b| b.clicks).sum::<i16>(), 1);
    for print in ["hippocampic_mechanocytes", "pan_weave"] {
        let hw = add(&mut g, print);
        runner::install_free(&mut g, hw).unwrap();
        play(&mut g, |_, m| prefer(m, Action::Prevent(1)));
    }
    assert!(g.winner.is_none());
    let p = rig(&mut g, "tremolo");
    let ice = rez(&mut g, "palisade", "hq");
    encounter(&mut g, ice);
    run::boost(&mut g, p, 5);
    g.runner.credits = 0;
    let a = breaking(&g.actions(), p).unwrap();
    g.apply(a).unwrap();
    settle(&mut g);
    assert!(g.run.as_ref().unwrap().subs[0].broken);
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn flux_capacitor_and_orca_both_charge_a_multi_counter_vial() {
    ruling!(
        [770, 775],
        "Flux Capacitor and Orca charge cards already holding multiple counters"
    );
    let mut g = table();
    let ice = rez(&mut g, "karuna", "hq");
    let p = rig(&mut g, "orca");
    let vial = rig(&mut g, "poison_vial");
    rig(&mut g, "flux_capacitor");
    encounter(&mut g, ice);
    let rows = (0..2)
        .map(|i| g.run.as_ref().unwrap().row_id(i).unwrap())
        .collect();
    run::confirm_break(&mut g, ice, p, rows).unwrap();
    play(&mut g, |g, m| {
        target(g, m, vial).or_else(|| prefer(m, Answer(true)))
    });
    assert_eq!(piece(&g, vial).power, 5);
}

#[test]
fn nanuq_triggers_trash_observers_even_when_removed_while_faceup() {
    ruling!(
        [772, 773, 774],
        "A facedown Nanuq stays installed then enters heap; a faceup removal still counts as a trash (fixture)"
    );
    for faceup in [false, true] {
        let mut g = table();
        let p = rig(&mut g, "nanuq");
        rig(&mut g, "reaver");
        g.piece_mut(p).unwrap().faceup = faceup;
        assert!(has(&g.rig, p));
        g.trash_by(Runner, p).unwrap();
        settle(&mut g);
        assert_eq!(has(&g.runner.discard, p), !faceup);
        assert_eq!(has(&g.runner.removed, p), faceup);
        assert_eq!(g.runner.hand.len(), 1);
    }
}

#[test]
fn world_tree_resolves_the_trash_draw_before_search_and_cannot_match_a_facedown_type() {
    ruling!(
        [776, 777, 779],
        "World Tree sees success, resolves the trash before searching, and cannot match a facedown type (fixture)"
    );
    for hidden in [false, true] {
        let mut g = table();
        let old = rig(&mut g, "leech");
        rig(&mut g, "world_tree");
        rig(&mut g, "reaver");
        g.piece_mut(old).unwrap().faceup = !hidden;
        g.runner.deck[0].id = id("gauss").unwrap();
        g.runner.deck[1].id = id("gauss").unwrap();
        let top = g.runner.deck[0].uid;
        let replacement = g.runner.deck[1].uid;
        approach(&mut g, "hq");
        drive(&mut g, done, |g, m| {
            if target(g, m, replacement).is_some() {
                assert!(has(&g.runner.discard, old));
                assert!(has(&g.runner.hand, top));
                assert!(!g.successful.is_empty());
            }
            target(g, m, old)
                .or_else(|| target(g, m, replacement))
                .or_else(|| prefer(m, Answer(true)))
        });
        assert!(has(&g.runner.discard, old));
        assert!(has(&g.runner.hand, top));
        assert_eq!(has(&g.runner.deck, replacement), hidden);
        assert_eq!(has(&g.rig, replacement), !hidden);
    }
}

#[test]
fn world_tree_rechecks_memory_before_replacing_a_console() {
    ruling!(
        [778],
        "World Tree checks memory before a console replacement"
    );
    let mut g = table();
    let old = rig(&mut g, "t400_memory_diamond");
    rig(&mut g, "world_tree");
    let mut programs = Vec::new();
    while runner::memory(&g) < runner::max_memory(&g) {
        assert!(programs.len() < 10);
        programs.push(rig(&mut g, "unity"));
    }
    g.runner.deck[0].id = id("dzmz_optimizer").unwrap();
    let fresh = g.runner.deck[0].uid;
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        if g.phase == Phase::Run {
            return None;
        }
        target(g, m, old)
            .or_else(|| target(g, m, fresh))
            .or_else(|| programs.iter().find_map(|&uid| target(g, m, uid)))
            .or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.runner.discard, old));
    assert!(has(&g.rig, fresh));
    assert_eq!(runner::memory(&g), 4);
}

#[test]
fn the_matryoshka_copy_on_its_host_is_not_a_second_installed_card() {
    ruling!(
        [782],
        "A hosted Matryoshka is excluded from installed-card costs (fixture)"
    );
    let mut g = table();
    let p = rig(&mut g, "matryoshka");
    let copy = add(&mut g, "matryoshka");
    activate(&mut g, p);
    play(&mut g, |g, m| target(g, m, copy));
    assert_eq!(
        g.hosted
            .iter()
            .filter(|q| q.host == Some(p))
            .map(|q| q.uid)
            .collect::<Vec<_>>(),
        [copy]
    );
    assert_eq!(g.rig.iter().map(|q| q.uid).collect::<Vec<_>>(), [p]);
}

#[test]
fn hafrun_prevents_even_a_bonus_break_by_its_target() {
    ruling!(
        [798],
        "Hafrún prevents all breaks by its target, including a bonus break ability fixture"
    );
    let mut g = table();
    let p = rig(&mut g, "echelon");
    let ice = put(&mut g, "hafrun", "hq");
    let cost = add(&mut g, "hedge_fund");
    approach(&mut g, "hq");
    g.rez(ice, 0).unwrap();
    play(&mut g, |g, m| {
        target(g, m, cost)
            .or_else(|| target(g, m, p))
            .or_else(|| prefer(m, Answer(true)))
    });
    drive(&mut g, |g| at(g, Window::EncounterIce), |_, _| None);
    run::boost(&mut g, p, 10);
    assert!(g.run.as_ref().unwrap().break_lock(p).is_some());
    assert!(breaking(&g.actions(), p).is_none());
    assert!(g.run.as_ref().unwrap().subs.iter().all(|s| !s.broken));
}

#[test]
fn vampyronassa_allows_the_corp_to_draw_zero_and_finish() {
    ruling!([799], "Vampyronassa can draw zero");
    let mut g = table();
    let ice = rez(&mut g, "vampyronassa", "hq");
    encounter(&mut g, ice);
    fire(&mut g, ice, 3);
    assert_eq!(g.side, Corp);
    let zero = Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(0));
    assert!(g.actions().contains(&zero));
    g.apply(zero).unwrap();
    assert!(at(&g, Window::EncounterIce));
    assert!(g.corp.hand.is_empty());
}

#[test]
fn klevetnik_blanks_bankhars_pending_damage_replacement() {
    ruling!(
        [758, 808],
        "Klevetnik blanks Bankhar’s pending subroutine replacement"
    );
    let mut g = table();
    let bank = rig(&mut g, "tsakhia_bankhar_gantulga");
    let ice = put(&mut g, "klevetnik", "hq");
    runner::start(&mut g).unwrap();
    play(&mut g, |g, m| choose_site(g, m, "hq"));
    approach(&mut g, "hq");
    g.rez(ice, 0).unwrap();
    play(&mut g, |g, m| target(g, m, bank));
    assert!(g.suppressed(bank));
    grip(&mut g, 3);
    pass(&mut g);
    assert!(g.successful.is_empty());
    assert!(g.runner.discard.is_empty());
}
