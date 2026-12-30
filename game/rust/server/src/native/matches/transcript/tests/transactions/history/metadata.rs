//! Decision metadata at the private access boundary. Every applied action
//! also round-trips through the same authenticated frame as a cold read.
use super::*;
use std::collections::HashSet;

fn central(print: &str, credits: i16, rig: Value) -> Table {
    let mut t = ledger::table(SYNDICATE, json!([print, print]), rig, json!([]), credits, 0);
    t.smart();
    t
}

fn access(t: &mut Table, server: &str) {
    t.step(Action::Run(server.into()));
    for _ in 0..20 {
        let menu = t.game.menu(t.game.trusted_game().side);
        if menu.contains(&Action::Encounter(RunChoice::Leave)) {
            return;
        }
        assert!(menu.contains(&Action::Continue), "{menu:?}");
        t.apply(Action::Continue);
    }
    panic!("missing access")
}

fn quote(t: &Table, access: &str) -> Value {
    let v = t.game.view(Runner).unwrap();
    v["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["access"] == access)
        .unwrap_or_else(|| panic!("missing {access} in {}", v["actions"]))
        .clone()
}

fn shortfall(value: &Value) -> bool {
    match value {
        Value::Object(map) => {
            (value["args"]["0"] == 5 && value["args"]["1"] == 4) || map.values().any(shortfall)
        }
        Value::Array(rows) => rows.iter().any(shortfall),
        _ => false,
    }
}

#[test]
fn leaving_an_unaffordable_agenda_discloses_the_quote_only_to_the_runner() {
    let mut t = central("bellona", 4, json!([]));
    let top = t.game.trusted_game().corp.deck[0].uid;
    access(&mut t, "rd");
    let v = t.game.view(Runner).unwrap();
    assert_eq!(v["phase"], "access");
    assert!(shortfall(&v["pickHintMessage"]), "{}", v["pickHintMessage"]);
    assert_eq!(v["actions"].as_array().unwrap().len(), 1);
    quote(&t, "leave");
    for viewer in ["corp", "public"] {
        let v = t.frames.last().unwrap().view(viewer);
        for key in ["pickHintMessage", "focus", "accessing"] {
            assert!(v.get(key).is_none(), "{viewer} {key}");
        }
        assert!(v["actions"].as_array().is_none_or(Vec::is_empty));
        assert!(
            history(&t, viewer, "events")
                .iter()
                .all(|e| e.get("access").is_none())
        );
    }
    t.apply(Action::Encounter(RunChoice::Leave));
    let g = t.game.trusted_game();
    assert_eq!(g.corp.deck[0].uid, top);
    assert_eq!((g.runner.credits, g.runner.points), (4, 0));
}

#[test]
fn a_prevented_net_cost_is_private_at_access_and_after_refusal() {
    let mut t = Table::position(json!({
        "id":"prevented","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":SYNDICATE,"credits":8,"deck":["obokata_protocol","hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":5,"deck":["diesel"],
            "hand":["sure_gamble","sure_gamble","diesel","diesel"]},
        "rig":["r_d_interface","guru_davinder"]
    }));
    let key = "Can’t steal · you can’t pay net damage as a cost.";
    t.smart();
    access(&mut t, "rd");
    assert_eq!(t.game.menu(Runner), [Action::Encounter(RunChoice::Leave)]);
    assert_eq!(t.game.view(Runner).unwrap()["pickHintMessage"]["key"], key);
    for viewer in ["corp", "public"] {
        let board = t.frames.last().unwrap().view(viewer);
        assert!(board["pickHintMessage"].is_null());
        assert!(board["accessing"].is_null());
    }
    t.apply(Action::Encounter(RunChoice::Leave));
    let g = t.game.trusted_game();
    assert_eq!((g.runner.hand.len(), g.runner.points), (4, 0));
    let board = t.game.view(Runner).unwrap();
    assert_eq!(board["priorAccess"]["summaryMessage"]["key"], key);
    assert_eq!(board["priorAccess"]["id"], "obokata_protocol");
    assert_eq!(board["priorAccess"]["index"], 1);
    for viewer in ["corp", "public"] {
        let board = t.frames.last().unwrap().view(viewer);
        assert!(board["priorAccess"].is_null());
        assert!(!board.to_string().contains("obokata_protocol"));
        assert!(!board.to_string().contains("Obokata Protocol"));
        assert!(!board.to_string().contains(key));
    }
}

#[test]
fn removal_records_the_paid_price_and_tool_only_for_the_runner() {
    let mut t = central(
        "marilyn_campaign",
        5,
        json!(["r_d_interface", "salsette_slums"]),
    );
    let [first, second] = std::array::from_fn(|i| t.game.trusted_game().corp.deck[i].uid);
    access(&mut t, "rd");
    t.choose(|a| {
        matches!(
            a,
            Action::Encounter(RunChoice::RemoveAccess { cost: 3, .. })
        )
    });
    let g = t.game.trusted_game();
    assert_eq!(g.runner.credits, 2);
    assert_eq!(g.accessed_card(), Some(second));
    assert_eq!(g.corp.removed[0].uid, first);
    assert!(g.corp.discard.is_empty());
    let board = t.game.view(Runner).unwrap();
    let prior = &board["priorAccess"];
    assert_eq!(prior["id"], "marilyn_campaign");
    assert_eq!(prior["index"], 1);
    let summary = &prior["summaryMessage"]["args"];
    assert_eq!(summary["0"]["key"], "Removed from game with {0}");
    let tool = &summary["0"]["args"]["0"];
    assert_eq!(tool["key"], "@card");
    assert_eq!(tool["args"]["0"], "Salsette Slums");
    assert_eq!(summary["1"], json!({"key":"paid {0}₡","args":{"0":3}}));
    for viewer in ["corp", "public"] {
        let board = t.frames.last().unwrap().view(viewer);
        assert!(board["priorAccess"].is_null());
        assert!(board["accessing"].is_null());
    }
}

#[test]
fn two_agendas_of_the_same_print_have_independent_steal_quotes() {
    let mut t = central("bellona", 6, json!(["r_d_interface"]));
    let [first, second] = std::array::from_fn(|i| t.game.trusted_game().corp.deck[i].uid);
    access(&mut t, "rd");
    assert!(t.game.view(Runner).unwrap().get("priorAccess").is_none());
    t.apply(Action::Encounter(RunChoice::Leave));
    assert_eq!(
        t.game.view(Runner).unwrap()["priorAccess"],
        json!({"id":"bellona","index":1,"summaryMessage":{"key":"Left in R&D"}})
    );
    for viewer in ["corp", "public"] {
        assert!(
            t.frames
                .last()
                .unwrap()
                .view(viewer)
                .get("priorAccess")
                .is_none()
        );
    }
    assert_eq!(quote(&t, "steal")["poolAfter"], 1);
    t.apply(Action::Encounter(RunChoice::Steal));
    let g = t.game.trusted_game();
    assert_eq!(g.runner.credits, 1);
    assert!(g.runner.scored.iter().any(|p| p.uid == second));
    assert_eq!(g.corp.deck[0].uid, first);
    assert!(t.game.view(Runner).unwrap().get("priorAccess").is_none());
}

#[test]
fn a_hosted_trash_payment_never_promises_an_unconditional_pool_debit() {
    let mut t = central(
        "nico_campaign",
        5,
        json!([{"id":"azimat","counters":{"credit":2}}]),
    );
    let top = t.game.trusted_game().corp.deck[0].uid;
    access(&mut t, "rd");
    let trash = quote(&t, "trash");
    assert_eq!(trash["creditCost"], 2);
    assert!(trash.get("poolAfter").is_none());
    t.choose(|a| matches!(a, Action::Encounter(RunChoice::Trash(_))));
    let g = t.game.trusted_game();
    assert_eq!(g.runner.credits, 5);
    assert_eq!(g.rig[0].credits, 0);
    assert!(g.corp.discard.iter().any(|p| p.uid == top));
}

#[test]
fn the_missed_steal_is_private_even_when_archives_batches_the_remaining_cards() {
    let mut discard = vec!["hedge_fund"; 7];
    discard.push("bellona");
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":SYNDICATE,"credits":5,"discard":discard,"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":4,"deck":["diesel"]}
    }));
    t.smart();
    t.step(Action::Run("archives".into()));
    for _ in 0..20 {
        if t.game.trusted_game().run.is_none() {
            break;
        }
        let menu = t.game.menu(t.game.trusted_game().side);
        assert!(menu.contains(&Action::Continue), "{menu:?}");
        t.apply(Action::Continue);
    }
    let g = t.game.trusted_game();
    assert!(g.run.is_none());
    assert_eq!(g.corp.discard.len(), 8);
    assert!(g.corp.discard.iter().any(|p| p.id.name() == "bellona"));
    for viewer in VIEWERS {
        let events = history(&t, viewer, "events");
        let blocked = events
            .iter()
            .filter(|e| e["kind"] == "run" && e["blockedSteal"] == "bellona")
            .count();
        assert_eq!(
            blocked,
            usize::from(viewer == "runner"),
            "{viewer}: {events:?}"
        );
        let logs = history(&t, viewer, "logMessages");
        assert_eq!(logs.iter().any(shortfall), viewer == "runner", "{logs:?}");
        assert!(
            logs.iter().any(|m| m["message"]["args"]["n"] == 7),
            "{logs:?}"
        );
    }
}

#[test]
fn repeat_breaches_assign_new_private_event_ids_and_restart_the_access_index() {
    let mut t = central("spin_doctor", 5, json!(["r_d_interface"]));
    let top = t.game.trusted_game().corp.deck[0].uid;
    for _ in 0..2 {
        access(&mut t, "rd");
        for _ in 0..2 {
            t.apply(Action::Encounter(RunChoice::Leave));
        }
    }
    assert_eq!(t.game.trusted_game().corp.deck[0].uid, top);
    for viewer in ["corp", "public"] {
        assert!(
            history(&t, viewer, "events")
                .iter()
                .all(|e| e.get("access").is_none())
        );
    }
    let events = history(&t, "runner", "events");
    let accesses = events
        .iter()
        .filter(|e| e.get("access").is_some())
        .collect::<Vec<_>>();
    assert_eq!(
        accesses
            .iter()
            .map(|e| e["eventId"].as_str().unwrap())
            .collect::<HashSet<_>>()
            .len(),
        4
    );
    for (e, i) in accesses.into_iter().zip([1, 2, 1, 2]) {
        assert_eq!(
            e["access"],
            json!({"id":"spin_doctor","from":"rd","index":i,"total":2})
        );
    }
}

#[test]
fn trashing_a_hidden_access_names_the_card_and_zone_without_the_old_handle() {
    let mut t = central("spin_doctor", 5, json!([]));
    let g = t.game.trusted_game();
    let handle = g.uid(g.corp.deck[0].uid);
    access(&mut t, "rd");
    t.choose(|a| matches!(a, Action::Encounter(RunChoice::Trash(_))));
    for viewer in ["corp", "runner"] {
        let events = history(&t, viewer, "events");
        let trash = events.iter().rev().find(|e| e["kind"] == "trash").unwrap();
        assert_eq!(trash["id"], "spin_doctor");
        assert_eq!(trash["zone"], "deck");
        assert_eq!(trash["from"], "rd");
        assert!(events.iter().all(|e| !e.to_string().contains(&handle)));
    }
}

#[test]
fn psi_bids_are_indistinguishable_until_both_choices_commit() {
    let sealed = |bid| {
        let mut t = ledger::table(
            SYNDICATE,
            json!(["hedge_fund"]),
            json!([]),
            json!([{"id":"hq","root":[{"id":"adrian_seis","rezzed":true}]}]),
            10,
            0,
        );
        t.step(Action::Run("hq".into()));
        for _ in 0..20 {
            if t.game.menu(Corp).contains(&Action::Bid(bid)) {
                break;
            }
            t.apply(Action::Continue);
        }
        let before = t.game.trusted_game().disclosure();
        t.apply(Action::Bid(bid));
        assert!(t.game.trusted_game().reversible_since(before));
        let runner = t.last()[Runner as usize].clone();
        let public = t.frames.last().unwrap().view("public");
        let question = &runner["psiBid"];
        assert_eq!(question["id"], "adrian_seis");
        for (field, key) in [
            ("matchMessage", "Skip {0}"),
            ("differMessage", "Access only {0}"),
        ] {
            assert_eq!(question[field]["key"], key);
            let card = &question[field]["args"]["0"];
            assert_eq!(card["key"], "@card");
            assert_eq!(card["args"]["0"], "Adrian Seis");
        }
        let prompt = &runner["promptMessage"];
        assert_eq!(
            prompt["key"],
            "Psi game · Matching bids · {0} · Different bids · {1}"
        );
        assert_eq!(prompt["args"]["0"], question["matchMessage"]);
        assert_eq!(prompt["args"]["1"], question["differMessage"]);
        assert!(public.get("promptMessage").is_none());
        t.apply(Action::Bid(0));
        assert!(!t.game.trusted_game().reversible_since(before));
        for viewer in VIEWERS {
            let events = history(&t, viewer, "events");
            let result = events.iter().find(|e| e["kind"] == "psi").unwrap();
            assert_eq!(result["corp"], bid);
            assert_eq!(result["runner"], 0);
            assert_eq!(
                result["effectMessage"],
                question[if bid == 0 {
                    "matchMessage"
                } else {
                    "differMessage"
                }]
            );
        }
        (runner, public)
    };
    assert_eq!(sealed(0), sealed(2));
}

#[test]
fn a_mulligan_records_two_disjoint_hands_and_only_the_owner_receives_the_handles() {
    let seed = "opening-hands";
    let mut t = Table::new(fixed_game(seed, "starter"));
    let hand = |game: &ManualMatch| {
        let g = game.trusted_game();
        g.corp.hand.iter().map(|p| g.uid(p.uid)).collect::<Vec<_>>()
    };
    let first = hand(&t.game);
    let facts = Events::capture(&t.game);
    let opening = SIDES.map(|seat| {
        let mut v = board::view(&t.game, seat);
        facts.project(&t.game, seat, Corp, "opening", &mut v);
        v
    });
    t.apply_in(
        Action::Mulligan,
        Binding {
            seed,
            formats: ["starter"; 2],
            ..binding(&t.game)
        },
    );
    let second = hand(&t.game);
    assert_eq!(
        first.iter().chain(&second).collect::<HashSet<_>>().len(),
        10
    );
    for side in SIDES {
        let i = side as usize;
        for (frame, expected) in [(&opening[i], &first), (&t.last()[i], &second)] {
            let draws = frame["events"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| e["kind"] == "draw" && e["side"] == "corp")
                .collect::<Vec<_>>();
            assert_eq!(draws.len(), 1);
            assert_eq!(draws[0]["count"], 5);
            if side == Corp {
                assert_eq!(draws[0]["uids"], json!(expected));
            } else {
                assert!(draws[0].get("uids").is_none());
            }
        }
    }
}

#[test]
fn each_revealed_position_has_a_choice_without_a_trackable_deck_handle() {
    let top = ["hedge_fund", "offworld_office", "hedge_fund"];
    let mut t = ledger::table(SYNDICATE, json!(top), json!(["stargate"]), json!([]), 5, 0);
    t.smart();
    let g = t.game.trusted_game();
    let gate = g.rig[0].uid;
    let slot = g.uid(gate);
    let first = g.corp.deck[0].uid;
    let third = g.corp.deck[2].uid;
    t.choose(|a| matches!(a,Action::Ability{uid,..} if *uid==gate));
    for _ in 0..20 {
        if t.game.menu(Runner).len() == 3
            && t.game.view(Runner).unwrap()["actions"][0]["cardPick"] == true
        {
            break;
        }
        t.apply(Action::Continue);
    }
    let v = t.game.view(Runner).unwrap();
    let menu = v["actions"].as_array().unwrap();
    assert_eq!(menu.len(), 3);
    for (a, id) in menu.iter().zip(top) {
        assert_eq!(a["id"], id);
        assert_eq!(a["cardPick"], true);
        assert!(a.get("card").is_none());
    }
    for viewer in ["corp", "runner", "public", "omni"] {
        let events = history(&t, viewer, "events");
        let reveal = events.iter().find(|e| e["kind"] == "reveal").unwrap();
        assert_eq!(reveal["side"], "runner");
        assert_eq!(reveal["ids"], json!(top));
        assert_eq!(reveal["from"], "deck");
        assert_eq!(reveal["source"], "stargate");
        assert_eq!(reveal["cause"]["id"], "stargate");
        assert_eq!(reveal["cause"]["uid"], slot);
        assert_eq!(reveal["action"]["kind"], "ability");
        assert_eq!(reveal["action"]["uid"], slot);
        assert_eq!(reveal["action"]["id"], "stargate");
        assert!(reveal["action"]["key"].is_string());
    }
    t.apply(t.game.menu(Runner)[2].clone());
    let g = t.game.trusted_game();
    assert_eq!(g.corp.deck[0].uid, first);
    assert_eq!(g.corp.discard[0].uid, third);
}

#[test]
fn declining_the_agenda_reveal_creates_a_private_look_tied_to_the_play() {
    let top = ["offworld_office", "hedge_fund", "ice_wall"];
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":SYNDICATE,"credits":5,"hand":["bellona"],"deck":top},
        "runner":{"identity":CATALYST,"credits":4,"hand":["chrysopoeian_skimming"],"deck":["diesel"]}
    }));
    t.choose(|a| matches!(a, Action::Play { .. }));
    t.choose(|a| matches!(a, Action::Answer(false) | Action::Runner(Choice::Decline)));
    let events = history(&t, "runner", "events");
    let play = events
        .iter()
        .find(|e| e["kind"] == "play" && e["id"] == "chrysopoeian_skimming")
        .unwrap();
    let peek = events.iter().find(|e| e["kind"] == "look").unwrap();
    assert_eq!(peek["side"], "runner");
    assert_eq!(peek["deck"], "corp");
    assert_eq!(peek["revealed"], true);
    assert_eq!(peek["ids"], json!(top));
    assert!(play["action"].is_object());
    assert_eq!(peek["action"], play["action"]);
    assert_eq!(peek["cause"]["id"], play["id"]);
    assert_eq!(peek["cause"]["uid"], play["action"]["uid"]);
    assert_eq!(peek["cause"]["playEvent"], play["eventId"]);
    for viewer in ["corp", "public"] {
        assert!(
            history(&t, viewer, "events")
                .iter()
                .all(|e| e["kind"] != "look" && e["kind"] != "reveal")
        );
    }
}

/// Project an isolated resolution with the same audience adapters used by
/// the live table. The rules tests cover the mutations that emitted it.
fn decision_frame(game: &ManualMatch, history: &Activity) -> Frame {
    let mut facts = Events::derive(game, history);
    facts.bind_slots(&Slots::capture(game));
    let seats = SIDES.map(|seat| {
        let mut board = board::view(game, seat);
        facts.project(game, seat, Corp, "choice", &mut board);
        board
    });
    let (observers, _) =
        crate::native::matches::timeline::test_tracks(game, facts, Corp, "choice", &seats, None);
    Frame {
        seats,
        observers: Some(observers),
    }
}

fn isolated_facts(facts: Vec<Fact>) -> Activity {
    use trace7_live::manual::{Origin, Rule};
    Activity {
        break_activations: Vec::new(),
        clicks: vec![],
        modifiers: vec![],
        events: facts
            .into_iter()
            .enumerate()
            .map(|(i, fact)| JournalEntry {
                id: trace7_rules::EventId::from_raw((i + 1) as _),
                parent: None,
                origin: Origin {
                    public_slot: false,
                    face: 0,
                    invocation: 1,
                    cause: Cause::Rule(Rule::Action),
                },
                fact,
            })
            .collect(),
    }
}

#[test]
fn shared_draws_only_disclose_hand_handles_to_the_respective_seat_and_omni() {
    let t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":SYNDICATE,"credits":5,"hand":["hedge_fund"],"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":4,"hand":["cleaver"],"deck":["sure_gamble"]},
        "rig":["the_class_act"]
    }));
    let g = t.game.trusted_game();
    let cards = [
        Source::from(&g.corp.hand[0]),
        Source::from(&g.runner.hand[0]),
    ];
    let facts = isolated_facts(
        SIDES
            .into_iter()
            .map(|side| Fact::Draw {
                side,
                cards: vec![cards[side as usize]],
            })
            .collect(),
    );
    let frame = decision_frame(&t.game, &facts);
    for viewer in ["corp", "runner", "omni", "public"] {
        let v = frame.view(viewer);
        let draws = v["events"].as_array().unwrap();
        assert_eq!(draws.len(), 2);
        for (i, owner) in ["corp", "runner"].into_iter().enumerate() {
            assert_eq!(draws[i]["kind"], "draw");
            assert_eq!(draws[i]["side"], owner);
            assert_eq!(draws[i]["count"], 1);
            let uid = g.public_handle(cards[i].handle);
            if viewer == owner || viewer == "omni" {
                assert_eq!(draws[i]["uids"], json!([uid]), "{viewer}: {draws:?}");
            } else {
                assert!(draws[i].get("uids").is_none());
                assert!(!v["events"].to_string().contains(&uid));
            }
        }
    }
}

#[test]
fn a_facedown_trash_preserves_the_installed_slot_but_never_the_opposing_hand_handle() {
    use trace7_rules::Location;
    let t = Table::position(json!({
        "id":"quoted","side":"corp","clicks":3,"target":{"kind":"points"},
        "corp":{"identity":SYNDICATE,"credits":5,"hand":["hedge_fund"],"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":5,"deck":["diesel"]},
        "servers":[{"id":"remote1","root":["spin_doctor"]}]
    }));
    let g = t.game.trusted_game();
    let installed = Source::from(&g.server("remote1").unwrap().root[0]);
    let held = Source::from(&g.corp.hand[0]);
    let facts = isolated_facts(
        [
            (installed, Location::Installed(Some("remote1".to_string()))),
            (held, Location::Hand),
        ]
        .into_iter()
        .map(|(card, from)| Fact::Trash {
            card,
            from,
            by: Some(Corp),
            faceup: false,
            prevented_draw: false,
            payment: None,
            into_deck: false,
        })
        .collect(),
    );
    let frame = decision_frame(&t.game, &facts);
    for viewer in ["corp", "runner", "omni", "public"] {
        let v = frame.view(viewer);
        let events = v["events"].as_array().unwrap();
        assert_eq!(events.len(), 2);
        let privileged = matches!(viewer, "corp" | "omni");
        for (i, (card, zone, from)) in [(installed, "installed", "remote1"), (held, "hand", "hq")]
            .into_iter()
            .enumerate()
        {
            let row = &events[i];
            assert_eq!(row["kind"], "trash");
            assert_eq!(row["side"], "corp");
            assert_eq!(row["zone"], zone);
            assert_eq!(row["from"], from);
            assert_eq!(
                row["id"].as_str(),
                privileged.then(|| card.print.name()),
                "{viewer}: {row}"
            );
            let handle = g.public_handle(card.handle);
            assert_eq!(
                row["uid"].as_str(),
                (i == 0 || privileged).then_some(handle.as_str()),
                "{viewer}: {row}"
            );
        }
    }
}

#[test]
fn an_uninstall_reaction_removes_from_the_heap_after_the_installation_is_trashed() {
    use trace7_live::manual::RunnerChoice;
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":SYNDICATE,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":4,"hand":["cleaver"],"deck":["sure_gamble"]},
        "rig":["nanuq"]
    }));
    let install = (0..6)
        .find_map(|_| {
            let install = t
                .game
                .menu(Runner)
                .iter()
                .find(|a| matches!(a, Action::Install { .. }))
                .cloned();
            if install.is_none() {
                t.apply(Action::Continue);
            }
            install
        })
        .expect("Cleaver install");
    let program = t.game.trusted_game().rig[0].uid;
    t.commit(install, binding(&t.game), |game, actor, i| {
        game.apply_review(actor, game.revision(), i, None).unwrap()
    });
    t.apply(Action::Runner(RunnerChoice::Replace(program)));
    assert_eq!(t.game.trusted_game().runner.removed[0].uid, program);
    for v in t.last() {
        let rows = v["events"].as_array().unwrap();
        let trash: Vec<_> = rows.iter().filter(|r| r["kind"] == "trash").collect();
        assert_eq!(trash.len(), 1, "{rows:?}");
        assert_eq!(trash[0]["id"], "nanuq");
        assert!(trash[0].get("removed").is_none(), "{rows:?}");
        let moves: Vec<_> = rows
            .iter()
            .filter(|r| {
                r["id"] == "nanuq" && matches!(r["kind"].as_str(), Some("trash" | "remove"))
            })
            .map(|r| (&r["kind"], &r["zone"]))
            .collect();
        assert_eq!(
            json!(moves),
            json!([["trash", "installed"], ["remove", "discard"]]),
            "{rows:?}"
        );
    }
}

#[test]
fn losing_cards_to_damage_has_no_separate_trash_receipts() {
    let t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":SYNDICATE,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":4,"hand":["cleaver","diesel"],"deck":["sure_gamble"]}
    }));
    let mut g = t.game.trusted_game().clone();
    g.begin_recording();
    g.damage(2, trace7_rules::cards::behavior::Damage::Net)
        .unwrap();
    let mut events = Events::derive(&t.game, g.activity());
    events.bind_slots(&Slots::capture(&t.game));
    let post = ManualMatch::opened(g.clone());
    for seat in SIDES {
        let mut v = board::view(&post, seat);
        events.project(&post, seat, Corp, "choice", &mut v);
        let rows = v["events"].as_array().unwrap();
        assert!(rows.iter().all(|r| r["kind"] != "trash"), "{rows:?}");
        let damage = rows.iter().find(|r| r["kind"] == "damage").unwrap();
        assert_eq!(damage["lost"].as_array().unwrap().len(), 2);
    }
}

#[test]
fn a_private_transfer_never_inherits_visibility_from_a_same_title_or_group_reveal() {
    use trace7_rules::Location;
    let t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":SYNDICATE,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":4,"hand":["cleaver"],"deck":["cleaver"]}
    }));
    let g = t.game.trusted_game();
    let card = Source::from(&g.runner.hand[0]);
    for n in [1, 2] {
        let facts = isolated_facts(vec![
            Fact::Reveal {
                side: Runner,
                ids: vec![card.print; n],
                from: Some(Location::Deck),
                by_source: false,
            },
            Fact::ToHand {
                card,
                from: Location::Deck,
                public: false,
                revealed: false,
            },
        ]);
        let frame = decision_frame(&t.game, &facts);
        for viewer in ["corp", "public"] {
            let v = frame.view(viewer);
            let event = v["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["kind"] == "transfer")
                .unwrap();
            assert!(event.get("revealed").is_none(), "{event}");
            assert!(event.get("handUid").is_none(), "{event}");
            assert!(!event.to_string().contains(&g.public_handle(card.handle)));
        }
    }
}

#[test]
fn foundry_moves_the_selected_copy_and_only_hq_knows_its_new_handle() {
    const FOUNDRY: &str = "the_foundry_refining_the_process";
    let mut t = ledger::table(
        FOUNDRY,
        json!(["tithe", "tithe", "hedge_fund"]),
        json!([]),
        json!([{"id":"hq","ice":[{"id":"tithe","rezzed":false}]}]),
        5,
        0,
    );
    t.step(Action::Run("hq".into()));
    t.choose(|a| matches!(a, Action::Rez { .. }));
    t.step(Action::Answer(true));
    let g = t.game.trusted_game();
    let (other, chosen) = (g.corp.deck[0].uid, g.corp.deck[1].uid);
    let before = g.uid(chosen);
    let other_before = g.uid(other);
    t.step(Action::Select(chosen));

    let g = t.game.trusted_game();
    let hand = g.uid(chosen);
    assert_ne!(hand, before);
    assert_eq!(g.corp.hand.len(), 1);
    assert_eq!(g.corp.hand[0].uid, chosen);
    assert!(g.corp.deck.iter().any(|p| p.uid == other));
    assert_ne!(other_before, g.uid(other));
    for seat in ["corp", "runner", "public", "omni"] {
        let events = history(&t, seat, "events");
        let find = |kind: &str| events.iter().find(|e| e["kind"] == kind).unwrap();
        let reveal = find("reveal");
        let transfer = find("transfer");
        assert_eq!(reveal["ids"], json!(["tithe"]));
        assert_eq!(transfer["source"], FOUNDRY);
        assert_eq!(transfer["from"], "deck");
        assert_eq!(transfer["destination"], "hand");
        assert_eq!(transfer["revealed"], true);
        assert!(reveal["eventId"].is_string());
        assert_eq!(transfer["revealEvent"], reveal["eventId"]);
        let own = matches!(seat, "corp" | "omni");
        assert_eq!(transfer["handUid"].as_str(), own.then_some(hand.as_str()));
        if !own {
            assert!(!events.iter().any(|e| e.to_string().contains(&hand)));
        }
    }
}

#[test]
fn a_last_credit_tag_payment_waits_for_damage_across_live_and_recorded_answers() {
    use trace7_live::manual::RunnerChoice;
    for smart in [false, true] {
        let mut t = Table::position(json!({
            "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
            "corp":{"identity":SYNDICATE,"credits":6,"deck":["hedge_fund"]},
            "runner":{"identity":CATALYST,"credits":2,"tags":3,
                "hand":["diesel","diesel","diesel","sure_gamble","sure_gamble"],
                "deck":["creative_commission"]},
            "rig":["misdirection","dadiana_chacon","titanium_ribs"]
        }));
        if smart {
            t.smart();
        }
        let uid = t.game.trusted_game().rig[0].uid;
        t.step(Action::Ability { uid, index: 0 });
        t.step(Action::Runner(RunnerChoice::Amount(2)));
        for _ in 0..3 {
            let g = t.game.trusted_game();
            assert!(g.has_resolution_frames());
            assert_eq!(
                (g.runner.tags, g.runner.credits, g.runner.clicks),
                (3, 0, 2)
            );
            for seat in ["corp", "public"] {
                let v = t.frames.last().unwrap().view(seat);
                assert!(v["actions"].as_array().is_none_or(Vec::is_empty));
                assert!(!v.to_string().contains("sure_gamble"));
            }
            t.choose(|a| matches!(a, Action::Select(_)));
        }
        let g = t.game.trusted_game();
        assert!(!g.has_resolution_frames());
        assert_eq!(
            (g.runner.tags, g.runner.credits, g.runner.clicks),
            (1, 0, 2)
        );
        assert_eq!(g.runner.hand.len(), 2);
    }
}
