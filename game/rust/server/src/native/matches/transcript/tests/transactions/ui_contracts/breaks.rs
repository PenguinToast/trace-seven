use super::*;

fn reach(ice: &str, rig: Value, protect: bool) -> Table {
    let mut data = setup(Runner);
    data["runner"]["credits"] = 5.into();
    data["clicks"] = 3.into();
    data["rig"] = rig;
    let root = if protect {
        json!([{"id":"tyrs_hand","rezzed":true}])
    } else {
        json!([])
    };
    data["servers"] = json!([{"id":"hq","ice":[ice],"root":root}]);
    let mut t = Table::position(data);
    t.step(Action::Run("hq".into()));
    until(&mut t, |t| {
        t.game.trusted_game().side == Runner
            && t.game.trusted_game().phase_name() == "encounter-ice"
    });
    t
}

fn select(t: &mut Table, pick: impl Fn(&Value) -> bool, row: usize) {
    let offers = menu(t);
    let i = offers
        .iter()
        .position(pick)
        .unwrap_or_else(|| panic!("{offers:?}"));
    let g = t.game.trusted_game();
    let run = g.run.as_ref().unwrap();
    let ice = g.uid(run.ice.unwrap());
    let ids = [g.row_handle(run.row_id(row).unwrap())];
    t.submit(
        t.game.menu(Runner)[i].clone(),
        binding(&t.game),
        Some((&ice, &ids)),
    );
}
fn broken(t: &Table) -> Vec<bool> {
    t.game
        .trusted_game()
        .run
        .as_ref()
        .unwrap()
        .subs
        .iter()
        .map(|s| s.broken)
        .collect()
}

fn protect(t: &mut Table, row: Option<u64>) {
    let offers = menu(t);
    assert_eq!(t.game.trusted_game().side, Corp);
    assert!(
        offers.iter().any(|a| a["protectSub"].is_number()),
        "{offers:?}"
    );
    choose(t, |a| a["protectSub"].as_u64() == row)
}

#[test]
fn preventing_the_second_e3_break_does_not_refund_its_credit() {
    for prevent in [true, false] {
        let mut t = reach("ansel_1_0", json!(["e3_feedback_implants"]), true);
        select(&mut t, |a| a["breakQuote"].is_object(), 0);
        protect(&mut t, None);
        let balance = t.game.trusted_game().runner.credits;
        select(&mut t, |a| a["paidSub"].is_object(), 1);
        protect(&mut t, prevent.then_some(1));
        assert_eq!(t.game.trusted_game().runner.credits, balance - 1);
        assert_eq!(broken(&t), [true, !prevent, false]);
    }
}

#[test]
fn choosing_one_of_two_hooks_keeps_the_source_and_exact_protection_rows_after_trash() {
    for prevent in [false, true] {
        let mut t = reach(
            "heimdall_1_0",
            json!(["grappling_hook", "grappling_hook"]),
            true,
        );
        let g = t.game.trusted_game();
        let [spare, tool] = [g.rig[0].uid, g.rig[1].uid];
        let uid = g.uid(tool);
        let options = menu(&t);
        let choices = options
            .iter()
            .filter(|a| a["exceptSub"].is_number())
            .collect::<Vec<_>>();
        assert_eq!(
            choices.iter().filter(|a| a["exceptSub"] == 1).count(),
            2,
            "{options:?}"
        );
        // The browser derives exact break sets from exceptSub for this family.
        for card in [g.uid(spare), uid.clone()] {
            let mut except = choices
                .iter()
                .filter(|a| a["card"] == card)
                .map(|a| a["exceptSub"].as_u64().unwrap())
                .collect::<Vec<_>>();
            except.sort_unstable();
            assert_eq!(except, [0, 1, 2]);
        }
        choose(&mut t, |a| a["card"] == uid && a["exceptSub"] == 1);
        let g = t.game.trusted_game();
        assert!(g.runner.discard.iter().any(|p| p.uid == tool));
        assert!(g.rig.iter().any(|p| p.uid == spare));
        assert_eq!(t.last()[0]["focus"]["id"], "tyrs_hand");
        let offers = menu(&t);
        let rows = offers
            .iter()
            .filter_map(|a| {
                a["protectSub"].as_u64().inspect(|_| {
                    assert_eq!(a["breakingCard"], uid);
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(rows, [0, 2]);
        protect(&mut t, prevent.then_some(2));
        assert_eq!(broken(&t), [true, false, !prevent]);
        if prevent {
            assert!(
                t.game
                    .trusted_game()
                    .corp
                    .discard
                    .iter()
                    .any(|p| p.id.name() == "tyrs_hand")
            );
        } else {
            let offers = menu(&t);
            // The client collapses identical complementary selections. Both
            // already-broken exceptions stay available for the card picker.
            let mut exceptions = offers
                .iter()
                .filter(|a| a["card"] == t.game.trusted_game().uid(spare))
                .filter_map(|a| a["exceptSub"].as_u64())
                .collect::<Vec<_>>();
            exceptions.sort_unstable();
            assert_eq!(exceptions, [0, 2]);
        }
    }
}

#[test]
fn street_magic_firing_keys_distinguish_identical_rows_even_after_the_order_is_resumed() {
    let mut t = reach("heimdall_1_0", json!(["street_magic"]), false);
    until(&mut t, |t| {
        menu(t).iter().any(|a| a["orderSub"].is_number())
    });
    let offers = menu(&t);
    let row = |i: u64| offers.iter().find(|a| a["orderSub"] == i).unwrap();
    assert_eq!(row(1)["labelMessage"], row(2)["labelMessage"]);
    assert_ne!(row(1)["key"], row(2)["key"]);
    choose(&mut t, |a| a["orderSub"] == 1);
    assert_eq!(
        menu(&t)
            .into_iter()
            .filter_map(|a| a["orderSub"].as_u64())
            .collect::<Vec<_>>(),
        [0, 2]
    );
    // Ordering a damage row after the stop does not resolve that damage.
    let grip = t.game.trusted_game().runner.hand.len();
    let moves = crate::native::matches::timeline::Decision::recorded_details(&t.game, Runner);
    assert_eq!(moves.len(), 2);
    for number in [1, 3] {
        let movement = moves.iter().find(|m| m["amount"] == number).unwrap();
        assert_eq!(movement["mode"], "order");
        assert_eq!(movement["source"]["id"], "heimdall_1_0");
        assert!(movement.get("effect").is_none());
    }
    choose(&mut t, |a| a["orderSub"] == 0);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.hand.len(), grip);
    assert!(g.run.is_none() && g.this_turn.successful.is_empty());
}

#[test]
fn a_signed_hook_keeps_one_trash_through_draw_exception_and_protection() {
    for smart in [false, true] {
        let mut data = setup(Runner);
        data["runner"]["deck"] = json!(["diesel", "sure_gamble", "corroder"]);
        data["rig"] = json!(["grappling_hook", "reaver", "the_class_act"]);
        data["servers"] = json!([{
            "id":"hq", "ice":["heimdall_1_0"],
            "root":[{"id":"tyrs_hand","rezzed":true},{"id":"warden_fatuma","rezzed":true}]
        }]);
        let mut t = Table::position(data);
        if smart {
            t.smart();
        }
        t.step(Action::Run("hq".into()));
        choose(&mut t, |a| a["exceptSub"] == 0);
        let g = t.game.trusted_game();
        let hook = g
            .runner
            .discard
            .iter()
            .find(|p| p.id.name() == "grappling_hook")
            .unwrap()
            .uid;
        let draw = Action::Select(g.runner.deck[0].uid);
        assert!(g.has_paid_exception());
        assert_eq!(broken(&t), [false; 4]);
        let mut changed = g.clone();

        // With no intervening change the exception still applies after
        // the private draw, with no second Runner decision before protection.
        t.step(draw.clone());
        assert!(!t.game.trusted_game().has_paid_exception());
        protect(&mut t, Some(1));
        assert_eq!(broken(&t), [false, false, true, true]);

        // Isolate a grant disappearing during that same pause. Start a
        // separate fixture so this mutation is never a recorded player move.
        changed.generation = 0;
        changed
            .servers
            .iter_mut()
            .flat_map(|s| &mut s.root)
            .find(|p| p.id.name() == "warden_fatuma")
            .unwrap()
            .rezzed = false;
        let mut t = Table::new(ManualMatch::opened(changed));
        if smart {
            t.smart();
        }
        t.step(draw);
        assert!(t.game.trusted_game().has_paid_exception());
        assert!(board::menu(&signed(&t), &t.game, Corp).is_empty());
        let mut options = menu(&t);
        assert_eq!(options.len(), 3, "{options:?}");
        assert!(options.iter().all(|a| a["kind"] == "choice"
            && a["card"].is_null()
            && a["exceptSub"].is_null()
            && a["terms"].is_null()));
        options.reverse();
        let choice = options
            .iter()
            .find(|a| a["labelMessage"]["args"]["effect"]["args"]["0"] == 3)
            .unwrap();
        choose(&mut t, |a| a["key"] == choice["key"]);
        assert!(!t.game.trusted_game().has_paid_exception());
        protect(&mut t, Some(0));
        let g = t.game.trusted_game();
        assert_eq!(broken(&t), [false, true, false]);
        assert_eq!(g.runner.discard.iter().filter(|p| p.uid == hook).count(), 1);
        assert_eq!(g.run.as_ref().unwrap().subs[1].by, Some(hook));
    }
}
