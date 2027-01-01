//! The same actions generate public events after every authenticated restore.
//! Check the English captions separately from stable, seat-safe identities.
use super::*;

fn history(t: &Table, seat: &str, field: &str) -> Vec<Value> {
    t.frames
        .iter()
        .flat_map(|f| f.view(seat)[field].as_array().cloned().unwrap_or_default())
        .collect()
}

fn nebula(face: u8, op: &str) -> Table {
    let t = Table::position(json!({
        "id":"quoted","side":"corp","clicks":1,"turns":2,"target":{"kind":"points"},
        "corp":{"identity":"nebula_talent_management_making_stars","credits":30,"hand":[op],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":["sure_gamble"]}
    }));
    let mut g = t.game.trusted_game().clone();
    g.corp.identity.face = face;
    let mut t = Table::new(ManualMatch::opened(g));
    t.choose(|a| matches!(a, Action::Play { .. }));
    t
}

#[test]
fn reversed_identity_credits_the_click_to_the_public_face() {
    let t = nebula(1, "nanomanagement");
    let lines = t.lines("runner");
    assert!(
        lines
            .iter()
            .any(|l| l == "Corp gains 1 click · Gemilang Arena: Burning Bright"),
        "{lines:?}"
    );
}

#[test]
fn identity_income_keeps_the_face_that_paid_before_flipping() {
    let mut t = nebula(0, "hedge_fund");
    t.step(Action::EndTurn);

    for _ in 0..10 {
        if t.game.trusted_game().corp.identity.face == 1 {
            break;
        }
        t.apply(Action::Continue);
    }
    assert_eq!(t.last()[Runner as usize]["corp"]["identity"]["face"], 1);
    let source = t.game.trusted_game().corp.identity.id;
    let rows = history(&t, "runner", "resources");
    let credit = rows
        .iter()
        .find(|r| r["identity"] == source.name())
        .unwrap_or_else(|| panic!("{rows:?}"));
    assert_eq!(credit["source"], source.card().title);
    let lines = t.lines("runner");
    assert!(
        lines.contains(&format!("Corp gains 1 credit · {}", source.card().title)),
        "{lines:?}"
    );
}

#[test]
fn buying_then_losing_power_keeps_the_original_copy_in_the_counter_ledger() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":["sure_gamble"]},
        "servers":[{"id":"rd","root":["reduced_service"]}]
    }));
    let g = t.game.trusted_game();
    let root = g.server("rd").unwrap().root[0].uid;
    let uid = g.uid(root);
    t.step(Action::Run("archives".into()));
    t.choose(|a| matches!(a, Action::Rez { uid,.. } if *uid==root));
    t.step(Action::CorpChoice(Choice::Amount(4)));
    for _ in 0..24 {
        if t.game.trusted_game().piece(root).unwrap().power == 3 {
            break;
        }
        t.apply(Action::Continue);
    }
    let rows = history(&t, "runner", "boardReceipts");
    let amounts: Vec<_> = rows
        .iter()
        .filter(|r| r["kind"] == "counter" && r["uid"] == uid && r["counter"] == "power")
        .map(|r| r["amount"].as_i64().unwrap())
        .collect();
    assert_eq!(amounts, [4, -1], "{rows:?}");
}

#[test]
fn adding_greenmail_reports_one_point_and_the_granting_agenda() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"corp","clicks":3,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,
            "deck":["greenmail","hedge_fund","hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":["sure_gamble"]},
        "servers":[{"id":"remote1","root":[{"id":"kingmaking","counters":{"advancement":6}}]}]
    }));
    let greenmail = t
        .game
        .trusted_game()
        .corp
        .deck
        .iter()
        .find(|p| p.id.name() == "greenmail")
        .unwrap()
        .uid;
    t.choose(|a| matches!(a, Action::Score(_)));
    t.step(Action::CorpChoice(Choice::Amount(3)));
    if !t
        .game
        .trusted_game()
        .corp
        .scored
        .iter()
        .any(|p| p.uid == greenmail)
    {
        t.step(Action::Select(greenmail));
    }
    let rows = history(&t, "runner", "events");
    let event = rows
        .iter()
        .find(|e| e["kind"] == "addToScore")
        .unwrap_or_else(|| panic!("{rows:?}"));
    assert_eq!(event["id"], "greenmail");
    assert_eq!(event["points"], 1);
    assert_eq!(event["cause"]["id"], "kingmaking");
    let lines = t.lines("runner");
    assert!(
        lines
            .iter()
            .any(|l| l == "Corp adds Greenmail to the score area · 1 point · Kingmaking"),
        "{lines:?}"
    );
}

#[test]
fn stolen_agenda_rezzes_for_zero_then_the_runner_swaps_without_revealing_the_other_ice() {
    ruling!(tao_encounter_swap.disclosure);
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":0,"hand":["send_a_message"],"deck":["hedge_fund"]},
        "runner":{"identity":"tao_salonga_telepresence_magician","credits":30,"deck":["sure_gamble"]},
        "servers":[{"id":"rd","ice":[{"id":"palisade","rezzed":false}]},{"id":"archives","ice":[{"id":"tithe","rezzed":false}]}]
    }));
    let g = t.game.trusted_game();
    let a = g.server("rd").unwrap().ice[0].uid;
    let b = g.server("archives").unwrap().ice[0].uid;
    let ids = [g.uid(a), g.uid(b)];
    let identity = g.runner.identity.id;
    t.step(Action::Run("hq".into()));
    t.step(Action::Encounter(RunChoice::Steal));
    for _ in 0..16 {
        let g = t.game.trusted_game();
        if g.server("rd").unwrap().ice[0].uid == b && g.piece(a).unwrap().rezzed {
            break;
        }
        let menu = t.game.menu(g.side);
        let act = [a, b]
            .into_iter()
            .find_map(|uid| {
                [
                    Action::Select(uid),
                    Action::Runner(trace7_rules::runner::Choice::Pick(uid)),
                ]
                .into_iter()
                .find(|p| menu.contains(p))
            })
            .or_else(|| {
                [Action::Continue, Action::Answer(true)]
                    .into_iter()
                    .find(|p| menu.contains(p))
            })
            .unwrap_or_else(|| panic!("{menu:?}"));
        t.apply(act);
    }
    for seat in ["corp", "runner", "public"] {
        let rows = history(&t, seat, "events");
        let swap = rows
            .iter()
            .find(|r| r["kind"] == "iceSwap")
            .unwrap_or_else(|| panic!("{rows:?}"));
        assert_eq!(swap["side"], "runner");
        assert_eq!(swap["first"], ids[0]);
        assert_eq!(swap["second"], ids[1]);
        assert_eq!(swap["cause"]["id"], identity.name());
        let lines = t.lines(seat);
        assert!(
            lines
                .iter()
                .any(|l| l == "Corp rezzes Palisade for 0 credits · Send a Message"),
            "{lines:?}"
        );
        assert!(
            lines.contains(&format!(
                "Runner swaps ice between R&D and Archives · {}",
                identity.card().title
            )),
            "{lines:?}"
        );
        if seat != "corp" {
            assert!(!rows.iter().any(|e| e.to_string().contains("tithe")));
            assert!(lines.iter().all(|l| !l.contains("Tithe")));
        }
    }
}

#[test]
fn hosted_exchange_records_both_destinations_under_one_public_event() {
    let t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":0,"hand":["greenmail"],"deck":["hedge_fund"]},
        "runner":{"identity":"tao_salonga_telepresence_magician","credits":30,"deck":["sure_gamble"]},
        "servers":[{"id":"rd","ice":["eli_1_0"]},
            {"id":"archives","ice":["metamorph","ice_wall"]},
            {"id":"remote1","ice":[{"id":"viktor_1_0","rezzed":false}],"root":[{"id":"awakening_center","rezzed":true}]}]
    }));
    let mut g = t.game.trusted_game().clone();
    let defender = g.server("rd").unwrap().ice[0].uid;
    let s = g.server_mut("remote1").unwrap();
    let center = s.root[0].uid;
    let mut hidden = s.ice.pop().unwrap();
    let guest = hidden.uid;
    hidden.host = Some(center);
    s.root.push(hidden);
    // Both abilities can swap installed ice. Only Eli can legally take
    // Viktor's place on Awakening Center. Metamorph also excludes itself.
    let mut probe = g.clone();
    let source = probe
        .server("archives")
        .unwrap()
        .ice
        .iter()
        .find(|p| p.id.name() == "metamorph")
        .unwrap()
        .uid;
    use trace7_rules::cards::{CorpEffect, Effect, Orders};
    probe
        .ask(
            Corp,
            Corp,
            source,
            Effect::Corp(CorpEffect::Orders(Orders::SwapOther)),
        )
        .unwrap();
    let targets = probe.actions();
    assert!(targets.contains(&Action::Select(defender)));
    assert!(targets.contains(&Action::Select(guest)));
    assert!(!targets.contains(&Action::Select(source)));
    probe.apply(Action::Select(guest)).unwrap();
    assert_eq!(probe.actions(), [Action::Select(defender)]);
    let ids = [g.uid(guest), g.uid(defender), g.uid(center)];
    let mut t = Table::new(ManualMatch::opened(g));
    t.step(Action::Run("hq".into()));
    t.step(Action::Encounter(RunChoice::Steal));
    t.step(Action::Runner(trace7_rules::runner::Choice::Pick(guest)));
    // The sole eligible partner can be resolved by the same selection.
    let second = Action::Runner(trace7_rules::runner::Choice::Pick(defender));
    if t.game.menu(Runner).contains(&second) {
        t.apply(second);
    }
    let g = t.game.trusted_game();
    assert_eq!(g.piece(defender).unwrap().host, Some(center));
    assert_eq!(g.server("rd").unwrap().ice[0].uid, guest);
    for seat in ["runner", "public", "corp"] {
        let events = history(&t, seat, "events");
        assert!(events.iter().all(|e| e["kind"] != "iceSwap"));
        let moves: Vec<_> = history(&t, seat, "boardReceipts")
            .into_iter()
            .filter(|e| e["kind"] == "move")
            .collect();
        assert_eq!(moves.len(), 2, "{seat} {moves:?}");
        assert_eq!(moves[0]["uid"], ids[0]);
        assert!(moves[0]["host"].is_null());
        assert_eq!(moves[1]["uid"], ids[1]);
        assert_eq!(moves[1]["host"], ids[2]);
        assert!(moves[0]["event"].is_string());
        assert_eq!(moves[0]["event"], moves[1]["event"]);
        if seat != "corp" {
            assert!(
                events
                    .iter()
                    .chain(&moves)
                    .all(|e| !e.to_string().contains("viktor_1_0"))
            );
        }
    }
}
