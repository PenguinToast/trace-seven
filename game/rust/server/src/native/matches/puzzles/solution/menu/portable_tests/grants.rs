use super::*;

fn after_draw(discount: bool) -> ManualMatch {
    let game = ManualMatch::from_puzzle(&json!({
        "id":"mandate","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
                "hand":["sudden_commandment"],
                "deck":["blue_level_clearance","ice_wall","ice_wall","ice_wall","ice_wall"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":[{"id":"synchrocyclotron","rezzed":discount}]}]
    }))
    .unwrap();
    let play = |a: &Action| matches!(a, Action::Play { .. });
    let mut game = reach(game, play);
    let i = game.menu(Corp).iter().position(play).unwrap();
    game.apply(Corp, game.revision(), i).unwrap();
    reach(game, |a| matches!(a, Action::Select(_)))
}

#[test]
fn a_granted_double_binds_the_remaining_click_even_when_zero() {
    let standard = after_draw(false);
    let reduced = after_draw(true);
    for (game, changed, clicks) in [(&standard, &reduced, 1), (&reduced, &standard, 0)] {
        let mut menu = Menu::new(game, Corp).unwrap();
        let pick = |a: &Action| matches!(a, Action::Select(_));
        let i = menu.actions().iter().position(pick).unwrap();
        assert!(game.menu(Runner).is_empty());
        let view = game.view(Corp).unwrap();
        let row = &view["actions"][i];
        assert_eq!(row["creditCost"], 2);
        assert_eq!(row["clickCost"].as_u64().unwrap_or(0), clicks as u64);
        assert!(
            !game
                .view(Runner)
                .unwrap()
                .to_string()
                .contains("blue_level_clearance")
        );
        let written = record(game, pick);
        let mut old = read(written.clone());
        old.credits = None;
        old.clicks = None;
        old.variant = Some(menu.instruction_v1(&old, i, 0).unwrap());
        assert!(old.selection(changed).is_ok());

        let mut exact = read(written.clone());
        exact.credits = Some(2);
        exact.clicks = Some(clicks);
        let base = menu.instruction_v1(&exact, i, 0).unwrap();
        exact.variant = menu.exact_subject(&exact, i, Some(base)).unwrap();
        assert!(exact.variant.is_some());
        assert_eq!(
            written,
            if super::super::WRITE_COMMITMENTS {
                json!(exact)
            } else {
                json!(old)
            }
        );
        assert!(exact.selection(changed).is_err());
        // Client-facing estimates can change without changing either
        // edition of the selection or its committed amount.
        menu.seat.offers[i].credit_cost = 9;
        menu.seat.offers[i].click_cost = 9;
        assert_eq!(json!(menu.record(i).unwrap()), written);
        let mut after = restore(game);
        let before = after.trusted_game();
        let expected = (before.corp.credits + 3, before.corp.clicks - clicks);
        exact
            .selection(&after)
            .unwrap()
            .apply(&mut after, Corp)
            .unwrap();
        let after = restore(&after);
        let g = after.trusted_game();
        assert_eq!((g.corp.credits, g.corp.clicks), expected);
        assert!(
            g.corp
                .discard
                .iter()
                .any(|p| p.id.name() == "blue_level_clearance")
        );
        assert!(exact.selection(&after).is_err());
    }
}
