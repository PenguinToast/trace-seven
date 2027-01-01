//! tests/engine/outcomesRunnerPrograms.test.ts
use super::super::roots::{has, installed};
use super::*;
use crate::{Event, Occurrence, Side};
use trace7_cards::Subroutine;

fn encounter(g: &mut Game, site: &str) {
    play(g, Action::Run(site.into()));
    reach(g, Window::EncounterIce);
}

fn first_row(g: &mut Game, source: Uid) {
    let a = manual(g, source)
        .or_else(|| ability(g, source))
        .unwrap_or_else(|| panic!("no interface among {:?}", g.actions()));
    play(g, a);
    reach(g, Window::EncounterIce);
}

fn has_offer(g: &Game, source: Uid) -> bool {
    choose(g, |o| o["card"] == g.uid(source)).is_some()
}

fn turn_start(g: &mut Game, seat: Side) {
    g.serial += 1;
    g.active = seat;
    g.side = seat;
    if seat == Runner {
        runner::start(g).unwrap();
    } else {
        g.corp_start_triggers().unwrap();
        runner::notify(g, Event::OpponentTurnStarted).unwrap();
    }
    g.settle().unwrap();
    drain(g, |_| None);
}

#[test]
fn only_the_first_full_break_each_turn_filters_the_grip() {
    let mut b = fixture();
    live(&mut b, "whitespace", "hq");
    let old = hand(&mut b, "overclock");
    let p = put(&mut b, "abaasy");
    let g = &mut b.game;
    let top = g.runner.deck[0].uid;
    for _ in 0..2 {
        let mut broke = false;
        run_to_end(g, "hq", |g| {
            let a = full(g, p)?;
            broke = true;
            Some(a)
        });
        assert!(broke);
        assert!(has(&g.runner.discard, old));
        assert_eq!(
            g.runner.hand.iter().map(|c| c.uid).collect::<Vec<_>>(),
            [top]
        );
    }
}

#[test]
fn finite_pumps_do_not_fall_back_to_pool_credits() {
    for (print, ice) in [
        ("afterimage", "karuna"),
        ("hantu", "karuna"),
        ("propeller", "palisade"),
    ] {
        let mut b = fixture();
        let p = put(&mut b, print);
        live(&mut b, ice, "hq");
        let bank = if print == "afterimage" {
            put(&mut b, "mantle")
        } else {
            p
        };
        let counters = |g: &Game| {
            let piece = g.piece(bank).unwrap();
            match print {
                "afterimage" => piece.credits,
                "hantu" => piece.virus,
                _ => piece.power,
            }
        };
        let g = &mut b.game;
        encounter(g, "hq");
        let count = counters(g);
        let before = strength(g, p);
        assert!(count > 0, "{print}");
        for i in 1..=count {
            let a = pump_offer(g, p).unwrap_or_else(|| panic!("{print}: {:?}", g.actions()));
            play(g, a);
            reach(g, Window::EncounterIce);
            assert_eq!(counters(g), count - i);
            assert_eq!(strength(g, p), before + 2 * i);
            assert_eq!(g.runner.credits, 30);
        }
        // The audited ability is the finite pump. Reaching the ice's
        // strength can make a separate paid break newly legal.
        assert!(pump_offer(g, p).is_none(), "{print}: {:?}", g.actions());
    }
}

#[test]
fn stealth_pays_the_rez_price_and_only_an_access_trash_charges_the_observer() {
    let mut b = fixture();
    let lamp = put(&mut b, "lampades");
    let audrey = put(&mut b, "audrey_v2");
    let toolkit = put(&mut b, "penumbral_toolkit");
    let asset = hand(&mut b, "regolith_mining_license");
    run_to_end(&mut b.game, "hq", |g| {
        choose(g, |o| o["accessSource"] == "lampades")
    });
    assert!(has(&b.game.corp.discard, asset));
    assert_eq!(piece(&b, toolkit).credits, 2);
    assert_eq!(b.game.runner.credits, 30);
    assert_eq!(piece(&b, lamp).power, 2);
    assert_eq!(piece(&b, audrey).virus, 1);
    let other = hand(&mut b, "regolith_mining_license");
    let g = &mut b.game;
    g.trash_by(Runner, other).unwrap();
    g.settle().unwrap();
    drain(g, |_| None);
    assert!(has(&g.corp.discard, other));
    assert_eq!(piece(&b, audrey).virus, 1);
}

#[test]
fn one_virus_breaks_one_host_row_without_a_strength_test() {
    let mut b = fixture();
    let host = live(&mut b, "envelopment", "hq");
    let p = put(&mut b, "botulus");
    assert_eq!(piece(&b, p).host, Some(host));
    live(&mut b, "tithe", "rd");
    let mut other = b.reopen();
    encounter(&mut other.game, "rd");
    assert!(!has_offer(&other.game, p));
    let g = &mut b.game;
    encounter(g, "hq");
    first_row(g, p);
    let rows = &g.run.as_ref().unwrap().subs;
    assert!(rows.len() > 1);
    assert_eq!(rows.iter().filter(|s| s.by == Some(p)).count(), 1);
    assert_eq!(g.piece(p).unwrap().virus, 0);
    assert!(!has_offer(g, p));
}

#[test]
fn install_turn_break_prices_and_interfaces_expire_together() {
    for (print, target, cost) in [("euler", "whitespace", 0), ("penrose", "palisade", 1)] {
        let mut b = fixture();
        let p = put(&mut b, print);
        live(&mut b, target, "hq");
        let mut later = b.reopen();
        let g = &mut b.game;
        encounter(g, "hq");
        first_row(g, p);
        assert_eq!(g.run.as_ref().unwrap().subs[0].by, Some(p));
        assert_eq!(g.runner.credits, 30 - cost);
        later.game.serial += 1;
        encounter(&mut later.game, "hq");
        let g = &mut later.game;
        let stale = Encounter(Choice::Alternate { uid: p, cost });
        assert!(!g.actions().contains(&stale), "{print}");
        assert!(g.apply(stale).is_err());
        assert_eq!(g.runner.credits, 30);
        if print == "euler" {
            // Its ordinary two-credit interface remains on a code gate.
            assert!(g.actions().contains(&Encounter(Choice::Break {
                uid: p,
                cost: 2,
                count: trace7_cards::ice::BreakLimit::Fixed(2)
            })));
        } else {
            assert!(!has_offer(g, p));
        }
    }
}

#[test]
fn an_income_source_and_a_virus_grow_only_on_runner_turns() {
    let mut b = fixture();
    let p = put(&mut b, "fermenter");
    put(&mut b, "rezeki");
    let g = &mut b.game;
    turn_start(g, Corp);
    assert_eq!(g.runner.credits, 30);
    assert_eq!(g.piece(p).unwrap().virus, 1);
    turn_start(g, Runner);
    assert_eq!(g.runner.credits, 31);
    assert_eq!(g.piece(p).unwrap().virus, 2);
    use_program(g, p);
    drain(g, |_| None);
    assert!(has(&g.runner.discard, p));
    assert_eq!(g.runner.credits, 35);
}

#[test]
fn moving_suppression_restores_only_the_original_hosts_gained_rows() {
    let mut b = fixture();
    let first = live(&mut b, "echo", "hq");
    let p = put(&mut b, "hush");
    let second = live(&mut b, "envelopment", "rd");
    let g = &mut b.game;
    assert_eq!(run::live_subroutines(g, g.piece(first).unwrap()).count(), 0);
    use_program(g, p);
    drain(g, |_| None);
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(g.piece(p).unwrap().host, Some(second));
    assert_eq!(run::live_subroutines(g, g.piece(first).unwrap()).count(), 1);
    let mut rows = run::live_subroutines(g, g.piece(second).unwrap());
    assert!(matches!(
        rows.next().unwrap().instruction,
        Subroutine::Resolve([trace7_cards::Effect::TrashSelf])
    ));
    assert!(rows.next().is_none());
}

#[test]
fn a_self_trash_bypass_preserves_the_entire_grip_and_the_run() {
    let mut b = fixture();
    let p = put(&mut b, "laser_pointer");
    for _ in 0..4 {
        hand(&mut b, "sure_gamble");
    }
    live(&mut b, "karuna", "hq");
    let g = &mut b.game;
    run_to_end(g, "hq", |g| ability(g, p));
    assert_eq!(g.runner.hand.len(), 4);
    assert!(has(&g.runner.discard, p));
    assert_eq!(g.this_turn.successful.servers(), ["hq"]);
}

#[test]
fn a_spent_hosted_copy_refreshes_only_on_the_next_runner_turn() {
    let mut b = fixture();
    let p = put(&mut b, "matryoshka");
    let copy = hand(&mut b, "matryoshka");
    use_program(&mut b.game, p);
    drain(&mut b.game, |_| None);
    live(&mut b, "palisade", "hq");
    let g = &mut b.game;
    let ready = |g: &Game| {
        g.hosted
            .iter()
            .find(|c| c.uid == copy && c.host == Some(p))
            .unwrap()
            .faceup
    };
    assert!(ready(g));
    encounter(g, "hq");
    first_row(g, p);
    assert_eq!(g.run.as_ref().unwrap().subs[0].by, Some(p));
    assert!(!ready(g));
    drain(g, |_| None);
    turn_start(g, Corp);
    assert!(!ready(g));
    turn_start(g, Runner);
    assert!(ready(g));
}

#[test]
fn both_score_and_steal_remove_the_same_program_and_release_its_memory() {
    for side in [Corp, Runner] {
        let mut b = fixture();
        let p = put(&mut b, "nanuq");
        assert!(runner::memory(&b.game) > 0);
        if side == Runner {
            hand(&mut b, "offworld_office");
            run_to_end(&mut b.game, "hq", |_| None);
        } else {
            let uid = install(&mut b, "offworld_office", "new");
            edit(&mut b, uid).advancement = 4;
            let g = &mut b.game;
            g.active = Corp;
            g.side = Corp;
            g.after_action().unwrap();
            play(g, Action::Score(uid));
            drain(g, |_| None);
        }
        assert_eq!(b.game.player(side).points, 2);
        assert!(has(&b.game.runner.removed, p));
        assert_eq!(runner::memory(&b.game), 0);
    }
}

#[test]
fn one_sabotage_each_turn_even_when_the_final_counter_empties_the_program() {
    let mut b = fixture();
    let p = put(&mut b, "nga");
    let g = &mut b.game;
    for turn in 1..=3 {
        g.serial += 1;
        g.runner.clicks = 4;
        g.this_turn.successful = Default::default();
        for _ in 0..2 {
            run_to_end(g, "hq", |_| None);
            assert_eq!(g.corp.discard.len(), turn);
        }
    }
    assert!(has(&g.runner.discard, p));
}

#[test]
fn purging_the_entangler_leaves_its_host_rezzed_and_installed() {
    let mut b = fixture();
    let host = live(&mut b, "karuna", "hq");
    let p = put(&mut b, "physarum_entangler");
    assert_eq!(piece(&b, p).host, Some(host));
    b.game.purge().unwrap();
    b.game.settle().unwrap();
    drain(&mut b.game, |_| None);
    assert!(has(&b.game.runner.discard, p));
    assert!(installed(&b, host));
    assert!(piece(&b, host).rezzed);
}

#[test]
fn removing_a_broken_row_does_not_reset_the_encounter_limit() {
    let mut b = fixture();
    let ice = live(&mut b, "envelopment", "hq");
    let vandal = put(&mut b, "slap_vandal");
    let smc = put(&mut b, "self_modifying_code");
    let hush = top(&mut b, "hush");
    let g = &mut b.game;
    g.begin_recording();
    encounter(g, "hq");
    first_row(g, vandal);
    assert_eq!(g.run.as_ref().unwrap().subs[0].by, Some(vandal));
    use_program(g, smc);
    reach(g, Window::EncounterIce);
    assert_eq!(g.piece(hush).unwrap().host, Some(ice));
    assert_eq!(g.run.as_ref().unwrap().subs.len(), 1);
    assert!(!has_offer(g, vandal));
    drain(g, |_| None);
    assert_eq!(
        g.activity()
            .events
            .iter()
            .filter_map(|e| match &e.fact {
                Occurrence::Broken {
                    source, indices, ..
                } if source.uid == vandal => Some(indices.len()),
                _ => None,
            })
            .sum::<usize>(),
        1
    );
    assert!(has(&g.corp.discard, ice));
}

#[test]
fn a_two_row_activation_cannot_be_repeated_on_the_next_ice() {
    let mut b = fixture();
    let p = put(&mut b, "utae");
    let inner = live(&mut b, "whitespace", "hq");
    let outer = live(&mut b, "whitespace", "hq");
    let g = &mut b.game;
    let mut uses = 0;
    let mut checked_inner = false;
    run_to_end(g, "hq", |g| {
        if g.side == Runner
            && g.phase == Phase::Run
            && g.run
                .as_ref()
                .is_some_and(|r| r.phase == Window::EncounterIce && r.ice == Some(inner))
        {
            checked_inner = true;
        }
        let a = choose(g, |o| o["breakCount"] == 2)?;
        assert_eq!(view::action(g, &a)["card"], g.uid(p));
        assert_eq!(g.run.as_ref()?.ice, Some(outer));
        uses += 1;
        Some(a)
    });
    assert!(checked_inner);
    assert_eq!(uses, 1);
    assert_eq!(g.runner.credits, 25);
    assert_eq!(g.this_turn.successful.servers(), ["hq"]);
}
