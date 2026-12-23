use super::*;
use crate::features::{Context, Encoded, encode};
use Variant::{Committed, Grip, Installed, Open};

fn encoded(g: &Game, ctx: &Context) -> Encoded {
    let v = g.observe(g.side, &g.legal_actions()).unwrap();
    encode(&v, ctx).unwrap()
}

#[test]
fn private_order_and_opponent_cards_do_not_reach_the_policy() {
    for stage in [Defend, Install] {
        let sample = pilot(stage);
        let mut g = sample.game;
        let side = g.side;
        let rival = side.other();
        let v = project(&g, side);
        let hidden = v[rival.name()]["hand"].as_array().unwrap();
        assert!(!hidden.is_empty() && hidden.iter().all(|p| p["id"].is_null()));
        assert!(v["corp"]["deckOrder"].is_null() && v["runner"]["deckOrder"].is_null());
        if stage == Defend {
            let remote = v["servers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == "remote1")
                .unwrap();
            assert!(remote["root"][0]["id"].is_null());
            assert!(remote["ice"][0]["id"].is_null());
        }
        let lists = sample.pair.map(|d| quantities(d.deck().copies));
        let before = encoded(
            &g,
            &Context {
                lists,
                ..Default::default()
            },
        );
        let opponent = g.player_mut(rival);
        let i = opponent
            .deck
            .iter()
            .position(|p| p.id != opponent.hand[0].id)
            .unwrap();
        std::mem::swap(&mut opponent.deck[i], &mut opponent.hand[0]);
        g.corp.deck.reverse();
        g.runner.deck.reverse();
        let lists = sample
            .pair
            .map(|d| quantities(d.deck().copies.into_iter().rev()));
        let after = encoded(
            &g,
            &Context {
                lists,
                ..Default::default()
            },
        );
        assert_eq!(after, before);
    }
}

#[test]
fn matched_interventions_keep_hidden_orders_turns_and_registrations() {
    assert!(matches!(
        breaker_lesson("invalid", 0, Pool::Dev, Grip, Smart, false, None),
        Err("Expected a training pool")
    ));
    for pool in [Standard, Varied] {
        for i in 0..16 {
            let seed = format!("lesson/{i}");
            let make = |arm| breaker_lesson(&seed, i, pool, arm, Smart, false, None).unwrap();
            let base = make(Grip);
            let Gear { guard, breaker } = base.gear;
            let reference = &base.start.game;
            for variant in [Grip, Installed, Open] {
                let lesson = make(variant);
                assert_eq!(lesson.gear, base.gear);
                assert_eq!(lesson.start.pair, base.start.pair);
                inventory(&lesson.start);
                let g = &lesson.start.game;
                assert_eq!(g.turn, reference.turn);
                assert_eq!(g.random_index, reference.random_index);
                for side in [Corp, Runner] {
                    let (a, b) = (g.player(side), reference.player(side));
                    for (x, y) in [
                        (&a.deck, &b.deck),
                        (&a.scored, &b.scored),
                        (&a.discard, &b.discard),
                    ] {
                        assert_eq!(ids(x), ids(y));
                    }
                    let v = project(g, side);
                    assert!(
                        v[side.other().name()]["hand"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .all(|p| p["id"].is_null())
                    );
                }
                let mut grip = ids(&reference.runner.hand);
                let slot = grip.iter().position(|&p| p == breaker).unwrap();
                let mut hq = ids(&reference.corp.hand);
                if variant == Installed {
                    grip.remove(slot);
                }
                if variant == Open {
                    hq.push(guard);
                }
                assert_eq!(ids(&g.runner.hand), grip);
                assert_eq!(ids(&g.corp.hand), hq);
                assert_eq!(
                    ids(&g.rig),
                    if variant == Installed {
                        vec![breaker]
                    } else {
                        vec![]
                    }
                );
                assert_eq!(
                    g.runner.credits,
                    reference.runner.credits
                        - if variant == Installed {
                            breaker.card().cost.unwrap()
                        } else {
                            0
                        }
                );
                assert_eq!(g.runner.clicks, if variant == Installed { 2 } else { 3 });
                let v = project(g, Runner);
                let remote = v["servers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|s| s["id"] == "remote1")
                    .unwrap();
                assert!(v["actions"].as_array().unwrap().len() > 1);
                assert!(
                    remote["root"][0]["counters"]["advancement"]
                        .as_i64()
                        .unwrap()
                        > 0
                );
                assert!(remote["root"][0]["id"].is_null());
                let ice: Vec<_> = remote["ice"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| p["id"].as_str().unwrap())
                    .collect();
                assert_eq!(
                    ice,
                    if variant == Open {
                        vec![]
                    } else {
                        vec![guard.name()]
                    }
                );
            }
        }
    }
}

#[test]
fn dry_openings_keep_spare_agendas_in_play_below_five_rd_accesses() {
    for i in 0..32 {
        let make =
            |arm| breaker_lesson(&format!("dry/{i}"), i, Varied, arm, Smart, true, None).unwrap();
        let a = make(Grip);
        let b = make(Installed);
        for lesson in [&a, &b] {
            inventory(&lesson.start);
            let g = &lesson.start.game;
            assert!(g.corp.deck.len() >= 5);
            assert!(
                g.corp
                    .hand
                    .iter()
                    .chain(&g.corp.deck[..5])
                    .all(|p| p.id.card().kind != Kind::Agenda)
            );
            assert_eq!(
                g.server("remote1").unwrap().root[0].id.card().kind,
                Kind::Agenda
            );
        }
        assert_eq!(ids(&a.start.game.corp.deck), ids(&b.start.game.corp.deck));
        assert_eq!(a.gear, b.gear);
        assert_eq!(a.start.pair, b.start.pair);
    }
}

#[test]
fn committed_start_matches_playing_a_basic_run_in_either_timing_mode() {
    for mode in [Smart, Mode::Always] {
        let make = |arm| {
            breaker_lesson("breaker-probe-a/88", 88, Varied, arm, mode, false, None)
                .unwrap()
                .start
                .game
        };
        let mut direct = make(Installed);
        let continued = make(Committed);
        for _ in 0..6 {
            if direct.phase == Phase::Action {
                break;
            }
            play(&mut direct, Action::Continue, mode);
        }
        play(&mut direct, Action::Run("remote1".into()), mode);
        assert_eq!(continued.runner.clicks, direct.runner.clicks);
        assert_eq!(continued.run.as_ref().unwrap().server, "remote1");
        assert_eq!(continued.side, direct.side);
        let ctx = Context::default();
        assert_eq!(encoded(&continued, &ctx), encoded(&direct, &ctx));
    }
}

fn full_break(g: &Game, a: &Action, breaker: PrintId) -> bool {
    matches!(a,Action::Encounter(Choice::FullBreak{uid,..}) if g.piece(*uid).is_some_and(|p|p.id==breaker))
}

fn solve(lesson: Lesson, mode: Mode, mut install: bool) -> (Game, bool) {
    let mut g = lesson.start.game;
    let breaker = lesson.gear.breaker;
    let mut broke = false;
    let mut launched = g.run.is_some();
    for _ in 0..35 {
        if g.is_finished() || g.active != Runner || g.phase == Phase::Action && launched {
            break;
        }
        let menu = g.legal_actions();
        let chosen = if g.phase == Phase::Action {
            if install {
                install = false;
                menu.iter().find(|a|matches!(a,Action::Install{uid,..} if g.piece(*uid).is_some_and(|p|p.id==breaker)))
            } else {
                launched = true;
                menu.iter().find(|a| remote(a))
            }
        } else if let Some(a) = menu.iter().find(|a| full_break(&g, a, breaker)) {
            broke = true;
            if let Some(amount) = lesson.required {
                assert_eq!(g.action_terms(a).full_break.unwrap().cost.credits, amount);
            }
            Some(a)
        } else {
            menu.iter()
                .find(|a| matches!(a, Action::Continue | Action::Encounter(Choice::Steal)))
                .or_else(|| menu.iter().find(|a| matches!(a, Action::Answer(false))))
        };
        let action = chosen
            .unwrap_or_else(|| panic!("{} {:?} {breaker:?} {menu:?}", g.phase_name(), g.side))
            .clone();
        play(&mut g, action, mode);
    }
    assert!(launched);
    (g, broke)
}

#[test]
fn each_real_breaker_pays_to_install_pump_and_break_before_a_winning_steal() {
    for pool in [Standard, Varied] {
        for i in 0..16 {
            for variant in [Grip, Installed, Open, Committed] {
                let mode = if i % 6 == 0 { Mode::Always } else { Smart };
                let lesson =
                    breaker_lesson(&format!("lesson/{i}"), i, pool, variant, mode, false, None)
                        .unwrap();
                let (g, broke) = solve(lesson, mode, variant == Grip);
                assert_eq!(broke, variant != Open, "{pool:?} {i} {variant:?}");
                winner(&g, Runner);
            }
        }
    }
}

#[test]
fn one_credit_bridges_the_actual_break_price_without_changing_the_deal() {
    for (arm, dry, offset) in [
        (Grip, false, -1),
        (Installed, true, 0),
        (Installed, false, 2),
    ] {
        assert!(matches!(
            breaker_lesson("price", 0, Varied, arm, Smart, dry, Some(offset)),
            Err("Expected an installed breaker diagnostic with at most one credit of offset")
        ));
    }
    for i in [0, 2, 5, 12, 13, 29, 35, 41, 58] {
        let make = |n| {
            breaker_lesson(
                &format!("price-a/{i}"),
                i,
                Varied,
                Installed,
                Smart,
                false,
                Some(n),
            )
            .unwrap()
        };
        let reference = make(0);
        for (offset, credit) in [(-1, false), (-1, true), (0, false), (1, false)] {
            let mut lesson = make(offset);
            let required = lesson.required.unwrap();
            assert!(required > 0);
            assert_eq!(lesson.required, reference.required);
            let g = &mut lesson.start.game;
            assert_eq!(g.side, Runner);
            assert_eq!(g.runner.credits, required + offset);
            assert_eq!(g.runner.clicks, 2);
            for side in [Runner, Corp] {
                let a = project(g, side);
                let b = project(&reference.start.game, side);
                assert_eq!(a["servers"], b["servers"]);
                assert_eq!(a["rig"], b["rig"]);
                assert_eq!(a[side.name()]["hand"], b[side.name()]["hand"]);
            }
            if credit {
                play(g, Action::Credit, Smart);
            }
            let affordable = credit || offset >= 0;
            let (g, broke) = solve(lesson, Smart, false);
            assert_eq!(broke, affordable, "{i} {offset} {credit}");
            assert_eq!(g.winner == Some(Runner), affordable);
        }
    }
}
