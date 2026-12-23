//! Contracts consumed by the table. Take the actual signed menu, apply the
//! selected action and reopen each authenticated frame before continuing.
use super::*;
use crate::native::{
    KEY,
    matches::{Match, test_seats},
};
use trace7_live::manual::Side;

mod breaks;
mod journal;
mod picks;
mod piles;
mod priority;
mod replay;
mod table;

const SYNDICATE: &str = "the_syndicate_profit_over_principle";
const CATALYST: &str = "the_catalyst_convention_breaker";
const OFFICE: &str = "offworld_office";

fn setup(side: Side) -> Value {
    json!({
        "id":"quoted","side":side.name(),"clicks":(if side==Runner {4}else{3}),
        "target":{"kind":"points"},
        "corp":{"identity":SYNDICATE,"credits":15,"deck":["hedge_fund","hedge_fund","hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":15,"hand":["sure_gamble","diesel","diesel"],"deck":["diesel"]},
        "servers":[],"rig":[]
    })
}

fn signed(t: &Table) -> Match {
    KEY.get_or_init(|| [42; 32]);
    let revision = t.game.revision();
    serde_json::from_value(json!({
        "id":"quoted","title":"Table","seed":"puzzle/quoted","at":10,
        "revision":revision,"branch":0,"head":revision,"score":{},"seats":test_seats()
    }))
    .unwrap()
}
fn menu(t: &Table) -> Vec<Value> {
    board::menu(&signed(t), &t.game, t.game.trusted_game().side)
}
fn choose(t: &mut Table, pick: impl Fn(&Value) -> bool) {
    for _ in 0..24 {
        let g = t.game.trusted_game();
        let legal = t.game.menu(g.side);
        let offers = menu(t);
        if let Some(approved) = offers.iter().find(|a| pick(a)) {
            let i = board::SignedMenu::new(&signed(t), &t.game, g.side)
                .authorize(approved["key"].as_str().unwrap())
                .unwrap();
            t.apply(legal[i].clone());
            return;
        }
        assert!(
            legal.contains(&Action::Continue),
            "missing offer at {legal:?}: {offers:?}"
        );
        t.apply(Action::Continue);
    }
    panic!("no matching offer")
}
fn until(t: &mut Table, done: impl Fn(&Table) -> bool) {
    for _ in 0..48 {
        if done(t) {
            return;
        }
        t.apply(Action::Continue);
    }
    panic!("did not reach the requested timing window")
}
fn cards(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

mod reboot_events;
