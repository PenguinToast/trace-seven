use super::*;
use crate::{Side::Corp, view::view};
use serde_json::json;

fn begin(g: &mut Game) {
    g.begin_turn(Runner).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
}

#[test]
fn runner_start_quotes_physical_copies_and_reviews_only_the_changed_payout() {
    let mut g = table();
    let first = install(&mut g, "daily_casts");
    let virus = install(&mut g, "fermenter");
    let second = install(&mut g, "daily_casts");
    let last = install(&mut g, "daily_casts");
    for (uid, credits) in [(first, 8), (second, 4), (last, 2)] {
        g.piece_mut(uid).unwrap().credits = credits;
    }
    begin(&mut g);
    let board = view(&g, Runner, &g.actions());
    let actions = &board["actions"];
    assert_eq!(actions[0]["label"], "Daily Casts · #1");
    assert_eq!(actions[1]["triggerText"], "Place 1 virus counter here.");
    assert_eq!(actions[2]["label"], "Daily Casts · #2");
    assert_eq!(actions[2]["trigger"], "turnStart");
    assert_eq!(actions[2]["triggerIncome"], 2);
    assert_eq!(actions[3]["triggerText"], "+2₡ · Trash this card");
    assert!(actions[3].get("triggerIncome").is_none());
    assert_eq!(actions[3]["triggerMessage"]["key"], "@join");
    assert_eq!(
        view(&g, Corp, &g.actions())["reaction"],
        json!({"ordering":true})
    );
    g.apply(Action::Runner(Choice::Order(second))).unwrap();
    assert_eq!(g.piece(first).unwrap().credits, 8);
    assert_eq!(g.piece(second).unwrap().credits, 2);
    assert_eq!(
        view(&g, Runner, &g.actions())["actions"][2]["label"],
        "Daily Casts · #3"
    );

    g = restore(&g);
    g.apply(Action::Runner(Choice::Order(last))).unwrap();
    g.apply(Action::Runner(Choice::Order(virus))).unwrap();
    assert_eq!(g.piece(first).unwrap().credits, 6);
    assert!(g.runner.discard.iter().any(|p| p.uid == last));
    begin(&mut g);
    let next = view(&g, Runner, &g.actions());
    assert_eq!(
        next["reaction"]["order"],
        json!({"previous":true, "added":[], "missing":1, "changed":[g.uid(second)],
            "cards":[g.uid(second),g.uid(virus),g.uid(first)]})
    );
    assert_eq!(next["actions"][0]["card"], g.uid(first));
    assert_eq!(
        view(&g, Corp, &g.actions())["reaction"],
        json!({"ordering":true})
    );
}

#[test]
fn charge_without_a_target_is_a_manual_choice_only() {
    for manual in [true, false] {
        let mut g = table();
        g.manual_windows = [manual; 2];
        g.runner.identity.id = id("captain_padma_isbister_intrepid_explorer").unwrap();
        let uid = install(&mut g, "side_hustle");
        g.apply(Action::Run("rd".into())).unwrap();
        if manual {
            let board = view(&g, Runner, &g.actions());
            let charge = &board["actions"][0];
            assert_eq!(charge["trigger"], "runStart");
            assert_eq!(charge["triggerText"], "Can’t use this ability right now.");
            g.apply(Action::Runner(Choice::Order(uid))).unwrap();
        }
        assert_eq!(g.phase, Phase::Run);
        assert_eq!(g.piece(uid).unwrap().credits, 1);
    }
}
