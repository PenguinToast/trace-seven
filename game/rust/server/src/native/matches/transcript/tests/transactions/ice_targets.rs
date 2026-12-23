use super::*;

// The rules test covers ezaM's preceding swap. Check the private look on
// both the live and authenticated replay projections of the resulting run.
#[test]
fn ezam_does_not_disclose_the_bottomed_card_to_the_runner_or_watchers() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,
            "deck":["offworld_office","hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,
            "deck":["diesel"]},
        "servers":[{"id":"rd","ice":[{"id":"ezam","rezzed":true}]}]
    }));
    let top = t.game.trusted_game().corp.deck[0].uid;
    t.step(Action::Run("rd".into()));
    t.step(Action::Answer(true));
    assert_eq!(t.game.trusted_game().corp.deck.last().unwrap().uid, top);
    for seat in ["corp", "runner", "public"] {
        let private = seat == "corp";
        let views = t.frames.iter().map(|f| f.view(seat)).collect::<Vec<_>>();
        let named = views
            .iter()
            .flat_map(|v| v["events"].as_array().unwrap())
            .any(|e| e["kind"] == "look" && e["ids"] == json!(["offworld_office"]));
        assert_eq!(named, private, "{seat}");
        if !private {
            assert!(!t.lines(seat).iter().any(|l| l.contains("Offworld Office")));
            assert!(
                !views
                    .iter()
                    .any(|v| v["logMessages"].to_string().contains("offworld_office"))
            );
        }
    }
}

#[test]
fn knowledge_seeker_privately_reverses_only_the_top_four_cards_of_rd() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,
            "deck":["offworld_office","palisade","tithe","greenmail","hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,
            "deck":["diesel"]},
        "servers":[{"id":"hq","ice":[{"id":"knowledge_seeker","rezzed":true}]}]
    }));
    let copies = |t: &Table| {
        t.game
            .trusted_game()
            .corp
            .deck
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>()
    };
    let mut expected = copies(&t);
    expected[..4].reverse();
    t.step(Action::Run("hq".into()));
    for uid in &expected[..3] {
        t.step(Action::Select(*uid));
    }
    assert_eq!(copies(&t), expected);
    for seat in ["corp", "runner", "public"] {
        let views = t.frames.iter().map(|f| f.view(seat)).collect::<Vec<_>>();
        let look = views
            .iter()
            .flat_map(|v| v["events"].as_array().unwrap())
            .any(|e| {
                e["kind"] == "look"
                    && e["ids"] == json!(["offworld_office", "palisade", "tithe", "greenmail"])
            });
        assert_eq!(look, seat == "corp", "{seat}");
        if seat != "corp" {
            assert!(!t.lines(seat).iter().any(|l| l.contains("Greenmail")));
            assert!(
                !views
                    .iter()
                    .any(|v| v["logMessages"].to_string().contains("greenmail"))
            );
        }
    }
}
