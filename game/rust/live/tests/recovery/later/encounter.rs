//! An encounter can resume with granted rows, a committed break or
//! a trace already in progress. Recreate the physical rows before applying
//! archived commitments, keeping repeated printed instructions distinct.
use super::{Action, Checkpoint, Game, Phase, Runner, Uid, Value, Window, instructions, json};

pub(super) fn restore(
    g: &mut Game,
    seed: &str,
    route: &Value,
    archive: &Checkpoint<'_>,
    lookup: impl Fn(&str) -> Uid + Copy,
) {
    let mut route = route.clone();
    let saved = archive.root.get("run").unwrap();
    let mut grants = Vec::new();
    let printed = saved
        .get("subs")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(index, sub)| {
            let row = sub.get("instruction").unwrap().as_array().unwrap();
            let print = row[0].as_str().unwrap();
            if let Some(n) = row[1].as_i64() {
                return instructions::Address::Printed(print, n);
            }
            let id = trace7_rules::id(print).unwrap();
            match row[1].as_str().unwrap() {
                "granted" => {
                    let target = route["ice"].as_str().unwrap();
                    if let Some(prefix) = saved.get("beforeSubs") {
                        let [copy] = prefix.as_array().unwrap() else {
                            unreachable!()
                        };
                        assert_eq!(
                            copy.get("$subroutine").unwrap().as_array().unwrap()[0].as_str(),
                            Some(print)
                        );

                        return instructions::Address::Granted(id);
                    }
                    let [copy] = saved
                        .get("gainedSubs")
                        .unwrap()
                        .get(target)
                        .unwrap()
                        .as_array()
                        .unwrap()
                    else {
                        panic!("ambiguous grant")
                    };
                    assert_eq!(
                        copy.get("$subroutine").unwrap().as_array().unwrap()[0].as_str(),
                        Some(print)
                    );
                    grants.push(json!({"Target":[lookup(target),id]}));
                    instructions::Address::Granted(id)
                }
                slot => {
                    assert_eq!(print, "winchester");
                    assert_eq!(["trash-program", "trash-hardware", "end-run"][index], slot);
                    if index == 2 {
                        instructions::Address::Extra(id)
                    } else {
                        instructions::Address::Printed(print, index as i64 + 1)
                    }
                }
            }
        })
        .collect::<Vec<_>>();
    if !grants.is_empty() {
        route["grants"] = json!(grants);
    }
    instructions::restore_run(g, seed, &route, &printed, lookup);
    g.phase = Phase::Run;
    g.side = Runner;
    g.passed = false;
}

pub(super) fn resolve_row(g: &mut Game, parent: &Value, lookup: impl Fn(&str) -> Uid) {
    let r = g.run.as_mut().unwrap();
    assert_eq!(r.phase, Window::EncounterIce);
    r.successful = false;
    if let Some(class) = parent.get("kindChosen") {
        let ice = r.ice.unwrap();
        r.card_types
            .push((ice, serde_json::from_value(class.clone()).unwrap()));
    }
    if parent["blocked"] == true {
        let mut state = json!(r);
        state["breaks"] = json!({"no_access":true,"bonuses":[],"targets":[],"skip":0,"skip_next":0,"block_next":false,"blocked":false});
        state["prevent_breach"] = json!(true);
        *r = serde_json::from_value(state).unwrap();
    }
    if let Some(n) = parent["paid"].as_i64() {
        g.corp.credits += i16::try_from(n).unwrap();
    }
    let hit = r.subs.iter_mut().rev().find(|x| x.fired).unwrap();
    hit.fired = false;
    g.manual_windows = [true; 2];
    g.passed = true;
    g.apply(Action::Continue).unwrap();
    if let Some(uid) = parent["target"].as_str().map(lookup) {
        g.apply(Action::Select(uid)).unwrap();
    }
    for a in parent["prior"].as_array().unwrap() {
        let action: Action = serde_json::from_value(a.clone()).unwrap();
        assert!(g.actions().contains(&action), "pending {:?}", g.actions());
        g.apply(action).unwrap();
    }
}

pub(super) fn pay_break(g: &mut Game, parent: &Value) {
    use trace7_rules::run::Choice;
    if let Some(i) = parent["paid"].as_u64() {
        let row = usize::try_from(i).unwrap();
        let r = g.run.as_mut().unwrap();
        assert!(r.subs[row].broken);
        r.subs[row].broken = false;
        g.runner.clicks += 1;
        g.apply(Action::Encounter(Choice::ClickBreak(1))).unwrap();
        g.apply(Action::Encounter(Choice::Sub(row))).unwrap();
    } else {
        g.apply(Action::Encounter(Choice::GripBreak)).unwrap();
    }
}
