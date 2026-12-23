//! Restore every operation decision and follow the original per-viewer
//! play through its reveal, prevention or opposed bids.
use super::*;
use trace7_rules::{cards::orders::modes::ModeId, corp_extra::orders::Choice};

mod corp;

pub(super) fn operation(print: &str, [corp, runner]: [i16; 2]) -> Table {
    let mut t = Table::position(json!({
        "id":"quoted","side":"corp","clicks":3,"target":{"kind":"points"},
        "flags":{"lastSuccess:archives":1},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":corp,
            "hand":[print],"deck":["bellona","hedge_fund"],
            "scored":["bellona","greenmail"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":runner,
            "hand":["sure_gamble","cleaver","sure_gamble","diesel","overclock"]},
        "rig":["simulchip","cleaver"]
    }));
    t.choose(|a| matches!(a, Action::Play { .. }));
    t
}

fn linked(t: &Table, seat: &str, operation: &str, kind: &str) -> Value {
    let events: Vec<_> = t
        .frames
        .iter()
        .flat_map(|f| {
            f.view(seat)["events"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .collect();
    let event = |k: &str| {
        let mut rows = events.iter().filter(|e| e["kind"] == k);
        let row = rows
            .next()
            .unwrap_or_else(|| panic!("missing {k} in {events:?}"));
        assert!(rows.next().is_none());
        row
    };
    let play = event("play");
    let result = event(kind);
    assert_eq!(play["id"], operation);
    assert!(play["uid"].is_string() && play["eventId"].is_string());
    assert_ne!(play["eventId"], result["eventId"]);
    assert_eq!(
        result["cause"],
        json!({"kind":"card","id":operation,"uid":play["uid"],"playEvent":play["eventId"]})
    );
    assert_eq!(result["action"], play["action"]);
    result.clone()
}

#[test]
fn drm_reveals_the_searched_agenda_to_the_runner_under_the_play_that_found_it() {
    let print = "digital_rights_management";
    let mut t = operation(print, [5, 5]);
    let id = trace7_live::manual::id("bellona").unwrap();
    let agenda = t
        .game
        .trusted_game()
        .corp
        .deck
        .iter()
        .find(|p| p.id == id)
        .unwrap()
        .uid;
    t.step(Action::Select(agenda));
    let reveal = linked(&t, "runner", print, "reveal");
    assert_eq!(reveal["ids"], json!(["bellona"]));
    assert_eq!(reveal["side"], "corp");
}

#[test]
fn measured_response_prevention_keeps_its_play_anchor_after_paying() {
    let print = "measured_response";
    let mut t = operation(print, [5, 8]);
    t.step(Action::Answer(true));
    let prevention = linked(&t, "runner", print, "prevent");
    assert_eq!(prevention["side"], "runner");
    assert_eq!(prevention["effectMessage"]["key"], "Prevented {damage}");
    let rows = t.last()[Runner as usize]["events"].as_array().unwrap();
    let payment = rows.iter().position(|r| r["type"] == "payment").unwrap();
    assert!(payment < rows.iter().position(|r| r == &prevention).unwrap());
    assert_eq!(rows[payment]["cause"], prevention["cause"]);
    assert_eq!(
        prevention["damage"],
        json!({"type":"meat","prevented":4,"remaining":0})
    );
}

#[test]
fn red_level_hq_warnings_stay_out_of_runner_and_spectator_boards() {
    let mut t = operation("red_level_clearance", [5, 5]);
    for step in 1..=2 {
        if step == 2 {
            t.apply(Action::CorpChoice(Choice::Mode(ModeId::GainClick)));
        }
        let f = t.frames.last().unwrap();
        let corp = f.view("corp");
        let modes = &corp["effectChoices"];
        assert_eq!(modes["limit"], 2);
        assert_eq!(modes["step"], step);
        assert!(
            modes["rows"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["mode"] == "install-a-non-agenda" && r["warningMessage"].is_object())
        );
        for seat in ["runner", "public"] {
            assert!(f.view(seat).get("effectChoices").is_none(), "{seat}");
        }
    }
}

#[test]
fn scapenet_trace_links_to_its_play_for_skipped_bids_one_point_and_a_tie() {
    for resist in [0, 6, 7] {
        let print = "scapenet";
        let price = trace7_live::manual::id(print).unwrap().card().cost.unwrap();
        let mut t = operation(print, if resist == 0 { [price, 0] } else { [5, 7] });
        if resist != 0 {
            t.step(Action::Bid(0));
            t.step(Action::Bid(resist));
        }
        let trace = linked(&t, "runner", print, "trace");
        assert_eq!(trace["id"], print);
        assert_eq!(trace["base"], 7);
        assert_eq!(trace["runner"], resist);
        assert_eq!(trace["success"], resist < 7);
    }
}

// A printed prevention choice does not open a pending damage window.
// Only the accepting branch can issue a receipt, after the actual loss.
fn prevention_offer(t: &Table, kind: &str, n: u8, cost: Value) {
    let game = t.game.trusted_game();
    assert_eq!(game.side, Runner);
    let menu = t.game.menu(Runner);
    assert!(menu.contains(&Action::Answer(true)) && menu.contains(&Action::Answer(false)));
    let yes = view::action(game, &Action::Answer(true));
    let terms = &yes["terms"];
    assert_eq!(terms["prevention"], json!({"avoids":kind,"amount":n}));
    assert_eq!(terms["effect"], json!({"key":"Prevent {0}","args":{"0":n}}));
    assert_eq!(terms["cost"], cost);
    assert_eq!(menu.len(), 2);
    let no = view::action(game, &Action::Answer(false));
    assert!(no["terms"].is_null());
    assert_eq!(no["answer"], false);
    assert_eq!(yes["answer"], true);
    let mut at = binding(&t.game);
    at.step = t.game.revision() as u32;
    let (_, frame) = at.save_step(&t.game, game.activity(), None).unwrap();
    let (resumed, _) = at.resume_step::<Activity>(&frame).unwrap();
    for (a, original) in [(true, yes), (false, no)] {
        let decision = Action::Answer(a);
        assert!(resumed.menu(Runner).contains(&decision));
        assert_eq!(
            view::action(resumed.trusted_game(), &decision)["terms"],
            original["terms"]
        );
    }
}

#[test]
fn hendrik_records_the_click_loss_before_prevention_only_on_acceptance() {
    for accept in [true, false] {
        let mut t = Table::position(json!({
            "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                    "deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["diesel"]},
            "servers":[{"id":"hq","root":["mr_hendrik"]}]
        }));
        t.step(Action::Run("hq".into()));
        for _ in 0..24 {
            if t.game.menu(Corp).contains(&Action::Answer(true)) {
                break;
            }
            let action = t
                .game
                .menu(Runner)
                .iter()
                .find(|a| matches!(a, Action::Encounter(RunChoice::Root(_))))
                .cloned()
                .unwrap_or(Action::Continue);
            t.apply(action);
        }
        assert!(t.game.menu(Corp).contains(&Action::Answer(true)));
        t.apply(Action::Answer(true));
        prevention_offer(
            &t,
            "core",
            1,
            json!({"key":"Lose {0} clicks","args":{"0":3}}),
        );
        t.apply(Action::Answer(accept));
        assert_eq!(
            t.game.trusted_game().runner.clicks,
            if accept { 0 } else { 3 }
        );
        assert_eq!(t.game.trusted_game().winner, (!accept).then_some(Corp));
        assert_eq!(
            t.game.trusted_game().reason.as_deref(),
            (!accept).then_some("flatline")
        );
        let events = t.last()[Runner as usize]["events"].as_array().unwrap();
        let prevent = events.iter().position(|e| e["kind"] == "prevent");
        if accept {
            let index = prevent.unwrap();
            let receipt = &events[index];
            assert_eq!(receipt["id"], "mr_hendrik");
            assert_eq!(receipt["side"], "runner");
            assert_eq!(receipt["effectMessage"]["key"], "Prevented {damage}");
            assert_eq!(
                receipt["damage"],
                json!({"type":"core","prevented":1,"remaining":0})
            );
            let loss = events[..index]
                .iter()
                .find(|e| e["type"] == "board")
                .unwrap();
            assert!(receipt["cause"].is_object());
            assert_eq!(receipt["cause"], loss["cause"]);
            assert_eq!(receipt["action"], loss["action"]);
            assert_ne!(receipt["eventId"], loss["eventId"]);
        } else {
            assert_eq!(prevent, None);
        }
    }
}

#[test]
fn measured_response_charges_and_reports_the_printed_reduction_only_on_acceptance() {
    for accept in [true, false] {
        let mut t = Table::position(json!({
            "id":"quoted","side":"corp","clicks":3,"target":{"kind":"flatline"},
            "flags":{"lastSuccess":1},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "hand":["measured_response"],"deck":["hedge_fund"],
                "scored":["bellona","greenmail"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":10,"deck":["diesel"]}
        }));
        t.choose(|a| matches!(a, Action::Play { .. }));
        prevention_offer(&t, "meat", 4, json!({"key":"{0}₡","args":{"0":8}}));
        t.apply(Action::Answer(accept));
        assert_eq!(
            t.game.trusted_game().runner.credits,
            if accept { 2 } else { 10 }
        );
        assert_eq!(t.game.trusted_game().winner, (!accept).then_some(Corp));
        assert_eq!(
            t.game.trusted_game().reason.as_deref(),
            (!accept).then_some("flatline")
        );
        let events = t.last()[Runner as usize]["events"].as_array().unwrap();
        let prevent = events.iter().find(|e| e["kind"] == "prevent");
        assert_eq!(
            prevent.map(|p| p["damage"].clone()),
            accept.then(|| json!({"type":"meat","prevented":4,"remaining":0}))
        );
    }
}
