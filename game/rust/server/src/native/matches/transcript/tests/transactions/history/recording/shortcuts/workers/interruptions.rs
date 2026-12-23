//! Interruptions at payment, bid and target consent boundaries. Every answer
//! crosses the real dispatch, SQL transaction and authenticated recovery path.
use super::saves::{expect, image};
use super::*;
use crate::native::matches::transcript::tests::transactions::{
    Table, continuations::ice_layout, interactions::through,
};
use trace7_rules::{Game, run::Window};

const SMC: &str = "self_modifying_code";

fn smc() -> ManualMatch {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":8},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":3,"deck":["mantle"]},
        "rig":[{"id":"mantle","counters":{"credit":1}},{"id":"mantle","counters":{"credit":1}},SMC]
    }))
    .unwrap();
    game.set_manual_funding([true; 2]);
    for _ in 0..8 {
        let seat = game.trusted_game().side;
        let menu = game.menu(seat);
        let i = menu
            .iter()
            .position(|a| matches!(a, Action::Ability { .. }))
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap();
        game.apply(seat, game.revision(), i).unwrap();
        if game.trusted_game().funding.is_some() {
            return game;
        }
    }
    panic!("SMC did not open a payment")
}

fn pending(print: &str) -> ManualMatch {
    if print == SMC {
        return smc();
    }
    let mut t = Table::position(ice_layout(print, json!(["mantle", "mantle"]), json!([])));
    t.step(Action::Run("hq".into()));
    through(&mut t, |g| {
        if print == "konjin" {
            g.actions().contains(&Action::Bid(0))
        } else {
            g.run
                .as_ref()
                .is_some_and(|r| r.phase == Window::SelectTrash)
        }
    });
    t.game
}

async fn interrupted(db: &mut Client, print: &str) -> Session {
    let mut seats = matches::test_seats();
    for n in ["corp", "runner"] {
        seats[n]["deck"]["format"] = "puzzle".into();
    }
    let game = pending(print);
    Session::insert(
        db,
        "puzzle/quoted",
        game,
        json!({"seats":seats}),
        Timing::manual(),
    )
    .await
}

async fn on_other_node(s: &Session, peer: &Peer, node: &testdb::Node) -> Value {
    Match::forget_cached_heads(&s.0);
    s.watch(&node.resume(peer)).await
}

async fn one(s: &Session, p: &Peer, n: i16) {
    pick(s, p, |v| v["mode"] == n).await;
}

fn assert_trashed(before: &Value, after: &Value) {
    assert_eq!(
        after["view"]["corp"]["credits"],
        before["view"]["corp"]["credits"].as_i64().unwrap() + 3
    );
    assert_eq!(after["view"]["rig"].as_array().unwrap().len(), 1);
    assert_eq!(after["view"]["rig"][0]["uid"], actions(before)[1]["card"]);
}

// interruptedSaves:45
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn sealed_zero_bid_survives_handoff_and_discloses_both_amounts_only_after_the_reply() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = interrupted(&mut db, "konjin").await;
        let public_question = s.watch(&c).await["view"]["psiBid"].clone();
        assert_eq!(public_question["id"], "konjin");
        one(&s, &c, 0).await;
        let before = s.watch(&r).await;
        let handoff = on_other_node(&s, &r, &right).await;
        assert_eq!(actions(&handoff), actions(&before));
        assert_eq!(handoff["view"]["psiBid"], public_question);
        assert!(
            handoff["view"]["events"]
                .as_array()
                .is_none_or(|events| events.iter().all(|event| event["kind"] != "psi"))
        );
        one(&s, &right.resume(&r), 1).await;
        let after = s.watch(&r).await;
        let events = after["view"]["events"].as_array().unwrap();
        assert_eq!(
            events
                .iter()
                .filter(|e| e["kind"] == "psi")
                .map(|e| json!([e["corp"], e["runner"]]))
                .collect::<Vec<_>>(),
            [json!([0, 1])]
        );
        assert_eq!(
            after["view"]["runner"]["credits"],
            before["view"]["runner"]["credits"].as_i64().unwrap() - 1
        );
        s.act(&c, "concede").await;
        for (p, seat) in [(&c, "corp"), (&r, "runner")] {
            let replay = p
                .send(
                    "replay",
                    json!({"match":s.0,"formatVersion":3,"perspective":seat}),
                )
                .await;
            let movement = &replay["steps"][1]["move"];
            if seat == "corp" {
                assert_eq!(movement["kind"], "bid");
                assert_eq!(movement["credits"], 0);
            } else {
                assert_eq!(movement, &json!({"kind":"private","actor":"corp"}));
            }
        }
    })
    .await;
}

// interruptedSaves:66
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn preflight_and_reopen_a_finished_game_at_the_original_trash_target_picker() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let s = interrupted(&mut db, "tyr").await;
        let before = s.watch(&c).await;
        assert_eq!(actions(&before).len(), 2);
        s.act(&c, "concede").await;
        seed_version(&db, &s).await;
        expect(&mut db, 1, 0, 0).await;
        Match::forget_cached_heads(&s.0);
        let peer = right.resume(&c);
        rewind(&s, &peer, 0).await;
        let offered = s.watch(&peer).await;
        crate::native::testdb::fresh_offer(&offered["view"], &before["view"]);
        command(&s, &peer, actions(&offered)[0]["key"].as_str().unwrap()).await;
        assert_trashed(&offered, &s.watch(&peer).await);
    })
    .await;
}

async fn attempt(s: &Session, p: &Peer, before: &Value, action: &Value) -> bool {
    p.request(
        "move",
        s.stamp(before, json!({"key": action["key"]})),
        &matches::random::<18>().unwrap(),
    )
    .await
    .is_ok()
}

async fn replace_opening(db: &mut Client, s: &Session, mutate: impl FnOnce(&mut Game)) -> Vec<u8> {
    let old = frame(db, s, 0).await.1;
    let m: Match = serde_json::from_value(solo::saved(db, s).await).unwrap();
    let tx = db.transaction().await.unwrap();
    let bad = m.conflicting_opening(&tx, mutate).await;
    tx.rollback().await.unwrap();
    overwrite(db, s, 0, &bad).await;
    old
}

// interruptedSaves:86
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_warm_writer_rejects_a_contradictory_payment_without_an_assignment_then_retries_once() {
    testdb::replicas(|mut db, left, right| async move {
        let r = left.peer("second").await;
        let s = interrupted(&mut db, SMC).await;
        let before = s.watch(&r).await;
        let debit = offer(&before, |a| a["mode"] == 1);
        let old = replace_opening(&mut db, &s, |g| g.funding.as_mut().unwrap().cost = 3).await;
        let bad = image(&db).await;
        assert!(!attempt(&s, &r, &before, debit).await);
        assert_eq!(image(&db).await, bad);
        overwrite(&db, &s, 0, &old).await;
        assert!(attempt(&s, &r, &before, debit).await);
        assert_eq!(image(&db).await.len(), bad.len() + 1);
        let resumed = on_other_node(&s, &r, &right).await;
        assert_eq!(resumed["view"]["funding"]["sources"][0]["assigned"], 1);
    })
    .await;
}

// interruptedSaves:111
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn zero_reservation_and_copy_identity_survive_reordered_accounts_and_two_rewinds() {
    testdb::replicas(|mut db, left, right| async move {
        let r = left.peer("second").await;
        let s = interrupted(&mut db, SMC).await;
        // Preserve the pending accounts and reverse the order in which the
        // same physical sources are found on the next engine bind.
        replace_opening(&mut db, &s, |g| g.rig.swap(0, 1)).await;
        Match::forget_cached_heads(&s.0);
        let start = s.watch(&r).await;
        one(&s, &r, 0).await;
        let partial = s.watch(&r).await;
        let sources = &partial["view"]["funding"]["sources"];
        assert_eq!(sources[0]["assigned"], 0);
        assert_ne!(
            start["view"]["focus"]["uid"],
            partial["view"]["focus"]["uid"]
        );
        expect(&mut db, 1, 0, 0).await;
        let peer = right.resume(&r);
        Match::forget_cached_heads(&s.0);
        one(&s, &peer, 1).await;
        let paid = s.watch(&peer).await;
        assert_eq!(
            paid["view"]["runner"]["credits"],
            start["view"]["runner"]["credits"].as_i64().unwrap() - 1
        );
        let restored = on_other_node(&s, &r, &left).await;
        assert_eq!(actions(&restored), actions(&paid));
        for (to, prior) in [(1, partial), (0, start)] {
            rewind(&s, &r, to).await;
            let after = s.watch(&r).await;
            assert_eq!(after["view"]["funding"], prior["view"]["funding"]);
            assert_eq!(after["view"]["focus"]["uid"], prior["view"]["focus"]["uid"]);
            crate::native::testdb::fresh_offer(&after["view"], &prior["view"]);
        }
    })
    .await;
}

async fn interrupted_owner(print: &'static str, mutations: &'static [fn(&mut Game)]) {
    testdb::replicas(move |mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = interrupted(&mut db, print).await;
        let actor = if print == "tyr" { &c } else { &r };
        let before = s.watch(actor).await;
        assert_eq!(
            before["view"]["decision"],
            if print == "tyr" { "corp" } else { "runner" }
        );
        assert!(actions(&before).len() >= 2);
        let first = &actions(&before)[0];
        for &mutate in mutations {
            let old = replace_opening(&mut db, &s, mutate).await;
            let bad = image(&db).await;
            expect(&mut db, 0, 0, 1).await;
            Match::forget_cached_heads(&s.0);
            let cold = right.resume(actor);
            let tx = db.transaction().await.unwrap();
            let m: Match = serde_json::from_value(bad[0].1.clone()).unwrap();
            assert!(m.position(&tx, 0).await.is_err());
            tx.rollback().await.unwrap();
            assert!(!attempt(&s, &cold, &before, first).await);
            assert_eq!(image(&db).await, bad);
            overwrite(&db, &s, 0, &old).await;
        }
        expect(&mut db, 1, 0, 0).await;
        let cold = right.resume(actor);
        assert!(attempt(&s, &cold, &before, first).await);
        let next = s.watch(&cold).await;
        if print == "tyr" {
            assert_trashed(&before, &next);
        } else {
            assert_eq!(first["mode"], 1);
            assert_eq!(next["view"]["funding"]["sources"][0]["assigned"], 1);
            assert_eq!(
                next["view"]["focus"]["uid"],
                before["view"]["funding"]["sources"][1]["uid"]
            );
            assert_eq!(
                next["view"]["runner"]["credits"],
                before["view"]["runner"]["credits"]
            );
        }
    })
    .await;
}

// interruptedSaves:144
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_trash_continuation_needs_its_firing_source_and_authorized_chooser() {
    interrupted_owner(
        "tyr",
        &[
            |g| g.run.as_mut().unwrap().focus = None,
            |g| g.run.as_mut().unwrap().trash = None,
            |g| g.run.as_mut().unwrap().trash.as_mut().unwrap().chooser = Runner,
            |g| g.run.as_mut().unwrap().focus = Some(g.rig[0].uid),
        ],
    )
    .await;
}

// interruptedSaves:144
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn interrupted_search_retains_one_owner_and_a_consistent_committed_payment() {
    interrupted_owner(
        SMC,
        &[
            |g| g.funding.as_mut().unwrap().cost = 1,
            |g| g.funding.as_mut().unwrap().assigned.push(5),
            |g| {
                let f = g.funding.as_mut().unwrap();
                f.sources[0] = f.sources[1];
            },
            |g| {
                g.funding.as_mut().unwrap().sources.remove(0);
            },
            |g| g.side = Corp,
        ],
    )
    .await;
}
