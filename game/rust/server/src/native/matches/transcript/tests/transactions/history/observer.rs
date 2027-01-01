//! Public and private views of decisions cross the same authenticated
//! frame boundaries. Verify previously issued move keys on both copies.
use super::*;
use crate::native::matches::{Match, selective::restore, test_seats};

fn central(server: &str, print: &str) -> Table {
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":SYNDICATE,"credits":5,"hand":[print,print],"deck":[print,print]},
        "runner":{"identity":CATALYST,"credits":5,"deck":["diesel"]}
    }));
    t.step(Action::Run(server.into()));
    t
}

fn seek(t: &mut Table, target: impl Fn(&Action) -> bool) {
    for _ in 0..20 {
        let menu = t.game.menu(t.game.trusted_game().side);
        if menu.iter().any(&target) {
            return;
        }
        assert!(menu.contains(&Action::Continue), "{menu:?}");
        t.apply(Action::Continue);
    }
    panic!("missing choice")
}

fn signed(game: &ManualMatch, selected: &Action) -> (ManualMatch, usize) {
    crate::native::KEY.get_or_init(|| [42; 32]);
    let mut m: Match = serde_json::from_value(json!({
        "id":"quoted","title":"Quoted","seed":"puzzle/quoted","at":1,"room":"test",
        "head":game.revision(),"revision":game.revision(),"branch":1,"score":{},"seats":test_seats()
    }))
    .unwrap();
    let seat = game.trusted_game().side;
    let k = game.menu(seat).iter().position(|a| a == selected).unwrap();
    let key = board::menu(&m, game, seat)[k]["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let reopened = restore(game);
    let position = board::SignedMenu::new(&m, &reopened, seat)
        .authorize(&key)
        .unwrap();
    assert_eq!(reopened.menu(seat)[position], *selected);
    let other = if seat == Corp { Runner } else { Corp };
    assert!(
        board::SignedMenu::new(&m, &reopened, other)
            .authorize(&key)
            .is_err()
    );
    m.branch += 1;
    assert!(
        board::SignedMenu::new(&m, &reopened, seat)
            .authorize(&key)
            .is_err()
    );
    (reopened, position)
}

// spectatorProjection:56
#[test]
fn an_access_names_hq_and_hides_rd_without_leaking_either_physical_handle() {
    for server in ["hq", "rd"] {
        let mut t = central(server, "offworld_office");
        seek(&mut t, |a| matches!(a, Action::Encounter(RunChoice::Steal)));
        let frame = t.frames.last().unwrap();
        let runner = frame.view("runner");
        let public = frame.view("public");
        assert_eq!(runner["focus"]["id"], "offworld_office", "{runner}");
        assert_eq!(public["phase"], "access");
        for field in ["focus", "prompt", "promptMessage"] {
            assert!(public.get(field).is_none(), "{public}")
        }
        assert!(
            public["corp"]["hand"]
                .as_array()
                .unwrap()
                .iter()
                .all(|f| f.get("id").is_none())
        );
        let game = t.game.trusted_game();
        let uid = &game.uid(game.accessed_card().unwrap());
        let seat = &frame.seats[Runner as usize];
        assert!(!seat.to_string().contains(uid));
        assert_eq!(runner["focus"]["id"], seat["focus"]["id"]);
        assert!(!runner.to_string().contains(uid));
        assert!(!public.to_string().contains(uid));
        let event = history(&t, "public", "events")
            .iter()
            .any(|e| e["kind"] == "run" && e["access"]["id"] == "offworld_office");
        assert_eq!(event, server == "hq");
        let runner_line = t.lines("runner").last().unwrap().clone();
        assert_eq!(t.lines("public").contains(&runner_line), server == "hq");
    }
}

// spectatorProjection:187
#[test]
fn the_future_perfect_uses_one_psi_handle_and_no_private_pile_handles() {
    for server in ["hq", "rd"] {
        let mut t = central(server, "the_future_perfect");
        seek(&mut t, |a| matches!(a, Action::Bid(1)));
        let g = t.game.trusted_game();
        let pile = if server == "hq" {
            &g.corp.hand
        } else {
            &g.corp.deck
        };
        let secret = pile.iter().map(|p| g.handle(p)).collect::<Vec<_>>();
        let source = t.last()[Corp as usize]["psiBid"].clone();
        assert_eq!(source["id"], "the_future_perfect");
        assert_eq!(source["uid"], "access");
        for action in [None, Some(Action::Bid(1)), Some(Action::Bid(0))] {
            if let Some(action) = &action {
                let (restored, _) = signed(&t.game, action);
                t.game = restored;
                t.apply(action.clone());
            }
            if action != Some(Action::Bid(0)) {
                let actor = t.game.trusted_game().side;
                let decision = t.game.observation(actor).unwrap();
                assert_eq!(decision.psi.unwrap().uid, "access");
                if actor == Runner && server == "hq" {
                    assert_eq!(decision.accessing.unwrap().uid, "seen-0");
                }
            }
            let frame = t.frames.last().unwrap();
            for seat in VIEWERS {
                if seat == "corp" && server == "hq" {
                    continue;
                }
                let view = frame.view(seat);
                let wire = view.to_string();
                assert!(
                    secret.iter().all(|token| !wire.contains(token)),
                    "{server} {seat} {wire}"
                );
                let contest = view.get("psiBid").unwrap_or_else(|| {
                    view["events"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|e| e["kind"] == "psi")
                        .unwrap_or_else(|| panic!("{server} {action:?} {seat} {wire}"))
                });
                assert_eq!(contest["id"], source["id"]);
                assert_eq!(contest["uid"], source["uid"]);
            }
        }
    }
}

// spectatorProjection:225
#[test]
fn winchester_preserves_public_trace_terms_and_the_original_private_response_key() {
    let mut t = ledger::table(
        SYNDICATE,
        json!(["hedge_fund"]),
        json!([]),
        json!([{"id":"hq","ice":[{"id":"winchester","rezzed":true}]}]),
        5,
        0,
    );
    t.step(Action::Run("hq".into()));
    t.step(Action::Bid(1));
    let frame = t.frames.last().unwrap();
    let runner = frame.view("runner");
    let bid = &runner["traceBid"];
    assert_eq!(bid["id"], "winchester");
    assert_eq!(bid["uid"], runner["run"]["ice"]);
    for (key, n) in [("base", 4), ("corp", 1), ("link", 0)] {
        assert_eq!(bid[key], n, "{bid}")
    }
    assert_eq!(
        bid["consequenceMessage"],
        json!({"key":"Trash 1 installed program"})
    );
    for seat in ["corp", "public"] {
        let view = frame.view(seat);
        assert_eq!(view["traceBid"], *bid);
        assert_eq!(view["actions"], json!([]));
        for key in ["prompt", "promptMessage", "focus"] {
            assert!(view.get(key).is_none(), "{seat} {key} {view}")
        }
    }
    let (reopened, _) = signed(&t.game, &Action::Bid(5));
    t.game = reopened;
    t.apply(Action::Bid(5));
    let trace = history(&t, "public", "events")
        .into_iter()
        .find(|e| e["kind"] == "trace")
        .unwrap();
    assert_eq!(trace["success"], false);
    assert_eq!(trace["runner"], 5);
}

// spectatorProjection:254
#[test]
fn cultivate_reopens_mid_order_and_the_signed_key_selects_only_that_copy() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"corp","clicks":3,"target":{"kind":"points"},
        "corp":{"identity":SYNDICATE,"credits":5,"hand":["cultivate"],"deck":vec!["cultivate";15]},
        "runner":{"identity":CATALYST,"credits":5,"deck":["diesel"]}
    }));
    t.choose(|a| matches!(a, Action::Play { .. }));
    for _ in 0..3 {
        t.choose(|a| matches!(a, Action::Select(_)))
    }
    let frame = t.frames.last().unwrap();
    let corp = frame.view("corp");
    assert_eq!(corp["pickProgress"]["orderedPrints"], json!(["cultivate"]));
    let steps = corp["pickSteps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].clone())
        .collect::<Vec<_>>();
    assert_eq!(
        steps,
        json!(["cultivate", "cultivate", null])
            .as_array()
            .unwrap()
            .clone()
    );
    for seat in ["runner", "public"] {
        let view = frame.view(seat);
        assert!(view.get("pickProgress").is_none() && view.get("pickSteps").is_none());
    }
    let next = t.game.menu(Corp).last().unwrap().clone();
    let Action::Select(copy) = next else {
        panic!("{next:?}")
    };
    let (mut resumed, index) = signed(&t.game, &next);
    resumed.begin_recording();
    resumed.apply(Corp, resumed.revision(), index).unwrap();
    t.apply(next);
    let order = |g: &ManualMatch| {
        g.trusted_game()
            .corp
            .deck
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>()
    };
    assert_eq!(order(&resumed)[1], copy);
    assert_eq!(order(&resumed), order(&t.game));
    for seat in SIDES {
        assert_eq!(board::view(&resumed, seat), board::view(&t.game, seat))
    }
}

// recording:79
#[test]
fn central_access_cannot_reveal_a_hand_position_even_when_the_print_is_retired() {
    for server in ["hq", "rd"] {
        let mut t = central(server, "offworld_office");
        seek(&mut t, |a| matches!(a, Action::Encounter(RunChoice::Steal)));
        let frame = t.frames.last().unwrap();
        let runner = frame.view("runner");
        let game = t.game.trusted_game();
        let uid = &game.uid(game.accessed_card().unwrap());
        let seat = &frame.seats[Runner as usize];
        assert!(!seat.to_string().contains(uid));
        assert_eq!(runner["phase"], "access");
        assert_eq!(runner["focus"]["id"], "offworld_office");
        assert_eq!(runner["focus"]["id"], seat["focus"]["id"]);
        assert!(!runner.to_string().contains(uid));
        let mut retired = frame.seats.clone();
        retired[Runner as usize]["focus"]["id"] = "retired-corp-printing".into();
        assert!(
            !perspective::project(&retired, "runner")
                .unwrap()
                .to_string()
                .contains(uid)
        );
        let hand = runner["corp"]["hand"].as_array().unwrap();
        if server == "hq" {
            assert_eq!(runner["focus"]["uid"], hand[0]["uid"]);
            assert!(hand[1..].iter().all(|c| c.get("id").is_none()));
            // Reorder the actual pile, before the seat projection has
            // replaced the physical handles and canonicalized the hand.
            let mut switched = game.clone();
            switched.corp.hand.reverse();
            let render = |g: &trace7_rules::Game| trace7_live::manual::view::recorded(g, Runner);
            assert_eq!(render(&switched), render(game));
        } else {
            assert!(hand.iter().all(|c| c.get("id").is_none()));
            assert!(frame.view("corp").get("focus").is_none());
        }
        let action = Action::Encounter(RunChoice::Steal);
        t.game = signed(&t.game, &action).0;
        t.apply(action);
        let next = t.frames.last().unwrap().view("runner");
        assert!(
            next["corp"]["hand"]
                .as_array()
                .unwrap()
                .iter()
                .all(|c| c.get("id").is_none())
        );
    }
}
