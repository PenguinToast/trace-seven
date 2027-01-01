//! tests/engine/auditProgramEffects.test.ts
use super::super::{
    identity::discard,
    roots::{has, installed},
};
use super::*;
use crate::{Occurrence, pay};
use trace7_cards::behavior::Damage;

#[test]
fn exposure_and_a_clean_breach_strengthen_the_ai_but_stealing_does_not() {
    let mut b = fixture();
    let source = put(&mut b, "aumakua");
    let asset = install(&mut b, "pad_campaign", "new");
    let event = hand(&mut b, "infiltration");
    let g = &mut b.game;
    let a = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play { uid, .. } if *uid == event))
        .unwrap();
    play(g, a);
    drain(g, |g| {
        answer(g, false).or_else(|| g.actions().contains(&pick(asset)).then_some(pick(asset)))
    });
    assert!(!piece(&b, asset).rezzed);
    assert_eq!(strength(&b.game, source), 1);
    let agenda = hand(&mut b, "offworld_office");
    run_to_end(&mut b.game, "hq", |_| None);
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!(b.game.runner.points, 2);
    assert_eq!(strength(&b.game, source), 1);
    run_to_end(&mut b.game, "rd", |_| None);
    assert_eq!(strength(&b.game, source), 2);
}

#[test]
fn two_non_ai_breakers_accept_the_daemon_and_only_one_host_exempts_memory() {
    for (print, used) in [("baba_yaga", 4), ("leprechaun", 2)] {
        let mut b = fixture();
        let host = put(&mut b, print);
        for child in ["corroder", "unity", "crypsis"] {
            let p = hand(&mut b, child);
            let g = &mut b.game;
            let a = action_install(g, p)
                .unwrap_or_else(|| panic!("{print} + {child}: {:?}", g.actions()));
            play(g, a);
            drain(g, |g| {
                g.actions()
                    .contains(&Action::Runner(runner::Choice::Host(host)))
                    .then_some(Action::Runner(runner::Choice::Host(host)))
            });
            assert!(installed(&b, p));
            assert_eq!(
                piece(&b, p).host,
                (child != "crypsis").then_some(host),
                "{print} with {child}"
            );
        }
        assert_eq!(runner::memory(&b.game), used, "{print}");
    }
}

#[test]
fn the_last_shared_virus_can_fund_a_swap_while_the_source_keeps_both_counters() {
    let mut b = fixture();
    let hive = put(&mut b, "hivemind");
    let source = put(&mut b, "cordyceps");
    let hq = install(&mut b, "wall_of_static", "hq");
    let rd = install(&mut b, "tithe", "rd");
    run_to_end(&mut b.game, "hq", |g| {
        [hq, rd, hive]
            .into_iter()
            .find_map(|uid| choose(g, |o| o["card"] == g.uid(uid) && o["kind"] != "rez"))
            .or_else(|| take_yes(g))
    });
    assert_eq!(b.game.server("hq").unwrap().ice[0].uid, rd);
    assert_eq!(b.game.server("rd").unwrap().ice[0].uid, hq);
    assert_eq!(piece(&b, hive).virus, 0);
    assert_eq!(piece(&b, source).virus, 2);
}

#[test]
fn central_success_earns_a_virus_and_weaken_expires_after_this_encounter() {
    for print in ["datasucker", "leech"] {
        let mut b = fixture();
        let source = put(&mut b, print);
        run_to_end(&mut b.game, "rd", take_yes);
        assert_eq!(piece(&b, source).virus, 1);
        let ice = live(&mut b, "wall_of_static", "hq");
        let g = &mut b.game;
        play(g, Action::Run("hq".into()));
        reach(g, Window::EncounterIce);
        use_program(g, source);
        assert_eq!(strength(g, ice), 2);
        assert_eq!(g.piece(source).unwrap().virus, 0);
        drain(g, |_| None);
        play(g, Action::Run("hq".into()));
        reach(g, Window::ApproachIce);
        assert_eq!(strength(g, ice), 3);
    }
}

#[test]
fn a_power_break_at_five_is_unavailable_one_strength_lower() {
    let mut b = fixture();
    let p = put(&mut b, "d4v1d");
    let ice = live(&mut b, "janus_1_0", "hq");
    assert_eq!(piece(&b, p).power, 3);
    let g = &mut b.game;
    play(g, Action::Run("hq".into()));
    reach(g, Window::EncounterIce);
    assert_eq!(strength(g, ice), 8);
    g.run
        .as_mut()
        .unwrap()
        .run_effects_mut()
        .ice_strength
        .push((ice, -3));
    use_program(g, p);
    play(g, Encounter(Choice::Sub(0)));
    assert_eq!(g.piece(p).unwrap().power, 2);
    assert_eq!(g.run.as_ref().unwrap().subs[0].by, Some(p));
    g.run.as_mut().unwrap().run_effects_mut().ice_strength[0].1 -= 1;
    assert!(choose(g, |o| o["id"] == "d4v1d").is_none());
}

#[test]
fn the_third_counter_allows_a_runner_only_look_at_the_unmoved_top_card() {
    let mut b = fixture();
    let source = put(&mut b, "deep_thought");
    let target = top(&mut b, "offworld_office");
    let g = &mut b.game;
    for n in [2, 3] {
        g.piece_mut(source).unwrap().virus = n;
        g.begin_recording();
        runner::start(g).unwrap();
        g.settle().unwrap();
        drain(g, take_yes);
        let peeked = |seat| {
            g.activity().events.iter().any(|e| {
                matches!(&e.fact, Occurrence::Look { side, deck: Corp, ids, .. }
                    if *side == seat && ids.contains(&id("offworld_office").unwrap()))
            })
        };
        assert_eq!(peeked(Runner), n == 3);
        assert!(!peeked(Corp));
        assert_eq!(g.corp.deck[0].uid, target);
    }
}

#[test]
fn central_success_and_a_rezzed_host_gate_the_two_installs_independently() {
    let mut b = fixture();
    let worm = hand(&mut b, "tapwrm");
    let egret = hand(&mut b, "egret");
    let ice = install(&mut b, "wall_of_static", "hq");
    let g = &mut b.game;
    assert!(action_install(g, worm).is_none() && action_install(g, egret).is_none());
    g.rez(ice, 0).unwrap();
    g.settle().unwrap();
    assert!(action_install(g, worm).is_none() && action_install(g, egret).is_some());
    run_to_end(g, "archives", |_| None);
    for p in [worm, egret] {
        let a = action_install(g, p).unwrap();
        play(g, a);
        drain(g, |_| None);
        assert!(g.rig.iter().any(|c| c.uid == p));
    }
    assert_eq!(g.piece(egret).unwrap().host, Some(ice));
}

#[test]
fn a_designated_server_awards_two_viruses_and_other_centrals_do_not() {
    let mut b = fixture();
    let p = put_on_server(&mut b, "plague", "archives");
    for (site, count) in [("hq", 0), ("archives", 2)] {
        run_to_end(&mut b.game, site, take_yes);
        assert_eq!(piece(&b, p).virus, count);
    }
}

#[test]
fn shared_viruses_destroy_a_host_and_a_purge_removes_exer() {
    let mut b = fixture();
    let ice = live(&mut b, "wall_of_static", "hq");
    let source = put(&mut b, "trypano");
    let other = put(&mut b, "exer");
    edit(&mut b, source).virus = 4;
    runner::enforce_hosts(&mut b.game).unwrap();
    b.game.settle().unwrap();
    assert!(installed(&b, ice));
    put(&mut b, "hivemind");
    runner::enforce_hosts(&mut b.game).unwrap();
    b.game.settle().unwrap();
    assert!(has(&b.game.corp.discard, ice));
    assert!(has(&b.game.runner.discard, source));
    b.game.purge().unwrap();
    b.game.settle().unwrap();
    assert!(has(&b.game.runner.discard, other));
}

#[test]
fn recurring_program_funds_cannot_pay_hardware_abilities_or_installs() {
    let mut b = fixture();
    let bank = put(&mut b, "multithreader");
    let p = put(&mut b, "study_guide");
    let hardware = put(&mut b, "desperado");
    let g = &mut b.game;
    g.runner.credits = 0;
    assert_eq!(pay::ability(g, hardware), 0);
    assert_eq!(pay::install(g, id("study_guide").unwrap()), 0);
    assert_eq!(pay::ability(g, p), 2);
    g.phase = Phase::Response;
    use_program(g, p);
    assert_eq!(g.piece(bank).unwrap().credits, 0);
    assert_eq!(strength(g, p), 1);
}

#[test]
fn only_a_matching_encounter_offers_the_heap_breaker_and_charges_before_breaking() {
    for (print, matching, wrong, price) in [
        ("mkultra", "cobra", "ice_wall", 2),
        ("black_orchestra", "enigma", "ice_wall", 3),
        ("paperclip", "ice_wall", "enigma", 4),
    ] {
        let mut b = fixture();
        let p = discard(&mut b, print);
        live(&mut b, matching, "hq");
        live(&mut b, wrong, "rd");
        let g = &mut b.game;
        play(g, Action::Run("rd".into()));
        reach(g, Window::EncounterIce);
        assert!(has(&g.runner.discard, p));
        assert!(
            !g.actions()
                .contains(&Action::Runner(runner::Choice::Confirm(true)))
        );
        run::finish(g).unwrap();
        g.settle().unwrap();
        drain(g, |_| None);
        play(g, Action::Run("hq".into()));
        let yes = Action::Runner(runner::Choice::Confirm(true));
        for _ in 0..16 {
            if g.actions().contains(&yes) {
                break;
            }
            play(g, Continue);
        }
        play(g, yes);
        assert!(g.rig.iter().any(|c| c.uid == p), "{print}");
        assert_eq!(g.runner.credits, 30 - price, "{print}");
        let a = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Encounter(Choice::Pump { uid, .. }) if *uid == p))
            .unwrap_or_else(|| panic!("{print}: {:?}", g.actions()));
        play(g, a);
        if print == "paperclip" {
            play(g, Action::Runner(runner::Choice::Amount(1)));
        }
        reach(g, Window::EncounterIce);
        assert_eq!(
            g.runner.credits,
            30 - price - if print == "paperclip" { 1 } else { 3 },
            "{print}"
        );
        assert!(g.run.as_ref().unwrap().subs.iter().all(|s| s.by == Some(p)));
    }
}

#[test]
fn one_click_funds_only_one_crypsis_survival() {
    let mut b = fixture();
    let p = put(&mut b, "crypsis");
    live(&mut b, "ice_wall", "hq");
    let g = &mut b.game;
    use_program(g, p);
    drain(g, |_| None);
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(g.piece(p).unwrap().virus, 1);
    for survives in [true, false] {
        run_to_end(g, "hq", |g| full(g, p));
        assert_eq!(has(&g.runner.discard, p), !survives);
        if survives {
            assert_eq!(g.piece(p).unwrap().virus, 0)
        }
    }
    assert_eq!(g.runner.credits, 26);
}

#[test]
fn a_returned_chameleon_can_name_a_different_class_on_reinstall() {
    let mut b = fixture();
    live(&mut b, "cobra", "hq");
    let p = put_with(&mut b, "chameleon", |g| {
        choose(g, |o| o["mode"] == "sentry")
    });
    let g = &mut b.game;
    play(g, Action::Run("hq".into()));
    reach(g, Window::EncounterIce);
    let a = manual(g, p).unwrap();
    play(g, a);
    reach(g, Window::EncounterIce);
    assert_eq!(g.run.as_ref().unwrap().subs[0].by, Some(p));
    run::finish(g).unwrap();
    g.settle().unwrap();
    drain(g, |_| None);
    runner::notify(g, crate::Event::DiscardEnded).unwrap();
    g.settle().unwrap();
    drain(g, |_| None);
    assert!(has(&g.runner.hand, p));
    let a = action_install(g, p).unwrap();
    play(g, a);
    drain(g, |g| choose(g, |o| o["mode"] == "barrier"));
    play(g, Action::Run("hq".into()));
    reach(g, Window::EncounterIce);
    assert!(manual(g, p).is_none());
}

#[test]
fn complete_breaks_charge_both_the_breaker_and_takobi_independently() {
    for (print, wall, fee) in [("nfr", "ice_wall", 1), ("sunya", "tithe", 2)] {
        let mut b = fixture();
        let p = put(&mut b, print);
        let other = put(&mut b, "takobi");
        let ice = live(&mut b, wall, "hq");
        let g = &mut b.game;
        let rows = run::live_subroutines(g, g.piece(ice).unwrap()).count() as i16;
        for round in [1, 2] {
            play(g, Action::Run("hq".into()));
            reach(g, Window::EncounterIce);
            let adjustment = 1 - strength(g, ice);
            g.run
                .as_mut()
                .unwrap()
                .run_effects_mut()
                .ice_strength
                .push((ice, adjustment));
            let a = full(g, p).unwrap();
            play(g, a);
            drain(g, take_yes);
            assert_eq!(g.piece(p).unwrap().power, round);
            assert_eq!(strength(g, p), 1 + round);
            assert_eq!(g.piece(other).unwrap().power, round);
        }
        assert_eq!(g.runner.credits, 30 - 2 * rows * fee);
        play(g, Action::Run("hq".into()));
        reach(g, Window::EncounterIce);
        use_program(g, other);
        play(g, pick(p));
        assert_eq!(strength(g, p), 6);
        assert_eq!(g.piece(other).unwrap().power, 0);
    }
}

#[test]
fn adding_and_removing_puffer_power_adjusts_memory_strength_and_clicks() {
    let mut b = fixture();
    let p = put(&mut b, "puffer");
    let g = &mut b.game;
    for (n, stats) in [(1, (3, 2, 3)), (-1, (2, 1, 2))] {
        use_program(g, p);
        play(g, Action::Runner(runner::Choice::Amount(n)));
        drain(g, |_| None);
        assert_eq!((strength(g, p), runner::memory(g), g.runner.clicks), stats);
    }
}

#[test]
fn the_ice_program_lock_blocks_net_prevention_on_later_damage() {
    let mut b = fixture();
    let p = put(&mut b, "deus_x");
    let ice = live(&mut b, "vikram_1_0", "hq");
    let card = hand(&mut b, "sure_gamble");
    let g = &mut b.game;
    play(g, Action::Run("hq".into()));
    reach(g, Window::EncounterIce);
    run::fire_printed(g, ice, 0).unwrap();
    g.settle().unwrap();
    g.damage(1, Damage::Net).unwrap();
    g.settle().unwrap();
    assert!(installed(&b, p));
    assert!(has(&b.game.runner.discard, card));
}

#[test]
fn the_bonus_rd_access_requires_two_stealth_and_cannot_substitute_pool_credits() {
    for n in [1, 2] {
        let mut b = fixture();
        put(&mut b, "mu_safecracker");
        let bank = put(&mut b, "penumbral_toolkit");
        edit(&mut b, bank).credits = n;
        let g = &mut b.game;
        g.begin_recording();
        run_to_end(g, "rd", take_yes);
        let accesses = g
            .activity()
            .events
            .iter()
            .filter(|e| matches!(e.fact, Occurrence::Accessed { .. }))
            .count();
        assert_eq!(accesses, n as usize);
        assert_eq!(g.runner.credits, 30);
        assert_eq!(piece(&b, bank).credits, if n == 2 { 0 } else { 1 });
    }
}

#[test]
fn bypass_spends_once_per_turn_and_threat_offers_independent_removal() {
    for threat in [true, false] {
        let mut b = fixture();
        let source = put(&mut b, "malandragem");
        let ice = live(&mut b, "wall_of_static", "hq");
        let g = &mut b.game;
        for n in 0..3 {
            if n == 2 {
                if threat {
                    g.corp.points = 4;
                } else {
                    g.serial += 1;
                }
            }
            play(g, Action::Run("hq".into()));
            if threat && n == 2 {
                let base = strength(g, ice);
                g.run
                    .as_mut()
                    .unwrap()
                    .run_effects_mut()
                    .ice_strength
                    .push((ice, 7 - base));
            }
            for _ in 0..20 {
                if g.run
                    .as_ref()
                    .is_some_and(|r| matches!(r.phase, Window::Bypass | Window::EncounterIce))
                {
                    break;
                }
                play(g, Continue);
            }
            match n {
                0 => {
                    play(g, Encounter(Choice::BypassPower));
                    assert_eq!(g.piece(source).unwrap().power, 1);
                }
                1 => {
                    assert!(!g.actions().contains(&Encounter(Choice::BypassPower)));
                }
                _ => {
                    play(
                        g,
                        Encounter(if threat {
                            Choice::BypassRemove
                        } else {
                            Choice::BypassPower
                        }),
                    );
                    assert!(has(&g.runner.removed, source));
                }
            }
            assert_eq!(g.run.as_ref().unwrap().bypassed == Some(ice), n != 1);
            run::finish(g).unwrap();
            g.settle().unwrap();
            drain(g, |_| None);
        }
    }
}

fn baba(pool: u8, ice: &str, children: &[&str]) -> (Board, Uid) {
    let mut b = pressure(ice, &[&["baba_yaga"][..], children].concat(), 8);
    b.game.pool_version = pool;
    let host = b.game.rig[0].uid;
    for child in &mut b.game.rig[1..] {
        child.host = Some(host);
    }
    play(&mut b.game, Action::Run("hq".into()));
    (b, host)
}

fn grants(g: &Game, source: Uid) -> Vec<Action> {
    g.actions()
        .into_iter()
        .filter(|a| matches!(a, Encounter(Choice::Granted { uid, .. }) if *uid == source))
        .collect()
}

#[test]
fn restored_equal_price_grants_keep_their_own_duration() {
    for pool in [4, 5] {
        let (b, host) = baba(pool, "ice_wall", &["corroder", "gordian_blade"]);
        let options = grants(&b.game, host);
        assert_eq!(options.len(), 2);
        assert_ne!(options[0], options[1]);
        let mut powers = vec![];
        for a in options {
            let mut back = b.reopen();
            play(&mut back.game, a);
            assert_eq!(back.game.runner.credits, 7);
            powers.push(strength(&back.game, host));
        }
        powers.sort_unstable();
        assert_eq!(powers, [0, 1]);
    }
}

#[test]
fn a_copied_pump_and_its_source_bypass_do_not_share_an_activation() {
    for pool in [4, 5] {
        let (mut b, host) = baba(pool, "enigma", &["abagnale"]);
        reach(&mut b.game, Window::EncounterIce);
        let grants_before = grants(&b.game, host);
        assert_eq!(grants_before.len(), 2);
        let mut back = b.reopen();
        let g = &mut back.game;
        let a = grants_before
            .into_iter()
            .find(|a| view::action(g, a)["creditCost"] == 2)
            .unwrap();
        play(g, a);
        assert_eq!(strength(g, host), 2);
        assert_eq!(g.runner.credits, 6);
        let bypass = grants(g, host)
            .into_iter()
            .find(|a| {
                matches!(
                    a,
                    Encounter(Choice::Granted {
                        grant: run::Grant::Ability(_),
                        ..
                    })
                )
            })
            .unwrap();
        play(g, bypass);
        assert!(has(&g.runner.discard, host));
        assert_eq!(g.runner.credits, 6);
    }
}
