//! tests/engine/turnDiscard.test.ts. Include actual journal projection and
//! cold recovery of incomplete selections as well as atomic bundled answers.
use super::*;
use trace7_live::manual::Side;

fn open(actor: Side, rig: Value, servers: Value, damage: u8) -> Table {
    let initial = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":actor.name(),"clicks":0,
        "corp":{"identity":"weyland_consortium_built_to_last","credits":8,
           "hand":["palisade","hedge_fund","palisade","offworld_office","hedge_fund","hedge_fund","palisade"],
           "deck":["ice_wall","hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":5,
           "hand":["cleaver","sure_gamble","overclock","cleaver","overclock","sure_gamble","cleaver"],
           "deck":["sure_gamble","overclock"]},
        "servers":servers,"rig":rig,
    }));
    let mut g = initial.game.trusted_game().clone();
    g.objective = None;
    g.phase = trace7_live::manual::Phase::Action;
    g.active = actor;
    g.side = actor;
    g.runner.core = damage;
    if !g.rig.is_empty() {
        g.runner.hand.truncate(6);
    }
    Table::new(ManualMatch::opened(g))
}

fn confirm(t: &mut Table, a: Action, ids: &[String]) {
    t.commit(a, binding(&t.game), |game, side, i| {
        game.apply_discards(side, game.revision(), i, ids).unwrap()
    })
}

fn reject(t: &mut Table, a: &Action, ids: &[String]) {
    let game = &mut t.game;
    let actor = game.trusted_game().side;
    let i = game
        .menu(actor)
        .iter()
        .position(|option| option == a)
        .unwrap();
    let rev = game.revision();
    let before = game.view(actor).unwrap();
    assert!(game.apply_discards(actor, rev, i, ids).is_err(), "{ids:?}");
    assert_eq!(game.revision(), rev);
    assert_eq!(before, game.view(actor).unwrap());
}

#[test]
fn an_ordered_discard_rejects_incomplete_and_duplicate_handles_and_protects_the_hand() {
    for side in [Corp, Runner] {
        let mut t = open(side, json!([]), json!([]), 0);
        let g = t.game.trusted_game();
        let end = Action::EndTurn;
        assert_eq!(view::action(g, &end)["discardCount"], 2);
        let hand = &g.player(side).hand;
        let ids = [g.handle(&hand[6]), g.handle(&hand[1])];
        let names = [hand[6].id, hand[1].id];
        let kept = hand
            .iter()
            .filter(|p| !ids.contains(&g.handle(p)))
            .map(|p| p.uid)
            .collect::<Vec<_>>();
        let [a, b] = ids.clone();
        let other = g.handle(&hand[0]);
        for invalid in [
            vec![],
            vec![a.clone()],
            vec![a.clone(), a.clone()],
            vec![a.clone(), "missing".into()],
            vec![a, b, other],
        ] {
            reject(&mut t, &end, &invalid);
        }
        confirm(&mut t, end, &ids);
        let p = t.game.trusted_game().player(side);
        assert_eq!(p.hand.iter().map(|p| p.uid).collect::<Vec<_>>(), kept);
        assert_eq!(p.discard.iter().map(|p| p.id).collect::<Vec<_>>(), names);
        assert!(p.discard.iter().all(|p| p.faceup == (side == Runner)));
        for viewer in ["corp", "runner", "public", "omni"] {
            let transfers = history(&t, viewer, "events")
                .into_iter()
                .filter(|e| {
                    e["kind"] == "transfer" && e["from"] == "hand" && e["destination"] == "discard"
                })
                .collect::<Vec<_>>();
            assert_eq!(transfers.len(), 2, "{viewer} {transfers:?}");
            for (i, e) in transfers.iter().enumerate() {
                assert_eq!(
                    e["handUid"].as_str(),
                    (viewer == side.name() || viewer == "omni").then_some(ids[i].as_str()),
                    "{viewer} {e}"
                );
                assert_eq!(
                    e["id"].as_str(),
                    (side == Runner).then_some(names[i].name())
                );
            }
        }
    }
}

#[test]
fn only_a_zero_grip_limit_offers_the_whole_hand_before_ending_the_turn() {
    for damage in [5, 6] {
        let mut t = open(Runner, json!([]), json!([]), damage);
        let g = t.game.trusted_game();
        let ids: Vec<_> = g.runner.hand.iter().map(|p| g.handle(p)).collect();
        let end = Action::EndTurn;
        let offer = view::action(g, &end);
        if damage == 5 {
            assert_eq!(offer["discardCount"], ids.len());
            confirm(&mut t, end, &ids);
            let g = t.game.trusted_game();
            assert!(g.winner.is_none());
            assert!(g.runner.hand.is_empty());
            assert_eq!(g.runner.discard.len(), ids.len());
        } else {
            assert!(offer.get("discardCount").is_none());
            reject(&mut t, &end, &ids);
            t.apply(end);
            let g = t.game.trusted_game();
            assert_eq!(g.winner, Some(Corp));
            assert_eq!(g.reason.as_deref(), Some("flatline"));
            assert_eq!(g.runner.hand.len(), ids.len());
            assert!(g.runner.discard.is_empty());
        }
    }
}

#[test]
fn a_phase_end_install_must_finish_before_the_reduced_discard_is_quoted() {
    let mut t = open(
        Corp,
        json!([]),
        json!([{"id":"hq","root":[{"id":"mercia_b4ll4rd","rezzed":true}]}]),
        0,
    );
    let g = t.game.trusted_game();
    assert!(view::action(g, &Action::EndTurn)["discardCount"].is_null());
    let ids = g
        .corp
        .hand
        .iter()
        .take(2)
        .map(|p| g.handle(p))
        .collect::<Vec<_>>();
    reject(&mut t, &Action::EndTurn, &ids);
    t.apply(Action::EndTurn);
    let args = &t.last()[Corp as usize]["promptMessage"]["args"];
    assert_eq!(args["0"], 1);
    assert_eq!(args["1"]["key"], "@card");
    assert_eq!(args["1"]["args"]["0"], "Mercia");
    for (field, value) in [
        ("id", "palisade"),
        ("server", "hq"),
        ("id", "offworld_office"),
    ] {
        let g = t.game.trusted_game();
        let options = t.game.menu(Corp);
        let action = options
            .iter()
            .find(|a| view::action(g, a)[field] == value)
            .unwrap_or_else(|| panic!("{field}={value} {options:?}"))
            .clone();
        if value == "offworld_office" {
            let a = view::action(g, &action);
            assert_eq!(a["discardCount"], 1);
            confirm(&mut t, action, &[a["card"].as_str().unwrap().to_owned()]);
        } else {
            t.apply(action);
        }
    }
    let p = &t.game.trusted_game().corp;
    assert_eq!(p.hand.len(), 5);
    assert_eq!(
        p.discard.iter().map(|p| p.id.name()).collect::<Vec<_>>(),
        ["offworld_office"]
    );
}

#[test]
fn partial_picks_are_locked_without_publishing_any_transfer_until_the_modified_limit_is_met() {
    let mut t = open(Runner, json!([]), json!([]), 1);
    t.apply(Action::EndTurn);
    let hand = t.game.trusted_game().runner.hand.clone();
    let chosen = [0, 3, 1].map(|i| hand[i].uid);
    t.apply(Action::Discard(chosen[0]));
    let g = t.game.trusted_game();
    let action = Action::Discard(chosen[1]);
    assert_eq!(view::action(g, &action)["discardCount"], 2);
    assert!(g.runner.discard.is_empty());
    assert!(
        !history(&t, "corp", "events")
            .iter()
            .any(|e| e["kind"] == "transfer" && e["destination"] == "discard")
    );
    let [first, next, last] = chosen.map(|uid| g.uid(uid));
    reject(&mut t, &action, &[next.clone(), first]);
    reject(&mut t, &action, &[last.clone(), next.clone()]);
    confirm(&mut t, action, &[next, last]);
    let p = &t.game.trusted_game().runner;
    assert_eq!(p.discard.iter().map(|p| p.uid).collect::<Vec<_>>(), chosen);
    assert_eq!(p.hand.len(), 4);
}

#[test]
fn completing_a_discard_still_allows_a_draw_in_the_end_window() {
    let mut t = open(Runner, json!(["stoneship_chart_room"]), json!([]), 0);
    let g = t.game.trusted_game();
    let id = g.handle(&g.runner.hand[0]);
    let source = g.rig[0].uid;
    confirm(&mut t, Action::EndTurn, &[id]);
    let g = t.game.trusted_game();
    assert_eq!(g.window(), Some("end-window"));
    assert_eq!(g.runner.hand.len(), 5);
    t.choose(|a| matches!(a,Action::Ability{uid,..} if *uid==source));
    assert_eq!(t.game.trusted_game().runner.hand.len(), 7);
}
