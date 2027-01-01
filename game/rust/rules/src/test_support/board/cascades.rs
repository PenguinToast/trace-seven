//! A cascade preserves a firing's own public consequences, including a
//! partial result during interruptions. Compare the two seat projections.
use super::{Board, ice_rows, identity, roots::through};
use crate::{
    Action, Game,
    Side::{Corp, Runner},
    run, view,
};
use serde_json::{Value, json};

const STARTER: &str = "the_syndicate_profit_over_principle";

fn face(ice: &str, rig: Value, credits: i16, corp: &str) -> Board {
    let mut b = Board::open(json!({
        "id":"firing","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":corp,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":credits,
            "hand":["sure_gamble","diesel","jailbreak","corroder","legwork"]},
        "rig":rig, "servers":[{"id":"rd","ice":[{"id":ice,"rezzed":true}]}]
    }));
    b.hold(Runner, "encounter-ice");
    b.run("rd");
    b
}

fn cascades(g: &Game) -> Vec<Value> {
    let menu = g.actions();
    let corp = view::view(g, Corp, &menu);
    let runner = view::view(g, Runner, &menu);
    assert_eq!(corp["cascades"], runner["cascades"]);
    let rows = runner["cascades"].as_array().expect("cascade");
    assert!(!rows.is_empty());
    rows.clone()
}

fn result(b: &Board) -> Value {
    cascades(&b.game).pop().unwrap()
}

#[track_caller]
fn complete(b: &mut Board) -> Value {
    through(b, |b| b.game.cascades().any(|c| c.complete));
    result(b)
}

fn rows(c: &Value, field: &str) -> Value {
    Value::Array(
        c["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r[field].clone())
            .collect(),
    )
}

// cascades:51
#[test]
fn whitespace_caps_the_loss_and_excludes_gamenets_credit_from_both_views() {
    for pool in [1, 10] {
        let mut b = face(
            "whitespace",
            json!([]),
            pool,
            "gamenet_where_dreams_are_real",
        );
        let uid = b.game.handle(&b.game.server("rd").unwrap().ice[0]);
        let c = complete(&mut b);
        assert_eq!(c["complete"], true);
        assert_eq!(c["ice"], json!({"id":"whitespace","uid":uid}));
        let second = if pool == 1 {
            json!([{"kind":"endRun"}])
        } else {
            Value::Null
        };
        assert_eq!(
            rows(&c, "effects"),
            json!([
                [{"kind":"credits","side":"runner","before":pool,"after":(pool-3).max(0)}], second
            ])
        );
        assert_eq!(b.game.corp.credits, 6);
        if pool == 1 {
            assert!(b.game.run.is_none());
            b.kind("credit");
            for seat in [Corp, Runner] {
                assert!(
                    view::view(&b.game, seat, &b.game.actions())
                        .get("cascades")
                        .is_none()
                );
            }
        }
    }
}

// cascades:75
#[test]
fn pharos_distinguishes_a_selected_break_from_an_identical_skipped_row() {
    for broken in [true, false] {
        let mut b = face("pharos", json!(["cleaver"]), 12, STARTER);
        if broken {
            through(&mut b, |b| {
                b.offers().iter().any(|o| o.get("breakQuote").is_some())
            });
            let index = b
                .offers()
                .iter()
                .position(|o| o.get("breakQuote").is_some())
                .unwrap();
            b.choose_index(index, Some(&[1]));
        }
        let c = complete(&mut b);
        let expected = if broken {
            ["fired", "broken", "fired"]
        } else {
            ["fired", "fired", "skipped"]
        };
        assert_eq!(rows(&c, "status"), json!(expected));
        assert_eq!(
            c["rows"][0]["effects"],
            json!([{"kind":"tags","side":"runner","before":0,"after":1}])
        );
        assert_eq!(
            c["rows"][if broken { 2 } else { 1 }]["effects"],
            json!([{"kind":"endRun"}])
        );
    }
}

// cascades:147
#[test]
fn mycoweb_separates_both_copied_arrows_without_ending_a_nonexistent_run() {
    use crate::corp_extra::orders::Choice as Order;
    let mut g = ice_rows::table();
    let source = ice_rows::rez(&mut g, "mycoweb", "rd");
    let sentry = ice_rows::rez(&mut g, "tithe", "hq");
    let gate = ice_rows::rez(&mut g, "whitespace", "archives");
    g.corp.credits = 5;
    g.runner.credits = 5;
    let expected = [sentry, gate, source].map(|uid| g.handle(g.piece(uid).unwrap()));
    assert!(g.run.is_none());
    g.begin_recording();
    run::encounter_ice(&mut g, source).unwrap();
    g.settle().unwrap();
    let mut copies = 0;
    ice_rows::drive(
        &mut g,
        |g| g.run.is_none(),
        |_, menu| {
            let row = menu.iter().find(|a| {
                matches!(
                    a,
                    Action::Encounter(run::Choice::Sub(1))
                        | Action::CorpChoice(Order::Subroutine(1))
                )
            });
            if row.is_some() {
                copies += 1;
                return row.cloned();
            }
            menu.iter()
                .find(|a| matches!(a,Action::Select(uid) if *uid==sentry||*uid==gate))
                .or_else(|| {
                    menu.iter().find(|a| {
                        matches!(
                            a,
                            Action::Answer(false)
                                | Action::Encounter(run::Choice::Decline)
                                | Action::CorpChoice(Order::Decline)
                        )
                    })
                })
                .cloned()
        },
    );
    assert_eq!(copies, 2);
    let all = cascades(&g);
    assert_eq!(all.len(), 3);
    let mut ids = std::collections::HashSet::new();
    for (c, uid) in all.iter().zip(expected) {
        assert_eq!(c["ice"]["uid"], uid);
        assert!(ids.insert(c["seq"].as_u64().unwrap()));
    }
    assert_eq!(all[0]["standalone"], true);
    assert_eq!(
        all[0]["rows"][0]["effects"],
        json!([{"kind":"credits","side":"corp","before":5,"after":6}])
    );
    assert!(all[1]["rows"][0].get("effects").is_none());
    assert!(
        all[2]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r.get("effects").is_none())
    );
}

// cascades:163
#[test]
fn lucky_charm_prevents_only_the_first_of_two_identical_end_the_run_rows() {
    let mut b = face("pharos", json!(["lucky_charm"]), 5, STARTER);
    b.game.this_turn.successful.push("hq".into());
    through(&mut b, |b| b.offers().iter().any(|o| o["answer"] == true));
    let pending = result(&b);
    let hit = &pending["rows"][1];
    assert_eq!(hit["status"], "resolving");
    assert!(hit.get("effects").is_none());
    identity::boolean(&mut b, true);
    let done = complete(&mut b);
    let fired = &done["rows"][1];
    assert_eq!(fired["status"], "fired");
    assert!(fired.get("effects").is_none());
    assert_eq!(
        fired["prevented"],
        json!([{"kind":"endRun","source":"lucky_charm"}])
    );
    assert!(hit.get("prevented").is_none());
    assert!(done["rows"][2].get("prevented").is_none());
    assert_eq!(done["rows"][2]["effects"], json!([{"kind":"endRun"}]));
}

fn karuna(rig: Value, damage: i16) -> Value {
    let shield = !rig.as_array().unwrap().is_empty();
    let mut b = face("karuna", rig, 5, STARTER);
    if shield {
        through(&mut b, |b| b.offers().iter().any(|o| o["mode"] == 1));
        identity::amount(&mut b, 1);
    }
    through(&mut b, |b| b.offers().iter().any(|o| o["answer"] == true));
    let pending = result(&b);
    assert_eq!(pending["rows"][0]["status"], "resolving");
    let hit = json!({"kind":"damage","type":"net","amount":damage});
    assert_eq!(pending["rows"][0]["effects"], json!([hit]));
    identity::boolean(&mut b, true);
    let done = complete(&mut b);
    assert_eq!(done["seq"], pending["seq"]);
    assert_eq!(done["rows"][0]["effects"], json!([hit,{"kind":"endRun"}]));
    assert_eq!(done["rows"][1]["status"], "skipped");
    assert_eq!(pending["rows"][0]["effects"], json!([hit]));
    done
}

// cascades:183
#[test]
fn airbladex_reduces_karuna_without_preventing_the_following_jack_out() {
    let done = karuna(
        json!([{"id":"airbladex_jsrf_ed","counters":{"power":3}}]),
        1,
    );
    assert_eq!(
        done["rows"][0]["prevented"],
        json!([{"kind":"damage","source":"airbladex_jsrf_ed","amount":1,"type":"net"}])
    );
    assert!(done["rows"][1].get("prevented").is_none());
}

// cascades:199
#[test]
fn karuna_publishes_the_first_hit_before_the_jack_out_question() {
    karuna(json!([]), 2);
}
