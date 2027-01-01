use super::*;

#[test]
fn archives_quotes_only_public_steal_reactions_and_stops_before_their_steal() {
    let make = |id: &str, rezzed: bool| {
        trial(
            &["film_critic", "cupellation"],
            &["project_atlas", "hedge_fund", "ice_wall"],
            |p| {
                p["servers"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"id":"remote1","root":[{"id":id,"rezzed":rezzed}]}))
            },
        )
    };
    let hidden = make("vera_ivanovna_shuyskaya", false);
    let other = make("pad_campaign", false);
    assert_eq!(hidden.row(0)["archives"], other.row(0)["archives"]);
    assert_eq!(hidden.row(0)["archives"]["steal"], true);
    let mut b = make("vera_ivanovna_shuyskaya", true);
    assert_eq!(b.row(0)["archives"]["safe"], false);
    assert!(b.row(0)["archives"]["steal"].is_null());
    b.play(&[(0, None), (1, Some(1))]);
    assert!(b.scored().is_empty());
    assert_eq!(b.g().side, Runner);
    assert!(b.menu().iter().any(|a| a["access"] == "steal"));
    b.game = resume(&b.game);
    b.choose(|a| a["access"] == "steal");
    assert_eq!(b.g().side, Side::Corp);
    assert!(b.game.menu(Runner).is_empty());
    assert_eq!(b.scored(), [b.pile[0]]);
    assert_eq!(b.g().runner.points, 2);
    b.game = resume(&b.game);
    b.choose(|a| a["answer"] == false);
    assert_eq!(b.g().side, Runner);
    assert!(b.hosted(1).is_empty());
    assert_eq!(b.g().runner.credits, 5);
    assert_eq!(b.g().runner.hand.len(), 1);
    assert_eq!(b.remaining(), b.pile[1..]);
}

// archivesQuick:150
#[test]
fn both_a_steal_price_and_a_free_steal_reaction_drop_queued_assignments() {
    for paid in [true, false] {
        let mut b = trial(
            &["film_critic", "cupellation"],
            &[
                if paid {
                    "napd_contract"
                } else {
                    "project_atlas"
                },
                "hedge_fund",
                "ice_wall",
            ],
            |p| {
                if !paid {
                    p["rig"].as_array_mut().unwrap().push("human_first".into());
                }
            },
        );
        assert_ne!(b.row(0)["archives"]["safe"], true);
        b.play(&[(0, None), (1, Some(1))]);
        let steal = b
            .menu()
            .into_iter()
            .find(|a| a["access"] == "steal")
            .unwrap();
        assert_eq!(steal["creditCost"], if paid { 4 } else { 0 });
        assert_eq!(b.g().runner.credits, 5);
        assert!(b.hosted(0).is_empty());
        b.choose(|a| a["access"] == "steal");
        assert_eq!(b.scored(), [b.pile[0]]);
        assert_eq!(b.g().runner.credits, if paid { 1 } else { 7 });
        assert!(b.hosted(1).is_empty());
        b.row(1);
        b.row(2);
    }
}

// archivesQuick:167
#[test]
fn a_purge_discards_unspent_assignments_and_new_hidden_cards_never_enter_the_quote() {
    let mut b = simple(
        &["heliamphora", "archives_interface"],
        &[
            "hedge_fund",
            "cyberdex_virus_suite",
            "project_atlas",
            "offworld_office",
        ],
    );
    assert_ne!(b.row(1)["archives"]["safe"], true);
    let plan = [(0, Some(1)), (1, None), (2, Some(0))];
    let stale = b.picks(&plan[2..]);
    b.play(&plan);
    let corp = board::view(&b.game, Side::Corp);
    assert_eq!(b.g().side, Side::Corp);
    assert_eq!(corp["focus"]["uid"], b.g().uid(b.pile[1]));
    assert!(b.removed(0));
    assert_eq!(b.count, 1);
    assert!(b.hosted(0).is_empty() && b.discarded(2));
    b.choose(|a| a["answer"] == true);
    let hidden: Vec<_> = b
        .menu()
        .into_iter()
        .filter(|a| a["pickPurpose"] == "access" && a["id"].is_null())
        .collect();
    assert_eq!(hidden.len(), 2);
    for a in hidden {
        assert!(a["archives"].is_null() && a["pickVerb"].is_null());
        b.reject(&json!({"quote":quote(&b.m,&b.game),"picks":[{"key":a["key"]}]}));
    }
    b.reject(&stale);
    assert_eq!(b.count, 1);
    assert!(b.discarded(2));
}

// archivesQuick:190
#[test]
fn manual_windows_or_a_single_access_limit_leave_each_answer_with_the_runner() {
    for hudson in [true, false] {
        let mut b = trial(&["heliamphora"], &["hedge_fund", "ice_wall"], |p| {
            if hudson {
                p["servers"][0]["ice"] = json!([{"id":"hudson_1_0","rezzed":true}]);
            } else {
                p["timing"] = json!({"runner":{"manualWindows":true}});
            }
        });
        if hudson {
            assert!(
                b.g()
                    .run
                    .as_ref()
                    .unwrap()
                    .run_effects()
                    .access_limit
                    .is_some()
            );
        }
        assert!(b.row(0)["archives"].is_null() && b.row(1)["archives"].is_null());
        b.reject(&b.picks(&[(0, None), (1, Some(0))]));
        assert_eq!(b.count, 0);
        let card = b.row(0)["card"].clone();
        b.choose(|a| a["card"] == card);
        b.choose(|a| a["answer"] == false);
        assert_eq!(b.count, 1);
        assert!(b.discarded(1) && b.hosted(0).is_empty());
    }
}

// archivesQuick:207
#[test]
fn esca_consumes_the_budget_for_a_later_assignment_exactly_once() {
    let mut b = trial(
        &["cupellation", "archives_interface"],
        &["esca", "ice_wall", "project_atlas"],
        |p| p["runner"]["credits"] = 1.into(),
    );
    b.play(&[(0, None), (1, Some(0))]);
    assert_eq!(b.g().runner.credits, 0);
    assert_eq!(b.count, 1);
    assert!(b.hosted(0).is_empty());
    assert!(!b.tools(1).iter().any(|t| t["uid"] == b.source(0)));
}

// archivesQuick:219
#[test]
fn an_unprompted_damage_draw_stops_the_plan_without_consuming_the_next_interface() {
    let mut b = trial(
        &["archives_interface"],
        &["shock", "project_atlas", "hedge_fund"],
        |p| p["runner"]["hand"] = json!(["ive_had_worse"]),
    );
    let before: Vec<_> = b.g().runner.deck.iter().map(|p| p.uid).collect();
    b.play(&[(0, None), (1, Some(0))]);
    assert_eq!(
        b.g().runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>(),
        before
    );
    assert!(
        b.g()
            .runner
            .discard
            .iter()
            .any(|p| p.id.name() == "ive_had_worse")
    );
    assert_eq!(b.count, 1);
    assert!(b.discarded(1));
    assert_eq!(b.tool_uids(1), [b.source(0)]);
}

// archivesQuick:234
#[test]
fn wendigos_lock_is_per_copy_and_cannot_be_overridden_by_an_assignment() {
    let mut b = trial(
        &["cupellation", "cupellation"],
        &["ice_wall", "hedge_fund"],
        |p| p["servers"][0]["ice"] = json!([{"id":"wendigo","rezzed":true}]),
    );
    assert_eq!(b.tool_uids(0), [b.source(1)]);
    b.reject(&b.picks(&[(0, Some(0))]));
    assert_eq!(b.count, 0);
    b.play(&[(0, Some(1))]);
    assert_eq!(b.hosted(1), [b.pile[0]]);
    assert_eq!(b.g().runner.credits, 4);
}

// archivesQuick:246
#[test]
fn manual_payment_stops_before_using_the_pool_or_ghost_runners_credits() {
    let mut b = trial(
        &["cupellation", "ghost_runner", "film_critic"],
        &["ice_wall", "offworld_office", "project_atlas"],
        |p| {
            p["rig"][1] = json!({"id":"ghost_runner","counters":{"credit":3}});
            p["timing"] = json!({"runner":{"stops":{"payment":"always"}}});
        },
    );
    b.play(&[(0, Some(0)), (1, Some(2))]);
    assert_eq!(board::view(&b.game, Runner)["funding"]["cost"], 1);
    assert_eq!(b.g().piece(b.rig[1]).unwrap().credits, 3);
    assert_eq!(b.g().runner.credits, 5);
    assert_eq!(b.count, 1);
    assert!(b.hosted(0).is_empty() && b.hosted(2).is_empty());
}
