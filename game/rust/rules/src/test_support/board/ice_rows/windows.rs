//! Interactive ICE timing and access windows from auditIceWindows.test.ts.
use super::*;
use crate::{Occurrence, corp_extra, run::Choice};

pub(super) fn in_pile(cards: &[Piece], uid: Uid) -> bool {
    cards.iter().any(|p| p.uid == uid)
}

pub(super) fn offered(g: &Game, uid: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(Choice::Break { uid: id, .. }) if *id == uid))
}

pub(super) fn boosted(g: &mut Game, uid: Uid) {
    g.run
        .as_mut()
        .unwrap()
        .break_history_mut()
        .strengthen(uid, 8)
        .unwrap();
}

#[test]
fn access_ice_is_public_in_rd_and_never_springs_in_archives() {
    for print in ["archangel", "herald", "sapper", "chrysalis"] {
        for server in ["archives", "rd"] {
            let mut g = table();
            let program = put(&mut g, "corroder", "");
            let p = g.create_copy(id(print).unwrap()).unwrap();
            let target = p.uid;
            let sprung = server == "rd";
            if sprung {
                g.corp.deck.insert(0, p);
            } else {
                g.corp.discard.push(p);
            }
            for _ in 0..4 {
                add(&mut g, "sure_gamble");
            }
            let before = g.corp.credits;
            let mut seen = Vec::new();
            let mut public = false;
            g.begin_recording();
            approach(&mut g, server);
            drive(
                &mut g,
                |g| {
                    for e in &g.activity().events {
                        match &e.fact {
                            Occurrence::Accessed {
                                card,
                                from,
                                public: true,
                                ..
                            } if card.uid == target => {
                                assert_eq!(card.print.name(), print);
                                assert_eq!(from, server);
                                public = true;
                            }
                            Occurrence::Encountered { ice: source, .. }
                                if source.print.name() == print && !seen.contains(&e.id) =>
                            {
                                seen.push(e.id)
                            }
                            _ => (),
                        }
                    }
                    ended(g)
                },
                |_, menu| {
                    [
                        Action::Answer(true),
                        Action::Bid(0),
                        Action::Select(program),
                        Action::Encounter(Choice::Decline),
                    ]
                    .into_iter()
                    .find(|a| menu.contains(a))
                },
            );
            if sprung {
                assert!(public, "{print}");
            }
            assert_eq!(seen.len(), usize::from(sprung), "{print} {server}");
            match print {
                "archangel" => assert!(in_pile(
                    if sprung { &g.runner.hand } else { &g.rig },
                    program
                )),
                "sapper" => assert!(in_pile(
                    if sprung { &g.runner.discard } else { &g.rig },
                    program
                )),
                "herald" => assert_eq!(g.corp.credits, before + 2 * i16::from(sprung)),
                "chrysalis" => assert_eq!(g.runner.hand.len(), 4 - 2 * usize::from(sprung)),
                _ => unreachable!(),
            }
        }
    }
}

#[test]
fn forfeiting_a_scored_penalty_cannot_pay_a_mandatory_rez_cost() {
    for print in ["archer", "enforcer_1_0"] {
        let mut g = table();
        let ice = put(&mut g, print, "hq");
        let protected = put(&mut g, "word_on_the_street", "");
        let agenda = put(&mut g, "project_atlas", "new");
        g.resolve_card(
            crate::Side::Runner,
            protected,
            crate::Event::BeforeScore,
            None,
        )
        .unwrap();
        assert!(in_pile(&g.corp.scored, protected));
        let fee = id(print).unwrap().card().cost.unwrap();
        assert!(g.rez_minimum(id(print).unwrap(), fee).is_err());
        let scored = g.detach(agenda).unwrap();
        g.add_to_score_area(scored, Corp, false).unwrap();
        assert!(g.rez_minimum(id(print).unwrap(), fee).is_ok());
        g.begin_rez(ice, fee).unwrap();
        play(&mut g, |_, menu| {
            assert!(!menu.contains(&Action::Select(protected)));
            None
        });
        assert!(piece(&g, ice).rezzed);
        assert!(in_pile(&g.corp.scored, protected));
        assert!(!in_pile(&g.corp.scored, agenda));
    }
}

#[test]
fn only_mandatory_forfeit_costs_accept_a_live_substitute() {
    let mut g = table();
    let archer = put(&mut g, "archer", "hq");
    let alternative = put(&mut g, "tithonium", "archives");
    let bow = put(&mut g, "reboot_bowstring", "rd");
    let protected = put(&mut g, "word_on_the_street", "");
    g.resolve_card(
        crate::Side::Runner,
        protected,
        crate::Event::BeforeScore,
        None,
    )
    .unwrap();
    let offer = |g: &Game, uid| {
        let print = piece(g, uid).id;
        g.rez_minimum(print, print.card().cost.unwrap())
    };
    assert!(offer(&g, archer).is_err());
    assert_eq!(
        g.observe(g.side, &[]).unwrap().corp.forfeit_cost_capacity(),
        0
    );
    pay_rez(&mut g, bow, 0);
    let fee = offer(&g, archer).unwrap();
    let ordinary = piece(&g, alternative).id.card().cost.unwrap();
    assert_eq!(offer(&g, alternative), Ok(ordinary));
    let status = g.observe(g.side, &[]).unwrap();
    assert_eq!(status.corp.forfeit_cost_capacity(), 1);
    assert_eq!(status.corp.forfeitable_agendas().count(), 0);
    g.begin_rez(archer, fee).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(bow)]);
    assert!(g.apply(Action::Select(protected)).is_err());
    g.apply(Action::Select(bow)).unwrap();
    assert!(piece(&g, archer).rezzed);
    assert!(in_pile(&g.corp.scored, protected));
    assert!(in_pile(&g.corp.discard, bow));
    assert_eq!(
        g.observe(g.side, &[]).unwrap().corp.forfeit_cost_capacity(),
        0
    );
}

#[test]
fn bloop_can_derez_an_inherited_harmonic_after_restore() {
    let mut g = table();
    let mirror = rez(&mut g, "mother_goddess", "rd");
    let donor = put(&mut g, "echo", "archives");
    let bloop = put(&mut g, "bloop", "hq");
    let observed_harmonic = |g: &Game| {
        let view = g.observe(g.side, &g.actions()).unwrap();
        let server = view.servers.iter().find(|s| s.id == "rd").unwrap();
        server.ice[0].ice_has_type("harmonic")
    };
    // A facedown defender contributes nothing, even though its owner knows its print.
    assert!(!observed_harmonic(&g));
    assert!(g.discounted_rez_cost(piece(&g, bloop), 0).is_none());
    pay_rez(&mut g, donor, 0);
    assert!(observed_harmonic(&g));
    let price = g.discounted_rez_cost(piece(&g, bloop), 0).unwrap();
    g.begin_rez(bloop, price).unwrap();
    let mut g = restore(&g);
    assert!(observed_harmonic(&g));
    let menu = g.actions();
    assert_eq!(menu.len(), 2);
    assert!(menu.contains(&Action::Select(donor)));
    assert!(menu.contains(&Action::Select(mirror)));
    g.apply(Action::Select(mirror)).unwrap();
    assert!(piece(&g, bloop).rezzed);
    assert!(piece(&g, donor).rezzed);
    assert!(!piece(&g, mirror).rezzed);
    assert!(!observed_harmonic(&g));
}

#[test]
fn stored_power_pays_for_one_activation_inside_the_correct_window() {
    for print in ["data_raven", "free_lunch", "mamba", "viktor_2_0"] {
        let mut g = table();
        let ice = rez(&mut g, print, "hq");
        let card = add(&mut g, "sure_gamble");
        let powers = |g: &Game| {
            let mut out = Vec::new();
            corp_extra::paid_options(g, &mut out);
            out.into_iter()
                .filter_map(|a| match a {
                    Action::Ability { uid, index } if uid == ice => Some(index),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(powers(&g).is_empty());
        encounter(&mut g, ice);
        fire(&mut g, ice, usize::from(print == "mamba"));
        play(&mut g, |g, menu| {
            let bid = Action::Bid(i16::from(print == "mamba" && g.side == Corp));
            menu.contains(&bid).then_some(bid)
        });
        assert_eq!(piece(&g, ice).power, 1);
        g.run = None;
        g.phase = Phase::Action;
        if print == "mamba" {
            assert!(powers(&g).is_empty());
            encounter(&mut g, ice);
        }
        let menu = powers(&g);
        assert_eq!(menu.len(), 1, "{print}");
        corp_extra::paid(&mut g, ice, menu[0]).unwrap();
        play(&mut g, |_, _| None);
        assert_eq!(piece(&g, ice).power, 0);
        assert!(powers(&g).is_empty());
        assert_eq!(g.runner.tags, u16::from(print == "data_raven"));
        assert_eq!(g.runner.credits, 30 - i16::from(print == "free_lunch"));
        assert_eq!(g.runner.core, u8::from(print == "viktor_2_0"));
        assert!(in_pile(
            if matches!(print, "mamba" | "viktor_2_0") {
                &g.runner.discard
            } else {
                &g.runner.hand
            },
            card
        ));
    }
}

#[test]
fn anti_ai_restrictions_allow_specialists_and_count_virtual_advancements() {
    for print in ["hortum", "swordsman", "turing"] {
        let mut g = table();
        let ice = rez(&mut g, print, "hq");
        let ai = put(&mut g, "crypsis", "");
        let specialist = put(
            &mut g,
            if print == "swordsman" {
                "ninja"
            } else {
                "gordian_blade"
            },
            "",
        );
        encounter(&mut g, ice);
        for uid in [ai, specialist] {
            boosted(&mut g, uid);
        }
        if print == "hortum" {
            g.piece_mut(ice).unwrap().advancement = 2;
            assert!(offered(&g, ai).is_some());
            rez(&mut g, "satellite_grid", "hq");
        }
        assert!(offered(&g, ai).is_none(), "{print}");
        assert!(offered(&g, specialist).is_some(), "{print}");
    }
}

#[test]
fn named_guard_does_not_offer_a_bypass() {
    let mut g = table();
    let guard = rez(&mut g, "guard", "hq");
    let femme = put(&mut g, "femme_fatale", "");
    assert!(g.runner_state.marked_ice.contains(&(femme, Some(guard))));
    approach(&mut g, "hq");
    drive(&mut g, ended, |g, _| {
        assert!(!at(g, Window::Bypass));
        None
    });
    assert!(ended(&g));
    assert!(g.this_turn.successful.is_empty());
}

#[test]
fn tithonium_removes_existing_hosts_and_excludes_new_parasites() {
    let mut g = table();
    let ice = put(&mut g, "tithonium", "hq");
    let rook = put(&mut g, "rook", "");
    g.piece_mut(rook).unwrap().host = Some(ice);
    pay_rez(&mut g, ice, 0);
    assert!(in_pile(&g.runner.discard, rook));
    let other = rez(&mut g, "palisade", "rd");
    let parasite = add(&mut g, "parasite");
    crate::runner::install_free(&mut g, parasite).unwrap();
    play(&mut g, |_, menu| {
        assert!(!menu.contains(&Action::Select(ice)));
        assert!(!menu.contains(&Action::Runner(crate::runner::Choice::Pick(ice))));
        None
    });
    assert_eq!(piece(&g, parasite).host, Some(other));
}

#[test]
fn ice_carver_respects_ice_that_forbids_strength_reduction() {
    let mut g = table();
    put(&mut g, "ice_carver", "");
    for print in ["lotus_field", "self_adapting_code_wall", "palisade"] {
        let ice = rez(&mut g, print, "hq");
        encounter(&mut g, ice);
        assert_eq!(
            run::strength(&g, ice).unwrap(),
            piece(&g, ice).id.card().strength.unwrap() - i16::from(print == "palisade")
        );
        g.run = None;
        g.phase = Phase::Action;
    }
}

#[test]
fn thimblerig_swaps_servers_and_keeps_advancement_only_on_corp_start() {
    let mut g = table();
    let ice = rez(&mut g, "thimblerig", "hq");
    let other = put(&mut g, "ice_wall", "rd");
    g.piece_mut(other).unwrap().advancement = 1;
    for side in [Runner, Corp] {
        g.begin_turn(side).unwrap();
        g.settle().unwrap();
        drive(
            &mut g,
            |g| g.phase == Phase::Action && g.side == side,
            |_, menu| {
                [Action::Select(other), Action::Answer(true)]
                    .into_iter()
                    .find(|a| menu.contains(a))
            },
        );
        let here = if side == Corp { "rd" } else { "hq" };
        let there = if side == Corp { "hq" } else { "rd" };
        assert_eq!(g.server(here).unwrap().ice[0].uid, ice);
        assert_eq!(g.server(there).unwrap().ice[0].uid, other);
        assert_eq!(piece(&g, other).advancement, 1);
    }
}

#[test]
fn snoop_reveals_the_grip_before_charging_power_from_the_trace() {
    let mut g = table();
    let ice = rez(&mut g, "snoop", "hq");
    let grip = ["sure_gamble", "corroder"].map(|p| add(&mut g, p));
    approach(&mut g, "hq");
    let mut shown = Vec::new();
    g.begin_recording();
    drive(
        &mut g,
        |g| {
            for event in &g.activity().events {
                if let Occurrence::Reveal { ids, .. } = &event.fact {
                    shown.extend(ids.iter().copied());
                }
            }
            g.actions().contains(&Action::Bid(0))
        },
        |_, _| None,
    );
    for card in grip {
        assert!(shown.contains(&piece(&g, card).id));
        assert!(in_pile(&g.runner.hand, card));
    }
    drive(&mut g, |g| at(g, Window::Movement), |_, _| None);
    assert_eq!(piece(&g, ice).power, 1);
}

#[test]
fn uroboros_stops_subsequent_runs_only_after_a_successful_trace() {
    let mut g = table();
    let ice = rez(&mut g, "uroboros", "hq");
    encounter(&mut g, ice);
    fire(&mut g, ice, 0);
    let mut g = restore(&g);
    play(&mut g, |g, _| {
        Some(Action::Bid(if g.side == Runner { 4 } else { 0 }))
    });
    assert_eq!(run::fees::prohibition(&g, g.server("rd").unwrap()), None);
    fire(&mut g, ice, 0);
    play(&mut g, |_, _| None);
    assert!(!ended(&g));
    g.run = None;
    assert_eq!(
        run::fees::prohibition(&g, g.server("rd").unwrap()),
        Some(run::fees::RunWarning::NoMoreRuns)
    );
}

#[test]
fn zed_checks_click_breaks_on_other_bioroids_this_run() {
    for (print, i, n) in [("zed_1_0", 0, 1), ("zed_1_0", 1, 1), ("zed_2_0", 2, 2)] {
        let mut g = table();
        let zed = rez(&mut g, print, "hq");
        let eli = rez(&mut g, "eli_1_0", "hq");
        encounter(&mut g, eli);
        for _ in 0..n {
            add(&mut g, "sure_gamble");
        }
        fire(&mut g, zed, i);
        play(&mut g, |_, _| None);
        assert_eq!(g.runner.core, 0);
        let pick = Action::Encounter(Choice::ClickBreak(1));
        assert!(g.actions().contains(&pick));
        g.apply_break(pick, &g.uid(eli), vec![0]).unwrap();
        assert_eq!(g.runner.clicks, 3);
        fire(&mut g, zed, i);
        play(&mut g, |_, _| None);
        assert_eq!(g.runner.core, n);
    }
}

#[test]
fn both_interrupt_taxes_stack_on_the_same_icebreaker_use() {
    let mut g = table();
    let tax = rez(&mut g, "interrupt_0", "hq");
    let ice = rez(&mut g, "ice_wall", "hq");
    let tool = put(&mut g, "corroder", "");
    encounter(&mut g, ice);
    for i in 0..2 {
        fire(&mut g, tax, i);
        play(&mut g, |_, _| None);
    }
    let pick = offered(&g, tool).unwrap();
    g.apply_break(pick, &g.uid(ice), vec![0]).unwrap();
    assert!(g.run.as_ref().unwrap().subs[0].broken);
    assert_eq!(g.runner.credits, 27);
}

#[test]
fn vikram_locks_programs_without_locking_paid_breaks_on_ice() {
    let mut g = table();
    let ice = rez(&mut g, "vikram_1_0", "hq");
    let tool = put(&mut g, "crypsis", "");
    encounter(&mut g, ice);
    boosted(&mut g, tool);
    assert!(offered(&g, tool).is_some());
    fire(&mut g, ice, 0);
    play(&mut g, |_, _| None);
    let menu = g.actions();
    assert!(!menu.iter().any(|a| matches!(
        a,
        Action::Ability { uid, .. }
            | Action::Encounter(
                Choice::Break { uid, .. }
                    | Choice::Pump { uid, .. }
                    | Choice::FullBreak { uid, .. }
            ) if *uid == tool
    )));
    assert!(menu.contains(&Action::Encounter(Choice::ClickBreak(1))));
}

#[test]
fn inazuma_blocks_jacking_out_and_breaking_until_the_next_encounter() {
    let mut g = table();
    let next = rez(&mut g, "pop_up_window", "hq");
    let ice = rez(&mut g, "inazuma", "hq");
    let tool = put(&mut g, "gordian_blade", "");
    approach(&mut g, "hq");
    drive(&mut g, |g| at(g, Window::EncounterIce), |_, _| None);
    assert_eq!(g.run.as_ref().unwrap().ice, Some(ice));
    drive(&mut g, |g| at(g, Window::Movement), |_, _| None);
    assert!(g.run.as_ref().unwrap().jack_locked());
    assert!(!g.actions().contains(&Action::Encounter(Choice::JackOut)));
    assert!(!ended(&g));
    drive(&mut g, |g| at(g, Window::EncounterIce), |_, _| None);
    assert_eq!(g.run.as_ref().unwrap().ice, Some(next));
    assert!(offered(&g, tool).is_none());
    drive(
        &mut g,
        |g| g.actions().contains(&Action::Encounter(Choice::JackOut)),
        |_, _| None,
    );
    assert!(!ended(&g));
    g.apply(Action::Encounter(Choice::JackOut)).unwrap();
    drive(&mut g, ended, |_, _| None);
    assert!(ended(&g));
}

#[test]
fn loki_copies_all_three_trashes_without_the_blades_limit() {
    let mut g = table();
    rez(&mut g, "loki", "hq");
    let blade = rez(&mut g, "sorocaban_blade", "rd");
    let targets = ["kati_jones", "desperado", "corroder"].map(|p| put(&mut g, p, ""));
    approach(&mut g, "hq");
    drive(&mut g, ended, |_, menu| {
        menu.contains(&Action::Select(blade))
            .then_some(Action::Select(blade))
    });
    for uid in targets {
        assert!(in_pile(&g.runner.discard, uid));
    }
}

#[test]
fn preventing_the_first_blade_trash_leaves_the_next_row_eligible() {
    let mut g = table();
    rez(&mut g, "sorocaban_blade", "hq");
    let [resource, guard, hardware, program] =
        ["kati_jones", "fall_guy", "desperado", "corroder"].map(|p| put(&mut g, p, ""));
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| at(g, Window::Movement),
        |_, menu| {
            [
                Action::Select(resource),
                Action::Runner(crate::runner::Choice::Pick(resource)),
                Action::Select(guard),
                Action::Prevent(0),
            ]
            .into_iter()
            .find(|a| menu.contains(a))
        },
    );
    assert!(in_pile(&g.rig, resource));
    assert!(in_pile(&g.runner.discard, guard));
    assert!(in_pile(&g.runner.discard, hardware));
    assert!(in_pile(&g.rig, program));
}

#[test]
fn loki_preserves_bioroid_and_psi_target_domains_including_its_new_subtypes() {
    for (copy, target) in [("ravana_1_0", "eli_1_0"), ("upayoga", "snowflake")] {
        let mut g = table();
        let ice = rez(&mut g, "loki", "hq");
        let source = rez(&mut g, copy, "rd");
        let other = rez(&mut g, target, "archives");
        rez(&mut g, "palisade", "hq");
        // Start on the inner ice, just as an effect selecting it directly.
        run::begin(&mut g, "hq", 1, None, trace7_cards::Run::ANY).unwrap();
        g.settle().unwrap();
        let mut choices = 0;
        drive(&mut g, ended, |g, menu| {
            let mut cards: Vec<_> = menu
                .iter()
                .filter_map(|a| {
                    if let Action::Select(uid) = a {
                        Some(*uid)
                    } else {
                        None
                    }
                })
                .collect();
            if cards.contains(&source) {
                choices += 1;
                if choices == 1 {
                    return Some(Action::Select(source));
                }
                let mut expected = vec![source, other];
                if copy == "upayoga" {
                    expected.push(ice);
                }
                expected.sort();
                cards.sort();
                assert_eq!(cards, expected);
                return Some(Action::Select(other));
            }
            if choices == 2 && g.side == Corp && menu.contains(&Action::Bid(1)) {
                return Some(Action::Bid(1));
            }
            None
        });
        assert_eq!(choices, 2);
        assert!(ended(&g));
    }
}

#[test]
fn declining_protection_after_restore_charges_the_firing_copy_once() {
    let mut g = table();
    let blade = rez(&mut g, "sorocaban_blade", "hq");
    let [resource, guard, hardware] =
        ["kati_jones", "fall_guy", "desperado"].map(|p| put(&mut g, p, ""));
    approach(&mut g, "hq");
    let decline = Action::Runner(crate::runner::Choice::Pass);
    drive(
        &mut g,
        |g| g.actions().contains(&decline),
        |_, a| {
            a.contains(&Action::Select(resource))
                .then_some(Action::Select(resource))
        },
    );
    let mut g = restore(&g);
    g.apply(decline).unwrap();
    drive(&mut g, |g| at(g, Window::Movement), |_, _| None);
    assert!(in_pile(&g.runner.discard, resource));
    assert!(in_pile(&g.rig, guard));
    assert!(in_pile(&g.rig, hardware));
    // A different encounter gets its own allowance.
    run::encounter_ice(&mut g, blade).unwrap();
    g.settle().unwrap();
    drive(&mut g, |g| at(g, Window::Movement), |_, _| None);
    assert!(in_pile(&g.runner.discard, guard));
    assert!(in_pile(&g.rig, hardware));
}

#[test]
fn hush_removes_the_trash_limit_but_keeps_all_three_printed_rows() {
    let mut g = table();
    let blade = rez(&mut g, "sorocaban_blade", "hq");
    put(&mut g, "hush", "");
    assert!(g.silenced_by_host(blade));
    let targets = ["kati_jones", "desperado", "corroder"].map(|p| put(&mut g, p, ""));
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| at(g, Window::Movement),
        |_, menu| {
            menu.contains(&Action::Select(targets[2]))
                .then_some(Action::Select(targets[2]))
        },
    );
    for uid in targets {
        assert!(in_pile(&g.runner.discard, uid));
    }
}
