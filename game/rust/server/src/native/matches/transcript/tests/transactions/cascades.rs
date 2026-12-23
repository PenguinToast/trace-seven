//! Restore every command and resolve causes by the event visible to that
//! audience. A private look deliberately separates the two caption cursors.
use super::*;

const VIEWERS: [&str; 4] = ["corp", "runner", "public", "omni"];

fn result(v: &Value) -> &Value {
    v["cascades"].as_array().unwrap().last().unwrap()
}

fn event<'a>(t: &'a [Value], id: &Value) -> &'a Value {
    assert!(id.is_string());
    let mut found = t
        .iter()
        .flat_map(|v| v["events"].as_array().unwrap())
        .filter(|e| e["eventId"] == *id);
    let e = found.next().expect("a visible firing");
    assert!(found.next().is_none());
    e
}

fn caption<'a>(v: &'a Value, e: &Value) -> &'a Value {
    let lines = v["logMessages"].as_array().unwrap();
    let behind = v["logCount"].as_u64().unwrap() - e["at"].as_u64().unwrap();
    &lines[lines.len() - 1 - behind as usize]
}

// cascades:23
#[test]
fn winchester_bids_restore_the_exact_firing_even_with_private_prior_knowledge() {
    let mut t = Table::position(json!({
        "id":"quoted", "target":{"kind":"points"}, "side":"runner", "clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["sure_gamble","diesel"]},
        "servers":[{"id":"hq","ice":[{"id":"winchester","rezzed":true}]}]
    }));
    ledger::private_prefix(&mut t, Corp);
    let g = t.game.trusted_game();
    let uid = g.handle(&g.server("hq").unwrap().ice[0]);
    t.step(Action::Run("hq".into()));
    let mut fired = Vec::new();
    for base in [4, 3, 3] {
        t.step(Action::Bid(0));
        let quoted = &t.frames[t.frames.len() - 2];
        assert_eq!(quoted.seats[0]["traceBid"]["base"], base);
        let before = VIEWERS.map(|s| quoted.view(s));
        let firing = result(&before[0]);
        assert_eq!(firing["action"]["kind"], "subroutine");
        assert!(!fired.contains(&firing["event"]));
        fired.push(firing["event"].clone());
        t.step(Action::Bid(0));
        for (seat, prior) in VIEWERS.into_iter().zip(&before) {
            let history: Vec<_> = t.frames.iter().map(|f| f.view(seat)).collect();
            let current = history.last().unwrap();
            let row = result(prior);
            let trace = current["events"]
                .as_array()
                .unwrap()
                .iter()
                .rfind(|e| e["kind"] == "trace")
                .unwrap();
            let owner = event(&history, &row["event"]);
            assert_eq!(trace["uid"], uid);
            assert_eq!(trace["base"], base);
            assert_eq!(row["action"]["kind"], "subroutine");
            assert_eq!(trace["action"], row["action"]);
            assert_eq!(owner["action"], row["action"]);
            assert_eq!(owner["at"], row["owner"]);
            assert_eq!(trace["cause"], json!({"kind":"event","event":row["event"]}));
            assert_eq!(caption(current, trace)["cause"], trace["cause"]);
        }
    }
}

// cascades:96
#[test]
fn prana_prevents_tithes_damage_and_keeps_its_payout_out_of_the_firing() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["sure_gamble"]},
        "servers":[{"id":"rd","ice":[{"id":"tithe","rezzed":true}]},
                   {"id":"remote1","root":[{"id":"prana_condenser","rezzed":true}]}]
    }));
    t.step(Action::Run("rd".into()));
    t.step(Action::Answer(true));
    let prior = &t.frames[t.frames.len() - 2].seats;
    let after = t.last();
    for seats in [prior, after] {
        assert_eq!(seats[0]["cascades"], seats[1]["cascades"]);
    }
    let waiting = result(&prior[1]);
    assert_eq!(waiting["complete"], false);
    assert_eq!(waiting["rows"][0]["status"], "resolving");
    assert_eq!(waiting["rows"][1]["status"], "live");
    assert!(waiting["rows"][0].get("effects").is_none());
    assert!(waiting["rows"][0].get("prevented").is_none());
    let done = result(&after[1]);
    assert_eq!(done["seq"], waiting["seq"]);
    assert_eq!(done["complete"], true);
    assert!(done["rows"][0].get("effects").is_none());
    assert_eq!(
        done["rows"][1]["effects"],
        json!([{"kind":"credits","side":"corp","before":8,"after":9}])
    );
    assert_eq!(
        done["rows"][0]["prevented"],
        json!([{"kind":"damage","source":"prana_condenser","amount":1,"type":"net"}])
    );
    assert!(done["rows"][1].get("prevented").is_none());
    for seat in VIEWERS {
        let history: Vec<_> = t.frames.iter().map(|f| f.view(seat)).collect();
        let current = history.last().unwrap();
        let first = result(&history[history.len() - 2]);
        let firing = event(&history, &first["event"]);
        assert_eq!(firing["at"], first["owner"]);
        assert!(
            history
                .iter()
                .flat_map(|v| v["events"].as_array().unwrap())
                .all(|e| e["kind"] != "damage")
        );
        let resolved = current["events"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|e| e["kind"] == "effect" && e["type"] == "damage")
            .expect("fully prevented hit still resolves");
        let line = caption(current, resolved);
        assert_eq!(line["kind"], "damage");
        assert_eq!(
            line["cause"],
            json!({"kind":"event","event":first["event"]})
        );
        assert_eq!(resolved["cause"], line["cause"]);
    }
}

// cascades:125
#[test]
fn bankhars_lethal_replacement_keeps_the_pharos_action_and_hides_the_grip() {
    use trace7_rules::runner::Choice;
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","active":"corp","clicks":1,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "rig":["tsakhia_bankhar_gantulga"],
        "servers":[{"id":"rd","ice":[{"id":"pharos","rezzed":true}]}]
    }));
    let g = t.game.trusted_game();
    let ice = g.handle(&g.server("rd").unwrap().ice[0]);
    let source = g.handle(&g.rig[0]);
    t.step(Action::Credit);
    t.step(Action::EndTurn);
    t.step(Action::Runner(Choice::Assign(Some("rd".into()))));
    t.step(Action::Run("rd".into()));
    for _ in 0..20 {
        if t.game.trusted_game().winner.is_some() {
            break;
        }
        t.apply(Action::Continue);
    }
    assert_eq!(t.game.trusted_game().winner, Some(Corp));
    assert_eq!(t.game.trusted_game().reason.as_deref(), Some("flatline"));
    assert!(t.game.menu(Runner).is_empty() && t.game.menu(Corp).is_empty());
    let v = &t.last()[1];
    assert_eq!(v["cascades"], t.last()[0]["cascades"]);
    let c = result(v);
    assert_eq!(c["complete"], true);
    assert_eq!(c["rows"][0]["status"], "fired");
    assert_eq!(c["rows"][1]["status"], "skipped");
    assert_eq!(c["rows"][2]["status"], "skipped");
    let hit = &c["rows"][0];
    assert_eq!(
        hit["labelMessage"]["args"]["0"],
        json!({"key":"@card","args":{"0":"Bankhar"}})
    );
    assert_eq!(
        hit["effects"],
        json!([{"kind":"damage","type":"net","amount":1}])
    );
    for seat in VIEWERS {
        let last = t.frames.last().unwrap().view(seat);
        let fire = last["events"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|e| e["kind"] == "run" && e.get("replacedBy").is_some())
            .unwrap();
        assert_eq!(fire["replacedBy"]["uid"], source);
        assert_eq!(fire["action"]["uid"], ice);
        assert_eq!(last["resultAction"], fire["action"]);
        assert!(last["flatline"].is_object());
    }
}
