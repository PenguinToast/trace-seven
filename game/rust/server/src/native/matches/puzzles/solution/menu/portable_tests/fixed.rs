use super::*;
use trace7_live::manual::RunnerChoice;

fn mine(assigned: &str) -> ManualMatch {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"fixed","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","hand":["palisade"],
                "deck":["hedge_fund"],"credits":1},
        "runner":{"identity":"the_catalyst_convention_breaker","hand":["diwan"],"credits":5},
        "servers":[{"id":"rd","ice":[{"id":"minelayer","rezzed":true}]}]
    }))
    .unwrap();
    let install = |a: &Action| matches!(a, Action::Install { server: None, .. });
    game = reach(game, install);
    let i = game.menu(Runner).iter().position(install).unwrap();
    game.apply(Runner, game.revision(), i).unwrap();
    let assignment = Action::Runner(RunnerChoice::Assign(Some(assigned.into())));
    game = reach(game, |a| *a == assignment);
    let i = game
        .menu(Runner)
        .iter()
        .position(|a| *a == assignment)
        .unwrap();
    game.apply(Runner, game.revision(), i).unwrap();
    restore(&reach(game, |a| matches!(a, Action::Select(_))))
}

#[test]
fn a_fixed_pick_binds_the_destination_and_surviving_tax() {
    let free = mine("hq");
    let taxed = mine("rd");
    for (base, changed, price) in [(&free, &taxed, 0), (&taxed, &free, 1)] {
        let menu = Menu::new(base, Corp).unwrap();
        let pick = |a: &Action| matches!(a, Action::Select(_));
        let i = menu.actions().iter().position(pick).unwrap();
        let mut exact = read(record(base, pick));
        exact.credits = Some(price);
        // Construct the new subject while the writing replica still
        // records an unqualified pick.
        exact.variant = Some(String::new());
        exact.variant = Some(menu.subject(&exact, i).unwrap());
        assert!(exact.selection(changed).is_err());
        let mut m = restore(base);
        exact.selection(&m).unwrap().apply(&mut m, Corp).unwrap();
        // The charge waits for the replacement decision.
        assert_eq!(m.trusted_game().corp.credits, 1);
        let mut m = restore(&m);
        let keep = m
            .menu(Corp)
            .iter()
            .position(|a| *a == Action::Answer(false))
            .unwrap();
        m.apply(Corp, m.revision(), keep).unwrap();
        assert_eq!(m.trusted_game().corp.credits, 1 - price);
        assert_eq!(m.trusted_game().server("rd").unwrap().ice.len(), 2);
        let reviewed = review(base, i, json!([]));
        assert!(reviewed.selection(changed).is_err());
    }
}
