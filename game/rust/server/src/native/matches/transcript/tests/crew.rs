use super::{ManualMatch, journal::seats, json, submit_as};
use crate::native::matches::selective::restore;
use trace7_live::manual::{Action, RunChoice};

#[test]
fn crew_trashes_the_accessed_chrysalis_without_disclosing_its_central_slot() {
    for (server, zone) in [("hq", "hand"), ("rd", "deck")] {
        let mut game = restore(&ManualMatch::from_puzzle(&json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "hand":if server == "hq" { vec!["chrysalis"] } else { vec![] },
                "deck":if server == "rd" { vec!["chrysalis","hedge_fund"] } else { vec!["hedge_fund"] }},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["diesel"]},
            "rig":["arruaceiras_crew"]
        })).unwrap());
        let g = game.trusted_game();
        let target = if server == "hq" {
            &g.corp.hand[0]
        } else {
            &g.corp.deck[0]
        };
        let (physical, secret) = (target.uid, g.handle(target));
        let crew = &g.rig[0];
        let (uid, grant) = (crew.uid, g.handle(crew));
        let mut history = Vec::new();
        // Each submission compares live and authenticated replay receipts,
        // then continues the next decision from the restored position.
        let mut plan = [
            (Action::Run(server.into()), "run"),
            (Action::Ability { uid, index: 0 }, "ability"),
            (Action::Ability { uid, index: 1 }, "ability"),
        ]
        .into_iter()
        .peekable();
        for _ in 0..40 {
            let g = game.trusted_game();
            if plan.peek().is_none() && g.run.is_none() {
                break;
            }
            let menu = game.menu(g.side);
            let (action, kind) = if plan.peek().is_some_and(|(a, _)| menu.contains(a)) {
                plan.next().unwrap()
            } else if menu.contains(&Action::Encounter(RunChoice::Central)) {
                (Action::Encounter(RunChoice::Central), "choice")
            } else {
                assert!(
                    menu.contains(&Action::Continue),
                    "{server} stalled at {menu:?}"
                );
                (Action::Continue, "continue")
            };
            history.push(seats(&submit_as(&mut game, action, kind)));
        }
        let g = game.trusted_game();
        assert!(plan.peek().is_none() && g.run.is_none() && g.winner.is_none());
        assert_eq!((g.runner.credits, g.runner.tags), (3, 1));
        let [trashed] = g.corp.discard.as_slice() else {
            panic!("expected one trash from {server}")
        };
        assert!(trashed.faceup && trashed.uid == physical);
        assert_ne!(g.handle(trashed), secret);
        for (i, viewer) in ["corp", "runner", "public", "omni"].into_iter().enumerate() {
            let frames = || history.iter().map(|frame| &frame[i]);
            let ice = frames().find_map(|v| v["run"].get("temporaryIce")).unwrap();
            assert_eq!(ice["id"], "chrysalis");
            assert!(ice["uid"].is_string() && ice["uid"] != secret);
            let events = || frames().flat_map(|v| v["events"].as_array().into_iter().flatten());
            let access: Vec<_> = events().filter_map(|event| event.get("access")).collect();
            assert_eq!(
                access,
                [&json!({"id":"chrysalis","from":server,"index":1,"total":1})],
                "{viewer}"
            );
            let mut losses = events().filter(|e| e["kind"] == "trash" && e["side"] == "corp");
            let loss = losses.next().unwrap();
            assert!(losses.next().is_none());
            assert_eq!(loss["id"], "chrysalis");
            assert_eq!(loss["from"], server);
            assert_eq!(loss["zone"], zone);
            assert_eq!(loss["action"]["kind"], "ability");
            assert_eq!(loss["action"]["id"], "arruaceiras_crew");
            assert_eq!(loss["action"]["uid"], grant);
            if server == "rd" || matches!(viewer, "runner" | "public") {
                assert!(loss.get("uid").is_none());
                for view in frames() {
                    assert!(!view.to_string().contains(&secret), "{server} {viewer}");
                }
            } else {
                assert_eq!(loss["uid"], secret);
            }
        }
    }
}
