//! Native counterparts of tests/server/puzzleHosting.test.ts.
use super::{positions::*, *};
use serde_json::json;
use trace7_live::manual::puzzle::decks;

fn ice<'a>(v: &'a Value, site: &str) -> &'a Value {
    &v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == site)
        .unwrap()["ice"][0]
}

fn counts(p: &Value) -> (usize, usize) {
    let game = ManualMatch::from_puzzle(p).unwrap();
    let g = game.trusted_game();
    let installed = g.rig.len()
        + g.servers
            .iter()
            .map(|site| site.ice.len() + site.root.len())
            .sum::<usize>();
    let cards = decks(p).unwrap();
    let total = [Corp, Runner]
        .iter()
        .map(|side| {
            1 + cards[side.name()]["cards"]
                .as_object()
                .unwrap()
                .values()
                .map(|n| n.as_u64().unwrap() as usize)
                .sum::<usize>()
        })
        .sum();
    (installed, total)
}

#[test]
fn authored_attachments_use_the_complete_rig_and_each_childs_printed_side() {
    let mut p = blank(Corp);
    p["rig"] = json!([{"id":"netchip","hosted":["garrote"]},"netchip"]);
    p["servers"] = json!([{"id":"rd","root":[{"id":"awakening_center","rezzed":true,
        "hosted":[{"id":"eli_1_0","rezzed":true,"hosted":[virus(3)]}]}]}]);
    p["intel"] = json!([{"zone":"root","server":"rd","hosts":[{"position":1},{"position":1}],"counter":"virus"}]);
    let valid = validate_draft(&p).unwrap();
    assert_eq!(counts(&valid), (6, 8));
    assert_eq!(decks(&valid).unwrap()["runner"]["cards"]["botulus"], 1);
    let facts = intel(&valid).unwrap();
    assert_eq!(facts[0]["value"], 3);
    assert!(!facts.to_string().contains("eli_1_0"));
    let mut too_small = p.clone();
    too_small["rig"].as_array_mut().unwrap().pop();
    assert!(validate_draft(&too_small).is_err());
    p["servers"][0]["root"][0]["hosted"][0]["id"] = json!("ice_wall");
    assert!(validate_draft(&p).is_err());
}

#[test]
fn trojans_remain_runner_owned_and_the_recorded_break_spends_only_the_chosen_copy() {
    let mut p = blank(Runner);
    p["servers"] = json!([
        {"id":"hq","ice":[{"id":"palisade","rezzed":false,"hosted":["botulus"]}]},
        {"id":"remote1","root":["offworld_office"],"ice":[{"id":"palisade","hosted":["hush",{"id":"botulus","counters":{"virus":1}},{"id":"botulus","counters":{"virus":2}}]}]}
    ]);
    let cards = decks(&p).unwrap();
    assert_eq!(cards["runner"]["cards"]["botulus"], 3);
    assert!(cards["corp"]["cards"]["botulus"].is_null());
    assert_eq!(counts(&p), (7, 9));
    let mut board = author(&p, "record");
    let v = &board["view"];
    assert_eq!(v["rig"], json!([]));
    assert_eq!(v["runner"]["memory"], 4);
    assert!(ice(v, "hq")["id"].is_null());
    assert_eq!(ice(v, "hq")["hosted"][0]["id"], "botulus");
    assert!(ice(v, "hq")["hosted"][0]["counters"].is_null());
    assert_eq!(ice(v, "remote1")["strength"], 2);
    for kind in ["run", "break", "approach", "steal"] {
        let view = &board["view"];
        let keys = view["actions"].as_array().unwrap();
        let option = keys
            .iter()
            .find(|a| match kind {
                "run" => a["kind"] == "run" && a["server"] == "remote1",
                "break" => {
                    a["dynamic"] == "auto-pump-and-break"
                        && a["card"] == ice(view, "remote1")["hosted"][2]["uid"]
                }
                "approach" => a["kind"] == "continue",
                "steal" => a["access"] == "steal",
                _ => false,
            })
            .unwrap_or_else(|| panic!("{kind} {keys:?}"));
        board = solution::author_play(
            &json!({"mode":"record","action":{"key":option["key"]}}),
            p.clone(),
        )
        .unwrap();
        assert!(board["error"].is_null(), "{kind} {}", board["error"]);
        p["moves"] = board["moves"].clone();
        assert_eq!(p["moves"].as_array().unwrap().last().unwrap()["kind"], kind);
    }
    assert_eq!(p["moves"][1]["breaker"]["uid"], "remote1.ice.1.hosted.3");
    assert_eq!(board["verified"], true);
    let tape = history(&validate_draft(&p).unwrap());
    let counters = |v: &Value| {
        [1, 2].map(|i| {
            ice(v, "remote1")["hosted"][i]["counters"]["virus"]
                .as_u64()
                .unwrap()
        })
    };
    assert_eq!(counters(&tape[0]), [1, 2]);
    assert_eq!(counters(tape.last().unwrap()), [1, 1]);
    assert_eq!(tape.last().unwrap()["winner"], "runner");
    assert!(tape.iter().all(|v| ice(v, "hq")["id"].is_null()));
    let g = Attempt::position(&p);
    for (host, expected) in [
        (json!({"position":1}), true),
        (json!({"id":"palisade"}), false),
    ] {
        let hidden = json!({"zone":"ice","server":"hq","hosts":[host],"card":"botulus","equals":1});
        assert_eq!(
            Condition::deserialize(&hidden)
                .unwrap()
                .matches_for(&g, Some(Runner)),
            expected
        );
    }
}

#[test]
fn nested_program_breaks_with_its_held_copies_but_only_the_program_consumes_memory() {
    let mut p = blank(Runner);
    p["servers"] = json!([{"id":"remote1","root":["offworld_office"],"ice":["tithe"]}]);
    p["rig"] = json!([
        {"id":"muse","hosted":[{"id":"matryoshka","hosted":["matryoshka",{"id":"matryoshka","faceup":false}]}]},
        {"id":"detente","hosted":["hedge_fund"]},
        {"id":"read_write_share","hosted":["cleaver"]}
    ]);
    let cards = decks(&p).unwrap();
    assert_eq!(cards["corp"]["cards"]["hedge_fund"], 1);
    assert_eq!(cards["runner"]["cards"]["matryoshka"], 3);
    assert_eq!(counts(&p), (6, 12));
    fn dolls(v: &Value) -> &[Value] {
        v["rig"][0]["hosted"][0]["hosted"].as_array().unwrap()
    }
    let mut corp = p.clone();
    corp["side"] = "corp".into();
    corp["target"] = json!({"kind":"score"});
    let v = &author(&corp, "preview")["view"];
    assert_eq!(v["runner"]["memory"], 5);
    assert_eq!(dolls(v)[0]["id"], "matryoshka");
    assert!(dolls(v)[1]["id"].is_null());
    assert_eq!(v["rig"][1]["hosted"][0]["id"], "hedge_fund");
    assert!(v["rig"][2]["hosted"][0]["id"].is_null());
    p["moves"] = json!([
       {"actor":"runner","kind":"run","server":"remote1"},
       {"actor":"runner","kind":"ability","credits":2,"mode":"break","source":{"id":"matryoshka"}},
       {"actor":"runner","kind":"subroutine","effect":"break","ice":{"id":"tithe"},"index":0},
       {"actor":"runner","kind":"subroutine","effect":"break","ice":{"id":"tithe"},"index":1},
       {"actor":"runner","kind":"approach","server":"remote1"},
       {"actor":"runner","kind":"steal","card":{"id":"offworld_office"},"credits":0}
    ]);
    for wrong in [
        json!({"index":0}),
        json!({"index":2}),
        json!({"ice":{"id":"palisade"}}),
        json!({"credits":1}),
    ] {
        let mut invalid = p.clone();
        invalid.as_object_mut().unwrap().remove("solutionPool");
        invalid["moves"][3]
            .as_object_mut()
            .unwrap()
            .extend(wrong.as_object().unwrap().clone());
        let board = author(&invalid, "record");
        assert_eq!(board["validCount"], 3);
        assert_ne!(board["verified"], true);
    }
    for older in [false, true] {
        let mut line = p.clone();
        if older {
            line.as_object_mut().unwrap().remove("solutionPool");
        } else {
            line["moves"].as_array_mut().unwrap().remove(3);
        }
        let board = author(&line, "record");
        assert_eq!(
            board["verified"], true,
            "older={older}, valid={} err={}",
            board["validCount"], board["error"]
        );
        let tape = history(&validate_draft(&line).unwrap());
        let first = &tape[0];
        assert_eq!(first["rig"][2]["hosted"][0]["id"], "cleaver");
        assert_eq!(first["rig"][0]["hosted"][0]["hostedState"], "installed");
        assert!(dolls(first).iter().all(|c| c["hostedState"] == "held"));
        assert_ne!(dolls(first)[0]["facedown"], true);
        assert_eq!(dolls(first)[1]["facedown"], true);
        let last = tape.last().unwrap();
        assert!(dolls(last).iter().all(|c| c["facedown"] == true));
        assert_eq!(last["winner"], "runner");
    }
}

#[test]
fn drafts_enforce_host_constraints_and_independent_installed_and_inventory_limits() {
    let site = |hosted: Value| json!([{"id":"hq","ice":[{"id":"palisade","hosted":hosted}]}]);
    for hosted in [
        json!(["cleaver"]),
        json!(["palisade"]),
        json!([{"id":"botulus","hosted":["hush"]}]),
        json!([{"id":"botulus","counters":{"virus":-1}}]),
    ] {
        let mut p = blank(Corp);
        p["servers"] = site(hosted);
        assert!(validate_draft(&p).is_err(), "{}", p["servers"]);
    }
    for host in [
        json!({"id":"cleaver","hosted":["botulus"]}),
        json!({"id":"muse","hosted":["botulus"]}),
        json!({"id":"muse","hosted":["cleaver","unity"]}),
        json!({"id":"asmund_pudlat","hosted":["botulus","botulus"]}),
        json!({"id":"read_write_share","hosted":[{"id":"cleaver","faceup":true}]}),
        json!({"id":"paules_cafe","hosted":[{"id":"botulus","counters":{"virus":1}}]}),
        json!({"id":"detente","hosted":[{"id":"palisade","hosted":["botulus"]}]}),
        json!({"id":"detente","hosted":[{"id":"palisade","rezzed":true}]}),
    ] {
        let mut p = blank(Corp);
        p["rig"] = json!([host]);
        assert!(validate_draft(&p).is_err(), "{host}");
    }
    let mut p = blank(Corp);
    p["rig"] = json!(vec!["cleaver"; 30]);
    p["servers"] = site(json!(vec!["botulus"; 19]));
    assert_eq!(counts(&validate_draft(&p).unwrap()).0, 50);
    p["servers"][0]["ice"][0]["hosted"]
        .as_array_mut()
        .unwrap()
        .push(json!("hush"));
    assert!(validate_draft(&p).is_err());
    let mut p = blank(Corp);
    p["runner"]["deck"] = json!(vec!["cleaver"; 99]);
    p["corp"]["deck"] = json!(vec!["palisade"; 97]);
    p["rig"] = json!([{"id":"detente","hosted":["hedge_fund"]}]);
    assert_eq!(counts(&validate_draft(&p).unwrap()), (1, 200));
    p["rig"][0]["hosted"]
        .as_array_mut()
        .unwrap()
        .push(json!("tithe"));
    assert!(validate_draft(&p).is_err());
}

#[test]
fn nested_counter_intel_masks_unnamed_hosts_and_allows_editing_but_not_publishing_stale_paths() {
    let mut p = blank(Runner);
    p["servers"] = json!([{"id":"hq","ice":[{"id":"tithe","rezzed":false,"hosted":["hush",
        {"id":"living_mural","hosted":[{"id":"gamedragon_pro","counters":{"power":3}}]}
    ]}]}]);
    p["intel"] = json!([{"zone":"ice","server":"hq","hosts":[{"position":1},{"position":2,"id":"living_mural"}],"counter":"power"}]);
    let fact = &intel(&validate_draft(&p).unwrap()).unwrap()[0];
    assert!(
        ["tithe", "hush"]
            .iter()
            .all(|s| !fact.to_string().contains(s))
    );
    assert_eq!(fact["kind"], "counter");
    assert_eq!(fact["id"], "gamedragon_pro");
    assert_eq!(fact["value"], 3);
    assert_eq!(fact["hosts"], p["intel"][0]["hosts"]);
    assert_eq!(fact["start"], 1);
    assert_eq!(fact["server"], "hq");
    p["intel"][0]["hosts"] = json!([{"position":1,"id":"palisade"}]);
    assert!(intel(&validate_draft(&p).unwrap()).is_none());
    p["intel"][0]["hosts"] = json!([{}]);
    assert!(validate_draft(&p).is_err());
}

fn virus(n: u8) -> Value {
    json!({"id":"botulus","counters":{"virus":n}})
}

#[test]
fn reply_conditions_measure_each_hosts_selected_slots_and_distinguish_missing_from_empty() {
    let mut p = blank(Runner);
    p["servers"] = json!([{"id":"hq","ice":[{"id":"tithe","hosted":[virus(2),virus(3)]},{"id":"tithe","hosted":["hush",virus(4)]},"palisade"]}]);
    p["rig"] = json!([{"id":"muse","hosted":[{"id":"read_write_share","hosted":["sure_gamble"]}]}]);
    let g = Attempt::position(&p);
    assert!(test(
        &g,
        json!({"zone":"ice","server":"hq","hosts":[{"id":"tithe"}],"start":2,"count":1,"card":"botulus","counter":"virus","equals":7})
    ));
    assert!(test(
        &g,
        json!({"zone":"ice","server":"hq","hosts":[{}],"count":1,"card":"botulus","equals":1})
    ));
    assert!(test(
        &g,
        json!({"zone":"ice","server":"hq","hosts":[{"position":3}],"equals":0})
    ));
    assert!(!test(
        &g,
        json!({"zone":"ice","server":"hq","hosts":[{"position":3,"id":"tithe"}],"equals":0})
    ));
    assert!(!test(
        &g,
        json!({"zone":"ice","server":"hq","hosts":[{"position":4}],"atMost":0})
    ));
    assert!(test(
        &g,
        json!({"zone":"rig","hosts":[{},{"id":"read_write_share"}],"card":"sure_gamble","equals":1})
    ));
    assert!(!test(
        &g,
        json!({"zone":"rig","hosts":[{},{"id":"read_write_share"}],"card":"sure_gamble","counter":"virus","equals":0})
    ));
}

#[test]
fn duplicate_trojans_keep_their_portable_paths_and_independent_counters_across_resume() {
    let mut p = blank(Runner);
    p["servers"] = json!([{"id":"hq","ice":[{"id":"palisade","hosted":[virus(4)]},{"id":"palisade","hosted":[virus(3),virus(2)]}]}]);
    let mut select = json!({"zone":"ice","server":"hq","hosts":[{"position":2,"id":"palisade"}],"start":2,"count":1,"counter":"virus"});
    p["intel"] = json!([select]);
    let fact = &intel(&p).unwrap()[0];
    assert_eq!(fact["kind"], "counter");
    assert_eq!(fact["value"], 2);
    let mut g = Attempt::position(&p);
    let opening = g.opening_frame();
    g.play([Run("hq")]);
    let path = "hq.ice.2.hosted.2";
    let uid = solution::location(&g.view(), path).unwrap()["uid"].clone();
    assert!(
        g.view()["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["card"] == uid)
    );
    p["moves"] = json!([{"kind":"run","actor":"runner","server":"hq"}]);
    let preview = author(&p, "record");
    let view = &preview["view"];
    let selected = &solution::location(view, path).unwrap()["uid"];
    let option = view["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["dynamic"] == "auto-pump-and-break" && a["card"] == *selected)
        .unwrap();
    let recorded = solution::author_play(
        &json!({"mode":"record","action":{"key":option["key"]}}),
        validate_draft(&p).unwrap(),
    )
    .unwrap();
    assert!(recorded["error"].is_null(), "{}", recorded["error"]);
    let movement = &recorded["moves"][1];
    assert_eq!(movement["kind"], "break");
    assert_eq!(movement["breaker"]["uid"], path);
    g.resume_from(Some(&opening));
    select["equals"] = 2.into();
    assert!(test(&g, select.clone()));
    let current = solution::location(&g.view(), path).unwrap()["uid"].clone();
    assert_eq!(current, uid);
    let step = solution::Step::deserialize(movement).unwrap();
    let choice = step.selection(&g.game).unwrap();
    assert_eq!(
        g.view()["actions"][choice.index(&g.game).unwrap()]["card"],
        current
    );
    g.apply(choice);
    select["equals"] = 1.into();
    assert!(test(&g, select.clone()));
    select["start"] = 1.into();
    select["equals"] = 3.into();
    assert!(test(&g, select));
}
