//! Compare retained balances without replaying old modifiers. The absence
//! of an optional legacy field provides no evidence in either direction.
use super::Check;
use serde_json::Value;
use trace7_rules::Game;

fn balance(saved: Option<&Value>, actual: impl Into<i64>, label: &'static str) -> Check<()> {
    if let Some(value) = saved
        && value.as_i64() != Some(actual.into())
    {
        return Err(label);
    }
    Ok(())
}

pub(super) fn verify(g: &Game, board: &Value) -> Check<()> {
    // The TS player projection recorded physical counters, even if a
    // static ability changed whether the Runner counted as tagged.
    balance(board["runner"].get("tags"), g.runner.tags, "tags")?;
    balance(board["corp"].get("badPub"), g.bad_pub, "bad publicity")?;
    // A terminal board can still show the run after cleanup. Otherwise
    // the recorded budget includes credits on the run event as well as
    // temporary credits from bad publicity. Never compare either alone.
    if !g.is_finished()
        && let Some(credits) = board["run"].get("credits")
    {
        let run = g.run.as_ref().ok_or("run credits")?.displayed();
        balance(Some(credits), run.displayed_credits(g), "run credits")?;
    }
    Ok(())
}

#[test]
fn retained_counters_distinguish_equal_credit_pools_without_assuming_missing_zeros() {
    use super::bindings::duplicate_deal;
    use serde_json::json;

    let mut g = duplicate_deal();
    g.runner.tags = 1;
    g.bad_pub = 2;
    let saved = json!({"runner":{"tags":1}, "corp":{"badPub":2}});
    verify(&g, &saved).unwrap();
    g.runner.tags = 0;
    assert_eq!(verify(&g, &saved), Err("tags"));
    g.runner.tags = 1;
    g.bad_pub = 1;
    assert_eq!(verify(&g, &saved), Err("bad publicity"));
    verify(&g, &json!({"runner":{}, "corp":{}, "run":{}})).unwrap();
}

#[test]
fn a_run_spend_must_match_the_whole_budget_even_when_the_pool_is_unchanged() {
    use super::bindings::duplicate_deal;
    use serde_json::json;
    use trace7_rules::{Action, Phase, Side, id, runner::Choice};

    let mut g = duplicate_deal();
    g.phase = Phase::Action;
    g.active = Side::Runner;
    g.side = Side::Runner;
    g.runner.clicks = 4;
    g.runner.credits = 1;
    g.bad_pub = 2;
    let event = &mut g.runner.hand[0];
    event.id = id("overclock").unwrap();
    let uid = event.uid;
    g.apply(Action::Play { uid, cost: 1 }).unwrap();
    if g.run.is_none() {
        g.apply(Action::Runner(Choice::Run("hq".into()))).unwrap();
    }
    let saved = json!({"run":{"server":"hq","credits":7}});
    verify(&g, &saved).unwrap();
    g.run.as_mut().unwrap().credits -= 1;
    assert_eq!(verify(&g, &saved), Err("run credits"));
    verify(&g, &json!({"run":{"server":"hq"}})).unwrap();
}
