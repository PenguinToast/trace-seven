//! Cross-seat checks for tests/engine/runnerCardOutcomes.test.ts.
use super::*;
use trace7_rules::runner::Choice;

fn finish(t: &mut Table) {
    for _ in 0..32 {
        let g = t.game.trusted_game();
        if g.phase == Phase::Action {
            return;
        }
        let menu = t.game.menu(g.side);
        let a = [
            Action::Answer(true),
            Action::Runner(Choice::Run("hq".into())),
            Action::Encounter(RunChoice::Steal),
            Action::Continue,
        ]
        .into_iter()
        .find(|a| menu.contains(a))
        .or_else(|| (menu.len() == 1).then(|| menu[0].clone()))
        .unwrap_or_else(|| panic!("unexpected choice: {menu:?}"));
        t.apply(a);
    }
    panic!("unresolved Runner event");
}

fn caption<'a>(board: &'a Value, event: &Value) -> &'a Value {
    let lines = board["logMessages"].as_array().unwrap();
    let start = board["logCount"].as_u64().unwrap() as usize - lines.len();
    &lines[event["at"].as_u64().unwrap() as usize - start - 1]["message"]
}

// runnerCardOutcomes:134
#[test]
fn window_derezzes_then_restores_palisade_for_free_after_the_theft() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":0,
            "hand":["offworld_office"], "deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,
            "hand":["window_of_opportunity"],"deck":["sure_gamble"]},
        "servers":[{"id":"hq","ice":["palisade"]}]
    }));
    let g = t.game.trusted_game();
    let target = g.corp.hand[0].uid;
    let ice = g.server("hq").unwrap().ice[0].uid;
    assert!(g.piece(ice).unwrap().rezzed);
    t.choose(|a| matches!(a, Action::Play { .. }));
    finish(&mut t);
    let g = t.game.trusted_game();
    assert!(g.runner.scored.iter().any(|p| p.uid == target));
    assert!(g.piece(ice).unwrap().rezzed);
    assert_eq!(g.corp.credits, 0);
    let mut flips = Vec::new();
    for frame in &t.frames {
        let board = &frame.seats[Corp as usize];
        for receipt in board["boardReceipts"].as_array().into_iter().flatten() {
            let Some(verb @ ("rez" | "derez")) = receipt["kind"].as_str() else {
                continue;
            };
            let event = board["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["eventId"] == receipt["event"])
                .unwrap();
            let line = caption(board, event);
            for print in ["palisade", "window_of_opportunity"] {
                assert!(
                    has_argument(line, &printed_title(id(print).unwrap())),
                    "{line}"
                );
            }
            if verb == "rez" {
                assert!(has_argument(line, &credit_message(0)));
            }
            flips.push(verb.to_owned());
        }
    }
    assert_eq!(flips, ["derez", "rez"]);
}

#[test]
fn the_reveal_caption_names_the_actor_without_changing_the_resolving_action() {
    for source in ["prognostic_q_loop", "eureka"] {
        let mut t = Table::position(json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":10,
                "hand":["eureka"],"deck":["carmen","jailbreak"]},
            "rig":["prognostic_q_loop"]
        }));
        let controller = source == "prognostic_q_loop";
        if controller {
            let uid = t.game.trusted_game().rig[0].uid;
            t.step(Action::Ability { uid, index: 0 });
        } else {
            t.choose(|a| matches!(a, Action::Play { .. }));
        }
        let card = printed_title(id(source).unwrap());
        let top = printed_title(id("carmen").unwrap());
        for viewer in VIEWERS {
            let board = t.frames.last().unwrap().view(viewer);
            let events = board["events"].as_array().unwrap();
            let [start, reveal] = events.as_slice() else {
                panic!("unexpected {viewer} history: {events:?}");
            };
            assert_eq!(reveal["kind"], "reveal");
            assert_eq!(reveal["ids"], json!(["carmen"]));
            assert_eq!(reveal["cause"]["id"], source);
            assert_eq!(reveal["action"]["id"], source);
            assert_eq!(reveal["action"], start["action"]);
            let line = caption(&board, reveal);
            if controller {
                assert_eq!(start["type"], "payment");
                assert_eq!(line["key"], "@join");
                assert_eq!(line["args"]["0"]["key"], "Runner reveals {card}");
                assert_eq!(line["args"]["0"]["args"]["card"], top);
                assert_eq!(line["args"]["1"], card);
            } else {
                assert_eq!(start["kind"], "play");
                assert_eq!(reveal["cause"]["playEvent"], start["eventId"]);
                assert_eq!(line["key"], "{card} reveals {card2}");
                assert_eq!(line["args"]["card"], card);
                assert_eq!(line["args"]["card2"], top);
            }
        }
    }
}

// runnerCardOutcomes:192
#[test]
fn q_loop_keeps_both_cards_on_top_and_their_order_private() {
    let mut t = placed(&["prognostic_q_loop"], |g| {
        g.runner.deck[0].id = id("cleaver").unwrap();
        g.runner.deck[1].id = id("carmen").unwrap();
    });
    ready(&mut t, Runner);
    let top = |g: &Game| [g.runner.deck[0].uid, g.runner.deck[1].uid];
    let original = top(t.game.trusted_game());
    play(&mut t, Action::Run("hq".into()));
    decide(&mut t, true);
    ready(&mut t, Runner);
    assert_eq!(top(t.game.trusted_game()), original);
    for seat in VIEWERS {
        let knows = matches!(seat, "runner" | "omni");
        for print in ["cleaver", "carmen"] {
            assert_eq!(named(&t, seat, print), knows, "{seat} {print}");
        }
        let mut seen = 0;
        for frame in &t.frames {
            let board = frame.view(seat);
            for event in board["events"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| matches!(e["kind"].as_str(), Some("look" | "reveal")))
            {
                assert!(knows, "{seat}: {event}");
                assert_eq!(event["kind"], "look");
                assert_eq!(event["deck"], "runner");
                assert_eq!(event["ids"], json!(["cleaver", "carmen"]));
                let list = &caption(&board, event)["args"]["1"]["args"];
                assert_eq!(list["0"], printed_title(id("cleaver").unwrap()));
                assert_eq!(list["1"], printed_title(id("carmen").unwrap()));
                seen += 1;
            }
        }
        assert_eq!(seen, usize::from(knows));
    }
}

// runnerCardOutcomes:216
#[test]
fn spark_reveals_only_through_the_first_program_then_returns_the_skipped_card() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,
            "hand":["spark_of_inspiration"],"deck":["sure_gamble","carmen","lobisomem","sure_gamble"]}
    }));
    let g = t.game.trusted_game();
    let (event, target, deeper) = (
        g.runner.deck[0].uid,
        g.runner.deck[1].uid,
        g.runner.deck[2].uid,
    );
    t.choose(|a| matches!(a, Action::Play { .. }));
    t.step(Action::Select(target));
    finish(&mut t);
    let g = t.game.trusted_game();
    assert!(g.rig.iter().any(|p| p.uid == target));
    for card in [event, deeper] {
        assert!(g.runner.deck.iter().any(|p| p.uid == card));
    }
    assert_eq!(g.runner.credits, 27);
    for seat in ["corp", "public"] {
        assert!(!named(&t, seat, "lobisomem"));
        let shown = reveals(&t, seat);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0]["ids"], json!(["sure_gamble", "carmen"]));
        assert_eq!(shown[0]["from"], "deck");
    }
}
