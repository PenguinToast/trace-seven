//! Spectator, receipt and playback assertions for outcomesCorpAgendas.
use super::*;
use trace7_rules::{Phase, id, puzzle::Position};

fn ready(print: &str) -> Value {
    let n = id(print).unwrap().card().advancement.unwrap();
    json!({"id":print,"counters":{"advancement":n}})
}

fn position(roots: Vec<Value>) -> Position {
    let servers = roots
        .into_iter()
        .enumerate()
        .map(|(i, card)| {
            json!({
                "id":format!("remote{}",i+1),"root":[card]
            })
        })
        .collect::<Vec<_>>();
    serde_json::from_value(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":1,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":20,"discard":["greenmail"],"deck":["hedge_fund","hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]},
        "servers":servers
    })).unwrap()
}

#[test]
fn extra_advancement_hints_are_private_and_do_not_enter_playback() {
    for (print, benefits) in [
        ("hostile_takeover", false),
        ("remastered_edition", false),
        ("embedded_reporting", true),
        ("project_yagi_uda", true),
        ("project_beale", true),
        ("reboot_braintrust", true),
        ("oaktown_renovation", true),
        ("city_works_project", true),
    ] {
        let mut t = Table::new(ManualMatch::opened(
            position(vec![ready(print)]).open().unwrap(),
        ));
        t.apply(Action::Continue);
        let frame = t.frames.last().unwrap();
        let card = |board: Value| {
            let mut cards = board["servers"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|s| s["root"].as_array().unwrap());
            let card = cards.next().unwrap().clone();
            assert!(cards.next().is_none());
            card
        };
        for viewer in ["corp", "runner", "public"] {
            let projected = card(frame.view(viewer));
            assert_eq!(
                projected.get("overadvanceBenefit"),
                (viewer == "corp" && benefits).then_some(&Value::Bool(true)),
                "{viewer} {print}"
            );
        }
        let recorded = card(playback::compact(frame.view("corp")).unwrap());
        assert!(recorded.get("overadvanceBenefit").is_none());
    }
}

#[test]
fn derezzing_keeling_restores_hand_size_and_stops_its_public_counter_gains() {
    let print = "dr_vientiane_keeling";
    let mut g = position(vec![json!(print), ready("elivagar_bifurcation")])
        .open()
        .unwrap();
    g.objective = None;
    g.phase = Phase::Start;
    let keeling = g.server("remote1").unwrap().root[0].uid;
    let agenda = g.server("remote2").unwrap().root[0].uid;
    let mut t = Table::new(ManualMatch::opened(g));
    t.choose(|a| matches!(a,Action::Rez{uid,..} if *uid==keeling));
    // Finish turn start before the Corp's first action.
    while t.game.trusted_game().phase == Phase::Start {
        t.apply(Action::Continue);
    }
    assert_eq!(t.game.trusted_game().hand_limit(Runner), 3);
    t.step(Action::Score(agenda));
    t.step(Action::Select(keeling));
    assert!(!t.game.trusted_game().piece(keeling).unwrap().rezzed);
    assert_eq!(t.game.trusted_game().hand_limit(Runner), 5);
    t.step(Action::Credit);
    t.step(Action::EndTurn);
    for _ in 0..4 {
        t.step(Action::Credit);
    }
    t.step(Action::EndTurn);
    t.step(Action::Credit);
    let current = t.game.trusted_game();
    assert_eq!(current.active, Corp);
    assert_eq!(current.piece(keeling).unwrap().power, 2);
    let card = printed_title(id(print).unwrap());
    for viewer in ["corp", "runner", "public"] {
        let mut changes = Vec::new();
        for frame in &t.frames {
            let board = frame.view(viewer);
            for row in board["logMessages"].as_array().unwrap() {
                let args = &row["message"]["args"];
                let counter = &args["1"]["args"]["counter"];
                if args["0"] == card && counter["args"]["0"]["key"] == "{n} power counter" {
                    assert_eq!(counter["key"], "+{0}");
                    assert_eq!(counter["args"]["0"]["args"]["n"], 1);
                    changes.push(args["1"]["args"]["n"].as_i64().unwrap());
                }
            }
        }
        assert_eq!(changes, [1, 2], "{viewer}");
    }
}

#[test]
fn runner_sees_the_specific_reveal_and_its_scored_source() {
    use trace7_rules::{cards::Origin, corp_extra::orders::Choice};
    for (agenda, print, archives, manual) in [
        ("let_them_dream", "greenmail", true, false),
        ("let_them_dream", "greenmail", true, true),
        ("embedded_reporting", "hedge_fund", false, false),
    ] {
        let mut g = position(vec![ready(agenda)]).open().unwrap();
        g.objective = None;
        let root = g.server("remote1").unwrap().root[0].uid;
        let target = if archives {
            g.corp.discard[0].uid
        } else {
            g.piece_mut(root).unwrap().advancement += 1;
            g.corp.deck[2].uid
        };
        let mut t = Table::new(ManualMatch::opened(g));
        t.step(Action::Score(root));
        if archives {
            t.game.set_priority([manual, false], false, false);
            t.step(Action::CorpChoice(Choice::SearchPile(Some(
                Origin::Archives,
            ))));
        } else {
            t.step(Action::Credit);
            t.step(Action::EndTurn);
            t.step(Action::Answer(true));
        }
        if archives && !manual {
            // The chosen pile has one mandatory reveal. Its receipt must
            // survive even when the next question is reached immediately.
            assert!(
                t.game
                    .menu(Corp)
                    .contains(&Action::CorpChoice(Choice::HandOrBottom(true)))
            );
        } else {
            t.step(Action::Select(target));
        }
        let v = &t.last()[Runner as usize];
        let reveals = v["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] == "reveal")
            .collect::<Vec<_>>();
        assert_eq!(reveals.len(), 1);
        let event = reveals[0];
        assert_eq!(event["ids"], json!([print]));
        assert_eq!(event["source"], agenda);
        let lines = v["logMessages"].as_array().unwrap();
        let start = v["logCount"].as_u64().unwrap() as usize - lines.len();
        let line = &lines[event["at"].as_u64().unwrap() as usize - start - 1]["message"];
        assert_eq!(
            line["args"]["0"]["args"]["card"],
            printed_title(id(print).unwrap())
        );
        assert_eq!(line["args"]["1"], printed_title(id(agenda).unwrap()));
    }
}

#[test]
fn initial_power_attaches_to_rez_but_same_amount_gained_on_rez_has_its_own_receipt() {
    for (asset, loaded) in [
        ("public_support", true),
        ("rex_campaign", true),
        ("reboot_rex_campaign", true),
        ("nihilo_agent", true),
        ("urban_renewal", false),
        ("drudge_work", false),
        ("reboot_project_genesis", false),
    ] {
        let g = position(vec![json!(asset)]).open().unwrap();
        let root = g.server("remote1").unwrap().root[0].uid;
        let mut t = Table::new(ManualMatch::opened(g));
        t.choose(|a| matches!(a, Action::Rez{uid,..} if *uid==root));
        for viewer in ["corp", "runner", "public"] {
            let v = t.frames.last().unwrap().view(viewer);
            let receipts = v["boardReceipts"].as_array().unwrap();
            let power = receipts
                .iter()
                .find(|r| r["counter"] == "power")
                .unwrap_or_else(|| panic!("{asset} {viewer}: {receipts:?}"));
            let rez = receipts
                .iter()
                .find(|r| r["kind"] == "rez")
                .unwrap_or_else(|| panic!("{asset} {viewer}: {receipts:?}"));
            assert!(power["event"].is_string() && rez["event"].is_string());
            assert_eq!(power["amount"], 3, "{asset} {viewer}");
            assert_eq!(power["initial"] == true, loaded, "{asset} {viewer}");
            assert_eq!(power["event"] == rez["event"], loaded, "{asset} {viewer}");
        }
    }
}
