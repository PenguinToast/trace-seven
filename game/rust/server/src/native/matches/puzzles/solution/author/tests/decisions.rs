//! The recorder and solver share opponent plans, including forks that
//! reach the same card again and defenses that stop before a win.
use super::super::super::{tape, verify};
use super::{drafts::*, *};

fn line(p: &Value, n: usize) -> Value {
    author_play(&json!({"mode":"record","line":n}), p.clone()).unwrap()
}

fn cmd(kind: &str) -> Value {
    match kind {
        "run" | "approach" => json!({"kind":kind,"actor":"runner","server":"remote1"}),
        "steal" => {
            json!({"kind":"steal","actor":"runner","card":{"id":"offworld_office"},"credits":0})
        }
        "break" => {
            json!({"kind":"break","actor":"runner","credits":1,"clicks":0,"breaker":{"id":"cleaver"},"ice":{"id":"maskirovka"},"subroutines":[0,1]})
        }
        "leave" => json!({"kind":"pass","actor":"corp"}),
        "rez" => json!({"kind":"rez","actor":"corp","card":{"id":"maskirovka"},"credits":3}),
        _ => json!({"kind":kind,"actor":"runner"}),
    }
}
fn moves(kinds: &str) -> Value {
    Value::Array(kinds.split_whitespace().map(cmd).collect())
}
fn capture(p: &Value) -> Value {
    author_play(&json!({"mode":"record","capture":true}), p.clone()).unwrap()
}
fn opening() -> (Value, Value) {
    let mut p = starter();
    p["clicks"] = 3.into();
    p["servers"][1]["ice"] = json!([{"id":"maskirovka","rezzed":false}]);
    p["moves"] = moves("run");
    let out = capture(&p);
    let at = &out["offer"]["step"]["at"];
    assert!(at.is_object(), "{out}");
    (p, at.clone())
}

#[test]
fn a_turn_preview_pass_does_not_consume_the_later_trigger_answer() {
    let mut p = json!({
        "id":"turn-preview", "side":"runner", "clicks":1, "turns":2, "solutionVersion":6,
        "target":{"kind":"points"}, "defense":true,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":2,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":2,"hand":["diesel"],"deck":["unity"]},
        "servers":[{"id":"remote1","root":[{"id":"reaper_function","rezzed":true}]}],
        "rig":["stoneship_chart_room"], "moves":moves("credit end-turn pass"),
    });
    let preview = capture(&p);
    let at = &preview["offer"]["step"]["at"];
    assert_eq!(at["phase"], "choice");
    assert_eq!(at["window"], "start-window");
    assert_eq!(at["focus"], "reaper_function");
    assert_eq!(
        at["question"],
        if crate::native::matches::puzzles::WRITE_INSTRUCTIONS {
            "choice/v2/preview/TrashForNetDamage"
        } else {
            "choice/v1/answer"
        }
    );
    p["moves"] = moves("credit end-turn pass pass");
    for question in ["Trash to do {0} net damage?", "choice/v1/answer"] {
        let mut trigger = at.clone();
        trigger["question"] = question.into();
        let preview = trigger.clone();
        trigger.as_object_mut().unwrap().remove("window");
        p["decisions"] = json!([
            {"at":preview, "move":cmd("leave")},
            {"at":trigger, "move":{"actor":"corp","kind":"choice","source":{"id":"reaper_function"},"answer":true}}
        ]);
        let out = record(&p);
        assert_eq!(out["steps"][0]["rule"], 0);
        assert_eq!(out["steps"][0]["after"], 3);
        assert_eq!(out["steps"][1]["rule"], 1);
        assert_eq!(out["steps"][1]["after"], 4);
        assert_eq!(out["view"]["winner"], "corp");
        assert_eq!(out["verified"], true);
    }
}

#[test]
fn an_approach_preview_has_the_same_private_address_in_replies_and_the_editor() {
    let mut p = starter();
    p["corp"]["hand"] = json!(["hedge_fund", "ice_wall"]);
    p["corp"]["credits"] = 2.into();
    p["servers"] =
        json!([{"id":"remote1","root":[{"id":"anoetic_void","rezzed":true},"offworld_office"]}]);
    p["moves"] = moves("run approach");
    let mut editor = Editor::open(&p, &p, Side::Runner).unwrap();
    editor
        .play(&Input::deserialize(&json!({"mode":"record","capture":true})).unwrap())
        .unwrap();
    let offer = editor.offer.unwrap();
    let mut at = offer["step"]["at"].clone();
    let corp = editor.game.view(Side::Corp).unwrap();
    assert_eq!(at["window"], "approach-server");
    assert_eq!(at["phase"], "choice");
    assert_eq!(at["phase"], corp["phase"]);
    assert_eq!(at["focus"], "anoetic_void");
    assert_eq!(at["focus"], corp["focus"]["id"]);
    assert_eq!(
        at["question"],
        if crate::native::matches::puzzles::WRITE_INSTRUCTIONS {
            "choice/v2/window/ApproachServer"
        } else {
            "choice/v1/answer"
        }
    );
    let runner = editor.game.view(Side::Runner).unwrap();
    assert!(runner["earlyChoice"].is_null());
    assert!(runner["focus"].is_null());
    assert!(editor.game.observation(Side::Runner).is_err());

    let decline = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["move"]["answer"] == false)
        .unwrap();
    assert_eq!(decline["move"]["source"]["id"], "anoetic_void");
    for question in [
        "choice/v2/window/ApproachServer",
        "choice/v1/answer",
        "Pay 2₡ and trash 2 cards from HQ to end the run?",
    ] {
        at["question"] = question.into();
        p["decisions"] = json!([{"at":at,"move":decline["move"]}]);
        let mut plan = Plan::load(&p).unwrap().unwrap();
        let reply = plan.choose(&editor.game, 1).unwrap().unwrap().into_move();
        let menu = Menu::new(&editor.game, Side::Corp).unwrap();
        assert_eq!(
            json!(menu.record(reply.index(menu.game).unwrap()).unwrap()),
            decline["move"]
        );
    }
}

#[test]
fn the_next_ice_uses_only_its_public_slot_until_rezzed() {
    for revealed in [false, true] {
        let mut p = starter();
        p["servers"][1]["ice"] = json!([{"id":"ice_wall","rezzed":revealed}, "maskirovka"]);
        p["moves"] = moves("run break");
        let mut editor = Editor::open(&p, &p, Side::Runner).unwrap();
        editor
            .play(&Input::deserialize(&json!({"mode":"record"})).unwrap())
            .unwrap();
        let menu = Menu::new(&editor.game, Side::Runner).unwrap();
        let mut step = cmd("approach");
        let slot = json!({"server":"remote1","zone":"ice","position":1});
        let named = json!({"id":"ice_wall"});
        step["ice"] = if revealed {
            named.clone()
        } else {
            slot.clone()
        };
        let expected = Step::deserialize(&step).unwrap().offered(&menu).unwrap();
        assert_eq!(
            json!(menu.record(expected.index(menu.game).unwrap()).unwrap()),
            step
        );

        for wrong in [
            if revealed { slot } else { named },
            json!({"server":"hq","zone":"ice","position":1}),
            json!({"server":"remote1","zone":"ice","position":2}),
            json!({"server":"remote1","zone":"root","position":1}),
            Value::Null,
        ] {
            step["ice"] = wrong;
            assert!(Step::deserialize(&step).unwrap().offered(&menu).is_err());
        }
    }
}

#[test]
fn a_current_offer_can_be_recorded_then_branched_without_changing_the_first_win() {
    let (mut p, at) = opening();
    p["moves"] = json!([]);
    let initial = record(&p);
    let k = key(&initial, |a| a["kind"] == "run" && a["server"] == "remote1");
    let paused = author_play(
        &json!({"mode":"record","capture":true,"includeLog":true,"action":{"key":k}}),
        p.clone(),
    )
    .unwrap();
    assert_eq!(paused["view"]["side"], "corp");
    let history = paused["log"].as_array().unwrap();
    let current = paused["view"]["logMessages"].as_array().unwrap();
    assert!(!current.is_empty() && history.ends_with(current));
    assert_eq!(
        history.len() as u64,
        paused["view"]["logCount"].as_u64().unwrap()
    );
    assert_eq!(
        paused["moves"],
        json!([{"actor":"runner","kind":"run","server":"remote1","credits":0,"clicks":1}])
    );
    assert_eq!(paused["offer"]["step"]["at"], at);
    let leave = paused["offer"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["move"]["kind"] == "pass")
        .unwrap();
    p["decisions"] = json!([{"at":at,"move":leave["move"]}]);
    p["moves"] = moves("run approach steal");
    let first = record(&p);
    assert_eq!(first["verified"], true, "{}", first["error"]);
    assert_eq!(first["view"]["side"], "runner");
    assert!(first["view"]["corp"]["deckOrder"].is_null());
    let mut prefix = p.clone();
    prefix["moves"] = moves("run");
    let seek = author_play(&json!({"mode":"record","stop":0}), prefix).unwrap();
    assert_eq!(seek["offer"]["step"]["rule"], 0);
    p["alternatives"] = json!([{"moves":moves("run break approach steal"),"decisions":[{"at":at,"move":cmd("rez"),"when":{"side":"runner","resource":"credits","atLeast":6}}]}]);
    assert_eq!(p["moves"], first["moves"]);
    let blocked = line(&p, 1);
    assert_eq!(blocked["view"]["winner"], "runner");
    assert_eq!(blocked["steps"][0]["mismatch"], true);
    assert_eq!(blocked["verified"], false);
    p["alternatives"][0]["moves"] = moves("credit run break approach steal");
    for n in 0..2 {
        assert_eq!(line(&p, n)["verified"], true, "line {n}");
        verify(&p, Side::Runner, n).unwrap();
    }
}

#[test]
fn a_defense_must_reach_its_reply_and_yield_to_a_winning_public_demonstration() {
    let (mut p, at) = opening();
    p["clicks"] = 2.into();
    p["runner"]["credits"] = 0.into();
    p["defense"] = true.into();
    p["decisions"] = json!([{"at":at,"move":cmd("rez"),"when":{"side":"runner","resource":"credits","equals":0}}]);
    assert_eq!(record(&p)["verified"], true);
    assert!(tape(&p, Side::Runner, 0, &json!({})).is_err());
    p["alternatives"] = json!([{"moves":moves("credit run approach steal"),"decisions":[{"at":at,"move":cmd("leave")}]}]);
    assert!(record(&p)["view"]["winner"].is_null());
    p["moves"] = moves("run pass credit end-turn");
    let loss = record(&p);
    assert_eq!(loss["verified"], true, "{}", loss["error"]);
    assert_eq!(loss["view"]["winner"], "corp");
    let movie = tape(&p, Side::Runner, 0, &json!({})).unwrap();
    assert_eq!(
        movie["views"].as_array().unwrap().last().unwrap()["winner"],
        "runner"
    );
    let mut wrong = p.clone();
    wrong["defense"] = false.into();
    assert!(verify(&wrong, Side::Runner, 0).is_err());
    p["moves"] = json!([]);
    assert!(verify(&p, Side::Runner, 0).is_err());
    p["defense"] = "true".into();
    assert!(Plan::load(&p).is_err());
}

#[test]
fn repeated_replies_yield_to_a_specific_later_approach_and_recheck_conditions() {
    let (mut p, at) = opening();
    let mut next = at.clone();
    next["occurrence"] = 3.into();
    p["decisions"] =
        json!([{"at":at,"move":cmd("leave"),"repeat":true},{"at":next,"move":cmd("rez")}]);
    p["moves"] = moves("run jack-out run jack-out run break approach steal");
    verify(&p, Side::Runner, 0).unwrap();
    let out = record(&p);
    let steps = out["steps"].as_array().unwrap();
    for (n, expected) in [(1, 0), (2, 0), (3, 1)] {
        assert!(
            steps
                .iter()
                .any(|s| s["at"]["occurrence"] == n && s["rule"] == expected),
            "{steps:?}"
        );
    }
    p["decisions"] = json!([{"at":at,"move":cmd("leave"),"repeat":true,"when":{"side":"runner","resource":"credits","atMost":5}}]);
    p["moves"] = moves("run jack-out credit run");
    let later = capture(&p);
    assert_eq!(later["offer"]["step"]["at"]["occurrence"], 2);
    assert!(later["offer"]["step"]["rule"].is_null());
}

#[test]
fn illegal_and_unmatched_replies_do_not_claim_a_visit_but_delegation_consumes_one() {
    let (mut p, at) = opening();
    p["decisions"] = json!([{"at":at,"move":cmd("rez"),"when":{"side":"runner","resource":"credits","equals":0}}]);
    let mut rez = cmd("rez");
    rez["credits"] = 2.into();
    p["alternatives"] = json!([{"moves":[],"decisions":[{"at":at,"move":rez}]}]);
    let mut editor = Editor::open(&p, &p, Side::Runner).unwrap();
    let step = Step::deserialize(&p["moves"][0]).unwrap();
    let run = step.selection(&editor.game).unwrap();
    editor.apply(Side::Runner, run).unwrap();
    let g = &editor.game;
    for delegate in [false, true] {
        if delegate {
            p["alternatives"]
                .as_array_mut()
                .unwrap()
                .push(json!({"moves":[],"decisions":[{"at":at}]}));
        }
        let mut plan = Plan::load(&p).unwrap().unwrap();
        assert!(plan.choose(g, 2).unwrap().is_none());
        if delegate {
            assert_eq!(plan.used(2), Some(0));
            assert!(plan.reached(2));
        } else {
            assert!(plan.used(2).is_none());
            assert!(!plan.reached(0));
        }
    }
    p["decisions"] = json!([{"at":at,"key":"23.1"}]);
    assert!(Plan::load(&p).is_err());
}

#[test]
fn identical_replay_facts_resolve_to_the_original_grip_or_stack_choice() {
    let mut p = starter();
    p["active"] = "corp".into();
    p["clicks"] = 1.into();
    p["corp"]["identity"] = "hyoubu_institute_absolute_clarity".into();
    p["runner"]["hand"] = json!(["sure_gamble"]);
    p["servers"][1]["ice"] = json!([]);
    let start = &capture(&p)["offer"];
    let ability = &start["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["move"]["kind"] == "ability")
        .unwrap()["move"];
    p["decisions"] = json!([{"at":start["step"]["at"],"move":ability}]);
    let offer = &capture(&p)["offer"];
    let options = offer["options"].as_array().unwrap();
    assert_eq!(options.len(), 2, "{offer}");
    let mut ambiguous = options[0]["move"].clone();
    let variant = ambiguous
        .as_object_mut()
        .unwrap()
        .remove("variant")
        .unwrap();
    assert_ne!(options[1]["move"]["variant"], variant);
    let mut editor = Editor::open(&p, &p, Side::Runner).unwrap();
    let view = |e: &Editor| {
        super::super::super::with_modes(
            &e.game,
            Side::Corp,
            e.game.acting_view(Side::Corp).unwrap(),
        )
    };
    let chosen = Step::deserialize(ability)
        .unwrap()
        .selection(&editor.game)
        .unwrap();
    editor.apply(Side::Corp, chosen).unwrap();
    let mut v = view(&editor);
    let keys = v["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["key"].clone())
        .collect::<Vec<_>>();
    let resolve = |v: &Value, m: &Value| {
        Step::deserialize(m)
            .unwrap()
            .resolve(v)
            .map(|i| v["actions"][i]["key"].clone())
    };
    v["actions"].as_array_mut().unwrap().reverse();
    assert_eq!(resolve(&v, &options[0]["move"]), Some(keys[0].clone()));
    for a in v["actions"].as_array_mut().unwrap() {
        a["labelMessage"] = json!({"key":"same"});
    }
    for (i, title) in ["Sure Gamble", "Unity"].into_iter().enumerate() {
        let movement = &options[i]["move"];
        assert_eq!(resolve(&v, movement), Some(keys[i].clone()));
        let quoted = Step::deserialize(movement).unwrap();
        assert_eq!(
            quoted
                .selection(&editor.game)
                .unwrap()
                .index(&editor.game)
                .unwrap(),
            i
        );
        let mut outdated = movement.clone();
        outdated["credits"] = json!(99);
        assert!(
            Step::deserialize(&outdated)
                .unwrap()
                .selection(&editor.game)
                .is_err()
        );
        outdated = movement.clone();
        outdated["actor"] = json!("runner");
        assert!(
            Step::deserialize(&outdated)
                .unwrap()
                .selection(&editor.game)
                .is_err()
        );
        p["moves"] = moves("run approach steal");
        p["decisions"].as_array_mut().unwrap().truncate(1);
        p["decisions"]
            .as_array_mut()
            .unwrap()
            .push(json!({"at":offer["step"]["at"],"move":movement}));
        let movie = tape(&p, Side::Runner, 0, &json!({})).unwrap();
        assert!(
            movie["views"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["logMessages"].to_string().contains(title)),
            "{title} {:?}",
            movie["views"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| &v["logMessages"])
                .collect::<Vec<_>>()
        );
    }
    assert!(resolve(&v, &ambiguous).is_none());
    assert!(
        Step::deserialize(&ambiguous)
            .unwrap()
            .selection(&editor.game)
            .is_err()
    );
    v["actions"].as_array_mut().unwrap().truncate(1);
    assert!(resolve(&v, &options[0]["move"]).is_none());
    assert!(resolve(&v, &options[1]["move"]).is_none());
    for bad in [
        json!("1"),
        json!("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
        json!(true),
    ] {
        ambiguous["variant"] = bad;
        assert!(Step::deserialize(&ambiguous).is_err());
    }
}

mod lines;

#[test]
fn authored_replacements_and_discards_use_the_same_copies_and_actual_price_as_live_selection() {
    use crate::native::{
        matches::{
            plan::{Choice, Plan as Selection},
            sample_position,
        },
        puzzles::validate_draft,
    };
    let mut p = sample_position(Side::Corp);
    p["corp"]["hand"] = json!([
        "ping",
        "hedge_fund",
        "hedge_fund",
        "hedge_fund",
        "hedge_fund",
        "hedge_fund",
        "hedge_fund",
        "hedge_fund",
        "hedge_fund"
    ]);
    p["servers"][1]["ice"] = json!(["maskirovka", "maskirovka"]);
    p["turns"] = 2.into();
    let mut live = Editor::open(&p, &p, Side::Corp).unwrap();
    let start = record(&p);
    let ice = &start["view"]["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "remote1")
        .unwrap()["ice"];
    let select = |board: &Value, key: &Value| {
        board["view"]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .position(|a| a["key"] == *key)
            .unwrap()
    };
    let k = key(&start, |a| a["id"] == "ping" && a["server"] == "remote1");
    let id = ice[1]["uid"].as_str().unwrap();
    let choice = Choice::planned(
        &live.game,
        Side::Corp,
        select(&start, &k),
        Selection::Install(vec![id.into()]),
    )
    .unwrap();
    let installed = apply(&mut p, json!({"key":k,"plan":{"trashInstalled":[id]}}));
    let original = &installed["moves"][0];
    assert!(original["variant"].is_string());
    let played = Step::deserialize(original)
        .unwrap()
        .selection(&live.game)
        .unwrap();
    let m =
        super::super::super::played_move(&live.game, &start["view"], original, &played).unwrap();
    live.apply(Side::Corp, choice).unwrap();
    let expected = seat(&live.game, Side::Corp, &live.timing).unwrap();
    assert_eq!(installed["view"]["servers"], expected["servers"]);
    assert_eq!(installed["moves"].as_array().unwrap().len(), 1);
    assert_eq!(m["kind"], "install");
    assert_eq!(
        m["credits"],
        start["view"]["corp"]["credits"].as_i64().unwrap()
            - installed["view"]["corp"]["credits"].as_i64().unwrap()
    );
    let end = key(&installed, |a| a["kind"] == "end-turn");
    let i = select(&installed, &end);
    assert_eq!(installed["view"]["actions"][i]["discardCount"], 2);
    let hand = installed["view"]["corp"]["hand"].as_array().unwrap();
    let discards: Vec<_> = hand[hand.len() - 2..]
        .iter()
        .map(|c| c["uid"].as_str().unwrap().to_owned())
        .collect();
    let invalid = author_play(
        &json!({"mode":"record","action":{"key":end,"plan":{"discards":&discards[..1]}}}),
        p.clone(),
    )
    .unwrap();
    assert!(invalid["error"]["key"].is_string());
    assert_eq!(invalid["moves"], p["moves"]);
    let choice = Choice::planned(
        &live.game,
        Side::Corp,
        i,
        Selection::Discards(discards.clone()),
    )
    .unwrap();
    live.apply(Side::Corp, choice).unwrap();
    let done = author_play(
        &json!({"mode":"record","capture":true,"action":{"key":end,"plan":{"discards":discards}}}),
        p.clone(),
    )
    .unwrap();
    assert_eq!(done["moves"].as_array().unwrap().len(), 2);
    let expected = live.game.view(Side::Corp).unwrap();
    let actual = done["offer"].get("board").unwrap_or(&done["view"]);
    let ids = |v: &Value| {
        v["corp"]["discard"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["uid"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(actual), ids(&expected));
    let mut saved = p.clone();
    saved["id"] = "changed-seed".into();
    saved["moves"] = done["moves"].clone();
    assert_eq!(record(&validate_draft(&saved).unwrap())["validCount"], 2);
    p["moves"][0]["bundle"] = json!({"orderKeys":installed["moves"]});
    assert!(validate_draft(&p).is_err());
}
mod forks;
