//! tests/engine/auditProgramChoices.test.ts
use super::super::{
    identity::{copy, discard},
    roots::{has, installed},
};
use super::*;
use crate::Occurrence;
use trace7_cards::behavior::Damage;

fn until(g: &mut Game, mut choose: impl FnMut(&Game) -> Option<Action>) -> Action {
    for _ in 0..80 {
        if let Some(a) = choose(g) {
            return a;
        }
        if g.phase == Phase::Action && g.run.is_none() {
            break;
        }
        let a = next(g);
        play(g, a);
    }
    panic!("expected decision did not occur: {:?}", g.actions())
}

fn negative(g: &Game) -> Option<Action> {
    let menu = g.actions();
    [
        Answer(false),
        Action::Runner(runner::Choice::Confirm(false)),
        Action::Runner(runner::Choice::Decline),
        Action::Runner(runner::Choice::Pass),
        Action::Runner(runner::Choice::Assign(None)),
        Action::Prevent(0),
    ]
    .into_iter()
    .find(|a| menu.contains(a))
    .or_else(|| {
        choose(g, |o| {
            o["answer"] == false || o["mode"] == "decline" || o["defaultDecline"] == true
        })
    })
}

fn amount(g: &Game, n: i16) -> Option<Action> {
    let a = Action::Runner(runner::Choice::Amount(n));
    if g.actions().contains(&a) {
        Some(a)
    } else {
        choose(g, |o| o["mode"] == n || o["amountOffer"]["value"] == n)
    }
}

fn reveals(g: &Game, print: &str) -> usize {
    g.activity()
        .events
        .iter()
        .filter(
            |e| matches!(&e.fact, Occurrence::Reveal { ids, .. } if ids.iter().any(|p| p.name() == print)),
        )
        .count()
}

fn accesses(g: &Game) -> usize {
    g.activity()
        .events
        .iter()
        .filter(|e| matches!(&e.fact, Occurrence::Accessed { .. }))
        .count()
}

#[test]
fn a_second_hook_may_keep_either_already_broken_row_and_break_the_one_left() {
    let mut b = pressure("heimdall_1_0", &["grappling_hook", "grappling_hook"], 16);
    let first = b.game.rig[0].uid;
    let second = b.game.rig[1].uid;
    play(&mut b.game, Action::Run("hq".into()));
    reach(&mut b.game, Window::EncounterIce);
    let exceptions = |g: &Game, source| {
        g.actions()
            .into_iter()
            .filter(|a| matches!(a, Encounter(Choice::KeepSub { uid, .. }) if *uid == source))
            .collect::<Vec<_>>()
    };
    let options = exceptions(&b.game, first);
    assert_eq!(options.len(), 3);
    let keys: std::collections::HashSet<_> = options
        .iter()
        .map(|a| serde_json::to_vec(&b.game.offer_terms(a)).unwrap())
        .collect();
    assert_eq!(keys.len(), 3);
    play(
        &mut b.game,
        Encounter(Choice::KeepSub {
            uid: first,
            except: 0,
        }),
    );
    let rows = |g: &Game| {
        g.run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .map(|s| s.broken)
            .collect::<Vec<_>>()
    };
    assert_eq!(rows(&b.game), [false, true, true]);
    assert!(has(&b.game.runner.discard, first));
    let rest = exceptions(&b.game, second);
    assert_eq!(rest.len(), 2);
    for a in rest {
        let mut back = b.reopen();
        play(&mut back.game, a);
        assert_eq!(rows(&back.game), [true; 3]);
        assert!(has(&back.game.runner.discard, first) && has(&back.game.runner.discard, second));
        assert_eq!(back.game.runner.core, 0);
    }
}

#[test]
fn bypasses_leave_the_source_and_every_cost_untouched_when_declined() {
    for (print, defense, cost) in [
        ("curupira", "ice_wall", "power"),
        ("femme_fatale", "ice_wall", "credit"),
        ("physarum_entangler", "quandary", "credit"),
        ("laser_pointer", "ice_wall", "trash"),
        ("afterimage", "cobra", "stealth"),
    ] {
        for accept in [false, true] {
            let mut b = fixture();
            let ice = live(&mut b, defense, "hq");
            let source = put(&mut b, print);
            let bank = (cost == "stealth").then(|| put(&mut b, "penumbral_toolkit"));
            if cost == "power" {
                edit(&mut b, source).power = 3;
            }
            let g = &mut b.game;
            play(g, Action::Run("hq".into()));
            if cost == "trash" {
                g.run
                    .as_mut()
                    .unwrap()
                    .run_effects_mut()
                    .run_types
                    .push((ice, "observer".into()));
            }
            let a = until(g, |g| answer(g, accept));
            play(g, a);
            assert_eq!(
                g.run.as_ref().unwrap().bypassed == Some(ice),
                accept,
                "{print}"
            );
            assert_eq!(
                g.runner.credits,
                if accept && cost == "credit" { 29 } else { 30 }
            );
            if let Some(bank) = bank {
                assert_eq!(g.piece(bank).unwrap().credits, if accept { 2 } else { 4 });
            }
            if cost == "power" {
                assert_eq!(g.piece(source).unwrap().power, if accept { 0 } else { 3 });
            }
            assert_eq!(has(&g.runner.discard, source), accept && cost == "trash");
            assert_eq!(installed(&b, source), !accept || cost != "trash");
        }
    }
}

#[test]
fn a_declined_heap_install_is_available_again_on_the_next_matching_encounter() {
    for (print, defense) in [
        ("paperclip", "ice_wall"),
        ("mkultra", "cobra"),
        ("black_orchestra", "quandary"),
    ] {
        let mut b = fixture();
        live(&mut b, defense, "hq");
        let p = discard(&mut b, print);
        let g = &mut b.game;
        for take in [false, true] {
            play(g, Action::Run("hq".into()));
            let a = until(g, |g| answer(g, take));
            play(g, a);
            assert_eq!(has(&g.runner.discard, p), !take);
            assert_eq!(g.rig.iter().any(|c| c.uid == p), take);
            assert_eq!(
                g.runner.credits,
                if take {
                    30 - id(print).unwrap().card().cost.unwrap()
                } else {
                    30
                }
            );
            run::finish(g).unwrap();
            g.settle().unwrap();
            drain(g, |_| None);
        }
    }
}

#[test]
fn declining_a_success_reward_does_not_disable_it_on_the_next_run() {
    for (print, credit, power, virus) in [
        ("bankroll", 1, 0, 0),
        ("upya", 0, 1, 0),
        ("musaazi", 0, 0, 1),
        ("yusuf", 0, 0, 1),
        ("plague", 0, 0, 2),
    ] {
        let mut b = fixture();
        let p = if print == "plague" {
            put_on_server(&mut b, print, "rd")
        } else {
            put(&mut b, print)
        };
        for take in [false, true] {
            let mut asked = 0;
            run_to_end(&mut b.game, "rd", |g| {
                let a = answer(g, take)?;
                asked += 1;
                Some(a)
            });
            assert_eq!(asked, 1, "{print}");
            let p = piece(&b, p);
            assert_eq!(
                (p.credits, p.power, p.virus),
                if take {
                    (credit, power, virus)
                } else {
                    (0, 0, 0)
                },
                "{print}"
            );
            assert_eq!(b.game.runner.credits, 30);
        }
    }
}

#[test]
fn passing_on_morning_programs_preserves_the_rig_and_all_resources() {
    for print in [
        "hyperdriver",
        "algernon",
        "deep_thought",
        "trypano",
        "tracker",
        "mammon",
        "god_of_war",
        "darwin",
        "read_write_share",
    ] {
        let mut b = fixture();
        let ice = live(&mut b, "ice_wall", "hq");
        let p = put(&mut b, print);
        if print == "deep_thought" {
            edit(&mut b, p).virus = 3;
        }
        if print == "trypano" {
            edit(&mut b, p).virus = 4;
        }
        let grip = hand(&mut b, "sure_gamble");
        let old = piece(&b, p);
        let counters = (old.virus, old.power);
        let g = &mut b.game;
        g.begin_recording();
        runner::start(g).unwrap();
        g.settle().unwrap();
        let a = until(g, |g| {
            if print == "mammon" {
                amount(g, 0)
            } else {
                negative(g)
            }
        });
        play(g, a);
        drain(g, |_| None);
        if print == "algernon" {
            runner::turn_end(g).unwrap();
            g.settle().unwrap();
            drain(g, |_| None);
        }
        let card = g.piece(p).unwrap();
        assert_eq!((card.virus, card.power), counters, "{print}");
        assert_eq!(
            (g.runner.clicks, g.runner.credits, g.runner.tags),
            (4, 30, 0)
        );
        assert!(has(&g.runner.hand, grip));
        assert!(!g.hosted.iter().any(|c| c.host == Some(p)));
        if print == "tracker" {
            assert!(ability(g, p).is_none());
        }
        if print == "deep_thought" {
            assert!(
                !g.activity()
                    .events
                    .iter()
                    .any(|e| matches!(e.fact, Occurrence::Look { .. }))
            );
        }
        assert!(installed(&b, p) && installed(&b, ice));
    }
}

#[test]
fn a_correct_prediction_offers_a_choice_between_cards_and_credits() {
    for outcome in ["decline", "miss", "draw", "credit"] {
        let mut b = fixture();
        put(&mut b, "rng_key");
        let g = &mut b.game;
        g.begin_recording();
        play(g, Action::Run("rd".into()));
        let a = until(g, |g| match outcome {
            "decline" => negative(g),
            "miss" => amount(g, 0),
            _ => amount(g, 5),
        });
        play(g, a);
        let mut rewards = 0;
        drain(g, |g| {
            let a = answer(g, outcome == "credit")?;
            rewards += 1;
            Some(a)
        });
        assert_eq!(reveals(g, "hedge_fund"), usize::from(outcome != "decline"));
        assert_eq!(rewards, usize::from(matches!(outcome, "credit" | "draw")));
        assert_eq!(g.runner.credits, if outcome == "credit" { 33 } else { 30 });
        assert_eq!(g.runner.hand.len(), if outcome == "draw" { 2 } else { 0 });
    }
}

#[test]
fn baker_spends_one_stealth_only_for_redirecting_to_another_central() {
    for (site, mode) in [("archives", "stay"), ("hq", "hq"), ("rd", "rd")] {
        let mut b = fixture();
        let p = put(&mut b, "baker");
        let bank = put(&mut b, "ghost_runner");
        live(&mut b, "ice_wall", "hq");
        live(&mut b, "ice_wall", "rd");
        install(&mut b, "manegarm_skunkworks", "hq");
        let g = &mut b.game;
        g.corp.credits = 0;
        use_program(g, p);
        let a = until(g, |g| {
            choose(g, |o| o["mode"] == mode && o["earlyAnswer"] != true)
        });
        play(g, a);
        drain(g, |_| None);
        assert_eq!(g.this_turn.successful.servers(), [site]);
        assert_eq!(
            g.piece(bank).unwrap().credits,
            if mode == "stay" { 3 } else { 2 }
        );
        assert_eq!(g.runner.credits, 30);
    }
}

#[test]
fn false_echo_decline_rez_and_return_have_distinct_payers_and_zones() {
    for reply in ["decline", "rez", "return"] {
        let mut b = fixture();
        let source = put(&mut b, "false_echo");
        let ice = install(&mut b, "ice_wall", "hq");
        let g = &mut b.game;
        play(g, Action::Run("hq".into()));
        let a = until(g, |g| answer(g, reply != "decline"));
        assert_eq!(g.side, Runner);
        play(g, a);
        if reply != "decline" {
            assert_eq!(g.side, Corp);
            let a = answer(g, reply == "rez").unwrap();
            play(g, a);
        } else {
            assert!(answer(g, true).is_none());
        }
        assert_eq!(has(&g.runner.discard, source), reply != "decline");
        assert_eq!(has(&g.corp.hand, ice), reply == "return");
        assert_eq!(g.piece(ice).is_some_and(|p| p.rezzed), reply == "rez");
        assert_eq!(g.corp.credits, if reply == "rez" { 29 } else { 30 });
        assert_eq!(installed(&b, source), reply == "decline");
        assert_eq!(installed(&b, ice), reply != "return");
    }
}

#[test]
fn declining_pass_ice_effects_keeps_the_server_ice_clicks_and_decks() {
    for print in ["pichacao", "copycat", "inversificator", "persephone"] {
        let mut b = fixture();
        let wall = if print == "inversificator" {
            "quandary"
        } else {
            "cobra"
        };
        let target = live(&mut b, wall, "hq");
        let p = put(&mut b, print);
        let other = live(&mut b, wall, "rd");
        let g = &mut b.game;
        play(g, Action::Run("hq".into()));
        reach(g, Window::EncounterIce);
        g.runner.clicks = 4;
        for s in &mut g.run.as_mut().unwrap().subs {
            if print == "inversificator" {
                s.broken = true;
                s.by = Some(p)
            } else {
                s.fired = true;
            }
        }
        let a = until(g, negative);
        play(g, a);
        assert_eq!(g.run.as_ref().unwrap().server, "hq");
        assert_eq!(g.server("hq").unwrap().ice[0].uid, target);
        assert_eq!(g.server("rd").unwrap().ice[0].uid, other);
        assert_eq!(g.runner.clicks, 4);
        assert_eq!((g.runner.deck.len(), g.corp.deck.len()), (8, 8));
        assert!(installed(&b, p));
    }
}

#[test]
fn equivocation_can_stop_before_or_after_revealing_or_force_a_draw() {
    for (take, draw) in [(false, false), (true, false), (true, true)] {
        let mut b = fixture();
        put(&mut b, "equivocation");
        let g = &mut b.game;
        let top = g.corp.deck[0].uid;
        let mut asked = 0;
        g.begin_recording();
        run_to_end(g, "rd", |g| {
            let a = answer(g, if asked == 0 { take } else { draw })?;
            asked += 1;
            Some(a)
        });
        assert_eq!(asked, if take { 2 } else { 1 });
        assert_eq!(has(&g.corp.hand, top), draw);
        assert_eq!(has(&g.corp.deck, top), !draw);
        assert_eq!(reveals(g, "hedge_fund") > 0, take);
    }
}

#[test]
fn the_runner_can_decline_a_breach_replacement_and_access_normally() {
    for print in ["analog_dreamers", "expert_schedule_analyzer"] {
        let mut b = fixture();
        let p = put(&mut b, print);
        let target = install(&mut b, "pad_campaign", "new");
        hand(&mut b, "hedge_fund");
        let g = &mut b.game;
        g.begin_recording();
        use_program(g, p);
        let a = until(g, negative);
        play(g, a);
        drain(g, |_| None);
        assert_eq!(g.this_turn.successful.len(), 1);
        assert_eq!(accesses(g), 1);
        assert_eq!(reveals(g, "hedge_fund"), 0);
        assert!(installed(&b, target));
    }
}

#[test]
fn declining_extra_access_preserves_hosted_cards_and_optional_counters() {
    for print in [
        "medium",
        "nerve_agent",
        "devadatta_drone",
        "nyashia",
        "cupellation",
    ] {
        let mut b = fixture();
        let source = put(&mut b, print);
        let hq = matches!(print, "cupellation" | "nerve_agent");
        let virus = matches!(print, "medium" | "nerve_agent");
        for _ in 0..5 {
            hand(&mut b, "hedge_fund");
        }
        if virus {
            edit(&mut b, source).virus = 2;
        }
        if print == "cupellation" {
            let card = copy(&mut b, "hedge_fund");
            b.game.host_card(card, source, true).unwrap();
        }
        let power = piece(&b, source).power;
        let hosts = |g: &Game| {
            g.hosted
                .iter()
                .filter(|c| c.host == Some(source))
                .map(|c| c.uid)
                .collect::<Vec<_>>()
        };
        let g = &mut b.game;
        let before = hosts(g);
        g.begin_recording();
        play(g, Action::Run(if hq { "hq" } else { "rd" }.into()));
        let a = until(g, |g| amount(g, 0).or_else(|| negative(g)));
        play(g, a);
        drain(g, |_| None);
        assert_eq!(accesses(g), 1, "{print}");
        assert_eq!(g.runner.credits, 30);
        assert_eq!(g.piece(source).unwrap().power, power);
        if virus {
            assert_eq!(g.piece(source).unwrap().virus, 3);
        }
        assert_eq!(hosts(g), before);
    }
}

#[test]
fn declining_an_interrupt_allows_damage_trash_or_a_trace_to_resolve() {
    for print in ["deus_x", "net_shield", "llds_energy_regulator", "disrupter"] {
        let mut b = fixture();
        let p = put(&mut b, print);
        let grip = hand(&mut b, "sure_gamble");
        let mut hardware = None;
        match print {
            "llds_energy_regulator" => {
                let target = put(&mut b, "box_e");
                hardware = Some(target);
                b.game.trash_by(Corp, target).unwrap();
            }
            "disrupter" => {
                let ice = live(&mut b, "hunter", "hq");
                let g = &mut b.game;
                play(g, Action::Run("hq".into()));
                reach(g, Window::EncounterIce);
                run::fire_printed(g, ice, 0).unwrap();
            }
            _ => b.game.damage(1, Damage::Net).unwrap(),
        }
        let g = &mut b.game;
        g.settle().unwrap();
        let a = until(g, negative);
        play(g, a);
        match print {
            "disrupter" => {
                for _ in 0..2 {
                    play(g, Action::Bid(0));
                }
                assert_eq!(g.runner.tags, 1);
            }
            "llds_energy_regulator" => assert!(has(&g.runner.discard, hardware.unwrap())),
            _ => assert!(has(&g.runner.discard, grip)),
        }
        assert_eq!(g.runner.credits, 30);
        assert!(installed(&b, p));
    }
}

#[test]
fn a_zero_declaration_or_empty_search_still_charges_the_fixed_action_cost() {
    for print in ["misdirection", "djinn"] {
        let mut b = fixture();
        let p = put(&mut b, print);
        let target = top(&mut b, "medium");
        let g = &mut b.game;
        g.runner.tags = 2;
        use_program(g, p);
        let a = until(g, |g| amount(g, 0).or_else(|| negative(g)));
        play(g, a);
        drain(g, |_| None);
        assert_eq!(
            (g.runner.clicks, g.runner.credits),
            if print == "djinn" { (3, 29) } else { (2, 30) }
        );
        assert_eq!(g.runner.tags, 2);
        assert!(has(&g.runner.deck, target));
        assert!(g.runner.hand.is_empty());
    }
}

#[test]
fn crypsis_can_leave_play_rather_than_spend_a_virus() {
    let mut b = fixture();
    let source = put(&mut b, "crypsis");
    live(&mut b, "ice_wall", "hq");
    let g = &mut b.game;
    use_program(g, source);
    drain(g, |_| None);
    assert_eq!(g.piece(source).unwrap().virus, 1);
    let mut asks = 0;
    run_to_end(g, "hq", |g| {
        if let Some(a) = full(g, source) {
            return Some(a);
        }
        let a = negative(g)?;
        asks += 1;
        Some(a)
    });
    assert_eq!(asks, 1);
    assert!(has(&g.runner.discard, source));
    assert_eq!(g.this_turn.successful.len(), 1);
}

#[test]
fn passing_the_outer_expose_can_leave_just_the_inner_ice_known() {
    let mut b = fixture();
    let inner = install(&mut b, "quandary", "hq");
    let outer = install(&mut b, "ice_wall", "hq");
    put(&mut b, "snitch");
    let mut asks = 0;
    run_to_end(&mut b.game, "hq", |g| {
        let a = answer(g, asks > 0)?;
        asks += 1;
        Some(a)
    });
    assert!(asks > 1);
    assert!(piece(&b, inner).runner_seen);
    assert!(!piece(&b, outer).runner_seen);
    assert!(b.game.this_turn.successful.is_empty());
}

fn subtype(g: &Game, kind: &'static str) -> Option<Action> {
    let a = runner::subtype_choice(kind);
    g.actions().contains(&a).then_some(a)
}

#[test]
fn a_declined_subtype_is_available_again_but_an_accepted_one_consumes_the_turn_limit() {
    for (print, kind) in [
        ("engolo", "code gate"),
        ("laamb", "barrier"),
        ("panchatantra", "next"),
    ] {
        let mut b = fixture();
        let ice = live(&mut b, "cobra", "hq");
        put(&mut b, print);
        let g = &mut b.game;
        for i in 0..3 {
            play(g, Action::Run("hq".into()));
            let mut asked = 0;
            for _ in 0..16 {
                if g.phase == Phase::Run && g.run.as_ref().unwrap().phase == Window::EncounterIce {
                    break;
                }
                let choice = if i == 0 {
                    negative(g)
                } else if print == "panchatantra" {
                    subtype(g, kind)
                } else {
                    answer(g, true)
                };
                if choice.is_some() {
                    asked += 1;
                }
                let a = choice.unwrap_or_else(|| next(g));
                play(g, a);
            }
            assert_eq!(asked, usize::from(i != 2), "{print} {i}");
            assert_eq!(
                g.ice_has_type(g.piece(ice).unwrap(), kind),
                i == 1,
                "{print}"
            );
            assert_eq!(
                g.runner.credits,
                if i > 0 && print != "panchatantra" {
                    28
                } else {
                    30
                }
            );
            run::finish(g).unwrap();
            g.settle().unwrap();
            drain(g, |_| None);
        }
    }
}

#[test]
fn wari_can_decline_miss_or_return_a_match_for_each_primary_type() {
    for (defense, kind, hit) in [
        ("ice_wall", None, false),
        ("ice_wall", Some("sentry"), false),
        ("ice_wall", Some("barrier"), true),
        ("cobra", Some("sentry"), true),
        ("quandary", Some("code gate"), true),
    ] {
        let mut b = fixture();
        let p = put(&mut b, "wari");
        let ice = install(&mut b, defense, "rd");
        let g = &mut b.game;
        play(g, Action::Run("hq".into()));
        let a = until(g, |g| answer(g, kind.is_some()));
        play(g, a);
        if let Some(n) = kind {
            play(g, runner::subtype_choice(n));
            play(g, Action::Select(ice));
        }
        drain(g, |_| None);
        assert_eq!(has(&g.runner.discard, p), kind.is_some());
        assert_eq!(has(&g.corp.hand, ice), hit);
        if !hit {
            assert_eq!(g.piece(ice).unwrap().runner_seen, kind.is_some());
        }
        assert_eq!(installed(&b, p), kind.is_none());
        assert_eq!(installed(&b, ice), !hit);
    }
}

#[test]
fn umbrella_offers_both_players_independent_draws_in_active_player_order() {
    for active in [Corp, Runner] {
        for draw_runner in [false, true] {
            for draw_corp in [false, true] {
                let mut b = fixture();
                live(&mut b, "quandary", "hq");
                let p = put(&mut b, "umbrella");
                put(&mut b, "botulus");
                let g = &mut b.game;
                play(g, Action::Run("hq".into()));
                reach(g, Window::EncounterIce);
                g.active = active;
                let a = manual(g, p).unwrap();
                play(g, a);
                let order = if active == Runner {
                    [Runner, Corp]
                } else {
                    [Corp, Runner]
                };
                for seat in order {
                    assert_eq!(g.side, seat);
                    let a = answer(g, if seat == Corp { draw_corp } else { draw_runner }).unwrap();
                    play(g, a);
                }
                assert!(g.run.as_ref().unwrap().subs[0].broken);
                assert_eq!(g.runner.hand.len(), usize::from(draw_runner));
                assert_eq!(g.corp.hand.len(), usize::from(draw_corp));
            }
        }
    }
}

#[test]
fn full_break_rewards_can_all_be_declined_without_moving_or_charging_a_card() {
    for print in ["abaasy", "flux_capacitor", "orca", "takobi"] {
        let mut b = fixture();
        live(
            &mut b,
            if print == "orca" { "cobra" } else { "quandary" },
            "hq",
        );
        let p = put(&mut b, print);
        let target = put(&mut b, "poison_vial");
        let power = piece(&b, target).power;
        let grip = hand(&mut b, "sure_gamble");
        let breaker = if matches!(print, "abaasy" | "orca") {
            p
        } else {
            put(&mut b, "gordian_blade")
        };
        let g = &mut b.game;
        play(g, Action::Run("hq".into()));
        reach(g, Window::EncounterIce);
        let a = full(g, breaker).unwrap();
        play(g, a);
        let a = until(g, negative);
        play(g, a);
        assert!(g.run.as_ref().unwrap().subs.iter().all(|s| s.broken));
        assert_eq!(g.piece(target).unwrap().power, power);
        assert_eq!(g.piece(p).unwrap().power, 0);
        assert_eq!(g.runner.deck.len(), 8);
        assert!(has(&g.runner.hand, grip));
    }
}

#[test]
fn success_can_preserve_installed_copies_ice_positions_and_counters() {
    for print in ["nga", "world_tree", "cordyceps", "conduit"] {
        let mut b = fixture();
        let p = put(&mut b, print);
        let other = put(&mut b, "docklands_pass");
        let rd = install(&mut b, "quandary", "rd");
        let hq = install(&mut b, "ice_wall", "hq");
        let g = &mut b.game;
        play(g, Action::Run("rd".into()));
        let a = until(g, negative);
        play(g, a);
        drain(g, |_| None);
        assert_eq!(g.corp.deck.len(), 8);
        assert!(g.corp.discard.is_empty());
        assert_eq!(
            g.piece(p).unwrap().virus,
            if print == "cordyceps" { 2 } else { 0 }
        );
        assert_eq!(
            g.piece(p).unwrap().power,
            if print == "nga" { 3 } else { 0 }
        );
        assert_eq!(g.server("rd").unwrap().ice[0].uid, rd);
        assert_eq!(g.server("hq").unwrap().ice[0].uid, hq);
        assert!(installed(&b, other));
    }
}

#[test]
fn every_program_granted_subtype_expires_at_the_encounter_or_run_boundary() {
    for print in ["pelangi", "panchatantra"] {
        let mut start = fixture();
        let p = put(&mut start, print);
        let pelangi = print == "pelangi";
        let types = if pelangi {
            start.game.ice_subtypes().to_vec()
        } else {
            start.game.secondary_subtypes()
        };
        assert_eq!(types.len(), if pelangi { 21 } else { 100 });
        for kind in types {
            let mut b = start.reopen();
            let ice = live(
                &mut b,
                if kind == "barrier" {
                    "quandary"
                } else {
                    "ice_wall"
                },
                "hq",
            );
            let g = &mut b.game;
            play(g, Action::Run("hq".into()));
            if pelangi {
                reach(g, Window::EncounterIce);
                g.piece_mut(p).unwrap().virus = 1;
                use_program(g, p);
            }
            let a = until(g, |g| subtype(g, kind));
            play(g, a);
            if pelangi {
                assert_eq!(g.piece(p).unwrap().virus, 0);
            }
            assert!(
                g.ice_has_type(g.piece(ice).unwrap(), kind),
                "{print} {kind}"
            );
            leave(g);
            assert_eq!(
                g.ice_has_type(g.piece(ice).unwrap(), kind),
                !pelangi,
                "{print} {kind}"
            );
            run::finish(g).unwrap();
            g.settle().unwrap();
            drain(g, |_| None);
            assert!(
                !g.ice_has_type(g.piece(ice).unwrap(), kind),
                "{print} {kind}"
            );
        }
    }
}

#[test]
fn naming_and_painting_any_primary_subtype_lets_chameleon_break_mythic_ice() {
    for kind in ["barrier", "code gate", "sentry"] {
        let mut b = fixture();
        let ice = live(&mut b, "mother_goddess", "hq");
        let p = put_with(&mut b, "chameleon", |g| subtype(g, kind));
        let tool = put(&mut b, "paintbrush");
        put(&mut b, "k2cp_turbine");
        let g = &mut b.game;
        use_program(g, tool);
        drain(g, |g| subtype(g, kind));
        assert!(g.ice_has_type(g.piece(ice).unwrap(), kind));
        play(g, Action::Run("hq".into()));
        reach(g, Window::EncounterIce);
        let a = manual(g, p).unwrap();
        play(g, a);
        assert!(g.run.as_ref().unwrap().subs[0].broken);
    }
}

#[test]
fn designating_one_central_scopes_rewards_runs_install_prices_and_breaks() {
    let sites = ["hq", "rd", "archives"];
    for site in sites {
        let mut b = fixture();
        let p = put_on_server(&mut b, "plague", site);
        for target in sites {
            let before = piece(&b, p).virus;
            run_to_end(&mut b.game, target, take_yes);
            assert_eq!(
                piece(&b, p).virus,
                before + if site == target { 2 } else { 0 }
            );
        }
        let mut b = fixture();
        let p = put(&mut b, "tracker");
        live(&mut b, "ice_wall", site);
        let g = &mut b.game;
        runner::start(g).unwrap();
        g.settle().unwrap();
        play(g, Action::Runner(runner::Choice::Assign(Some(site.into()))));
        use_program(g, p);
        drain(g, |_| None);
        assert_eq!(g.this_turn.successful.servers(), [site]);
        assert_eq!(g.runner.credits, 28);

        let mut b = fixture();
        let p = put_on_server(&mut b, "cyber_cypher", site);
        put_on_server(&mut b, "diwan", site);
        for target in sites {
            let ice = hand(&mut b, "quandary");
            let g = &mut b.game;
            let price = g
                .install_destinations(g.piece(ice).unwrap())
                .find(|(key, _)| key == target)
                .unwrap()
                .1;
            let before = g.corp.credits;
            g.install_corp(ice, target.into(), price).unwrap();
            g.settle().unwrap();
            drain(g, |_| None);
            assert_eq!(g.corp.credits, before - i16::from(site == target));
            g.rez(ice, 0).unwrap();
            g.settle().unwrap();
            run_to_end(g, target, |g| full(g, p));
            assert_eq!(
                g.this_turn.successful.servers().iter().any(|s| s == target),
                target == site
            );
            assert!(installed(&b, p));
        }
    }
}

#[test]
fn atman_can_take_zero_and_puffer_can_grow_twice() {
    let mut b = fixture();
    let p = put_with(&mut b, "atman", |g| amount(g, 0));
    let q = put(&mut b, "puffer");
    let g = &mut b.game;
    assert_eq!(strength(g, p), 0);
    assert_eq!(g.runner.credits, 30);
    for _ in 0..2 {
        use_program(g, q);
        play(g, Action::Runner(runner::Choice::Amount(1)));
        drain(g, |_| None);
    }
    assert_eq!(strength(g, q), 4);
    assert_eq!(runner::memory(g), 4);
    assert_eq!(g.runner.clicks, 2);
}

fn target(g: &Game, uid: Uid) -> Option<Action> {
    [
        pick(uid),
        Action::Select(uid),
        Action::Runner(runner::Choice::Host(uid)),
    ]
    .into_iter()
    .find(|a| g.actions().contains(a))
}

#[test]
fn declining_a_private_search_leaves_a_legal_program_in_the_stack() {
    for print in [
        "self_modifying_code",
        "world_tree",
        "muse",
        "customized_secretary",
    ] {
        let mut b = fixture();
        let card = top(&mut b, "corroder");
        let original = put(&mut b, "leech");
        let mut skipped = 0;
        let mut select = |g: &Game| {
            if print == "world_tree"
                && let Some(a) = target(g, original)
            {
                return Some(a);
            }
            // Count the skipped search with a legal target. A pass in an
            // unrelated response window is not a search or a decline.
            target(g, card)?;
            let a = negative(g)?;
            skipped += 1;
            Some(a)
        };
        let p = put_with(&mut b, print, &mut select);
        let g = &mut b.game;
        if print == "world_tree" {
            run_to_end(g, "rd", &mut select);
        }
        if print == "self_modifying_code" {
            g.phase = Phase::Response;
            use_program(g, p);
            drain(g, &mut select);
        }
        assert_eq!(skipped, 1, "{print}");
        assert!(has(&g.runner.deck, card));
        assert!(!g.hosted.iter().any(|c| c.host == Some(p)));
        assert_eq!(
            g.runner.credits,
            if print == "self_modifying_code" {
                28
            } else {
                30
            }
        );
        assert_eq!(has(&g.runner.discard, p), print == "self_modifying_code");
        assert_eq!(has(&g.runner.discard, original), print == "world_tree");
        assert_eq!(installed(&b, p), print != "self_modifying_code");
        assert_eq!(installed(&b, original), print != "world_tree");
    }
}

#[test]
fn muse_hosts_the_grip_program_unless_it_belongs_on_the_ice() {
    for print in ["botulus", "unity"] {
        let mut b = fixture();
        let ice = live(&mut b, "ice_wall", "hq");
        let card = hand(&mut b, print);
        let host = put_with(&mut b, "muse", |g| {
            Some(Action::Runner(runner::Choice::Area(
                trace7_cards::selection::ProgramArea::Grip,
            )))
            .filter(|a| g.actions().contains(a))
            .or_else(|| target(g, card))
        });
        assert!(installed(&b, card));
        assert_eq!(
            piece(&b, card).host,
            Some(if print == "botulus" { ice } else { host })
        );
        assert_eq!(
            b.game.runner.credits,
            30 - id(print).unwrap().card().cost.unwrap()
        );
    }
}

#[test]
fn an_archives_replacement_can_be_reserved_for_the_second_card_only() {
    let mut b = fixture();
    let p = put(&mut b, "heliamphora");
    let first = discard(&mut b, "hedge_fund");
    let second = discard(&mut b, "ice_wall");
    let last = discard(&mut b, "offworld_office");
    let g = &mut b.game;
    let mut asks = 0;
    run_to_end(g, "archives", |g| {
        for uid in [first, second, last] {
            if let Some(a) = target(g, uid) {
                return Some(a);
            }
        }
        let a = answer(g, asks == 1)?;
        asks += 1;
        Some(a)
    });
    assert_eq!(asks, 2);
    assert!(has(&g.corp.discard, first));
    assert_eq!(
        g.hosted
            .iter()
            .filter(|c| c.host == Some(p))
            .map(|c| c.uid)
            .collect::<Vec<_>>(),
        [second]
    );
    assert_eq!(g.runner.points, 2);
    assert!(has(&g.runner.scored, last));
}

#[test]
fn consume_can_ignore_one_trash_and_count_the_next() {
    let mut b = fixture();
    let p = put(&mut b, "consume");
    for take in [false, true] {
        let source = hand(&mut b, "ice_wall");
        let g = &mut b.game;
        g.trash_by(Runner, source).unwrap();
        g.settle().unwrap();
        let a = until(g, |g| answer(g, take));
        play(g, a);
        drain(g, |_| None);
        assert!(has(&g.corp.discard, source));
        assert_eq!(g.piece(p).unwrap().virus, i16::from(take));
    }
}

#[test]
fn the_first_fully_broken_outer_ice_consumes_the_only_swap_offer_even_after_decline() {
    let mut b = fixture();
    put(&mut b, "sipa");
    let first = live(&mut b, "ice_wall", "hq");
    let second = live(&mut b, "ice_wall", "rd");
    let breaker = put(&mut b, "corroder");
    let g = &mut b.game;
    let mut asks = 0;
    for site in ["hq", "rd"] {
        run_to_end(g, site, |g| {
            if let Some(a) = full(g, breaker) {
                return Some(a);
            }
            let a = negative(g)?;
            asks += 1;
            Some(a)
        });
        assert_eq!(asks, 1);
        assert!(g.this_turn.successful.servers().iter().any(|s| s == site));
        assert_eq!(g.server("hq").unwrap().ice[0].uid, first);
        assert_eq!(g.server("rd").unwrap().ice[0].uid, second);
    }
}

#[test]
fn a_suspended_pair_requires_the_second_target_on_restore_in_every_pool() {
    for pool in [5, trace7_catalog::CURRENT_CARD_POOL] {
        let mut b = pressure("fairchild_3_0", &["savant", "box_e", "k2cp_turbine"], 12);
        b.game.pool_version = pool;
        let p = b.game.rig[0].uid;
        play(&mut b.game, Action::Run("hq".into()));
        reach(&mut b.game, Window::EncounterIce);
        let a = manual(&b.game, p).unwrap();
        play(&mut b.game, a);
        play(&mut b.game, Encounter(Choice::Sub(1)));
        let mut back = b.reopen();
        let g = &mut back.game;
        assert!(!g.actions().contains(&Encounter(Choice::Done)));
        assert!(g.apply(Encounter(Choice::Done)).is_err());
        play(g, Encounter(Choice::Sub(2)));
        assert_eq!(
            g.run
                .as_ref()
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [false, true, true]
        );
        assert_eq!(g.runner.credits, 10);
    }
}

#[test]
fn surfer_carries_the_encounter_in_both_directions_and_adjusts_remaining_break_costs() {
    for outward in [false, true] {
        let mut b = fixture();
        let inner = live(&mut b, "ice_wall", "hq");
        let middle = live(&mut b, "ice_wall", "hq");
        let outer = live(&mut b, "ice_wall", "hq");
        let surfer = put(&mut b, "surfer");
        let breaker = put(&mut b, "corroder");
        let g = &mut b.game;
        let mut moved = false;
        run_to_end(g, "hq", |g| {
            if !moved
                && g.run.as_ref()?.ice == Some(middle)
                && let Some(a) = ability(g, surfer)
            {
                moved = true;
                return Some(a);
            }
            target(g, if outward { outer } else { inner }).or_else(|| full(g, breaker))
        });
        assert!(moved);
        assert_eq!(
            g.server("hq").unwrap().ice[if outward { 2 } else { 0 }].uid,
            middle
        );
        assert_eq!(g.this_turn.successful.len(), 1);
        assert_eq!(g.runner.credits, if outward { 24 } else { 26 });
    }
}

#[test]
fn a_paperclip_purchase_keeps_its_strength_even_when_short_of_the_barrier() {
    for x in [1, 2] {
        let mut b = fixture();
        live(&mut b, "wall_of_static", "hq");
        let p = put(&mut b, "paperclip");
        let g = &mut b.game;
        play(g, Action::Run("hq".into()));
        reach(g, Window::EncounterIce);
        play(
            g,
            Encounter(Choice::Pump {
                uid: p,
                cost: 0,
                amount: 0,
            }),
        );
        play(g, Action::Runner(runner::Choice::Amount(x)));
        reach(g, Window::EncounterIce);
        assert_eq!(strength(g, p), 1 + x);
        assert_eq!(g.runner.credits, 30 - x);
        assert_eq!(g.run.as_ref().unwrap().subs[0].broken, x == 2);
    }
}

#[test]
fn pawn_can_promote_a_distinct_chess_piece_from_either_hidden_or_public_zones() {
    for from_grip in [true, false] {
        let mut b = fixture();
        let ice = install(&mut b, "ice_wall", "rd");
        let pawn = put(&mut b, "pawn");
        use_program(&mut b.game, pawn);
        drain(&mut b.game, |_| None);
        assert_eq!(piece(&b, pawn).host, Some(ice));
        let grip = hand(&mut b, "knight");
        let heap = discard(&mut b, "rook");
        run_to_end(&mut b.game, "hq", |g| {
            target(g, if from_grip { grip } else { heap }).or_else(|| take_yes(g))
        });
        assert!(has(&b.game.runner.discard, pawn));
        assert_eq!(installed(&b, grip), from_grip);
        assert_eq!(installed(&b, heap), !from_grip);
        assert_eq!(has(&b.game.runner.hand, grip), !from_grip);
        assert_eq!(has(&b.game.runner.discard, heap), from_grip);
        assert_eq!(b.game.runner.credits, 30);
    }
}

#[test]
fn endless_hunger_breaks_only_end_the_run_even_when_its_own_copy_pays_the_cost() {
    for trash_self in [false, true] {
        let mut b = fixture();
        live(&mut b, "enigma", "hq");
        let p = put(&mut b, "endless_hunger");
        let other = put(&mut b, "daily_casts");
        let g = &mut b.game;
        play(g, Action::Run("hq".into()));
        reach(g, Window::EncounterIce);
        let a = manual(g, p).or_else(|| ability(g, p)).unwrap();
        play(g, a);
        let a = target(g, if trash_self { p } else { other }).unwrap();
        play(g, a);
        let rows = &g.run.as_ref().unwrap().subs;
        assert_eq!(
            rows.iter().map(|s| s.broken).collect::<Vec<_>>(),
            [false, true]
        );
        assert_eq!(rows[1].by, Some(p));
        assert_eq!(has(&g.runner.discard, p), trash_self);
        assert_eq!(has(&g.runner.discard, other), !trash_self);
        assert_eq!(installed(&b, p), !trash_self);
        assert_eq!(installed(&b, other), trash_self);
    }
}

#[test]
fn each_virus_spend_selects_the_physical_source_for_both_pumping_and_breaking() {
    for own in [true, false] {
        for (print, ice) in [("musaazi", "rototurret"), ("yusuf", "ice_wall")] {
            let mut b = fixture();
            live(&mut b, ice, "hq");
            let p = put(&mut b, print);
            let cache = put(&mut b, "cache");
            edit(&mut b, p).virus = 3;
            let g = &mut b.game;
            let before = strength(g, p);
            play(g, Action::Run("hq".into()));
            reach(g, Window::EncounterIce);
            for breaking in [false, true] {
                let a = if breaking {
                    manual(g, p)
                } else {
                    pump_offer(g, p)
                }
                .unwrap();
                play(g, a);
                play(g, pick(if own { p } else { cache }));
                reach(g, Window::EncounterIce);
                let left = if breaking { 1 } else { 2 };
                assert_eq!(g.piece(p).unwrap().virus, if own { left } else { 3 });
                assert_eq!(g.piece(cache).unwrap().virus, if own { 3 } else { left });
                assert_eq!(strength(g, p), before + 1);
                assert_eq!(g.run.as_ref().unwrap().subs[0].broken, breaking);
            }
        }
    }
}

#[test]
fn two_facedown_targets_return_only_the_exposed_matching_copy() {
    for hit in [false, true] {
        let mut b = fixture();
        let wall = install(&mut b, "ice_wall", "rd");
        let decoy = install(&mut b, "quandary", "rd");
        let p = put(&mut b, "wari");
        let g = &mut b.game;
        play(g, Action::Run("hq".into()));
        let a = until(g, take_yes);
        play(g, a);
        play(g, runner::subtype_choice("barrier"));
        play(g, Action::Select(if hit { wall } else { decoy }));
        drain(g, |_| None);
        assert_eq!(has(&g.corp.hand, wall), hit);
        assert!(has(&g.runner.discard, p));
        assert_eq!(installed(&b, wall), !hit);
        assert!(installed(&b, decoy));
        assert_eq!(piece(&b, decoy).runner_seen, !hit);
    }
}
