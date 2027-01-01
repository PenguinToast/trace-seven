//! tests/engine/runnerCardOutcomes.test.ts. Keep the two starter decks
//! predictable while still taking each decision through the restore driver.
use super::*;
use crate::test_support::rig::runner_table::Pick::*;

fn position() -> Board {
    let mut b = board();
    set_identity(&mut b, "the_catalyst_convention_breaker");
    b.game.runner.deck.clear();
    b.game.corp.deck.clear();
    for _ in 0..8 {
        top(&mut b, "hedge_fund");
        top(&mut b, "sure_gamble");
    }
    b
}

fn play(b: &mut Board, print: &str) -> Uid {
    let source = hand(b, print);
    choose(b, source);
    source
}

fn begin_turn(b: &mut Board, side: Side) {
    b.game.begin_turn(side).unwrap();
    settle(b);
}

// runnerCardOutcomes:6
#[test]
fn credit_and_draw_events_only_take_available_extra_clicks() {
    for (print, credit, cards, penalty) in [
        ("sure_gamble", 34, 0, 0),
        ("creative_commission", 34, 0, 1),
        ("vrcation", 29, 4, 1),
    ] {
        for remaining in [0u8, 2] {
            let mut b = position();
            b.game.runner.clicks = remaining + 1;
            play(&mut b, print);
            let runner = &b.game.runner;
            assert_eq!(runner.credits, credit, "{print}");
            assert_eq!(runner.hand.len(), cards, "{print}");
            assert_eq!(runner.clicks, remaining.saturating_sub(penalty), "{print}");
        }
    }
}

// runnerCardOutcomes:21
#[test]
fn running_hot_survives_the_final_grip_card_and_leaves_three_clicks() {
    let mut b = position();
    hand(&mut b, "sure_gamble");
    b.game.runner.clicks = 1;
    play(&mut b, "running_hot");
    assert_eq!(b.game.runner.core, 1);
    assert_eq!(b.game.runner.clicks, 3);
    assert!(b.game.runner.hand.is_empty());
    assert!(b.game.winner.is_none());
}

// runnerCardOutcomes:32
#[test]
fn implants_and_marrow_distinguish_meat_damage_from_core_loss_on_install() {
    for (print, core) in [
        ("wake_implant_v2a_jrj", 0),
        ("pan_weave", 0),
        ("hippocampic_mechanocytes", 0),
        ("marrow", 1),
        ("basilar_synthgland_2kvj", 2),
    ] {
        let mut b = position();
        hand(&mut b, "sure_gamble");
        hand(&mut b, "cleaver");
        let source = rig(&mut b, print);
        assert_eq!(
            b.game.runner.hand.len(),
            2 - (core as usize).max(1),
            "{print}"
        );
        assert_eq!(b.game.runner.core, core, "{print}");
        if print == "hippocampic_mechanocytes" {
            assert_eq!(piece(&b, source).power, 2);
        }
    }
}

// runnerCardOutcomes:47
#[test]
fn az_and_masterwork_reward_only_the_first_hardware_install() {
    let mut opening = position();
    let az = set_identity(&mut opening, "az_mccaffrey_mechanical_prodigy");
    let console = hand(&mut opening, "masterwork_v37");
    for first in [None, Some(az), Some(console)] {
        let mut b = opening.reopen();
        b.game.manual_windows[Runner as usize] = first.is_some();
        let before = b.game.runner.credits;
        choose(&mut b, console);
        // Smart can settle the fixed stamp and the unobserved draw together.
        // Manual leaves both orders available, including after restoring.
        if let Some(source) = first {
            choose_action(&mut b, Action::Runner(runner::Choice::Order(source)));
        }
        assert_eq!(b.game.phase, Phase::Action);
        assert!(installed(&b, console));
        assert_eq!(b.game.runner.identity.used, Some(b.game.serial));
        assert_eq!(
            b.game.runner.credits,
            before - piece(&b, console).id.card().cost.unwrap() + 1
        );
        let draw = b
            .game
            .activity()
            .events
            .iter()
            .find(|e| matches!(e.fact, crate::Occurrence::Draw { side: Runner, .. }))
            .unwrap();
        assert_eq!(draw.origin.cause.source().unwrap().uid, console);
        assert_eq!(b.game.runner.hand.len(), 1);

        let before = b.game.runner.credits;
        let pass = play(&mut b, "docklands_pass");
        assert_eq!(b.game.phase, Phase::Action);
        assert!(installed(&b, pass));
        assert_eq!(
            b.game.runner.credits,
            before - piece(&b, pass).id.card().cost.unwrap()
        );
        assert_eq!(b.game.runner.hand.len(), 1);
    }
}

// runnerCardOutcomes:57
#[test]
fn gamedragon_transfers_between_breakers_at_the_next_turn_start() {
    let mut b = position();
    let a = rig(&mut b, "cleaver");
    let c = rig(&mut b, "carmen");
    let hardware = play(&mut b, "gamedragon_pro");
    b.finish_script("gamedragon_pro", &[Card(a)], &[]);
    assert_eq!(piece(&b, hardware).host, Some(a));
    begin_turn(&mut b, Runner);
    b.finish_script("transfer", &[Card(c)], &[]);
    assert_eq!(piece(&b, hardware).host, Some(c));
}

// runnerCardOutcomes:65
#[test]
fn each_independent_mark_source_identifies_a_single_central() {
    let sable = "nyusha_sable_sintashta_symphonic_prodigy";
    for print in [sable, "virtuoso", "tunnel_vision"] {
        let mut b = position();
        if print == sable {
            set_identity(&mut b, print);
        } else {
            rig(&mut b, print);
        }
        begin_turn(&mut b, Runner);
        b.finish_script(print, &[], &[Answer(true)]);
        assert!(
            matches!(
                b.game.runner_state.this_turn.mark.as_deref(),
                Some("hq" | "rd" | "archives")
            ),
            "{print}"
        );
    }
}

// runnerCardOutcomes:75
#[test]
fn botulus_loads_on_install_and_only_the_runners_turn_start() {
    let mut b = position();
    let ice = live(&mut b, "palisade", "hq");
    active(&mut b, Runner);
    let p = hand(&mut b, "botulus");
    runner::install_free(&mut b.game, p).unwrap();
    settle(&mut b);
    b.finish_script("botulus", &[], &[Card(ice)]);
    assert!(installed(&b, p));
    assert_eq!(piece(&b, p).host, Some(ice));
    assert_eq!(piece(&b, p).virus, 1);
    for (side, n) in [(Corp, 1), (Runner, 2)] {
        begin_turn(&mut b, side);
        b.finish_script("botulus", &[], &[Answer(true)]);
        assert_eq!(piece(&b, p).virus, n);
    }
}

// runnerCardOutcomes:87
#[test]
fn revolver_loads_six_and_lobisomem_gains_power_by_fully_breaking_whitespace() {
    let mut b = position();
    let gun = rig(&mut b, "revolver");
    assert_eq!(piece(&b, gun).power, 6);
    let wolf = rig(&mut b, "lobisomem");
    assert_eq!(piece(&b, wolf).power, 1);
    live(&mut b, "whitespace", "hq");
    active(&mut b, Runner);
    b.run("hq");
    b.finish_script("lobisomem", &[Kind("dynamic-ability")], &[Answer(true)]);
    assert_eq!(piece(&b, wolf).power, 2);
}

// runnerCardOutcomes:97
#[test]
fn leech_only_gains_a_virus_for_a_central_success() {
    let mut b = position();
    let p = rig(&mut b, "leech");
    install(&mut b, "nico_campaign", "new");
    active(&mut b, Runner);
    for (site, n) in [("remote1", 0), ("archives", 1)] {
        b.run(site);
        finish(&mut b);
        assert_eq!(piece(&b, p).virus, n);
    }
}

// runnerCardOutcomes:105
#[test]
fn curupira_bypasses_a_barrier_for_three_power_without_paying_for_breaks() {
    let mut b = position();
    let p = rig(&mut b, "curupira");
    edit(&mut b, p).power = 3;
    live(&mut b, "palisade", "hq");
    active(&mut b, Runner);
    b.run("hq");
    b.finish_script("curupira", &[Answer(true)], &[]);
    assert_eq!(piece(&b, p).power, 0);
    assert_eq!(b.game.runner.credits, 30);
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
}

// runnerCardOutcomes:115
#[test]
fn backup_plan_retries_the_blocked_server_and_steals_behind_the_stopping_ice() {
    let mut b = position();
    live(&mut b, "palisade", "hq");
    let target = hand(&mut b, "offworld_office");
    active(&mut b, Runner);
    play(&mut b, "always_have_a_backup_plan");
    b.finish_script("backup", &[Site("hq")], &[Answer(true), Access("steal")]);
    assert_eq!(b.game.this_turn.ran.servers(), ["hq", "hq"]);
    assert!(has(&b.game.runner.scored, target));
}

// runnerCardOutcomes:124
#[test]
fn hannah_only_takes_the_tag_when_the_remote_run_fails() {
    for stopped in [true, false] {
        let mut b = position();
        let card = rig(&mut b, "hannah_wheels_pilintra");
        install(&mut b, "offworld_office", "new");
        if stopped {
            live(&mut b, "palisade", "remote1");
        }
        active(&mut b, Runner);
        activate(&mut b, card);
        b.finish_script("hannah", &[], &[Site("remote1"), Access("steal")]);
        assert_eq!(b.game.this_turn.ran.servers(), ["remote1"]);
        assert_eq!(b.game.runner.tags, u16::from(stopped));
    }
}

#[test]
fn trashing_hannah_during_her_run_does_not_cancel_its_delayed_tag() {
    let mut b = position();
    let source = rig(&mut b, "hannah_wheels_pilintra");
    install(&mut b, "offworld_office", "new");
    live(&mut b, "biawak", "remote1");
    active(&mut b, Runner);
    activate(&mut b, source);
    b.finish_script(
        "hannah",
        &[],
        &[
            Site("remote1"),
            Sub(0),
            Mode("trash"),
            Sub(1),
            Select(source),
            Sub(2),
        ],
    );
    assert!(has(&b.game.runner.discard, source));
    assert!(b.game.run.is_none());
    assert_eq!(b.game.runner.tags, 1);
}

// runnerCardOutcomes:146
#[test]
fn clean_getaway_and_katorga_breakout_require_success_for_their_rewards() {
    for stopped in [false, true] {
        let mut b = position();
        if stopped {
            live(&mut b, "palisade", "hq");
        }
        active(&mut b, Runner);
        play(&mut b, "clean_getaway");
        b.finish_script("clean_getaway", &[Site("hq")], &[]);
        assert_eq!(b.game.runner.credits, if stopped { 27 } else { 33 });
        let target = identity::discard(&mut b, "cleaver");
        play(&mut b, "katorga_breakout");
        b.finish_script("katorga_breakout", &[Site("hq")], &[Card(target)]);
        assert!(has(
            if stopped {
                &b.game.runner.discard
            } else {
                &b.game.runner.hand
            },
            target
        ));
    }
}

// runnerCardOutcomes:158
#[test]
fn finality_pays_core_damage_and_reaches_the_fourth_card() {
    let mut b = position();
    hand(&mut b, "cleaver");
    let target = top(&mut b, "greenmail");
    for _ in 0..3 {
        top(&mut b, "hedge_fund");
    }
    play(&mut b, "finality");
    b.finish_script("finality", &[], &[Access("steal")]);
    assert_eq!(b.game.runner.core, 1);
    assert!(has(&b.game.runner.scored, target));
}

// runnerCardOutcomes:168
#[test]
fn devadatta_and_trick_shot_reach_the_third_card_while_holding_six_credits() {
    let mut b = position();
    let drone = rig(&mut b, "devadatta_drone");
    assert_eq!(piece(&b, drone).power, 2);
    let target = top(&mut b, "greenmail");
    for _ in 0..2 {
        top(&mut b, "hedge_fund");
    }
    let shot = play(&mut b, "trick_shot");
    let spend = Action::Runner(runner::Choice::Confirm(true));
    through(&mut b, |b| b.game.actions().contains(&spend));
    assert_eq!(piece(&b, shot).credits, 6);
    choose_action(&mut b, spend);
    b.finish_script("trick_shot", &[], &[Access("steal")]);
    assert_eq!(piece(&b, drone).power, 1);
    assert!(has(&b.game.runner.scored, target));
}

// runnerCardOutcomes:185
#[test]
fn methuselah_converts_spare_hardware_to_run_credits() {
    let mut b = position();
    let console = rig(&mut b, "methuselah");
    let spare = hand(&mut b, "docklands_pass");
    b.run("hq");
    b.finish_script("methuselah", &[Card(spare)], &[]);
    assert!(has(&b.game.runner.discard, spare));
    assert_eq!(piece(&b, console).credits, 2);
}

// runnerCardOutcomes:229
#[test]
fn mutual_favor_installs_the_found_breaker_only_after_a_successful_run() {
    for ran in [false, true] {
        let mut b = position();
        let target = top(&mut b, "cleaver");
        if ran {
            b.run("hq");
            finish(&mut b);
        }
        play(&mut b, "mutual_favor");
        b.finish_script("mutual_favor", &[], &[Card(target), Answer(true)]);
        assert_eq!(installed(&b, target), ran);
        assert_eq!(has(&b.game.runner.hand, target), !ran);
        assert_eq!(b.game.runner.credits, if ran { 27 } else { 30 });
    }
}

// runnerCardOutcomes:206
#[test]
fn trickster_taka_demands_a_tag_to_stay_installed_with_three_credits() {
    use crate::test_support::rig::resource_table::{end_runner, until};
    for keep in [true, false] {
        let mut b = position();
        let source = rig(&mut b, "trickster_taka");
        edit(&mut b, source).credits = 3;
        end_runner(&mut b);
        until(&mut b, |b| b.offers().iter().any(|a| a["answer"] == keep));
        boolean(&mut b, keep);
        assert_eq!(installed(&b, source), keep);
        assert_eq!(has(&b.game.runner.discard, source), !keep);
        assert_eq!(b.game.runner.tags, u16::from(keep));
    }
}
