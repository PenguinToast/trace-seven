//! Validate the shipped books through both presentation formats. Reconstruct
//! the server rows a browser receives so remembered faces cannot disappear
//! from delta tapes while remaining present in expanded frames.
use super::*;
use trace7_live::manual::{
    CURRENT_TIMING, Kind,
    cards::{Modifier, definition},
    id,
};

pub(super) fn books() -> impl Iterator<Item = Value> {
    [
        include_str!("../../../../../../../puzzles/catalog.json"),
        include_str!("../../../../../../../puzzles/expansion.json"),
    ]
    .into_iter()
    .flat_map(|book| serde_json::from_str::<Vec<Value>>(book).unwrap())
}

#[test]
fn earlier_printed_editions_recover_the_exact_program_step_but_never_replace_edits() {
    for original in books() {
        let edition = u8::try_from(original["solutionVersion"].as_u64().unwrap()).unwrap();
        assert!((6..=CURRENT_TIMING).contains(&edition));
        for version in edition..=CURRENT_TIMING {
            let mut authored = original.clone();
            authored["solutionVersion"] = version.into();
            assert_eq!(catalog(&authored), &authored);
        }
        for version in [None, Some(4), Some(5)]
            .into_iter()
            .chain((6..edition).map(Some))
        {
            let mut previous = original.clone();
            if let Some(v) = version {
                previous["solutionVersion"] = v.into();
            } else {
                previous.as_object_mut().unwrap().remove("solutionVersion");
            }
            if previous["id"] == "leapfrog" && version.unwrap_or(1) < 6 {
                let removed = previous["moves"].as_array_mut().unwrap().remove(3);
                assert_eq!(removed["card"]["id"], "flux_capacitor");
                if version == Some(5) {
                    let mut edited = previous.clone();
                    edited["title"] = "Edited".into();
                    assert_eq!(catalog(&edited), &edited);
                    assert!(verify(&edited, Side::Runner, 0).is_ok());
                }
            }
            assert_eq!(
                *catalog(&previous),
                original,
                "{} {version:?}",
                original["id"]
            );
        }
    }
}

fn restore_servers(current: &mut Value, delta: &Value) {
    if let Some(servers) = delta.get("servers") {
        *current = servers.clone();
    }
    if let Some(changes) = delta["serverChanges"].as_object() {
        for (i, site) in changes {
            let row = current[i.parse::<usize>().unwrap()]
                .as_object_mut()
                .unwrap();
            for (field, value) in site.as_object().unwrap() {
                if value.is_null() {
                    row.remove(field);
                } else {
                    row.insert(field.clone(), value.clone());
                }
            }
        }
    }
}

fn check_line(p: &Value, side: Side, line: usize) -> Result<()> {
    let reply = tape(p, side, line, &json!({"formatVersion":3}))?;
    let stored = serde_json::from_slice::<Value>(&serde_json::to_vec(&reply).unwrap()).unwrap();
    let steps = stored["steps"].as_array().unwrap();
    let movie = tape(p, side, line, &json!({}))?;
    let views = movie["views"].as_array().unwrap();
    assert_eq!(views.len(), steps.len());
    assert_eq!(
        views.len(),
        movie["decisionMessages"].as_array().unwrap().len()
    );
    assert!(views[0]["winner"].is_null());
    assert_eq!(views.last().unwrap()["winner"], side.name());
    let mut servers = Value::Null;
    let mut winner = Value::Null;
    let mut remembered = false;
    for (i, (step, v)) in steps.iter().zip(views).enumerate() {
        let movement = &step["move"];
        assert_ne!(movement["kind"], "legacy");
        if i != 0 && movement["actor"] != side.name() {
            assert_eq!(*movement, json!({"kind":"private","actor":side.other()}));
        }
        let delta = &step["board"];
        restore_servers(&mut servers, delta);
        if let Some(w) = delta.get("winner") {
            winner = w.clone();
        }
        assert_eq!(winner, v["winner"]);
        assert_eq!(v["side"], side.name());
        if v["decision"] == side.other().name() && winner.is_null() {
            assert_eq!(v["actions"], json!([]));
            assert_eq!(
                steps[i + 1]["move"],
                json!({"kind":"private","actor":side.other()})
            );
        }
        if side.is_corp() {
            continue;
        }
        for (site, expanded) in servers
            .as_array()
            .unwrap()
            .iter()
            .zip(v["servers"].as_array().unwrap())
        {
            for pile in ["ice", "root"] {
                let rows = site[pile].as_array().unwrap();
                assert_eq!(rows.len(), expanded[pile].as_array().unwrap().len());
                for (j, f) in rows.iter().enumerate() {
                    let other = &expanded[pile][j];
                    assert_eq!(f["id"], other["id"]);
                    assert_eq!(f["seenId"], other["seenId"]);
                    if f["id"].is_null() && f["seenId"] == "manegarm_skunkworks" {
                        assert_ne!(i, 0);
                        remembered = true;
                    }
                    if let Some(print) = f["id"].as_str()
                        && f["rezzed"] != true
                        && f["facedown"] != true
                    {
                        let address = id(print).unwrap();
                        assert!(
                            address.card().kind == Kind::Agenda
                                || definition(address)
                                    .unwrap()
                                    .modifiers
                                    .contains(&Modifier::InstallFaceup),
                            "{} {i} shows {print}",
                            p["id"]
                        );
                    }
                }
            }
        }
    }
    assert_eq!(winner, side.name());
    if p["id"] == "cold-call" {
        assert!(remembered);
    }
    Ok(())
}

#[test]
fn every_published_line_reaches_a_winning_side_safe_example_in_both_tape_formats() {
    let mut unique = std::collections::HashSet::new();
    let mut failures = Vec::new();
    for p in books() {
        assert!(unique.insert(p["id"].as_str().unwrap().to_owned()));
        let side = Side::deserialize(&p["side"]).unwrap();
        for (line, _) in super::super::lines(&p).enumerate() {
            if let Err(error) = check_line(&p, side, line) {
                failures.push(format!("{} line {line} {error}", p["id"]));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
