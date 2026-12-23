use super::*;
use crate::native::matches::playback::messages::english;

fn hand(cards: &[&str]) -> Table {
    let mut t = table(
        "runner",
        json!({"hand":["project_atlas"],"credits":5}),
        json!({"hand":cards,"credits":16}),
        json!([]),
    );
    edit(&mut t, |g| g.runner.clicks = 4);
    t
}

fn play(t: &mut Table, print: &str) {
    let uid = t
        .game
        .trusted_game()
        .runner
        .hand
        .iter()
        .find(|p| p.id.name() == print)
        .unwrap()
        .uid;
    t.choose(|a| matches!(a,Action::Play{uid:p,..}|Action::Install{uid:p,..} if *p==uid));
}

fn offers(t: &mut Table) -> Vec<(Action, Value)> {
    for _ in 0..16 {
        let g = t.game.trusted_game();
        let menu = t.game.menu(g.side);
        let rows = view::action_offers(g, menu);
        if rows
            .iter()
            .any(|r| r["amountOffer"].is_object() || r["mode"].is_number())
        {
            return menu.iter().cloned().zip(rows).collect();
        }
        assert!(menu.contains(&Action::Continue), "{menu:?} {rows:?}");
        t.apply(Action::Continue);
    }
    panic!("Amount prompt not reached");
}

fn amount(rows: &[(Action, Value)], n: i16) -> &(Action, Value) {
    rows.iter()
        .find(|(_, r)| r["amountOffer"]["value"] == n || r["mode"] == n)
        .unwrap_or_else(|| panic!("No {n} in {rows:?}"))
}

#[test]
fn wanton_keeps_breaching_separate_from_spending_zero_and_from_an_excess_spend() {
    for spend in [None, Some(0), Some(1), Some(3)] {
        let mut t = hand(&["wanton_destruction"]);
        play(&mut t, "wanton_destruction");
        let options = offers(&mut t);
        let (_, one) = amount(&options, 1);
        assert_eq!(one["amountOffer"]["preferred"], true);
        let g = t.game.trusted_game();
        let mut reversed = g.actions();
        reversed.reverse();
        for (action, row) in reversed.iter().zip(view::action_offers(g, &reversed)) {
            assert_eq!(options.iter().find(|(a, _)| a == action).unwrap().1, row);
        }
        if let Some(n) = spend {
            let (action, row) = amount(&options, n);
            let quote = &row["amountOffer"];
            assert_eq!(quote["replaces"], true);
            let preview = english(&quote["preview"]).unwrap();
            assert!(
                preview.contains(&format!("{n}[click]"))
                    && preview.contains(&format!("Trash {}", n.min(1)))
            );
            t.apply(action.clone());
            let g = t.game.trusted_game();
            assert_eq!(g.runner.clicks, 3 - n as u8);
            assert_eq!(g.corp.hand.len(), usize::from(n == 0));
            assert!(g.runner.scored.is_empty());
        } else {
            let replacements = options
                .iter()
                .filter(|(_, v)| v["amountOffer"].is_null())
                .collect::<Vec<_>>();
            assert_eq!(replacements.len(), 1);
            t.apply(replacements[0].0.clone());
            t.step(Action::Encounter(RunChoice::Steal));
            assert_eq!(
                t.game.trusted_game().runner.scored[0].id.name(),
                "project_atlas"
            );
        }
    }
}

#[test]
fn a_restricted_wager_excludes_two_and_keeps_the_unsettled_bid_private() {
    let mut t = hand(&["government_investigations", "push_your_luck"]);
    play(&mut t, "government_investigations");
    play(&mut t, "push_your_luck");
    let bids = offers(&mut t);
    assert_eq!(
        bids.iter()
            .take(3)
            .map(|(_, r)| r["amountOffer"]["value"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        [0, 1, 3]
    );
    assert!(
        bids.iter()
            .all(|(_, r)| r["amountOffer"]["deliberate"] == true)
    );
    let (action, row) = amount(&bids, 3);
    assert_eq!(
        english(&row["amountOffer"]["preview"]).unwrap(),
        "Pay 3₡ · Odd"
    );
    let before = t.game.trusted_game().runner.credits;
    t.apply(action.clone());
    assert_eq!(t.game.trusted_game().runner.credits, before);
    assert_eq!(t.last()[0]["runner"]["credits"], before);
    assert!(
        t.last()[0]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r.get("amountOffer").is_none())
    );
    t.step(Action::Answer(false));
    assert_eq!(t.game.trusted_game().runner.credits, before + 3);
}

#[test]
fn a_variable_install_quotes_the_discount_separately_and_zero_trashes_the_resource() {
    for n in [0, 3, 5] {
        let mut t = hand(&["career_fair", "angel_arena"]);
        play(&mut t, "career_fair");
        let options = offers(&mut t);
        let before = t.game.trusted_game().runner.credits;
        let (action, row) = amount(&options, n);
        let pay = (n - 3).max(0);
        assert_eq!(row["amountOffer"]["pay"], pay);
        assert_eq!(
            english(&amount(&options, 0).1["amountOffer"]["preview"]).unwrap(),
            "Trash this card · Pay 0₡"
        );
        assert_eq!(
            options
                .iter()
                .filter(|(_, v)| v["amountOffer"]["pay"] == 0)
                .count(),
            4
        );
        t.apply(action.clone());
        let g = t.game.trusted_game();
        assert_eq!(g.runner.credits, before - pay);
        assert_eq!(g.rig.first().map(|p| p.power), (n > 0).then_some(n));
        assert_eq!(
            g.runner
                .discard
                .iter()
                .any(|p| p.id.name() == "angel_arena"),
            n == 0
        );
    }
}

#[test]
fn a_refill_suggestion_respects_stack_size_credits_and_free_counters_then_refills_on_expiry() {
    for (stack, pool, discount, refill) in
        [(8, 12, 0, 5), (2, 12, 0, 2), (8, 4, 0, 4), (8, 12, 3, 3)]
    {
        let hand = if discount == 0 {
            vec!["bug_out_bag"]
        } else {
            vec!["career_fair", "bug_out_bag"]
        };
        let mut t = table(
            "runner",
            json!({}),
            json!({"hand":hand,"deck":vec!["sure_gamble";stack],"credits":pool}),
            json!([]),
        );
        play(&mut t, hand[0]);
        let options = offers(&mut t);
        let (action, row) = amount(&options, refill);
        if discount == 0 {
            assert_eq!(row["amountOffer"]["preferred"], true);
        } else {
            assert_eq!(
                options
                    .iter()
                    .filter(|(_, v)| v["amountOffer"]["pay"] == 0)
                    .count(),
                4
            );
        }
        t.apply(action.clone());
        let g = t.game.trusted_game();
        assert_eq!(g.rig[0].power, refill);
        assert_eq!(g.runner.credits, pool - refill + discount);
        while t.game.trusted_game().runner.clicks > 0 {
            t.step(Action::Credit);
        }
        t.step(Action::EndTurn);
        for _ in 0..12 {
            if t.game.trusted_game().rig.is_empty() {
                break;
            }
            t.step(Action::Continue);
        }
        let g = t.game.trusted_game();
        assert_eq!(g.runner.hand.len(), refill as usize);
        assert!(
            g.runner
                .discard
                .iter()
                .any(|p| p.id.name() == "bug_out_bag")
        );
    }
}

#[test]
fn tag_prevention_only_suggests_an_affordable_complete_block_in_a_long_menu() {
    for (incoming, pool, tags, preferred) in
        [(6, 12, 0, 6), (6, 10, 0, 0), (6, 12, 1, 0), (4, 8, 0, 0)]
    {
        let mut t = table(
            "corp",
            json!({}),
            json!({"credits":pool,"tags":tags,"rig":["new_angeles_city_hall"]}),
            json!([]),
        );
        edit(&mut t, |g| {
            g.begin_recording();
            g.effects(Corp, g.corp.identity.uid, &[Effect::Tag(incoming)])
                .unwrap();
        });
        t.apply(Action::Continue);
        let options = offers(&mut t);
        let picks = options
            .iter()
            .filter(|(_, r)| r["amountOffer"]["preferred"] == true)
            .collect::<Vec<_>>();
        assert_eq!(
            picks.len(),
            usize::from(preferred != 0),
            "{incoming} {pool} {tags} {picks:?}"
        );
        assert_eq!(t.last()[1]["focus"]["id"], "new_angeles_city_hall");
        let pick = amount(&options, preferred);
        if preferred != 0 {
            assert_eq!(picks[0], pick);
        }
        t.apply(pick.0.clone());
        let g = t.game.trusted_game();
        assert_eq!(g.runner.credits, pool - 2 * preferred);
        assert_eq!(
            g.runner.tags,
            tags + incoming - u16::try_from(preferred).unwrap()
        );
    }
}

#[test]
fn the_expend_split_offers_the_installation_share_without_using_the_rez_discount_twice() {
    for n in [0, 2] {
        let mut t = table(
            "corp",
            json!({"hand":["eminent_domain","palisade"]}),
            json!({}),
            json!([{"id":"hq","ice":["ping","ice_wall"]}]),
        );
        t.game.set_manual_funding([true, false]);
        let ice = t.game.trusted_game().corp.hand[1].uid;
        choose(&mut t, |r| r["kind"] == "expend");
        if t.game.menu(Corp).contains(&Action::Select(ice)) {
            t.apply(Action::Select(ice));
        }
        t.choose(|a| matches!(a,Action::Install{uid, server:Some(s),..} if *uid==ice&&s=="hq"));
        t.step(Action::Answer(false));
        let options = offers(&mut t);
        assert_eq!(amount(&options, 2).1["amountOffer"]["preferred"], true);
        t.apply(amount(&options, n).0.clone());
        until_action(&mut t);
        let g = t.game.trusted_game();
        assert!(
            g.server("hq")
                .unwrap()
                .ice
                .iter()
                .any(|p| p.uid == ice && p.rezzed)
        );
        assert_eq!(g.corp.credits, 20 - 1 - (2 - n));
    }
}

#[test]
fn vamp_caps_the_loss_and_charges_a_tag_only_for_positive_spending() {
    for n in [0, 9] {
        let mut t = hand(&["vamp"]);
        play(&mut t, "vamp");
        let options = offers(&mut t);
        let (action, row) = amount(&options, n);
        let before = t.game.trusted_game().runner.credits;
        let preview = english(&row["amountOffer"]["preview"]).unwrap();
        assert_eq!(row["amountOffer"]["replaces"], true);
        assert_eq!(preview.contains("Take 1 tag"), n > 0);
        if n != 0 {
            assert!(preview.contains("Corp loses 5₡"), "{preview}");
        }
        t.apply(action.clone());
        let g = t.game.trusted_game();
        assert_eq!(g.runner.credits, before - n);
        assert_eq!(g.runner.tags, u16::from(n > 0));
        assert_eq!(g.corp.credits, (5 - n).max(0));
    }
}

#[test]
fn rewiring_suggests_grip_size_then_draws_once_and_returns_only_the_selected_grip() {
    let mut t = table(
        "corp",
        json!({}),
        json!({"hand":["diesel","sure_gamble"],"deck":["corroder"]}),
        json!([{"id":"remote1","root":[{"id":"brain_rewiring","counters":{"advancement":5}}]}]),
    );
    let g = t.game.trusted_game();
    let grip = g.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>();
    let agenda = g.server("remote1").unwrap().root[0].uid;
    t.step(Action::Score(agenda));
    let options = offers(&mut t);
    let (action, row) = amount(&options, 2);
    assert_eq!(row["amountOffer"]["preferred"], true);
    assert_eq!(
        english(&row["amountOffer"]["preview"]).unwrap(),
        "Pay 2₡ · Runner draws 1 card"
    );
    t.apply(action.clone());
    let g = t.game.trusted_game();
    assert_eq!(g.corp.credits, 18);
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.runner.hand[0].id.name(), "corroder");
    assert_eq!(g.runner.deck.len(), 2);
    assert!(g.runner.deck.iter().all(|p| grip.contains(&p.uid)));
}
