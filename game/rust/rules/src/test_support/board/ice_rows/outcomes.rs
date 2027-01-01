//! Full runs from tests/engine/outcomesIceRuns.test.ts. Start by effect so
//! click checks measure only the loss dealt by ice.
use super::values::count;
use super::windows::{boosted, in_pile, offered};
use super::*;
use crate::run::Choice;
use Action::Encounter;

fn through(g: &mut Game, server: &str, select: impl FnMut(&Game, &[Action]) -> Option<Action>) {
    approach(g, server);
    drive(g, |g| g.run.is_none(), select);
}

fn run_hq(g: &mut Game) {
    through(g, "hq", |_, _| None);
}

#[test]
fn paywall_charges_on_encounter_before_collecting_the_toll() {
    for pool in [1, 2] {
        let mut g = table();
        rez(&mut g, "paywall", "hq");
        g.runner.credits = pool;
        run_hq(&mut g);
        assert_eq!(g.runner.credits, 0);
        assert_eq!(g.this_turn.successful.len(), usize::from(pool == 2));
    }
}

#[test]
fn vertigo_locks_both_stealing_and_trashing_only_for_the_last_click_run() {
    let mut g = table();
    rez(&mut g, "vertigo", "hq");
    let agenda = add(&mut g, "offworld_office");
    let upgrade = put(&mut g, "manegarm_skunkworks", "hq");
    g.runner.clicks = 1;
    let trash = |_: &Game, menu: &[Action]| {
        menu.iter()
            .find(|a| matches!(a, Encounter(Choice::Trash(_) | Choice::Steal)))
            .cloned()
    };
    through(&mut g, "hq", trash);
    assert_eq!(g.runner.clicks, 0);
    assert!(in_pile(&g.corp.hand, agenda));
    assert!(in_pile(&g.server("hq").unwrap().root, upgrade));
    g.runner.clicks = 2;
    through(&mut g, "hq", trash);
    assert!(in_pile(&g.runner.scored, agenda));
    assert!(in_pile(&g.corp.discard, upgrade));
}

#[test]
fn congratulations_pays_for_firing_and_separately_for_passing() {
    let mut g = table();
    rez(&mut g, "congratulations", "hq");
    run_hq(&mut g);
    assert_eq!(g.corp.credits, 33);
    assert_eq!(g.runner.credits, 31);
    let event = add(&mut g, "s_dobrado");
    drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
    let card = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play { uid, .. } if *uid == event))
        .unwrap();
    g.apply(card).unwrap();
    drive(
        &mut g,
        |g| g.run.is_none() && g.phase == Phase::Response,
        |_, menu| {
            let hq = Action::Runner(crate::runner::Choice::Run("hq".into()));
            menu.contains(&hq).then_some(hq)
        },
    );
    assert_eq!(g.corp.credits, 34);
}

#[test]
fn phoneutria_checks_the_grip_after_both_hits() {
    for size in [5, 6] {
        let mut g = table();
        rez(&mut g, "phoneutria", "hq");
        for _ in 0..size {
            add(&mut g, "sure_gamble");
        }
        run_hq(&mut g);
        assert_eq!(g.runner.hand.len(), size - 2);
        assert_eq!(g.runner.tags, u16::from(size == 6));
    }
}

#[test]
fn sandstone_weakens_on_each_encounter_until_a_purge() {
    let mut g = table();
    let ice = rez(&mut g, "sandstone", "hq");
    let before = run::strength(&g, ice).unwrap();
    for i in 1..=2 {
        run_hq(&mut g);
        assert_eq!(piece(&g, ice).virus, i);
        assert_eq!(run::strength(&g, ice), Some(before - i));
    }
    g.purge().unwrap();
    play(&mut g, |_, _| None);
    assert_eq!(run::strength(&g, ice), Some(before));
}

#[test]
fn attini_closes_all_three_payment_options_at_threat_three() {
    for points in [2, 3] {
        let mut g = table();
        g.runner.points = points;
        rez(&mut g, "attini", "hq");
        for _ in 0..3 {
            add(&mut g, "sure_gamble");
        }
        run_hq(&mut g);
        assert_eq!(g.runner.hand.len(), if points == 3 { 0 } else { 3 });
        assert_eq!(g.runner.credits, if points == 3 { 30 } else { 24 });
    }
}

#[test]
fn pulse_and_echo_count_rezzed_harmonics_before_the_inner_stop() {
    let mut g = table();
    let echo = rez(&mut g, "echo", "hq");
    let pulse = put(&mut g, "pulse", "hq");
    put(&mut g, "echo", "rd");
    let mut encounters = 0;
    through(&mut g, "hq", |g, menu| {
        encounters = encounters.max(g.run.as_ref().unwrap().run_effects().encounters);
        menu.iter()
            .find(|a| matches!(a, Action::Rez { uid, .. } if *uid == pulse))
            .cloned()
    });
    assert!(piece(&g, pulse).rezzed);
    assert_eq!(piece(&g, echo).power, 2);
    assert_eq!(count(&g, echo), 2);
    assert_eq!(g.runner.credits, 28);
    assert_eq!(g.runner.clicks, 2);
    assert_eq!(encounters, 2);
    assert!(g.this_turn.successful.is_empty());
}

#[test]
fn mic_takes_the_last_two_clicks_before_ending_the_run() {
    let mut g = table();
    rez(&mut g, "m_i_c", "hq");
    g.runner.clicks = 2;
    run_hq(&mut g);
    assert_eq!(g.runner.clicks, 0);
    assert!(g.this_turn.successful.is_empty());
}

#[test]
fn grubber_only_gives_bad_publicity_on_a_central_and_both_tolls_can_be_paid() {
    let mut g = table();
    rez(&mut g, "grubber", "new");
    assert_eq!(g.bad_pub, 0);
    rez(&mut g, "grubber", "hq");
    assert_eq!(g.bad_pub, 1);
    g.runner.credits = 5;
    run_hq(&mut g);
    assert_eq!(g.this_turn.successful.len(), 1);
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn loot_box_neither_pays_out_nor_leaves_play_if_the_toll_is_refused() {
    let mut g = table();
    let ice = rez(&mut g, "loot_box", "hq");
    through(&mut g, "hq", |_, menu| {
        menu.iter()
            .find(|a| {
                matches!(
                    a,
                    Encounter(Choice::Resolve(trace7_cards::ice::Penalty::EndRun))
                )
            })
            .cloned()
    });
    assert!(g.this_turn.successful.is_empty());
    assert!(in_pile(&g.server("hq").unwrap().ice, ice));
    assert_eq!(g.corp.credits, 30);
    assert!(g.runner.hand.is_empty());
}

#[test]
fn jaguarundi_demands_a_click_at_threat_four_and_tags_before_core_damage() {
    for points in [3, 4] {
        let mut g = table();
        g.corp.points = points;
        rez(&mut g, "jaguarundi", "hq");
        add(&mut g, "sure_gamble");
        run_hq(&mut g);
        assert_eq!(g.runner.clicks, if points == 4 { 3 } else { 4 });
        assert_eq!(g.runner.tags, 1);
        assert_eq!(g.runner.core, 1);
        assert!(g.runner.hand.is_empty());
    }
}

#[test]
fn airbladex_only_interrupts_the_active_encounter_ability() {
    for ice in ["jaguarundi", "starlit_knight"] {
        for points in [3, 4] {
            let mut g = table();
            let shield = put(&mut g, "airbladex_jsrf_ed", "");
            g.corp.points = points;
            g.runner.tags = 1;
            rez(&mut g, ice, "hq");
            add(&mut g, "sure_gamble");
            run_hq(&mut g);
            assert_eq!(
                piece(&g, shield).power,
                if points == 4 { 2 } else { 3 },
                "{ice} threat {points}"
            );
            assert_eq!(g.runner.clicks, 4);
            assert_eq!(g.this_turn.successful.servers(), ["hq"]);
        }
    }
}

#[test]
fn lamplighter_ends_the_run_with_its_own_tag_then_leaves_only_the_scored_server() {
    let mut g = table();
    let agenda = put(&mut g, "offworld_office", "new");
    let remote = g
        .servers
        .iter()
        .find(|s| in_pile(&s.root, agenda))
        .unwrap()
        .id
        .clone();
    let ice = rez(&mut g, "lamplighter", &remote);
    let other = rez(&mut g, "lamplighter", "hq");
    g.runner.credits = 2;
    through(&mut g, &remote, |_, _| None);
    assert_eq!(g.runner.tags, 1);
    assert!(g.this_turn.successful.is_empty());
    g.active = Corp;
    g.piece_mut(agenda).unwrap().advancement = 4;
    g.after_action().unwrap();
    g.apply(Action::Score(agenda)).unwrap();
    play(&mut g, |_, _| None);
    assert!(in_pile(&g.corp.discard, ice));
    assert!(in_pile(&g.server("hq").unwrap().ice, other));
}

fn ability(g: &Game, card: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a, Action::Ability { uid, .. } if *uid == card))
}

#[test]
fn detente_steals_outside_a_run_and_trashes_the_ice_defending_hq() {
    let mut g = table();
    let ice = rez(&mut g, "lamplighter", "hq");
    let console = put(&mut g, "detente", "");
    for _ in 0..2 {
        let prize = add(&mut g, "offworld_office");
        g.host_corp(prize, console).unwrap();
    }
    drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
    let activate = ability(&g, console)
        .unwrap_or_else(|| panic!("expected HQ access on {console:?}, got {:?}", g.actions()));
    g.apply(activate).unwrap();
    drive(
        &mut g,
        |g| g.phase == Phase::Response && g.run.is_none(),
        |_, menu| {
            [Action::Answer(true), Encounter(Choice::Steal)]
                .into_iter()
                .find(|a| menu.contains(a))
        },
    );
    assert_eq!(g.runner.points, 2);
    assert!(in_pile(&g.corp.discard, ice));
}

#[test]
fn lethe_only_tags_when_the_second_single_break_completes_the_set() {
    let mut g = table();
    let ice = rez(&mut g, "lethe", "hq");
    let breaker = put(&mut g, "mayfly", "");
    encounter(&mut g, ice);
    boosted(&mut g, breaker);
    for i in 0..2 {
        let action = offered(&g, breaker).unwrap();
        g.apply(action).unwrap();
        if g.actions().contains(&Encounter(Choice::Sub(i))) {
            g.apply(Encounter(Choice::Sub(i))).unwrap();
        }
        play(&mut g, |_, _| None);
        assert_eq!(g.runner.tags, i as u16);
    }
}

#[test]
fn event_horizon_ends_a_run_only_on_its_own_server_even_after_both_tolls() {
    let mut g = table();
    let ice = rez(&mut g, "event_horizon", "hq");
    let program = put(&mut g, "cleaver", "");
    for server in ["rd", "hq"] {
        approach(&mut g, server);
        drive(
            &mut g,
            |g| at(g, Window::ApproachServer) && g.side == Corp,
            |_, _| None,
        );
        if server == "rd" {
            assert!(ability(&g, ice).is_none());
            drive(&mut g, |g| g.run.is_none(), |_, _| None);
            continue;
        }
        assert_eq!(g.runner.credits, 24);
        assert!(in_pile(&g.rig, program));
        assert!(!ended(&g));
        g.apply(ability(&g, ice).unwrap()).unwrap();
        drive(&mut g, ended, |_, _| None);
        assert!(ended(&g));
        assert!(in_pile(&g.corp.discard, ice));
    }
}

#[test]
fn lionsmane_charges_for_the_second_hit_and_allows_jacking_out_before_the_third() {
    let mut g = table();
    rez(&mut g, "lionsmane", "hq");
    for _ in 0..3 {
        add(&mut g, "sure_gamble");
    }
    through(&mut g, "hq", |g, _| {
        matches!(g.run.as_ref()?.phase, Window::JackOutOrDamage(_)).then_some(Action::Answer(true))
    });
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.runner.credits, 27);
    assert!(g.this_turn.successful.is_empty());
}

#[test]
fn envelopment_loses_a_stop_only_on_corp_turns_and_trashes_itself_when_empty() {
    let mut g = table();
    let ice = rez(&mut g, "envelopment", "hq");
    for (side, remaining) in [
        (Runner, 5),
        (Corp, 4),
        (Corp, 3),
        (Corp, 2),
        (Corp, 1),
        (Runner, 1),
    ] {
        g.begin_turn(side).unwrap();
        drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
        assert_eq!(count(&g, ice), remaining);
    }
    run_hq(&mut g);
    assert!(in_pile(&g.corp.discard, ice));
    assert_eq!(g.this_turn.successful.len(), 1);
}
