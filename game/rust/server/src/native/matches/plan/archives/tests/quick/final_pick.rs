use super::*;

// archivesQuick:259
#[test]
fn the_last_replacement_uses_the_exact_copy_that_was_quoted() {
    let mut b = simple(
        &["archives_interface", "archives_interface"],
        &["hedge_fund", "hedge_fund"],
    );
    assert_eq!(b.tool_uids(0), [b.source(0)]);
    b.reject(&b.picks(&[(1, None), (0, Some(1))]));
    b.play(&[(1, None), (0, Some(0))]);
    assert!(b.removed(0) && b.discarded(1));
    assert_eq!(b.count, 1);
}

// archivesQuick:271
#[test]
fn final_row_retains_all_three_options_and_the_runner_only_quote_after_restore() {
    let mut b = simple(
        &["cupellation", "archives_interface"],
        &["offworld_office", "hedge_fund"],
    );
    let stale = quote(&b.m, &b.game).unwrap();
    b.play(&[(0, None)]);
    assert_eq!(b.count, 1);
    assert_eq!(b.g().runner.points, 2);
    let mut actions: Vec<_> = b
        .tools(1)
        .iter()
        .map(|a| a["action"].as_str().unwrap().to_owned())
        .collect();
    actions.sort();
    assert_eq!(actions, ["host", "remove"]);
    let mut invalid = b.picks(&[(1, None)]);
    invalid["quote"] = stale.into();
    b.reject(&invalid);
    let initial = resume(&b.game);
    let current = quote(&b.m, &b.game).unwrap();
    for tool in [Some(0), Some(1), None] {
        b.game = resume(&initial);
        b.count = 1;
        for side in [Runner, Side::Corp] {
            let view =
                b.m.interactive_view(&b.game, &b.timing, side, board::view(&b.game, side));
            if side == Runner {
                assert_eq!(view["archivesQuote"], current);
            } else {
                assert!(view.get("archivesQuote").is_none());
            }
        }
        b.play(&[(1, tool)]);
        assert!(b.g().run.is_none());
        assert_eq!(b.count, if tool == Some(1) { 1 } else { 2 });
        assert_eq!(b.removed(1), tool == Some(1));
        assert_eq!(b.hosted(0).contains(&b.pile[1]), tool == Some(0));
    }
}

// archivesQuick:309
#[test]
fn a_spent_host_does_not_hide_a_free_steal_or_pay_a_steal_cost() {
    for paid in [false, true] {
        let mut b = simple(
            &["cupellation"],
            &[
                "hedge_fund",
                if paid {
                    "napd_contract"
                } else {
                    "offworld_office"
                },
            ],
        );
        b.play(&[(0, Some(0))]);
        let last = b.row(1)["archives"].clone();
        assert_eq!(last["safe"], !paid);
        assert_eq!(last["steal"] == true, !paid);
        assert_eq!(last["tools"], json!([]));
        b.play(&[(1, None)]);
        assert_eq!(b.g().runner.credits, 4);
        if paid {
            assert_eq!(b.g().runner.points, 0);
            assert_eq!(
                b.menu().iter().find(|a| a["access"] == "steal").unwrap()["creditCost"],
                4
            );
        } else {
            assert_eq!(b.g().runner.points, 2);
            assert!(b.g().run.is_none());
        }
    }
}

// archivesQuick:330
#[test]
fn competing_replacements_stop_the_order_before_choosing_either_source() {
    let mut b = trial(
        &["archives_interface"],
        &["ice_wall", "hedge_fund", "project_atlas"],
        |p| {
            p["servers"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}));
            p["runner"]["hand"] = json!(["immolation_script"]);
        },
    );
    assert_ne!(b.row(0)["archives"]["safe"], true);
    assert!(b.tools(0).is_empty());
    b.play(&[(1, None), (0, None)]);
    assert_eq!(
        board::view(&b.game, Runner)["reaction"]["ordering"],
        true,
        "{:?} {:?}",
        b.game.menu(Runner),
        b.menu()
    );
    let mut ids: Vec<_> = b
        .menu()
        .into_iter()
        .filter(|a| a["trigger"].is_string())
        .map(|a| a["id"].as_str().unwrap().to_owned())
        .collect();
    ids.sort();
    assert_eq!(ids, ["archives_interface", "immolation_script"]);
    assert!(b.discarded(0));
    assert_eq!(b.count, 1);
    assert_eq!(b.g().server("hq").unwrap().ice.len(), 1);
}

// archivesQuick:345
#[test]
fn old_hollywood_can_deny_stealing_without_preventing_film_critic() {
    let mut b = trial(
        &["film_critic", "archives_interface"],
        &["project_atlas", "offworld_office", "hedge_fund"],
        |p| p["servers"][0]["root"] = json!([{"id":"old_hollywood_grid","rezzed":true}]),
    );
    b.play(&[(0, None)]);
    assert!(b.discarded(0));
    assert_eq!((b.g().runner.points, b.count), (0, 1));
    b.play(&[(1, Some(0))]);
    assert_eq!(b.hosted(0), [b.pile[1]]);
    assert_eq!((b.g().runner.points, b.count), (0, 2));
}
