use super::{Action, ManualMatch, Menu, Side::Corp, Step};
use serde_json::{Value, json};

fn reach_pick(position: Value) -> ManualMatch {
    let mut game = ManualMatch::from_puzzle(&position).unwrap();
    game.set_priority([true; 2], false, false);
    for _ in 0..48 {
        let g = game.trusted_game();
        let side = g.side;
        let actions = game.menu(side);
        if side == Corp && actions.iter().any(|a| matches!(a, Action::Select(_))) {
            return game;
        }
        let index = actions
            .iter()
            .position(|a| {
                matches!(a, Action::Run(site) if site == "hq")
                    || matches!(a, Action::Rez { uid, .. } if g.piece(*uid).unwrap().id.name() == "archer")
                    || matches!(a, Action::Answer(true))
            })
            .or_else(|| actions.iter().position(|a| *a == Action::Continue))
            .or_else(|| actions.iter().position(|a| *a == Action::EndTurn))
            .unwrap_or_else(|| panic!("unexpected menu {actions:?}"));
        game.apply(side, game.revision(), index).unwrap();
    }
    panic!("did not reach a pick")
}

fn index(m: &Menu<'_>, step: Value) -> Option<usize> {
    m.index(&serde_json::from_value::<Step>(step).unwrap())
}

#[test]
fn old_unlabelled_rez_picks_record_the_exact_payment_on_extension() {
    let game = reach_pick(json!({
        "id":"rez", "side":"runner", "active":"runner", "clicks":1, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,
                "scored":["offworld_office"],"deck":["hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["sure_gamble","diesel"]},
        "servers":[{"id":"hq","ice":[{"id":"archer","rezzed":false}]},
                   {"id":"rd","ice":[{"id":"reboot_bowstring","rezzed":true}]}]
    }));
    let m = Menu::new(&game, Corp).unwrap();
    for (id, correct, wrong) in [
        ("offworld_office", "forfeit", "trash"),
        ("reboot_bowstring", "trash", "forfeit"),
    ] {
        let mut step = json!({"actor":"corp","kind":"select","targets":[{"id":id}]});
        let i = index(&m, step.clone()).unwrap();
        let written = serde_json::to_value(m.record(i).unwrap()).unwrap();
        assert_eq!(written["purpose"], correct);
        assert_eq!(written["targets"][0]["id"], id);
        assert_eq!(index(&m, written), Some(i));
        step["purpose"] = json!(wrong);
        assert_eq!(index(&m, step), None);
    }
}

#[test]
fn old_archive_reveal_is_bound_to_the_selected_copy() {
    let game = reach_pick(json!({
        "id":"cohort", "side":"corp", "active":"runner", "clicks":0, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,
                "hand":["ice_wall"],"discard":[{"id":"ice_wall","faceup":false}],
                "deck":["petty_cash","hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["sure_gamble"]},
        "servers":[{"id":"remote1","root":[{"id":"cohort_guidance_program","rezzed":true}]}]
    }));
    let m = Menu::new(&game, Corp).unwrap();
    let mut step = json!({"actor":"corp","kind":"select","purpose":"trash",
        "targets":[{"id":"ice_wall","uid":"archives.1"}]});
    let i = index(&m, step.clone()).unwrap();
    let written = serde_json::to_value(m.record(i).unwrap()).unwrap();
    assert!(written["purpose"].is_null());
    assert_eq!(written["targets"][0]["id"], "ice_wall");
    assert_eq!(index(&m, written), Some(i));
    step["targets"][0] = json!({"id":"ice_wall"});
    assert_eq!(index(&m, step.clone()), None);
    step["targets"][0]["uid"] = json!("hq.1");
    let hand = index(&m, step.clone()).unwrap();
    assert_ne!(hand, i);
    let written = serde_json::to_value(m.record(hand).unwrap()).unwrap();
    assert_eq!(written["purpose"], "trash");
    assert_eq!(index(&m, written), Some(hand));
    step["targets"][0]["uid"] = json!("archives.2");
    assert_eq!(index(&m, step.clone()), None);
    step["targets"][0]["uid"] = json!("archives.1");
    step["source"] = json!({"id":"hedge_fund"});
    assert_eq!(index(&m, step), None);
}
