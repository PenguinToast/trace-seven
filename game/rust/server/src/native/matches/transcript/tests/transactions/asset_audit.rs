//! The same public action must be identifiable after each authenticated
//! save, even when one physical source acts on several consecutive turns.
use super::*;
mod operations;

fn opening(asset: &str, deck: Value) -> Table {
    let mut t = Table::position(json!({
        "id":"campaign","turns":8,"target":{"kind":"points"},"side":"runner","active":"runner","clicks":0,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":deck},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble","diesel"]},
        "servers":[{"id":"remote1","root":[{"id":asset,"rezzed":true,"counters":{"badPub":if asset=="superdeep_borehole"{6}else{0}}}]}]
    }));
    t.step(Action::EndTurn);
    t
}

#[test]
fn the_revealed_print_and_owning_asset_stay_linked_in_the_runner_history() {
    for (asset, print) in [
        ("public_health_portal", "hedge_fund"),
        ("gaslight", "vulture_fund"),
    ] {
        let mut t = opening(asset, json!([print, "ice_wall", "palisade"]));
        if asset == "gaslight" {
            t.step(Action::Answer(true));
            let uid = t.game.trusted_game().corp.deck[0].uid;
            t.step(Action::Select(uid));
        }
        t.step(Action::Credit);
        let name = &trace7_live::manual::id(print).unwrap().card().title;
        let owner = &trace7_live::manual::id(asset).unwrap().card().title;
        for viewer in ["corp", "runner", "public", "omni"] {
            let views = t
                .frames
                .iter()
                .map(|frame| frame.view(viewer))
                .collect::<Vec<_>>();
            let reveals = views
                .iter()
                .flat_map(|v| v["events"].as_array().unwrap())
                .filter(|e| e["kind"] == "reveal")
                .collect::<Vec<_>>();
            assert_eq!(reveals.len(), 1, "{viewer} {asset}");
            let reveal = reveals[0];
            assert_eq!(reveal["ids"], json!([print]));
            assert_eq!(reveal["source"], asset);
            assert_eq!(reveal["side"], "corp");
            assert!(
                t.lines(viewer)
                    .contains(&format!("corp reveals {name} · {owner}")),
                "{viewer} {:?}",
                t.lines(viewer)
            );
        }
    }
}

#[test]
fn the_winning_borehole_receipt_names_the_sixth_use_of_the_same_copy() {
    let mut t = opening("superdeep_borehole", json!(vec!["hedge_fund"; 6]));
    let uid = t.game.trusted_game().server("remote1").unwrap().root[0].uid;
    let handle = t.game.trusted_game().uid(uid);
    // Let every paid window close by explicit passes. Each pair of
    // turns adds one payout, including after the mandatory draw in the
    // previous turn. Five complete rounds suffice after the opening.
    for payout in 1..=6 {
        for _ in 0..48 {
            let g = t.game.trusted_game();
            if g.bad_pub == payout || g.winner.is_some() {
                break;
            }
            let menu = t.game.menu(g.side);
            let next = menu
                .iter()
                .find(|a| {
                    matches!(
                        a,
                        Action::Continue | Action::EndTurn | Action::Credit | Action::Discard(_)
                    )
                })
                .unwrap_or_else(|| panic!("Unexpected menu: {menu:?}"));
            t.apply(next.clone());
        }
        let g = t.game.trusted_game();
        assert_eq!(g.bad_pub, payout, "turn {} {:?}", g.turn, g.phase);
        assert_eq!(g.winner, (payout == 6).then_some(Corp));
    }
    for seat in [Corp, Runner] {
        let actions = t
            .frames
            .iter()
            .flat_map(|frame| {
                frame.seats[seat as usize]["logMessages"]
                    .as_array()
                    .unwrap()
            })
            .filter(|line| line["kind"] != "result" && line["action"]["uid"] == handle)
            .map(|line| line["action"]["key"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            actions
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            6
        );
        let view = &t.last()[seat as usize];
        let result = view["logMessages"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|line| line["kind"] == "result")
            .unwrap();
        // The payout and counter removal share an invocation. Only the
        // counter removal owns the victory, even if the payout comes last.
        let debit = view["boardReceipts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| {
                r["kind"] == "counter"
                    && r["counter"] == "badPub"
                    && r["uid"] == handle
                    && r["amount"] == -1
            })
            .unwrap();
        let event = debit["event"].as_str().unwrap();
        assert_eq!(result["cause"], json!({"kind":"event","event":event}));
        assert_eq!(view["resultCause"], result["cause"]);
        let owner = view["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["eventId"] == event)
            .unwrap();
        assert_eq!(
            owner["cause"],
            json!({"kind":"card","id":"superdeep_borehole","uid":handle})
        );
        assert_eq!(owner["action"], view["resultAction"]);
        assert_eq!(debit["action"], view["resultAction"]);
        // Alternate win conditions use a print identifier, so every seat
        // can render the same title in their own locale.
        assert_eq!(
            result["message"]["args"]["1"],
            trace7_live::manual::view::printed_title(
                trace7_live::manual::id("superdeep_borehole").unwrap()
            )
        );
        assert_eq!(view["resultAction"]["key"], *actions.last().unwrap());
        assert_eq!(result["action"], view["resultAction"]);
    }
}
