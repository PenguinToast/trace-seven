//! Exercise the producer of seat-visible UI inputs. Every submitted choice
//! crosses the same save/restore and independent observer projection as Table.
use super::rulings::{choose, choose_card, fixture, rows, until_action};
use super::*;
use trace7_rules::{DamageType, Effect, Game, Uid, runner::Choice};

mod amounts;
mod changes;
mod damage;
mod endings;
mod hosts;
mod identities;
mod looks;
mod messages;

const AUDIENCES: [&str; 4] = ["corp", "runner", "public", "omni"];

fn table(side: &str, mut corp: Value, mut runner: Value, servers: Value) -> Table {
    for (player, identity, top) in [
        (
            &mut corp,
            "the_syndicate_profit_over_principle",
            "hedge_fund",
        ),
        (
            &mut runner,
            "the_catalyst_convention_breaker",
            "sure_gamble",
        ),
    ] {
        let p = player.as_object_mut().unwrap();
        p.entry("credits").or_insert(json!(20));
        p.entry("identity").or_insert(json!(identity));
        p.entry("deck").or_insert(json!([top]));
    }
    fixture(corp, runner, servers, side)
}

fn edit(t: &mut Table, set: impl FnOnce(&mut Game)) {
    let mut g = t.game.trusted_game().clone();
    set(&mut g);
    t.game = ManualMatch::opened(g);
}

fn events(t: &Table, seat: &str, kind: &str) -> Vec<Value> {
    t.frames
        .iter()
        .flat_map(|frame| {
            let mut v = frame.view(seat);
            v["events"].take().as_array().cloned().unwrap_or_default()
        })
        .filter(|e| e["kind"] == kind)
        .collect()
}
mod receipts;
