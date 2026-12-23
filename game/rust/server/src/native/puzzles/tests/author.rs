use super::*;

fn play(p: &Value) -> Result<Value, String> {
    author_recording(&json!({"mode":"record","puzzle":p}))
}

#[test]
fn optional_builder_notes_are_not_a_substitute_for_official_hints() {
    let all: Vec<Value> =
        serde_json::from_str(include_str!("../../../../../../puzzles/catalog.json")).unwrap();
    let mut p = all
        .into_iter()
        .find(|p| p["id"] == "pocket-change")
        .unwrap();
    let hints = p.as_object_mut().unwrap().remove("hints").unwrap();
    let insight = p.as_object_mut().unwrap().remove("insight").unwrap();
    let empty = validate_draft(&p).unwrap();
    assert_eq!(empty["hints"], json!(["", ""]));
    assert_eq!(empty["insight"], "");
    for notes in [
        json!({}),
        json!({"hints":[],"insight":insight}),
        json!({"hints":[hints[0]]}),
        json!({"hints":["",hints[1]],"insight":insight}),
        json!({"hints":hints}),
    ] {
        let mut position = p.clone();
        position
            .as_object_mut()
            .unwrap()
            .extend(notes.as_object().unwrap().clone());
        let report = play(&position).unwrap();
        assert_eq!(report["verified"], true, "{}", report["error"]);
        assert_eq!(report["moves"], p["moves"]);
        assert!(catalog::check(&position, &mut Default::default()).is_err());
    }
}

#[test]
fn stale_moves_stop_at_the_last_valid_frame_but_missing_intel_keeps_the_win_visible() {
    let mut p = author_sample();
    p["moves"] = json!([
        {"actor":"corp","kind":"advance","card":{"id":"offworld_office"},"credits":1},
        {"actor":"corp","kind":"score","card":{"id":"offworld_office"}}
    ]);
    assert_eq!(play(&p).unwrap()["verified"], true);
    let mut stale = p.clone();
    stale["corp"]["credits"] = 0.into();
    let result = play(&stale).unwrap();
    assert_eq!(result["validCount"], 0);
    assert_eq!(result["moves"], p["moves"]);
    assert_eq!(result["verified"], false);
    assert!(result["error"].is_object());
    for missing in [
        json!({"title":" "}),
        json!({"intel":[" "]}),
        json!({"intel":[{"zone":"hq","start":5}]}),
    ] {
        let mut draft = p.clone();
        draft
            .as_object_mut()
            .unwrap()
            .extend(missing.as_object().unwrap().clone());
        let report = play(&draft).unwrap();
        assert_eq!(report["validCount"], 2);
        assert_eq!(report["view"]["winner"], "corp");
        assert_eq!(report["verified"], false);
        assert!(report["error"].is_object());
        assert!(catalog::check(&draft, &mut Default::default()).is_err());
    }
}

#[test]
fn raw_browser_input_cannot_inject_scripts_unavailable_cards_or_excess_inventory() {
    let mut p = author_sample();
    p["side"] = "runner".into();
    p["target"]["kind"] = "steal".into();
    assert!(validate_draft(&p).is_ok());
    for unsafe_input in [
        json!({"hints":["a","b","c"]}),
        json!({"hints":[null]}),
        json!({"hints":["\0"]}),
        json!({"insight":"x".repeat(2001)}),
        json!({"art":"heist_agenda_salvage"}),
        json!({"flags":{"other":1}}),
        json!({"rig":[{"id":"cleaver","counters":{"constructor":2}}]}),
        json!({"replies":[{}]}),
        json!({"servers":[{"id":"hq","root":["offworld_office"]}]}),
        json!({"runner":{"identity":p["runner"]["identity"],"credits":5,"deck":vec!["cleaver";100],"hand":vec!["unity";100]}}),
        json!({"rig":vec!["cleaver";30],"servers":[{"id":"hq","ice":vec!["maskirovka";21]}]}),
    ] {
        let mut input = p.clone();
        input
            .as_object_mut()
            .unwrap()
            .extend(unsafe_input.as_object().unwrap().clone());
        assert!(validate_draft(&input).is_err(), "{unsafe_input}");
    }
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn rewinding_a_shared_attempt_rechecks_the_ice_and_selects_a_winning_demonstration() {
    use super::session::{create, publish, replicas, solve, stamp};
    use crate::native::matches;
    use trace7_live::manual::Side;
    replicas(async |_db,left,right| {
        let author=left.peer("author").await;
        let solver=right.peer("solver").await;
        let mut p=matches::sample_position(Side::Runner);
        p["clicks"]=3.into();
        p["servers"][1]["ice"]=json!([{"id":"maskirovka","rezzed":false}]);
        let run=json!({"actor":"runner","kind":"run","server":"remote1"});
        let approach=json!({"actor":"runner","kind":"approach","server":"remote1"});
        let steal=json!({"actor":"runner","kind":"steal","card":{"id":"offworld_office"},"credits":0});
        let opening=author_recording(&json!({"mode":"record","puzzle":p,"moves":[run],"capture":true})).unwrap();
        let at=&opening["offer"]["step"]["at"];
        assert!(at.is_object());
        let pass=json!({"kind":"pass","actor":"corp"});
        let rez=json!({"kind":"rez","actor":"corp","card":{"id":"maskirovka"},"credits":3});
        let breaker=json!({"actor":"runner","kind":"break","breaker":{"id":"cleaver"},"credits":1,"clicks":0,"ice":{"id":"maskirovka"},"subroutines":[0,1]});
        p["moves"]=json!([run,breaker,approach,steal]);
        p["decisions"]=json!([]);
        p["alternatives"]=json!([{
            "moves":[{"kind":"credit","actor":"runner"},run,approach,steal],
            "decisions":[{"at":at,"move":pass,"when":{"all":[
                {"zone":"rig","card":"cleaver","atLeast":1},{"side":"runner","resource":"credits","atLeast":6}
            ]}}]
        }]);
        matches::check_scripts(&p,true).unwrap();
        p["decisions"]=json!([{"at":at,"move":rez}]);
        p["alternatives"].as_array_mut().unwrap().push(json!({
            "defense":true,"moves":[{"kind":"draw","actor":"runner"},run],
            "decisions":[{"at":at,"move":pass,"when":{"zone":"grip","card":"unity","equals":1}}]
        }));
        let draft=create(&author,&p).await;
        let posted=publish(&author,&draft,"link").await;
        let publication=&posted["publication"];
        let id=solver.send("solo",json!({"puzzle":publication["id"],"puzzleKey":publication["key"]})).await;
        let mut first=None;
        for (i,line) in super::super::lines(&p).enumerate() {
            let mut script=line.clone();
            script["side"]="runner".into();
            if line["defense"]==true {
                script["moves"].as_array_mut().unwrap().extend([approach.clone(),steal.clone()]);
            }
            let won=solve(&solver,&id,&script).await;
            assert_eq!(won["view"]["winner"],"runner");
            let tape=solver.send("puzzleSolution",json!({"match":id,"formatVersion":3})).await;
            let steps=tape["steps"].as_array().unwrap();
            let moves=steps.iter().filter(|s|s["move"]["actor"]=="runner").map(|s|s["move"]["kind"].clone()).collect::<Vec<_>>();
            let expected=if i==1 {&p["alternatives"][0]} else {&p};
            assert_eq!(moves,expected["moves"].as_array().unwrap().iter().map(|m|m["kind"].clone()).collect::<Vec<_>>());
            if i==0 {first=Some(tape["steps"].clone());}
            if i==2 {assert_eq!(first.as_ref().unwrap(),&tape["steps"]);}
            if i<2 {
                let mut rewind=stamp(&won);
                rewind["to"]=0.into();
                solver.send("rewind",rewind).await;
            }
        }
    }).await;
}
