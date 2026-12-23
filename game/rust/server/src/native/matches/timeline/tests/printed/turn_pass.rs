//! Private start-window instructions are scoped to the viewer and turn
//! owner. Exercise actual signed passes, including cold handoffs.
use super::*;
use crate::native::matches::perspective;

fn open() -> Table {
    let mut t = Table::open(
        Corp,
        json!({
            "active":"runner", "clicks":0,
            "corp":{"credits":10,"hand":vec!["hedge_fund";5],"deck":vec!["hedge_fund"; 7]},
            "runner":{"credits":10},
            "rig":["self_modifying_code"],
            "servers":[{"id":"remote1","root":["nico_campaign"]}]
        }),
    );
    t.meta.settings.insert("room".into(), "test".into());
    t.act("end-turn");
    t
}

fn player(t: &Table, side: Side) -> Value {
    t.meta
        .interactive_view(&t.game, &t.timing, side, board::view(&t.game, side))
}

fn watch(t: &Table, mode: &str) -> Value {
    let seats = [Corp, Runner].map(|side| board::view(&t.game, side));
    perspective::project(&seats, mode).unwrap()
}

fn pass(t: &mut Table, keep: bool) {
    let a = t.offer(|a| a["kind"] == "continue");
    let owner = t.side();
    let frame = if keep {
        assert_eq!(a["keepTurnPass"], true);
        json!({"key":format!("keep-turn/{}",a["key"].as_str().unwrap()),"keepTurnPass":true})
    } else {
        json!({"key":a["key"]})
    };
    let choice = Request::parse(owner, &frame)
        .unwrap()
        .resolve(&t.meta, &t.game, owner)
        .unwrap();
    t.timing.before_choice(&t.game, choice.index).unwrap();
    choice.apply(&mut t.game, owner).unwrap();
    t.timing.settle(&mut t.game).unwrap();
    t.meta.head += 1;
    t.meta.revision += 1;
    t.resume();
}

fn finish(t: &mut Table) {
    let side = t.side();
    for _ in 0..16 {
        let g = t.game.trusted_game();
        assert_eq!(side, g.active);
        if t.menu().iter().any(|a| a["kind"] == "end-turn") {
            let before = g.disclosure();
            t.act("end-turn");
            t.resume();
            if side == Corp && t.game.trusted_game().phase == trace7_live::manual::Phase::Discard {
                t.take(|o| o["discardCount"] == 1);
                t.resume();
            }
            if side == Runner && t.game.trusted_game().phase_name() == "action" {
                assert!(!t.game.trusted_game().reversible_since(before));
            }
            return;
        }
        if g.phase_name() == "response" {
            t.act("continue");
        } else {
            t.act("credit");
        }
        t.resume();
    }
    panic!("turn failed to end");
}

#[test]
fn remembered_passes_stay_private_across_three_rounds_and_allow_responses_after_draw() {
    let mut t = open();
    let mut other = open();
    let prepared = player(&t, Runner);
    assert!(
        !prepared["prepare"]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["keepTurnPass"] == true)
    );
    for side in [Corp, Runner] {
        assert_eq!(t.side(), side);
        pass(&mut t, true);
        pass(&mut other, false);
        assert!(player(&other, side).get("turnPasses").is_none());
        assert_eq!(player(&t, side)["turnPasses"], json!(["corp"]));
        if side == Corp {
            assert_eq!(player(&t, Runner), player(&other, Runner));
        }
        for mode in ["public", "omni", "corp", "runner"] {
            assert_eq!(watch(&t, mode), watch(&other, mode));
        }
    }
    for n in 0..3 {
        finish(&mut t);
        if n == 0 {
            assert_eq!(player(&t, Runner)["window"], "start-window");
            pass(&mut t, true);
        }
        assert_eq!(player(&t, Runner)["turnPasses"], json!(["corp", "runner"]));
        assert_eq!(player(&t, Runner)["phase"], "action");
        let left = t.game.trusted_game().corp.deck.len();
        finish(&mut t);
        assert_eq!(t.game.trusted_game().corp.deck.len() + 1, left);
        let projected = player(&t, Corp);
        assert_eq!(
            projected["phase"],
            "action",
            "round {n}, active {:?}, priority {:?}, phase {:?}, window {:?}, actions {:?}, stops {:?}",
            t.game.trusted_game().active,
            t.side(),
            t.game.trusted_game().phase,
            t.game.trusted_game().window(),
            t.game.menu(t.side()),
            projected["stops"]
        );
        assert_eq!(player(&t, Corp)["turnPasses"], json!(["corp"]));
        assert!(
            player(&t, Runner)["responses"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["id"] == "self_modifying_code")
        );
    }
}

#[test]
fn forgetting_another_turns_pass_leaves_the_present_decision_unchanged() {
    let mut t = open();
    assert!(t.timing.forget(&mut t.game, Runner, Corp).is_err());
    pass(&mut t, true);
    pass(&mut t, true);
    let menu = t.menu();
    for seat in [Corp, Runner] {
        t.timing.forget(&mut t.game, seat, Corp).unwrap();
        assert_eq!(menu, t.menu());
        assert_eq!(player(&t, seat)["turnPasses"], json!([]));
        if seat == Corp {
            assert_eq!(player(&t, Runner)["turnPasses"], json!(["corp"]));
        }
    }
    finish(&mut t);
    pass(&mut t, false);
    finish(&mut t);
    for seat in [Corp, Runner] {
        assert_eq!(t.side(), seat);
        assert_eq!(player(&t, seat)["window"], "start-window");
        pass(&mut t, false);
    }
}

#[test]
fn an_explicit_ask_hold_manual_stop_or_intervening_rez_supersedes_a_saved_pass() {
    for mode in ["ask", "windows", "hold", "rez"] {
        let mut t = open();
        pass(&mut t, false);
        pass(&mut t, true);
        finish(&mut t);
        pass(&mut t, false);
        finish(&mut t);
        assert_eq!(t.side(), Corp);
        let before = t.game.trusted_game().corp.hand.len();
        if mode == "ask" {
            let v = player(&t, Runner);
            let ask = v["prepare"]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["kind"] == "ask")
                .unwrap();
            t.timing
                .prepare(&t.meta, &t.game, Runner, ask["key"].as_str().unwrap())
                .unwrap();
        } else if mode != "rez" {
            t.timing.update(Runner, mode).unwrap();
            t.timing.reconfigure(&mut t.game, Runner, mode).unwrap();
        }
        if mode == "rez" {
            t.act("rez");
        } else {
            pass(&mut t, false);
        }
        assert_eq!(t.side(), Runner, "{mode}");
        let v = player(&t, Runner);
        assert_eq!(v["window"], "start-window", "{mode}");
        assert_eq!(v["turnPasses"], json!(["corp"]));
        assert!(t.menu().iter().any(|a| a["id"] == "self_modifying_code"));
        if mode == "windows" {
            assert!(!t.menu().iter().any(|a| a["keepTurnPass"] == true));
        }
        assert_eq!(t.game.trusted_game().corp.hand.len(), before);
    }
}
