//! Duplicate copies in search, install and simultaneous trash prompts.
//! The script may identify a particular copy while the tape cannot identify
//! a hidden slot in the underlying deck.
use super::super::super::super::{tape, with_modes};
use super::*;

pub(super) fn replay(p: &Value, side: Side) -> Value {
    let mut movie = tape(p, side, 0, &json!({})).unwrap();
    let portable = tape(p, side, 0, &json!({"formatVersion":3})).unwrap();
    let positions = portable["steps"].as_array().unwrap();
    assert_eq!(positions.len(), movie["views"].as_array().unwrap().len());
    movie["moves"] = Value::Array(positions.iter().map(|p| p["move"].clone()).collect());
    let final_view = movie["views"].as_array().unwrap().last().unwrap();
    assert_eq!(final_view["winner"], side.name());
    movie
}

#[test]
fn a_recorder_round_trip_preserves_each_portable_action_and_split() {
    for id in ["pocket-change", "service-entrance", "double-exposure"] {
        let mut p = shipped(id);
        let side = Side::deserialize(&p["side"]).unwrap();
        let mut expected = std::mem::replace(&mut p["moves"], json!([]));
        let mut out = record(&p);
        for movement in expected.as_array_mut().unwrap() {
            if movement["kind"] == "pay" {
                movement["credits"] = 2.into();
                movement["remaining"] = json!([{"account":"pool","credits":1}]);
            }
            let i = Step::deserialize(&*movement)
                .unwrap()
                .index(&out["view"])
                .unwrap_or_else(|| panic!("{id} {movement}: {}", out["view"]["actions"]));
            let mut act = json!({"key":out["view"]["actions"][i]["key"]});
            if movement["kind"] == "pay" {
                let source = &out["view"]["funding"]["sources"][0]["uid"];
                // The shipped command above is readable by print alone.
                // A fresh recording identifies the selected source.
                assert_eq!(source, &out["view"]["rig"][0]["uid"]);
                movement["source"]["uid"] = "rig.1".into();
                act["plan"] = json!({"fundingPlan":[{"source":source,"amount":2},{"source":"pool","amount":1}]});
            }
            out = apply(&mut p, act);
            // Published scripts predate exact selectors and omit ordinary
            // click costs. A fresh recording commits the full activation.
            if matches!(movement["kind"].as_str(), Some("play" | "ability")) {
                movement["clicks"] = 1.into();
            }
            if movement["source"]["id"] == "the_holo_man" && movement["kind"] == "ability" {
                movement["credits"] = 4.into();
            }
            if movement["source"]["id"] == "capybara" {
                assert_eq!(movement["answer"], true);
                movement["credits"] = 0.into();
            }
            if matches!(
                movement["kind"].as_str(),
                Some("steal" | "ability" | "choice" | "select" | "run")
            ) || (movement["kind"] == "install" && movement["actor"] == "runner")
            {
                let saved = p["moves"].as_array().unwrap().last().unwrap();
                assert!(saved["variant"].is_string());
                movement["variant"] = saved["variant"].clone();
                // Service Entrance attacks Archives but breaches R&D via Eru.
                if movement["purpose"] == "access" {
                    assert_eq!(movement["server"], "archives");
                    movement["server"] = "rd".into();
                }
            }
        }
        assert_eq!(out["verified"], true, "{id}");
        assert_eq!(p["moves"], expected, "{id}");
        replay(&p, side);
    }
}

const OB: &str = "ob_superheavy_logistics_extract_export_excel";
fn opening(operation: &str, ice: Value, deck: Value, credits: i16, clicks: i16) -> Value {
    let mut p = sample(Side::Corp);
    p["corp"] = json!({"identity":OB,"hand":[operation],"deck":deck,"credits":credits});
    p["servers"] = json!([{"id":"hq","ice":ice},{"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":3}}]}]);
    p["clicks"] = clicks.into();
    p
}

fn finish(p: &mut Value, mut b: Value, steps: &[&str]) -> Value {
    for &kind in steps {
        let k = key(&b, |a| match kind {
            "yes" => a["answer"] == true,
            "rd" => a["server"] == "rd" || a["mode"] == "rd",
            "advance" | "score" => a["kind"] == kind && a["id"] == "offworld_office",
            "steal" => a["access"] == "steal",
            _ => a["id"] == kind || a["kind"] == kind,
        });
        b = apply(p, json!({"key":k}));
    }
    assert_eq!(b["verified"], true);
    b
}

fn rd(view: &Value) -> &Value {
    view["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "rd")
        .unwrap()
}

fn internal(p: &Value) -> Value {
    let mut e = Editor::open(p, p, Side::Corp).unwrap();
    e.play(&Input::deserialize(&json!({"mode":"record"})).unwrap())
        .unwrap();
    with_modes(
        &e.game,
        Side::Corp,
        seat(&e.game, Side::Corp, &e.timing).unwrap(),
    )
}

#[test]
fn an_ob_search_records_a_copy_among_matches_and_never_its_deck_position() {
    let mut p = opening(
        "extract",
        json!(["winchester"]),
        json!(["mavirus", "afshar", "mavirus"]),
        3,
        2,
    );
    p["moves"] = json!([
        {"kind":"play","actor":"corp","card":{"id":"extract"},"credits":3},
        {"kind":"select","actor":"corp","purpose":"trash","targets":[{"id":"winchester"}]},
        {"kind":"choice","actor":"corp","source":{"id":OB},"answer":true}
    ]);
    let search = record(&p);
    let copies: Vec<_> = search["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["id"] == "mavirus")
        .collect();
    assert_eq!(
        copies.len(),
        2,
        "{} {}",
        search["error"],
        search["view"]["actions"]
    );
    let mut reversed = internal(&p);
    reversed["actions"].as_array_mut().unwrap().reverse();
    for (i, copy) in copies.iter().enumerate() {
        let mut f = p.clone();
        let mut b = apply(&mut f, json!({"key":copy["key"]}));
        let picked = b["moves"].as_array().unwrap().last().unwrap();
        assert_eq!(picked["kind"], "install");
        assert_eq!(
            picked["card"],
            json!({"id":"mavirus","uid":format!("copy.{}",i+1)})
        );
        assert!(picked["server"].is_null() && picked["credits"].is_null());
        assert!(picked["variant"].is_string());
        let mut stale = picked.clone();
        let original = picked["variant"].as_str().unwrap();
        let changed = if original.starts_with('a') { "b" } else { "a" };
        stale["variant"] = format!("{changed}{}", &original[1..]).into();
        assert!(
            Step::deserialize(&stale)
                .unwrap()
                .resolve(&reversed)
                .is_none()
        );
        let idx = Step::deserialize(picked)
            .unwrap()
            .resolve(&reversed)
            .unwrap();
        assert_eq!(reversed["actions"][idx]["key"], copy["key"]);
        // Published searches used the original signed-offer ranking.
        // This fixture's ranks match the deck traversal, with an unrelated
        // print between them. Both saved copies must still be accepted.
        let mut old = f.clone();
        old["moves"][3]["card"]["uid"] = format!("pick.{}", i + 1).into();
        assert_eq!(record(&old)["view"], b["view"]);
        let k = key(&b, |a| a["server"] == "rd");
        b = apply(&mut f, json!({"key":k}));
        assert!(
            rd(&b["view"])["root"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["id"] == "mavirus" && c["rezzed"] == true)
        );
        finish(&mut f, b, &["advance", "score"]);
        f["id"] = "another-search-seed".into();
        let t = replay(&f, Side::Corp);
        let found = t["moves"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["kind"] == "install")
            .unwrap();
        assert_eq!(found["card"], json!({"id":"mavirus"}));
    }
}

#[test]
fn an_ob_trigger_identifies_the_trashed_copy_that_determines_the_replacement_cost() {
    let mut p = opening(
        "mutually_assured_destruction",
        json!(["winchester", "afshar", "winchester"]),
        json!(["mavirus", "diviner"]),
        8,
        4,
    );
    p["moves"] = json!([{"kind":"play","actor":"corp","card":{"id":"mutually_assured_destruction"},"clicks":3,"credits":4}]);
    let start = record(&p);
    let keys = start["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["id"] == "winchester" || a["id"] == "afshar")
        .map(|a| a["key"].clone())
        .collect::<Vec<_>>();
    assert_eq!(
        keys.len(),
        3,
        "{} {}",
        start["error"],
        start["view"]["actions"]
    );
    let order = apply(&mut p, json!({"key":keys[0],"plan":{"pickKeys":keys}}));
    let choices = order["view"]["actions"].as_array().unwrap();
    assert_eq!(choices.len(), 3, "{choices:?}");
    let view = internal(&p);
    for (i, action) in choices.iter().enumerate() {
        let mut f = p.clone();
        let movement = encode::record(&view, i).unwrap();
        assert_eq!(movement["kind"], "ability");
        let replacement = match movement["target"]["id"].as_str().unwrap() {
            "winchester" => "mavirus",
            "afshar" => "diviner",
            _ => unreachable!(),
        };
        let b = apply(&mut f, json!({"key":action["key"]}));
        let mut saved = b["moves"].as_array().unwrap().last().unwrap().clone();
        assert!(saved.as_object_mut().unwrap().remove("variant").is_some());
        assert_eq!(saved, movement);
        finish(&mut f, b, &["yes", replacement, "rd", "advance", "score"]);
        f["id"] = "trash-order".into();
        let t = replay(&f, Side::Corp);
        let end = t["views"].as_array().unwrap().last().unwrap();
        assert_eq!(end["runner"]["tags"], 3);
        let server = rd(end);
        assert!(
            ["ice", "root"]
                .iter()
                .flat_map(|k| server[*k].as_array().into_iter().flatten())
                .any(|c| c["id"] == replacement && c["rezzed"] == true)
        );
    }
}

#[test]
fn cataloguer_requires_a_permutation_of_the_duplicate_top_cards() {
    let mut p = sample(Side::Runner);
    p["rig"] = json!([{"id":"cataloguer","counters":{"power":2}}]);
    p["corp"]["deck"] = json!(["hedge_fund", "offworld_office", "hedge_fund", "tithe"]);
    p["target"] = json!({"kind":"steal","card":"offworld_office","server":"rd"});
    p["servers"] = json!([]);
    p["moves"] = json!([
        {"kind":"run","actor":"runner","server":"rd"},
        {"kind":"approach","actor":"runner","server":"rd"},
        {"kind":"choice","actor":"runner","source":{"id":"cataloguer"},"answer":true}
    ]);
    let start = record(&p);
    let actions = start["view"]["actions"].as_array().unwrap();
    assert!(actions.iter().all(|a| a["card"].is_null()));
    let keys = [2, 3, 4, 1].map(|n| key(&start, |a| a["deckPosition"] == n));
    let repeated=author_play(&json!({"mode":"record","action":{"key":keys[0],"plan":{"pickKeys":[keys[0],keys[1],keys[2],keys[1]]}}}),p.clone()).unwrap();
    assert!(repeated["error"].is_object());
    assert_eq!(repeated["moves"], p["moves"]);
    let b = apply(&mut p, json!({"key":keys[0],"plan":{"pickKeys":keys}}));
    let selected = b["moves"].as_array().unwrap().last().unwrap();
    let picks = selected["bundle"]["pickKeys"].as_array().unwrap();
    assert_eq!(
        picks[0]["targets"][0]["id"], "offworld_office",
        "{selected}"
    );
    assert_eq!(
        picks[1]["targets"][0],
        json!({"id":"hedge_fund","uid":"top.3"})
    );
    assert_eq!(picks[2]["targets"][0]["id"], "tithe");
    finish(&mut p, b, &["ability", "steal"]);
    let movie = replay(&p, Side::Runner);
    assert!(
        movie["views"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["corp"].get("deckOrder").is_none())
    );
    let targets = movie["moves"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["kind"] == "select")
        .flat_map(|a| a["targets"].as_array().into_iter().flatten())
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(
        targets,
        [
            json!({"id":"offworld_office"}),
            json!({"id":"hedge_fund"}),
            json!({"id":"tithe"})
        ]
    );
}
