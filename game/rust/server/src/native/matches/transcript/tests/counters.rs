use super::*;
use trace7_live::manual::{Action, Side::Runner};

fn ready(game: &mut ManualMatch) {
    for _ in 0..2 {
        let actor = game.trusted_game().side;
        if game.menu(actor).contains(&Action::Continue) {
            submit(game, Action::Continue);
        }
    }
}

#[test]
fn placing_a_virus_on_opposing_ice_reports_the_actor_and_the_target_separately() {
    for rezzed in [true, false] {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":10,
                "deck":["diesel"],"hand":["reboot_bad_seed"]},
            "servers":[{"id":"hq","ice":[{"id":"palisade","rezzed":rezzed}],"root":[]}]
        })).unwrap();
        ready(&mut game);
        let play = game
            .menu(Runner)
            .iter()
            .find(|a| matches!(a, Action::Play { .. }))
            .unwrap()
            .clone();
        let mut views = submit(&mut game, play);
        if let Some(pick) = game
            .menu(Runner)
            .iter()
            .find(|a| matches!(a, Action::Select(_)))
            .cloned()
        {
            views = submit(&mut game, pick);
        }
        for view in views {
            let line = view["logMessages"]
                .as_array()
                .unwrap()
                .iter()
                .find(|line| {
                    line["message"]["args"]["1"]["key"] == "Runner places {counter} on {card}"
                })
                .unwrap();
            assert_eq!(line["cause"]["id"], "reboot_bad_seed");
            assert_eq!(line["side"], "runner");
            assert_eq!(line["kind"], "other");
            let placement = &line["message"]["args"]["1"]["args"];
            assert_eq!(placement["counter"]["args"]["n"], 1);
            assert_eq!(placement["card"].to_string().contains("Palisade"), rezzed);
        }
    }
}

#[test]
fn spending_the_last_counter_records_the_requested_draw_despite_trash_and_a_short_stack() {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["diesel"]},
        "rig":[{"id":"dr_nuka_vrolyck","counters":{"power":1}}]
    }))
    .unwrap();
    ready(&mut game);
    let uid = game.trusted_game().rig[0].uid;
    let views = submit(&mut game, Action::Ability { uid, index: 0 });
    assert!(game.trusted_game().rig.is_empty());
    assert_eq!(game.trusted_game().runner.hand.len(), 1);
    for view in views {
        let line = view["logMessages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|line| {
                line["message"]["args"]["0"]["key"] == "Runner spends {counter} to draw {n} cards"
            })
            .unwrap();
        assert_eq!(line["cause"]["id"], "dr_nuka_vrolyck");
        assert_eq!(line["message"]["args"]["0"]["args"]["n"], 3);
    }
}
