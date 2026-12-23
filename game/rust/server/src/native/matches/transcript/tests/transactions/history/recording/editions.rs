use super::*;
use crate::native::rooms::deck;
use trace7_command::Side;

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn announced_mwl_and_only_disclosed_printings_reach_live_log_and_replays() {
    testdb::replicas(|_, left, right| async move {
        let corp = left.peer("Builder").await;
        let runner = left.peer("Player").await;
        let format = "history:standard-terminal_directive_cards:napd_mwl_1_2";
        let room = corp.send("room", json!({"side":"corp","format":format})).await;
        runner.send("join", json!({"room":room,"side":"runner"})).await;
        for (p, side, name) in [
            (&runner, Side::Runner, "original-criminal"),
            (&corp, Side::Corp, "original-jinteki"),
        ] {
            let mut deck = deck::opponent(&json!(name), side).unwrap();
            if side == Side::Runner {
                p.reject("deck", json!({"room":room,"deck":deck}), "").await;
            }
            deck["format"] = format.into();
            p.send("deck", json!({"room":room,"deck":deck})).await;
        }
        assert_eq!(runner.send("inspect", json!({"room":room})).await["deck"]["format"], format);
        let identities = json!({"jinteki_personal_evolution":"31050","gabriel_santiago_consummate_professional":"20019"});
        let mut pins = identities.clone();
        pins["hedge_fund"] = "30075".into();
        corp.send("ready", json!({"room":room,"ready":true,"printings":pins})).await;
        assert_eq!(
            runner.send("inspect", json!({"room":room})).await["identityPrintings"],
            json!({"jinteki_personal_evolution":"31050"})
        );
        runner
            .send(
                "ready",
                json!({"room":room,"ready":true,
            "printings":{"gabriel_santiago_consummate_professional":"20019"}}),
            )
            .await;
        let info = runner.send("inspect", json!({"room":room})).await;
        assert_eq!(info["format"], format);
        let session = Session(info["match"].as_str().unwrap().into());
        assert_eq!(info["identityPrintings"], identities);
        assert!(info.get("readyPrintings").is_none());
        let opening = session.watch(&runner).await;
        assert_eq!(opening["brief"]["identityPrintings"], identities);
        assert_eq!(opening["printings"], identities);
        assert_eq!(opening["brief"]["deckFormats"], json!({"corp":format,"runner":format}));
        // The test must include a real private pin, not just a rejected code.
        assert_eq!(session.watch(&corp).await["printings"]["hedge_fund"], "30075");
        let returned = right.resume(&runner);
        for (finished, p) in [(false, &runner), (true, &returned)] {
            if finished {
                session.act(&corp, "concede").await;
            }
            let args = session.stamp(&session.watch(p).await, json!({"details":true}));
            assert_eq!(p.send("log", args).await["printings"], identities);
        }
        for version in [None, Some(3)] {
            let mut request = json!({"match":session.0,"perspective":"runner"});
            if let Some(version) = version {
                request["formatVersion"] = version.into();
            }
            let replay = returned.send("replay", request).await;
            assert_eq!(replay["printings"], identities);
            assert_eq!(replay["deckFormats"], opening["brief"]["deckFormats"]);
        }
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn reboot_rejects_the_original_and_keeps_both_dealt_editions() {
    testdb::replicas(|_, left, _| async move {
        let corp = left.peer("Builder").await;
        let runner = left.peer("Player").await;
        let deck = deck::opponent(&json!("reboot-precon-5"), Side::Runner).unwrap();
        let format = &deck["format"];
        let room = corp
            .send(
                "room",
                json!({"format":format,"ruleChoice":{"current":"reboot"},"side":"corp","private":true}),
            )
            .await;
        runner.send("join", json!({"room":room,"side":"runner"})).await;
        let mut original = deck.clone();
        original["identity"] = "kate_mac_mccaffrey_digital_tinker".into();
        runner.reject("deck", json!({"room":room,"deck":original}), "").await;
        runner.send("deck", json!({"room":room,"deck":deck})).await;
        let corp_deck = deck::opponent(&json!("reboot-precon-22"), Side::Corp).unwrap();
        corp.send("deck", json!({"room":room,"deck":corp_deck})).await;
        for p in [&corp, &runner] {
            p.send("ready", json!({"room":room,"ready":true})).await;
        }
        let info = runner.send("inspect", json!({"room":room})).await;
        let session = Session(info["match"].as_str().unwrap().into());
        let snap = session.watch(&runner).await;
        assert_eq!(snap["brief"]["deckFormats"], json!({"corp":format,"runner":format}));
        for p in [&corp, &runner] {
            session.act(p, "keep").await;
        }
        session.act(&corp, "concede").await;
    })
    .await
}

/// The browser can register a display alias for a retired key. A native
/// position has a closed PrintId instead. Exercise an actual archived-only
/// print for the chosen format and preserve the played copy through a delta.
#[test]
fn a_historical_card_in_a_recording_never_becomes_an_open_registration() {
    use trace7_rules::{Deck, Game, PrintId, id};
    let old = id("15_minutes").unwrap();
    let operation = id("hedge_fund").unwrap();
    let mut deck = deck::opponent(&json!("starter-corp"), Side::Corp).unwrap();
    deck["format"] = "open".into();
    let pool = trace7_catalog::Scope::new(trace7_catalog::CURRENT_CARD_POOL, None).unwrap();
    assert!(!pool.nameable(false).contains(&old));
    assert!(pool.nameable(true).contains(&old));
    deck["cards"][old.name()] = 1.into();
    assert!(deck::opponent(&deck, Side::Corp).is_err());
    assert!(
        serde_json::from_value::<PrintId>(json!({"id":"hedge_fund","title":"Sure Gamble"}))
            .is_err()
    );
    let roster = |identity: &str, card: PrintId| Deck {
        identity: id(identity).unwrap(),
        format: "unlimited".into(),
        copies: vec![card; 20],
    };
    let mut g = Game::new(
        "archive",
        [
            roster("the_syndicate_profit_over_principle", operation),
            roster(
                "the_catalyst_convention_breaker",
                id("sure_gamble").unwrap(),
            ),
        ],
    )
    .unwrap();
    g.corp.hand[4].id = old;
    let mut game = ManualMatch::opened(g);
    for side in [Corp, Runner] {
        let index = game
            .menu(side)
            .iter()
            .position(|a| *a == Action::Keep)
            .unwrap();
        game.apply(side, game.revision(), index).unwrap();
    }
    for _ in 0..10 {
        if !game
            .menu(game.trusted_game().side)
            .contains(&Action::Continue)
        {
            break;
        }
        let side = game.trusted_game().side;
        let index = game
            .menu(side)
            .iter()
            .position(|a| *a == Action::Continue)
            .unwrap();
        game.apply(side, game.revision(), index).unwrap();
    }
    let mut seal = Binding {
        seed: "archive",
        formats: ["unlimited"; 2],
        ..binding(&game)
    };
    let (opening, _) = seal.save_step(&game, &(), None).unwrap();
    let parent = seal.open_step(&opening, None).unwrap();
    let index = game
        .menu(Corp)
        .iter()
        .position(|a| matches!(a, Action::Play { .. }))
        .unwrap();
    game.apply(Corp, game.revision(), index).unwrap();
    seal.step = game.revision() as u32;
    let (bytes, _) = seal.save_step(&game, &(), Some(&parent)).unwrap();
    let next = seal.open_step(&bytes, Some(&parent)).unwrap();
    let (restored, ()) = seal.resume_step::<()>(&next).unwrap();
    let v = board::view(&restored, Corp);
    assert_eq!(v["corp"]["hand"][0]["id"], "hedge_fund");
    assert!(
        v["corp"]["hand"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == old.name())
    );
    assert_eq!(restored.trusted_game().corp.discard[0].id, operation);
}
