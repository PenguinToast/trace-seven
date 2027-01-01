//! Timing policy sees public threats, legal costs and the Runner's own options.
use super::*;

fn ability(menu: &[Action], source: Uid) -> Option<Action> {
    menu.iter()
        .find(|a| matches!(a, Action::Ability{uid,..} if *uid==source))
        .cloned()
}
fn host(g: &mut Game, uid: Uid, print: &str) -> Uid {
    let mut p = g.create_copy(id(print).unwrap()).unwrap();
    let target = p.uid;
    p.host = Some(uid);
    p.faceup = true;
    g.hosted.push(p);
    target
}
fn deck(g: &mut Game, print: &str) -> Uid {
    g.runner.deck.truncate(1);
    g.runner.deck[0].id = id(print).unwrap();
    g.runner.deck[0].uid
}

// runnerTiming:4
#[test]
fn emergency_credits_use_the_same_estimate_before_unknown_agendas_and_operations() {
    for print in ["bellona", "hedge_fund"] {
        let mut g = smart();
        let first = put(&mut g, "no_free_lunch", "");
        let second = put(&mut g, "coalescence", "");
        g.runner.credits = 1;
        g.corp.deck.truncate(1);
        g.corp.deck[0].id = id(print).unwrap();
        approach(&mut g, "rd");
        let windows = walk(&mut g, Runner, |g, m| {
            (!run::combined_movement(g) && g.window().is_some() && g.side == Runner)
                .then(|| ability(m, first).or_else(|| ability(m, second)))
                .flatten()
        });
        assert_eq!(windows, ["approach-server", "approach-server"], "{print}");
        assert!(g.this_turn.breached.iter().any(|s| s == "rd"));
    }
}

// runnerTiming:22
#[test]
fn an_open_empty_archives_offers_only_the_free_movement_decision() {
    let mut g = smart();
    put(&mut g, "flip_switch", "");
    put(&mut g, "no_free_lunch", "");
    let source = put(&mut g, "madani", "");
    host(&mut g, source, "cleaver");
    g.runner.credits = 3;
    approach(&mut g, "archives");
    let mut phases = vec![];
    walk(&mut g, Runner, |g, _| {
        if g.side == Runner {
            phases.push(g.window().unwrap_or_else(|| g.phase_name()));
        }
        None
    });
    assert_eq!(phases, ["movement"]);
}

// runnerTiming:37
#[test]
fn a_newly_rezzed_encounter_threat_allows_a_draw_or_jack_out_first() {
    for print in ["flip_switch", "stoneship_chart_room"] {
        let mut g = smart();
        let source = put(&mut g, print, "");
        let ice = put(&mut g, "seraph", "rd");
        g.runner.deck.truncate(2);
        approach(&mut g, "rd");
        let menu = next_stop(&mut g);
        assert_eq!(g.side, Corp);
        g.apply(
            menu.into_iter()
                .find(|a| matches!(a,Action::Rez{uid,..} if *uid==ice))
                .unwrap(),
        )
        .unwrap();
        let menu = next_stop(&mut g);
        assert_eq!(g.side, Runner);
        assert_eq!(g.window(), Some("approach-ice"));
        assert_eq!(g.run.as_ref().unwrap().run_effects().encounters, 0);
        g.apply(ability(&menu, source).unwrap()).unwrap();
        assert!(g.runner.discard.iter().any(|p| p.uid == source));
        if print == "flip_switch" {
            assert!(g.run.is_none());
        } else {
            assert_eq!(g.runner.hand.len(), 2);
        }
    }
}

// runnerTiming:59
#[test]
fn fresh_tags_reopen_declined_removal_ahead_of_a_damage_response() {
    let mut g = smart();
    let source = put(&mut g, "no_free_lunch", "");
    rez(&mut g, "b_1001", "new");
    rez(&mut g, "doomscroll", "rd");
    for _ in 0..5 {
        add(&mut g, "sure_gamble");
    }
    g.runner.tags = 1;
    approach(&mut g, "rd");
    let windows = walk(&mut g, Runner, |g, m| {
        (g.side == Runner && g.window() == Some("movement") && !run::combined_movement(g))
            .then(|| {
                m.iter()
                    .find(|a| matches!(a,Action::Ability{uid,index:1} if *uid==source))
                    .cloned()
            })
            .flatten()
    });
    assert_eq!(windows, ["initiation", "encounter-ice", "movement"]);
    assert_eq!(g.runner.tags, 1);
}

// runnerTiming:76
#[test]
fn after_the_full_break_only_a_reachable_derez_merits_an_extra_strength_stop() {
    for counters in [0, 1] {
        let mut g = smart();
        let ice = rez(&mut g, "palisade", "rd");
        let breaker = put(&mut g, "cleaver", "");
        let derez = put(&mut g, "baklan_bochkin", "");
        let leech = put(&mut g, "leech", "");
        g.piece_mut(leech).unwrap().virus = counters;
        approach(&mut g, "rd");
        let mut stops = 0;
        walk(&mut g, Runner, |g, m| {
            if g.window() != Some("encounter-ice") || g.side != Runner {
                return None;
            }
            if !g.run.as_ref().unwrap().subs[0].broken {
                return m.iter().find(|a|matches!(a,Action::Encounter(Choice::FullBreak{uid,..}) if *uid==breaker)).cloned();
            }
            stops += 1;
            ability(m, leech).or_else(|| ability(m, derez))
        });
        assert_eq!(stops, if counters == 0 { 0 } else { 2 });
        assert_eq!(piece(&g, ice).rezzed, counters == 0);
    }
}

// runnerSmartWindows:3
#[test]
fn a_newly_rezzed_threat_reopens_jack_out_while_an_ordinary_campaign_does_not() {
    for print in ["angelique_garza_correa", "nico_campaign"] {
        let mut g = smart();
        let source = put(&mut g, "flip_switch", "");
        let root = put(&mut g, print, "new");
        add(&mut g, "sure_gamble");
        approach(&mut g, "remote1");
        let mut windows = vec![];
        walk(&mut g, Runner, |g, m| {
            if g.side == Corp {
                return m
                    .iter()
                    .find(|a| matches!(a,Action::Rez{uid,..} if *uid==root))
                    .cloned();
            }
            if g.window().is_some() || g.phase_name() == "movement" {
                windows.push(g.window().unwrap_or_else(|| g.phase_name()));
            }
            if g.window() == Some("approach-server") {
                assert!(piece(g, root).rezzed);
                return ability(m, source);
            }
            None
        });
        let threat = print == "angelique_garza_correa";
        assert_eq!(
            windows,
            if threat {
                vec!["movement", "approach-server"]
            } else {
                vec!["movement"]
            }
        );
        assert_eq!(g.runner.discard.iter().any(|p| p.uid == source), threat);
        assert_eq!(g.this_turn.successful.is_empty(), threat);
    }
}

#[test]
fn arissana_keeps_a_legal_install_window_with_only_a_hosted_program() {
    for (print, credits, legal) in [
        ("cleaver", 5, true),
        ("cleaver", 0, false),
        ("sure_gamble", 5, false),
    ] {
        let mut g = smart();
        g.runner.identity.id = id("arissana_rocha_nahu_street_artist").unwrap();
        let me = g.runner.identity.uid;
        let bling = put(&mut g, "bling", "");
        let uid = host(&mut g, bling, print);
        g.runner.credits = credits;
        let ice = put(&mut g, "palisade", "hq");
        approach(&mut g, "hq");
        until(&mut g, Window::ApproachIce);
        assert_eq!(g.side, Runner);
        assert!(g.runner.hand.is_empty());
        let menu = g.actions();
        assert_eq!(ability(&menu, me).is_some(), legal);
        assert_eq!(
            matches!(
                priority::policy(&g, &menu, Mode::Smart, true),
                Decision::Stop
            ),
            legal
        );
        if !legal {
            continue;
        }

        // Pass before the rez. The Runner can still install before the encounter.
        g.apply(Action::Continue).unwrap();
        let menu = next_stop(&mut g);
        g.apply(
            menu.into_iter()
                .find(|a| matches!(a, Action::Rez { uid, .. } if *uid == ice))
                .unwrap(),
        )
        .unwrap();
        let mut g = restore(&g);
        let menu = next_stop(&mut g);
        assert!(at(&g, Window::ApproachIce));
        assert_eq!(g.side, Runner);
        g.apply(ability(&menu, me).unwrap()).unwrap();
        if !g.rig.iter().any(|p| p.uid == uid) {
            select(&mut g, |a| {
                *a == Action::Runner(crate::runner::Choice::Pick(uid))
            });
        }
        assert!(g.rig.iter().any(|p| p.uid == uid && p.host.is_none()));
        assert!(!g.hosted.iter().any(|p| p.uid == uid));
    }
}

// runnerSmartWindows:66
#[test]
fn a_pre_rez_install_changes_the_offer_without_a_private_ice_peek() {
    for print in ["afshar", "palisade"] {
        let mut g = smart();
        let source = put(&mut g, "madani", "");
        let program = host(&mut g, source, "cats_cradle");
        let ice = put(&mut g, print, "rd");
        g.corp.credits = 3;
        approach(&mut g, "rd");
        let m = next_stop(&mut g);
        assert_eq!(g.side, Runner);
        assert_eq!(g.window(), Some("approach-ice"));
        g.apply(ability(&m, source).unwrap()).unwrap();
        // The unique legal selection may have been resolved by the ordinary
        // single-target shortcut. Otherwise choose this exact hosted copy.
        let mut m = next_stop(&mut g);
        if !g.rig.iter().any(|p| p.uid == program) {
            assert_eq!(
                g.side,
                Runner,
                "{m:?} installed {:?}",
                g.rig.iter().map(|p| p.id.name()).collect::<Vec<_>>()
            );
            let pick = Action::Runner(crate::runner::Choice::Pick(program));
            assert!(m.contains(&pick), "{m:?}");
            g.apply(pick).unwrap();
            m = next_stop(&mut g);
        }
        assert!(g.rig.iter().any(|p| p.uid == program));
        assert_eq!(g.side, Corp);
        assert_eq!(
            m.iter()
                .any(|a| matches!(a,Action::Rez{uid,..} if *uid==ice)),
            print == "palisade"
        );
    }
}

// runnerSmartWindows:101
#[test]
fn one_affordable_tutor_reminder_across_hidden_ice_is_independent_of_stack_contents() {
    for print in ["pichacao", "sure_gamble"] {
        for credits in [2, 3] {
            let mut g = smart();
            put(&mut g, "self_modifying_code", "");
            deck(&mut g, print);
            for _ in 0..2 {
                put(&mut g, "palisade", "rd");
            }
            g.corp.credits = 0;
            g.runner.credits = credits;
            approach(&mut g, "rd");
            let mut stops = vec![];
            walk(&mut g, Runner, |g, _| {
                if g.window() == Some("approach-ice") {
                    stops.push(g.side)
                }
                None
            });
            assert_eq!(
                stops,
                if credits == 3 {
                    vec![Runner, Corp, Corp]
                } else {
                    vec![Corp, Corp]
                },
                "{print} {credits}"
            );
        }
    }
}

// runnerSmartWindows:87,120
#[test]
fn the_tutor_can_be_used_before_passing_or_after_revealing_a_threat() {
    for (print, target) in [("pichacao", "palisade"), ("hush", "seraph")] {
        let mut g = smart();
        let tutor = put(&mut g, "self_modifying_code", "");
        let program = deck(&mut g, print);
        let ice = put(&mut g, target, "rd");
        g.runner.clicks = 3;
        let wait = target == "seraph";
        if wait {
            for _ in 0..3 {
                add(&mut g, "sure_gamble");
            }
        } else {
            g.corp.credits = 0;
            g.runner.credits = 3;
        }
        let mut reveals = vec![];
        approach(&mut g, "rd");
        walk(&mut g, Runner, |g, m| {
            if wait {
                assert!(!m.contains(&Action::Encounter(Choice::Alternative(
                    trace7_cards::ice::Alternative::LoseCredits(3)
                ))));
            }
            if g.side == Corp {
                return m
                    .iter()
                    .find(|a| matches!(a,Action::Rez{uid,..} if *uid==ice))
                    .cloned();
            }
            if g.window() == Some("approach-ice") {
                let rezzed = piece(g, ice).rezzed;
                reveals.push(rezzed);
                if !wait || rezzed {
                    return ability(m, tutor);
                }
            }
            let pick = m
                .iter()
                .find(|a| view::action(g, a)["id"] == print)
                .cloned();
            if !wait && m.contains(&Action::Answer(true)) {
                return Some(Action::Answer(true));
            }
            pick
        });
        assert_eq!(piece(&g, program).host, Some(ice), "{print}");
        if wait {
            assert_eq!(reveals, [false, true]);
        } else {
            assert_eq!(g.runner.clicks, 4);
        }
    }
}

// runnerSmartWindows:173
#[test]
fn install_reminders_account_for_funds_remaining_after_paid_activation() {
    for funded in [false, true] {
        let mut g = smart();
        let cafe = put(&mut g, "paules_cafe", "");
        let program = host(&mut g, cafe, "coalescence");
        if funded {
            let bank = put(&mut g, "paladin_poemu", "");
            g.piece_mut(bank).unwrap().credits = 2;
        }
        g.runner.credits = 1;
        approach(&mut g, "archives");
        let mut stopped = false;
        walk(&mut g, Runner, |g, m| {
            if g.window() == Some("approach-server") && g.side == Runner {
                stopped = true;
                return ability(m, cafe);
            }
            m.iter()
                .find(|a| view::action(g, a)["id"] == "coalescence")
                .cloned()
        });
        assert_eq!(stopped, funded);
        assert_eq!(g.runner.credits, if funded { 0 } else { 1 });
        assert_eq!(g.rig.iter().any(|p| p.uid == program), funded);
        assert_eq!(g.hosted.iter().any(|p| p.uid == program), !funded);
    }
}

fn top_deck(g: &mut Game, print: &str) {
    let mut p = g.create_copy(id(print).unwrap()).unwrap();
    p.faceup = true;
    g.runner.discard.push(p);
}

// runnerSmartWindows:26
#[test]
fn the_runner_draws_between_rez_and_the_start_of_turn_damage() {
    for print in ["clearinghouse", "reaper_function"] {
        let mut g = smart();
        let room = put(&mut g, "stoneship_chart_room", "");
        let root = put(&mut g, print, "new");
        if print == "clearinghouse" {
            g.piece_mut(root).unwrap().advancement = 2;
        }
        add(&mut g, "sure_gamble");
        g.runner.deck.truncate(2);
        for p in &mut g.runner.deck {
            p.id = id("bravado").unwrap();
        }
        g.begin_turn(Corp).unwrap();
        let mut drew = false;
        walk(&mut g, Runner, |g, m| {
            if let Some(a) = ability(m, room) {
                assert!(piece(g, root).rezzed);
                assert_eq!(g.runner.hand.len(), 1);
                drew = true;
                return Some(a);
            }
            if drew && g.runner.discard.len() == 1 {
                assert_eq!(g.runner.hand.len(), 3);
            }
            m.iter()
                .find(|a| {
                    matches!(a,Action::Rez{uid,..} if *uid==root)
                        || matches!(a, Action::Answer(true))
                })
                .cloned()
        });
        assert!(drew);
        assert!(g.runner.discard.iter().any(|p| p.uid == room));
        assert!(g.corp.discard.iter().any(|p| p.uid == root));
        assert_eq!(g.runner.hand.len(), 1);
        assert_eq!(g.runner.deck.len(), 0);
    }
}

// runnerSmartWindows:49
#[test]
fn charging_at_the_start_window_waits_for_the_immediate_sabotage_threshold() {
    for power in [1, 2] {
        let mut g = smart();
        let room = put(&mut g, "stoneship_chart_room", "");
        g.this_turn.successful.push("rd".into());
        let bomb = put(&mut g, "time_bomb", "");
        g.piece_mut(bomb).unwrap().power = power;
        g.corp.deck.truncate(4);
        g.begin_turn(Runner).unwrap();
        walk(&mut g, Runner, |g, m| {
            m.iter()
                .find(|a| {
                    matches!(a,Action::Ability{uid,index:1}if *uid==room)
                        || view::action(g, a)["id"] == "time_bomb"
                })
                .cloned()
        });
        for uid in [room, bomb] {
            assert_eq!(g.runner.discard.iter().any(|p| p.uid == uid), power == 2);
        }
        assert_eq!(g.corp.deck.len(), if power == 2 { 1 } else { 4 });
    }
}

// runnerSmartWindows:141
#[test]
fn the_first_successful_run_can_set_up_a_draw_and_a_later_run_skips_it() {
    for first in [true, false] {
        let mut g = smart();
        let buffer = put(&mut g, "buffer_drive", "");
        put(&mut g, "dreamnet", "");
        top_deck(&mut g, "sure_gamble");
        deck(&mut g, "bravado");
        if !first {
            g.this_turn.successful.push("hq".into());
        }
        let mut stopped = false;
        approach(&mut g, "archives");
        walk(&mut g, Runner, |g, m| {
            if g.side == Runner && g.window() == Some("approach-server") {
                stopped = true;
            }
            if run::combined_movement(g) {
                return None;
            }
            ability(m, buffer).or_else(|| {
                m.iter()
                    .find(|a| view::action(g, a)["id"] == "sure_gamble")
                    .cloned()
            })
        });
        assert_eq!(stopped, first);
        assert_eq!(
            g.runner
                .hand
                .iter()
                .map(|p| p.id.name())
                .collect::<Vec<_>>(),
            if first { vec!["sure_gamble"] } else { vec![] }
        );
    }
}

// runnerSmartWindows:160
#[test]
fn only_a_charged_badge_can_read_the_stack_at_turn_start() {
    for power in [0, 1] {
        let mut g = smart();
        let buffer = put(&mut g, "buffer_drive", "");
        let badge = put(&mut g, "solidarity_badge", "");
        top_deck(&mut g, "sure_gamble");
        g.piece_mut(badge).unwrap().power = power;
        g.begin_turn(Runner).unwrap();
        let mut stops = 0;
        walk(&mut g, Runner, |g, m| {
            if g.side == Runner && g.window() == Some("start-window") {
                assert_eq!(piece(g, badge).power, 1);
                if let Some(play) = ability(m, buffer) {
                    stops += 1;
                    return Some(play);
                }
                // Drawing on Badge can be queued after the stack changes.
                assert!(m.iter().any(|a| g.early_answer(a)));
            }
            m.iter()
                .find(|a| {
                    let v = view::action(g, a);
                    v["id"] == "sure_gamble" || v["mode"] == "draw"
                })
                .cloned()
        });
        assert_eq!(stops, usize::from(power == 1));
        assert_eq!(
            g.runner
                .hand
                .iter()
                .map(|p| p.id.name())
                .collect::<Vec<_>>(),
            if power == 1 {
                vec!["sure_gamble"]
            } else {
                vec![]
            }
        );
    }
}
