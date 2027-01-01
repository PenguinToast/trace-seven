//! Transition from the preceding Corp turn so start triggers, automatic
//! passes, and cards installed or trashed during that window are exercised.
use super::*;

fn start(id: &str, mut setup: Value, answers: &[Step<'_>]) -> Board {
    setup["preceding"] = json!(true);
    setup["clicks"] = json!(1);
    let mut plan = vec![Kind("credit"), Kind("end-turn")];
    plan.extend_from_slice(answers);
    scenario(id, setup, &plan)
}

// hardware:alarm_clock
#[test]
fn accepting_the_run_and_paying_for_the_bypass_are_separate_decisions() {
    for (run, bypass) in [(false, false), (true, false), (true, true)] {
        let mut plan = vec![Answer(run)];
        if run {
            plan.push(Answer(bypass));
        }
        let b = start("alarm_clock", json!({"ice":["ice_wall"]}), &plan);
        assert_eq!(
            b.game.this_turn.ran.servers().iter().any(|id| id == "hq"),
            run
        );
        assert_eq!(b.game.runner.clicks, if bypass { 2 } else { 4 });
        assert_eq!(
            b.game
                .this_turn
                .successful
                .servers()
                .iter()
                .any(|id| id == "hq"),
            bypass
        );
    }
}

// hardware:chop_bot_3000
#[test]
fn a_sacrifice_can_pay_for_either_a_draw_or_tag_removal() {
    use runner::Mode::{Draw, RemoveTags};
    for pick in [None, Some(Draw), Some(RemoveTags)] {
        let mut plan = vec![Take(pick.is_some())];
        if let Some(n) = pick {
            plan.push(Reward(n));
        }
        let b = start(
            "chop_bot_3000",
            json!({"rig":["chop_bot_3000","mimic"],"tags":1}),
            &plan,
        );
        assert_eq!(installed(&b, "mimic").is_some(), pick.is_none());
        assert_eq!(b.game.runner.tags, u16::from(pick != Some(RemoveTags)));
        assert_eq!(
            b.game.runner.hand.len(),
            3 + usize::from(pick == Some(Draw))
        );
    }
}

// hardware:solidarity_badge
#[test]
fn the_power_spend_can_be_declined_or_used_for_either_reward() {
    use runner::Mode::{Decline, Draw, RemoveTags};
    for n in [Decline, Draw, RemoveTags] {
        let b = start(
            "solidarity_badge",
            json!({"rig":[{"id":"solidarity_badge","counters":{"power":3}}],"tags":1}),
            &[Reward(n)],
        );
        assert_eq!(b.game.runner.tags, u16::from(n != RemoveTags));
        assert_eq!(b.game.runner.hand.len(), 3 + usize::from(n == Draw));
    }
}

// hardware:friday_chip can move a counter at turn start,friday_chip triggers for simultaneous trashes
#[test]
fn a_start_window_transfer_and_a_simultaneous_trash_reward_have_separate_limits() {
    for take in [true, false] {
        let b = start(
            "friday_chip",
            json!({"rig":[{"id":"friday_chip","counters":{"virus":1}},"imp"]}),
            &[Take(take)],
        );
        assert_eq!(installed(&b, "imp").unwrap().virus, i16::from(take));
        let b = scenario(
            "friday_chip",
            json!({"root":["pad_campaign","crisium_grid"],"hand":["singularity"]}),
            &[Play("singularity"), Count(i16::from(take))],
        );
        assert_eq!(b.game.corp.discard.len(), 2);
        assert_eq!(installed(&b, "friday_chip").unwrap().virus, i16::from(take));
    }
}

// hardware:logos
#[test]
fn the_runner_can_decline_the_search_after_a_corp_score() {
    for search in [true, false] {
        let b = scenario(
            "logos",
            json!({"preceding":true,"clicks":1,"root":[{"id":"project_atlas","counters":{"advancement":3}}]}),
            &[Kind("score"), Answer(search)],
        );
        assert_eq!(b.game.runner.hand.len(), 3 + usize::from(search));
    }
}
